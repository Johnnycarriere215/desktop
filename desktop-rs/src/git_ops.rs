use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config;

const MAX_DIFF_LINES: usize = 5000;
const MAX_PREVIEW_BYTES: u64 = 2_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    Untracked,
    Conflicted,
}

impl ChangeKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Added => "Added",
            Self::Modified => "Modified",
            Self::Deleted => "Deleted",
            Self::Renamed => "Renamed",
            Self::Untracked => "Added",
            Self::Conflicted => "Conflicted",
        }
    }
}

#[derive(Clone, Debug)]
pub struct FileChange {
    pub path: String,
    pub old_path: Option<String>,
    pub kind: ChangeKind,
    pub staged: bool,
}

#[derive(Clone, Debug)]
pub struct CommitInfo {
    pub oid: String,
    pub short: String,
    pub author: String,
    pub email: String,
    pub timestamp: i64,
    pub summary: String,
}

#[derive(Clone, Debug)]
pub struct CommitFile {
    pub path: String,
    pub additions: u32,
    pub deletions: u32,
    pub binary: bool,
}

#[derive(Clone, Debug)]
pub struct CommitDetails {
    pub oid: String,
    pub short: String,
    pub author: String,
    pub timestamp: i64,
    pub summary: String,
    pub body: String,
    pub files: Vec<CommitFile>,
}

#[derive(Clone, Debug)]
pub struct RepoSnapshot {
    pub root: PathBuf,
    pub name: String,
    pub branch: String,
    pub detached: bool,
    pub has_commits: bool,
    pub changes: Vec<FileChange>,
    pub branches: Vec<String>,
    pub ahead: usize,
    pub behind: usize,
    pub remote_name: Option<String>,
    pub remote_url: Option<String>,
    pub has_upstream: bool,
    pub last_fetched: Option<i64>,
    pub history: Vec<CommitInfo>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffKind {
    Hunk,
    Add,
    Delete,
    Context,
}

#[derive(Clone, Debug)]
pub struct DiffLine {
    pub old: Option<u32>,
    pub new: Option<u32>,
    pub kind: DiffKind,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct DiffView {
    pub lines: Vec<DiffLine>,
    pub binary: bool,
    pub too_large: bool,
    pub truncated: bool,
    pub additions: usize,
    pub deletions: usize,
    pub max_chars: usize,
    pub error: Option<String>,
    pub empty_file: bool,
}

impl DiffView {
    fn error(message: String) -> Self {
        Self {
            error: Some(message),
            ..Default::default()
        }
    }
}

fn build_command<S: AsRef<OsStr>>(
    cwd: Option<&Path>,
    args: &[S],
    token: Option<&str>,
) -> Result<Command, String> {
    let mut cmd = Command::new("git");
    cmd.arg("-c")
        .arg("core.quotepath=false")
        .arg("-c")
        .arg("core.pager=cat");
    if let Some(token) = token {
        let askpass = config::ensure_askpass()?;
        cmd.arg("-c").arg("credential.helper=");
        cmd.env("GIT_ASKPASS", askpass);
        cmd.env("GIT_TERMINAL_PROMPT", "0");
        cmd.env("GH_DESKTOP_TOKEN", token);
        cmd.env("GH_DESKTOP_USER", "x-access-token");
    }
    if let Some(cwd) = cwd {
        cmd.arg("-C").arg(cwd);
    }
    cmd.args(args);
    cmd.env("LC_ALL", "C");
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    Ok(cmd)
}

fn git_output<S: AsRef<OsStr>>(
    cwd: Option<&Path>,
    args: &[S],
    token: Option<&str>,
) -> Result<Output, String> {
    build_command(cwd, args, token)?
        .output()
        .map_err(|e| format!("Could not start git: {e}"))
}

fn clean_git_error(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if text.is_empty() {
        text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    }
    let lines: Vec<&str> = text
        .lines()
        .map(|line| line.trim_end())
        .filter(|line| !line.trim().is_empty())
        .take(10)
        .collect();
    let mut joined = lines.join("\n");
    if joined.len() > 1800 {
        joined.truncate(1800);
        joined.push_str("...");
    }
    if joined.is_empty() {
        "git failed without an error message.".to_string()
    } else {
        joined
    }
}

fn git_ok<S: AsRef<OsStr>>(
    cwd: Option<&Path>,
    args: &[S],
    token: Option<&str>,
) -> Result<String, String> {
    let output = git_output(cwd, args, token)?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_string())
    } else {
        Err(clean_git_error(&output))
    }
}

fn git_text(repo: &Path, args: &[&str]) -> Result<String, String> {
    git_ok(Some(repo), args, None).map(|value| value.trim().to_string())
}

fn parse_hunk_header(line: &str) -> (u32, u32) {
    let mut old = 1u32;
    let mut new = 1u32;
    let mut parts = line.split_whitespace();
    let _ = parts.next();
    if let Some(token) = parts.next() {
        if let Some(rest) = token.strip_prefix('-') {
            old = rest
                .split(',')
                .next()
                .and_then(|value| value.parse().ok())
                .unwrap_or(1);
        }
    }
    if let Some(token) = parts.next() {
        if let Some(rest) = token.strip_prefix('+') {
            new = rest
                .split(',')
                .next()
                .and_then(|value| value.parse().ok())
                .unwrap_or(1);
        }
    }
    (old, new)
}

struct ParsedPatch {
    lines: Vec<DiffLine>,
    binary: bool,
    truncated: bool,
    additions: usize,
    deletions: usize,
    max_chars: usize,
}

fn display_columns(text: &str) -> usize {
    text.chars().map(|ch| if ch == '\t' { 4 } else { 1 }).sum()
}

fn parse_patch(text: &str) -> ParsedPatch {
    let binary = text.contains("Binary files ") || text.contains("GIT binary patch");
    let mut parsed = ParsedPatch {
        lines: Vec::new(),
        binary,
        truncated: false,
        additions: 0,
        deletions: 0,
        max_chars: 0,
    };
    if binary {
        return parsed;
    }

    let mut in_hunk = false;
    let mut old_line = 0u32;
    let mut new_line = 0u32;

    let push_line = |line: DiffLine, parsed: &mut ParsedPatch| {
        parsed.max_chars = parsed.max_chars.max(display_columns(&line.text));
        if parsed.lines.len() < MAX_DIFF_LINES {
            parsed.lines.push(line);
        } else {
            parsed.truncated = true;
        }
    };

    for line in text.lines() {
        if line.starts_with("@@ ") {
            let (old, new) = parse_hunk_header(line);
            old_line = old;
            new_line = new;
            in_hunk = true;
            push_line(
                DiffLine {
                    old: None,
                    new: None,
                    kind: DiffKind::Hunk,
                    text: line.to_string(),
                },
                &mut parsed,
            );
            continue;
        }
        if !in_hunk {
            continue;
        }
        if line.starts_with('\\') {
            continue;
        }

        if let Some(rest) = line.strip_prefix('+') {
            parsed.additions += 1;
            push_line(
                DiffLine {
                    old: None,
                    new: Some(new_line),
                    kind: DiffKind::Add,
                    text: rest.to_string(),
                },
                &mut parsed,
            );
            new_line += 1;
        } else if let Some(rest) = line.strip_prefix('-') {
            parsed.deletions += 1;
            push_line(
                DiffLine {
                    old: Some(old_line),
                    new: None,
                    kind: DiffKind::Delete,
                    text: rest.to_string(),
                },
                &mut parsed,
            );
            old_line += 1;
        } else if let Some(rest) = line.strip_prefix(' ') {
            push_line(
                DiffLine {
                    old: Some(old_line),
                    new: Some(new_line),
                    kind: DiffKind::Context,
                    text: rest.to_string(),
                },
                &mut parsed,
            );
            old_line += 1;
            new_line += 1;
        }
    }
    parsed
}

fn diff_from_patch(text: &str) -> DiffView {
    let parsed = parse_patch(text);
    DiffView {
        lines: parsed.lines,
        binary: parsed.binary,
        truncated: parsed.truncated,
        additions: parsed.additions,
        deletions: parsed.deletions,
        max_chars: parsed.max_chars,
        ..Default::default()
    }
}

fn parse_status(stdout: &[u8]) -> (String, bool, bool, bool, usize, usize, Vec<FileChange>) {
    let text = String::from_utf8_lossy(stdout);
    let mut tokens = text.split('\0');
    let mut branch = "HEAD".to_string();
    let mut detached = false;
    let mut has_commits = false;
    let mut has_upstream = false;
    let mut ahead = 0usize;
    let mut behind = 0usize;
    let mut changes = Vec::new();

    while let Some(token) = tokens.next() {
        if token.is_empty() {
            continue;
        }
        if let Some(value) = token.strip_prefix("# branch.oid ") {
            has_commits = value.trim() != "(initial)";
        } else if let Some(value) = token.strip_prefix("# branch.head ") {
            let value = value.trim();
            if value == "(detached)" {
                detached = true;
                branch = "HEAD".to_string();
            } else {
                branch = value.to_string();
            }
        } else if token.starts_with("# branch.upstream ") {
            has_upstream = true;
        } else if let Some(value) = token.strip_prefix("# branch.ab ") {
            for part in value.split_whitespace() {
                if let Some(count) = part.strip_prefix('+') {
                    ahead = count.parse().unwrap_or(0);
                } else if let Some(count) = part.strip_prefix('-') {
                    behind = count.parse().unwrap_or(0);
                }
            }
        } else if let Some(rest) = token.strip_prefix("1 ") {
            let parts: Vec<&str> = rest.splitn(8, ' ').collect();
            if parts.len() >= 8 {
                let xy: Vec<char> = parts[0].chars().collect();
                if xy.len() >= 2 {
                    let x = xy[0];
                    let y = xy[1];
                    let staged = x != '.' && y == '.';
                    let effective = if y != '.' { y } else { x };
                    let kind = match effective {
                        'A' => ChangeKind::Added,
                        'D' => ChangeKind::Deleted,
                        'R' => ChangeKind::Renamed,
                        _ => ChangeKind::Modified,
                    };
                    changes.push(FileChange {
                        path: parts[7].to_string(),
                        old_path: None,
                        kind,
                        staged,
                    });
                }
            }
        } else if let Some(rest) = token.strip_prefix("2 ") {
            let parts: Vec<&str> = rest.splitn(9, ' ').collect();
            let old_path = tokens.next().map(|value| value.to_string());
            if parts.len() >= 9 {
                let xy: Vec<char> = parts[0].chars().collect();
                if xy.len() >= 2 {
                    let x = xy[0];
                    let y = xy[1];
                    let staged = x != '.' && y == '.';
                    changes.push(FileChange {
                        path: parts[8].to_string(),
                        old_path,
                        kind: ChangeKind::Renamed,
                        staged,
                    });
                }
            }
        } else if let Some(rest) = token.strip_prefix("u ") {
            let parts: Vec<&str> = rest.splitn(10, ' ').collect();
            if parts.len() >= 10 {
                changes.push(FileChange {
                    path: parts[9].to_string(),
                    old_path: None,
                    kind: ChangeKind::Conflicted,
                    staged: false,
                });
            }
        } else if let Some(path) = token.strip_prefix("? ") {
            changes.push(FileChange {
                path: path.to_string(),
                old_path: None,
                kind: ChangeKind::Untracked,
                staged: false,
            });
        }
    }

    (
        branch,
        detached,
        has_commits,
        has_upstream,
        ahead,
        behind,
        changes,
    )
}

fn untracked_diff(root: &Path, path: &str) -> DiffView {
    let full_path = root.join(path);
    let metadata = match fs::metadata(&full_path) {
        Ok(metadata) => metadata,
        Err(error) => return DiffView::error(format!("Could not read file: {error}")),
    };
    if metadata.len() > MAX_PREVIEW_BYTES {
        return DiffView {
            too_large: true,
            ..Default::default()
        };
    }
    let bytes = match fs::read(&full_path) {
        Ok(bytes) => bytes,
        Err(error) => return DiffView::error(format!("Could not read file: {error}")),
    };
    if bytes.iter().take(8000).any(|byte| *byte == 0) {
        return DiffView {
            binary: true,
            ..Default::default()
        };
    }
    let text = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => {
            return DiffView {
                binary: true,
                ..Default::default()
            }
        }
    };
    let mut lines = Vec::new();
    let mut additions = 0usize;
    let mut truncated = false;
    let mut max_chars = 0usize;
    for (index, line) in text.lines().enumerate() {
        additions += 1;
        max_chars = max_chars.max(display_columns(line));
        if lines.len() < MAX_DIFF_LINES {
            lines.push(DiffLine {
                old: None,
                new: Some((index + 1) as u32),
                kind: DiffKind::Add,
                text: line.to_string(),
            });
        } else {
            truncated = true;
        }
    }
    DiffView {
        empty_file: additions == 0,
        additions,
        truncated,
        max_chars,
        lines,
        ..Default::default()
    }
}

pub fn file_diff(root: &Path, change: &FileChange, has_commits: bool) -> DiffView {
    if change.kind == ChangeKind::Untracked {
        return untracked_diff(root, &change.path);
    }
    let full_path = root.join(&change.path);
    if let Ok(metadata) = fs::metadata(&full_path) {
        if metadata.len() > MAX_PREVIEW_BYTES {
            return DiffView {
                too_large: true,
                ..Default::default()
            };
        }
    }

    let mut args: Vec<String> = vec!["diff".to_string()];
    if has_commits {
        args.push("HEAD".to_string());
    } else {
        args.push("--cached".to_string());
    }
    args.extend(
        [
            "--no-color",
            "--no-ext-diff",
            "--unified=3",
            "--",
            change.path.as_str(),
        ]
        .iter()
        .map(|value| value.to_string()),
    );
    match git_output(Some(root), &args, None) {
        Ok(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout);
            let mut view = diff_from_patch(&text);
            view.empty_file = view.lines.is_empty() && !view.binary;
            view
        }
        Ok(output) => DiffView::error(clean_git_error(&output)),
        Err(error) => DiffView::error(error),
    }
}

pub fn snapshot(path: &Path) -> Result<RepoSnapshot, String> {
    let root_text = git_text(path, &["rev-parse", "--show-toplevel"])
        .map_err(|_| "That folder is not a Git repository.".to_string())?;
    if root_text.is_empty() {
        return Err("That folder is not a Git repository.".to_string());
    }
    let root = PathBuf::from(root_text);
    let name = root
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "repository".to_string());

    let status_output = git_output(
        Some(&root),
        &[
            "status",
            "--porcelain=v2",
            "--branch",
            "--untracked-files=all",
            "-z",
        ],
        None,
    )?;
    if !status_output.status.success() {
        return Err(clean_git_error(&status_output));
    }
    let (branch, detached, has_commits, has_upstream, ahead, behind, changes) =
        parse_status(&status_output.stdout);

    let branches = git_ok(
        Some(&root),
        &[
            "for-each-ref",
            "--sort=refname",
            "--format=%(refname:short)",
            "refs/heads",
        ],
        None,
    )
    .map(|text| {
        text.lines()
            .map(|line| line.trim().to_string())
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
    })
    .unwrap_or_default();

    let remotes = git_ok(Some(&root), &["remote"], None).unwrap_or_default();
    let remote_names: Vec<String> = remotes
        .lines()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect();
    let remote_name = if remote_names.iter().any(|name| name == "origin") {
        Some("origin".to_string())
    } else {
        remote_names.first().cloned()
    };
    let remote_url = remote_name.as_ref().and_then(|remote| {
        git_ok(Some(&root), &["remote", "get-url", remote.as_str()], None)
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    });

    let history = history(&root, 120).unwrap_or_default();
    let last_fetched = git_text(&root, &["rev-parse", "--git-path", "FETCH_HEAD"])
        .ok()
        .map(|path| {
            let path = PathBuf::from(path.trim());
            if path.is_absolute() {
                path
            } else {
                root.join(path)
            }
        })
        .and_then(|path| fs::metadata(path).ok())
        .and_then(|metadata| metadata.modified().ok())
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs() as i64);

    Ok(RepoSnapshot {
        root,
        name,
        branch,
        detached,
        has_commits,
        changes,
        branches,
        ahead,
        behind,
        remote_name,
        remote_url,
        has_upstream,
        last_fetched,
        history,
    })
}

pub fn stage_file(root: &Path, change: &FileChange) -> Result<(), String> {
    let mut args: Vec<String> = vec!["add".to_string(), "-A".to_string(), "--".to_string()];
    args.push(change.path.clone());
    if let Some(old_path) = &change.old_path {
        args.push(old_path.clone());
    }
    git_ok(Some(root), &args, None).map(|_| ())
}

pub fn unstage_file(root: &Path, change: &FileChange, has_commits: bool) -> Result<(), String> {
    if has_commits {
        let mut args: Vec<String> = vec![
            "reset".to_string(),
            "-q".to_string(),
            "HEAD".to_string(),
            "--".to_string(),
        ];
        args.push(change.path.clone());
        if let Some(old_path) = &change.old_path {
            args.push(old_path.clone());
        }
        git_ok(Some(root), &args, None).map(|_| ())
    } else {
        let args = vec![
            "rm".to_string(),
            "--cached".to_string(),
            "-q".to_string(),
            "--".to_string(),
            change.path.clone(),
        ];
        git_ok(Some(root), &args, None).map(|_| ())
    }
}

pub fn stage_all(root: &Path) -> Result<(), String> {
    git_ok(Some(root), &["add", "-A"], None).map(|_| ())
}

pub fn unstage_all(root: &Path, has_commits: bool) -> Result<(), String> {
    if has_commits {
        git_ok(Some(root), &["reset", "-q", "HEAD"], None).map(|_| ())
    } else {
        git_ok(Some(root), &["rm", "--cached", "-r", "-q", "--", "."], None).map(|_| ())
    }
}

fn configured_value(repo: &Path, key: &str) -> Option<String> {
    git_text(repo, &["config", "--get", key])
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn resolve_identity(
    repo: &Path,
    fallback_name: &str,
    fallback_email: &str,
) -> Result<(String, String), String> {
    let name = configured_value(repo, "user.name")
        .or_else(|| {
            let value = fallback_name.trim();
            (!value.is_empty()).then(|| value.to_string())
        })
        .ok_or_else(|| {
            "Git author name is not set. Open Preferences and add your name.".to_string()
        })?;
    let email = configured_value(repo, "user.email")
        .or_else(|| {
            let value = fallback_email.trim();
            (!value.is_empty()).then(|| value.to_string())
        })
        .ok_or_else(|| {
            "Git author email is not set. Open Preferences and add your email.".to_string()
        })?;
    Ok((name, email))
}

pub fn commit_changes(
    root: &Path,
    summary: &str,
    description: &str,
    fallback_name: &str,
    fallback_email: &str,
) -> Result<String, String> {
    let summary = summary.trim();
    if summary.is_empty() {
        return Err("Enter a commit summary first.".to_string());
    }
    let (name, email) = resolve_identity(root, fallback_name, fallback_email)?;
    let mut args: Vec<String> = vec![
        "-c".to_string(),
        format!("user.name={name}"),
        "-c".to_string(),
        format!("user.email={email}"),
        "commit".to_string(),
        "-m".to_string(),
        summary.to_string(),
    ];
    let description = description.trim();
    if !description.is_empty() {
        args.push("-m".to_string());
        args.push(description.to_string());
    }
    match git_output(Some(root), &args, None) {
        Ok(output) if output.status.success() => git_text(root, &["rev-parse", "--short", "HEAD"]),
        Ok(output) => {
            let error = clean_git_error(&output);
            if error.to_ascii_lowercase().contains("nothing to commit") {
                Err("There are no staged changes to commit.".to_string())
            } else {
                Err(error)
            }
        }
        Err(error) => Err(error),
    }
}

pub fn checkout_branch(root: &Path, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Branch name is empty.".to_string());
    }
    git_ok(Some(root), &["checkout", name], None).map(|_| ())
}

pub fn create_branch(root: &Path, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Enter a branch name first.".to_string());
    }
    git_ok(Some(root), &["check-ref-format", "--branch", name], None)
        .map_err(|_| "That branch name is not valid.".to_string())?;
    git_ok(Some(root), &["checkout", "-b", name], None).map(|_| ())
}

pub fn create_repository(
    parent: &Path,
    name: &str,
    readme: bool,
    fallback_name: &str,
    fallback_email: &str,
) -> Result<PathBuf, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Enter a repository name.".to_string());
    }
    if name == "." || name == ".." || name.contains('/') || name.contains('\\') {
        return Err("That repository name is not valid.".to_string());
    }
    let target = parent.join(name);
    if target.exists() {
        let empty = fs::read_dir(&target)
            .map(|mut entries| entries.next().is_none())
            .unwrap_or(false);
        if !empty {
            return Err(format!(
                "A folder named \"{}\" already exists in that location.",
                name
            ));
        }
    } else {
        fs::create_dir_all(&target)
            .map_err(|e| format!("Could not create repository folder: {e}"))?;
    }
    git_ok(Some(&target), &["init", "-q"], None)?;
    let _ = git_ok(
        Some(&target),
        &["symbolic-ref", "HEAD", "refs/heads/main"],
        None,
    );
    if readme {
        let readme_text = format!("# {name}\n");
        fs::write(target.join("README.md"), readme_text)
            .map_err(|e| format!("Could not create README.md: {e}"))?;
        git_ok(Some(&target), &["add", "--", "README.md"], None)?;
        if let Ok((author_name, author_email)) =
            resolve_identity(&target, fallback_name, fallback_email)
        {
            let name_arg = format!("user.name={author_name}");
            let email_arg = format!("user.email={author_email}");
            let _ = git_ok(
                Some(&target),
                &[
                    "-c",
                    name_arg.as_str(),
                    "-c",
                    email_arg.as_str(),
                    "commit",
                    "-q",
                    "-m",
                    "Initial commit",
                ],
                None,
            );
        }
    }
    Ok(target)
}

pub fn history(root: &Path, limit: usize) -> Result<Vec<CommitInfo>, String> {
    let format = "--format=%H%x1f%h%x1f%an%x1f%ae%x1f%at%x1f%s%x1f%b%x1e";
    let limit_arg = format!("-n{limit}");
    let output = git_output(Some(root), &["log", limit_arg.as_str(), format], None)?;
    if !output.status.success() {
        return Ok(Vec::new());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut commits = Vec::new();
    for record in text.split('\x1e') {
        let record = record.trim_start_matches(['\n', '\r']);
        if record.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = record.splitn(7, '\x1f').collect();
        if parts.len() < 7 {
            continue;
        }
        commits.push(CommitInfo {
            oid: parts[0].to_string(),
            short: parts[1].to_string(),
            author: parts[2].to_string(),
            email: parts[3].to_string(),
            timestamp: parts[4].parse().unwrap_or(0),
            summary: parts[5].to_string(),
        });
    }
    Ok(commits)
}

pub fn commit_details(root: &Path, oid: &str) -> Result<CommitDetails, String> {
    let meta = git_ok(
        Some(root),
        &[
            "show",
            "-s",
            "--format=%H%x1f%h%x1f%an%x1f%ae%x1f%at%x1f%s%x1f%b",
            oid,
        ],
        None,
    )?;
    let parts: Vec<&str> = meta.splitn(7, '\x1f').collect();
    if parts.len() < 7 {
        return Err("Could not read that commit.".to_string());
    }

    let numstat = git_ok(
        Some(root),
        &["show", "--numstat", "--format=", "--no-color", oid],
        None,
    )
    .unwrap_or_default();
    let mut files = Vec::new();
    for line in numstat.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.splitn(3, '\t').collect();
        if parts.len() < 3 {
            continue;
        }
        let binary = parts[0] == "-" || parts[1] == "-";
        files.push(CommitFile {
            additions: parts[0].parse().unwrap_or(0),
            deletions: parts[1].parse().unwrap_or(0),
            binary,
            path: parts[2].to_string(),
        });
    }

    Ok(CommitDetails {
        oid: parts[0].to_string(),
        short: parts[1].to_string(),
        author: parts[2].to_string(),
        timestamp: parts[4].parse().unwrap_or(0),
        summary: parts[5].to_string(),
        body: parts[6].trim().to_string(),
        files,
    })
}

pub fn commit_file_diff(root: &Path, oid: &str, path: &str) -> DiffView {
    let args = [
        "show",
        "--format=",
        "--no-color",
        "--no-ext-diff",
        "--unified=3",
        oid,
        "--",
        path,
    ];
    match git_output(Some(root), &args, None) {
        Ok(output) if output.status.success() || output.status.code() == Some(1) => {
            let text = String::from_utf8_lossy(&output.stdout);
            let mut view = diff_from_patch(&text);
            if view.lines.is_empty() && !view.binary {
                view.empty_file = true;
            }
            view
        }
        Ok(output) => DiffView::error(clean_git_error(&output)),
        Err(error) => DiffView::error(error),
    }
}

pub fn fetch(root: &Path, remote: &str, token: Option<&str>) -> Result<(), String> {
    git_ok(Some(root), &["fetch", "--prune", remote], token).map(|_| ())
}

pub fn pull(root: &Path, token: Option<&str>) -> Result<(), String> {
    git_ok(Some(root), &["pull", "--no-rebase", "--no-edit"], token).map(|_| ())
}

pub fn push(
    root: &Path,
    remote: &str,
    branch: &str,
    has_upstream: bool,
    token: Option<&str>,
) -> Result<(), String> {
    if has_upstream {
        git_ok(Some(root), &["push"], token).map(|_| ())
    } else {
        git_ok(Some(root), &["push", "-u", remote, branch], token).map(|_| ())
    }
}

pub fn add_remote(root: &Path, name: &str, url: &str) -> Result<(), String> {
    git_ok(Some(root), &["remote", "add", name, url], None).map(|_| ())
}

pub fn remove_remote(root: &Path, name: &str) -> Result<(), String> {
    git_ok(Some(root), &["remote", "remove", name], None).map(|_| ())
}

pub fn clone_repo(
    url: &str,
    parent: &Path,
    name: &str,
    token: Option<&str>,
) -> Result<PathBuf, String> {
    let destination = parent.join(name);
    if destination.exists() {
        return Err(format!(
            "The destination already exists: {}",
            destination.display()
        ));
    }
    fs::create_dir_all(parent).map_err(|e| format!("Could not create destination folder: {e}"))?;
    git_ok(
        Some(parent),
        &["clone", "--", url, destination.to_string_lossy().as_ref()],
        token,
    )
    .map_err(|error| format!("Clone failed: {error}"))?;
    Ok(destination)
}

pub fn repo_name_from_url(url: &str) -> String {
    let trimmed = url.trim().trim_end_matches('/');
    let trimmed = trimmed.strip_suffix(".git").unwrap_or(trimmed);
    let raw = trimmed
        .rsplit(|character| character == '/' || character == ':')
        .next()
        .unwrap_or("repository");
    let cleaned: String = raw
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-') {
                character
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "repository".to_string()
    } else {
        cleaned
    }
}

pub fn relative_time(timestamp: i64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    let diff = now.saturating_sub(timestamp).max(0);
    if diff < 60 {
        "just now".to_string()
    } else if diff < 3600 {
        format!("{} minutes ago", diff / 60)
    } else if diff < 86_400 {
        let hours = diff / 3600;
        if hours == 1 {
            "1 hour ago".to_string()
        } else {
            format!("{hours} hours ago")
        }
    } else if diff < 86_400 * 30 {
        let days = diff / 86_400;
        if days == 1 {
            "yesterday".to_string()
        } else {
            format!("{days} days ago")
        }
    } else {
        let (year, month, day) = civil_from_days(timestamp.div_euclid(86_400));
        format!("{year}-{month:02}-{day:02}")
    }
}

pub fn full_time(timestamp: i64) -> String {
    let days = timestamp.div_euclid(86_400);
    let seconds = timestamp.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = seconds / 3600;
    let minute = (seconds % 3600) / 60;
    format!("{year}-{month:02}-{day:02} {hour:02}:{minute:02} UTC")
}

fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        if month <= 2 { year + 1 } else { year },
        month as u32,
        day as u32,
    )
}

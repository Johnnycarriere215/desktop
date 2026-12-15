use std::fs;
use std::path::Path;
use std::process::Command;

use crate::app::{self, SyncAction};
use crate::git_ops::{self, ChangeKind, DiffKind};

pub fn run() -> Result<(), String> {
    let base =
        std::env::temp_dir().join(format!("github-desktop-rs-selftest-{}", std::process::id()));
    if base.exists() {
        fs::remove_dir_all(&base)
            .map_err(|error| format!("Could not clear test folder: {error}"))?;
    }
    fs::create_dir_all(&base).map_err(|error| format!("Could not create test folder: {error}"))?;
    let result = run_inner(&base);
    let _ = fs::remove_dir_all(&base);
    result
}

fn run_inner(base: &Path) -> Result<(), String> {
    let parent = base.join("repos");
    fs::create_dir_all(&parent)
        .map_err(|error| format!("Could not create repos folder: {error}"))?;

    let root = git_ops::create_repository(&parent, "demo", true, "Test User", "test@example.com")?;
    let snapshot = git_ops::snapshot(&root)?;
    if snapshot.branch != "main" {
        return Err(format!("Expected branch main, got {}", snapshot.branch));
    }
    if snapshot.history.len() != 1 || !snapshot.has_commits {
        return Err("Initial commit was not created.".to_string());
    }
    println!("PASS create repository and initial commit");

    fs::write(root.join("notes.txt"), "hello\nworld\n")
        .map_err(|error| format!("Could not write notes.txt: {error}"))?;
    let snapshot = git_ops::snapshot(&root)?;
    if snapshot.changes.len() != 1 {
        return Err(format!(
            "Expected 1 changed file, got {}",
            snapshot.changes.len()
        ));
    }
    let change = snapshot.changes[0].clone();
    if change.kind != ChangeKind::Untracked || change.staged {
        return Err("Untracked file was not reported correctly.".to_string());
    }
    let diff = git_ops::file_diff(&root, &change, snapshot.has_commits);
    if diff.error.is_some() || diff.additions != 2 || diff.lines.len() != 2 {
        return Err(format!(
            "Untracked diff was wrong: error={:?}, additions={}, lines={}",
            diff.error,
            diff.additions,
            diff.lines.len()
        ));
    }
    println!("PASS untracked file status and diff");

    git_ops::stage_file(&root, &change)?;
    let snapshot = git_ops::snapshot(&root)?;
    if !snapshot.changes[0].staged {
        return Err("File was not staged.".to_string());
    }
    let short = git_ops::commit_changes(&root, "Add notes", "body line", "", "")?;
    if short.is_empty() {
        return Err("Commit did not return a short hash.".to_string());
    }
    let snapshot = git_ops::snapshot(&root)?;
    if !snapshot.changes.is_empty() || snapshot.history.len() != 2 {
        return Err("Commit did not clear changes or update history.".to_string());
    }
    println!("PASS stage and commit");

    fs::write(root.join("notes.txt"), "hello\nrust\n")
        .map_err(|error| format!("Could not update notes.txt: {error}"))?;
    let snapshot = git_ops::snapshot(&root)?;
    let change = snapshot.changes[0].clone();
    if change.kind != ChangeKind::Modified {
        return Err("Modified file was not reported correctly.".to_string());
    }
    let diff = git_ops::file_diff(&root, &change, snapshot.has_commits);
    if diff.additions != 1 || diff.deletions != 1 {
        return Err(format!(
            "Modified diff stats were wrong: +{} -{}",
            diff.additions, diff.deletions
        ));
    }
    if !diff
        .lines
        .iter()
        .any(|line| line.kind == DiffKind::Add && line.text == "rust")
    {
        return Err("Modified diff did not include the added line.".to_string());
    }
    if !diff
        .lines
        .iter()
        .any(|line| line.kind == DiffKind::Delete && line.text == "world")
    {
        return Err("Modified diff did not include the deleted line.".to_string());
    }
    git_ops::stage_file(&root, &change)?;
    git_ops::commit_changes(&root, "Update notes", "", "Test User", "test@example.com")?;
    let snapshot = git_ops::snapshot(&root)?;
    if snapshot.history[0].summary != "Update notes" {
        return Err("Modified commit was not recorded.".to_string());
    }
    let head = snapshot.history[0].oid.clone();
    let details = git_ops::commit_details(&root, &head)?;
    if details.files.len() != 1 || details.files[0].path != "notes.txt" {
        return Err("Commit details did not list the changed file.".to_string());
    }
    let commit_diff = git_ops::commit_file_diff(&root, &head, "notes.txt");
    if !commit_diff
        .lines
        .iter()
        .any(|line| line.kind == DiffKind::Add && line.text == "rust")
    {
        return Err("Commit file diff was missing the added line.".to_string());
    }
    println!("PASS modified diff and commit details");

    git_ops::create_branch(&root, "feature/demo")?;
    let snapshot = git_ops::snapshot(&root)?;
    if snapshot.branch != "feature/demo" {
        return Err(format!(
            "Expected feature/demo branch, got {}",
            snapshot.branch
        ));
    }
    if !snapshot.branches.iter().any(|branch| branch == "main") {
        return Err("Branch list is missing main.".to_string());
    }
    git_ops::checkout_branch(&root, "main")?;
    println!("PASS create and switch branches");

    fs::write(root.join("scratch.txt"), "temporary\n")
        .map_err(|error| format!("Could not write scratch.txt: {error}"))?;
    let snapshot = git_ops::snapshot(&root)?;
    let scratch = snapshot
        .changes
        .iter()
        .find(|change| change.path == "scratch.txt")
        .cloned()
        .ok_or_else(|| "scratch.txt was not reported.".to_string())?;
    git_ops::stage_file(&root, &scratch)?;
    let snapshot = git_ops::snapshot(&root)?;
    let scratch = snapshot
        .changes
        .iter()
        .find(|change| change.path == "scratch.txt")
        .cloned()
        .ok_or_else(|| "staged scratch.txt was not reported.".to_string())?;
    if !scratch.staged {
        return Err("scratch.txt was not staged.".to_string());
    }
    git_ops::unstage_file(&root, &scratch, snapshot.has_commits)?;
    let snapshot = git_ops::snapshot(&root)?;
    let scratch = snapshot
        .changes
        .iter()
        .find(|change| change.path == "scratch.txt")
        .cloned()
        .ok_or_else(|| "unstaged scratch.txt was not reported.".to_string())?;
    if scratch.staged || scratch.kind != ChangeKind::Untracked {
        return Err("scratch.txt was not unstaged correctly.".to_string());
    }
    if git_ops::commit_changes(&root, "Nothing staged", "", "Test User", "test@example.com").is_ok()
    {
        return Err("Commit should fail when nothing is staged.".to_string());
    }
    println!("PASS unstage and empty commit guard");

    if git_ops::repo_name_from_url("https://github.com/owner/My-Repo.git") != "My-Repo" {
        return Err("Repository name parser returned a wrong value.".to_string());
    }
    println!("PASS repository URL parsing");

    let remote_path = base.join("remote.git");
    let status = Command::new("git")
        .args(["init", "--bare", "--quiet", "--initial-branch=main"])
        .arg(&remote_path)
        .status()
        .map_err(|error| format!("Could not start git for clone test: {error}"))?;
    if !status.success() {
        return Err("Could not create bare test remote.".to_string());
    }
    let remote_url = remote_path.to_string_lossy().into_owned();
    git_ops::add_remote(&root, "origin", &remote_url)?;
    git_ops::push(&root, "origin", "main", false, None)?;
    let cloned = git_ops::clone_repo(&remote_url, &parent, "cloned-demo", None)?;
    let snapshot = git_ops::snapshot(&cloned)?;
    if snapshot.branch != "main"
        || snapshot.remote_name.as_deref() != Some("origin")
        || !snapshot.has_upstream
    {
        return Err("Cloned repository did not track origin/main.".to_string());
    }
    git_ops::create_branch(&cloned, "feature/publish")?;
    let snapshot = git_ops::snapshot(&cloned)?;
    if snapshot.branch != "feature/publish"
        || snapshot.has_upstream
        || snapshot.remote_name.as_deref() != Some("origin")
    {
        return Err("New cloned branch did not report a missing upstream.".to_string());
    }
    let action = app::sync_action(
        snapshot.remote_name.is_some(),
        snapshot.has_upstream,
        snapshot.detached,
        snapshot.ahead,
        snapshot.behind,
    );
    if action != SyncAction::PublishBranch {
        return Err("New cloned branch did not select Publish branch in the toolbar.".to_string());
    }
    let remote_name = snapshot.remote_name.clone().unwrap_or_default();
    let branch = snapshot.branch.clone();
    git_ops::push(&cloned, &remote_name, &branch, snapshot.has_upstream, None)?;
    let snapshot = git_ops::snapshot(&cloned)?;
    if !snapshot.has_upstream {
        return Err("Publishing the new branch did not set its upstream.".to_string());
    }
    if app::sync_action(true, true, false, 0, 0) != SyncAction::Fetch {
        return Err("Synced branch did not select Fetch origin.".to_string());
    }
    if app::sync_action(true, true, false, 2, 0) != SyncAction::Push
        || app::sync_action(true, true, false, 0, 2) != SyncAction::Pull
        || app::sync_action(false, false, false, 0, 0) != SyncAction::PublishRepository
    {
        return Err("Toolbar sync action selection is wrong.".to_string());
    }
    println!("PASS cloned branch shows Publish branch and pushes with upstream setup");

    if std::env::var("GHD_TEST_GITHUB").ok().as_deref() == Some("1") {
        let token = crate::github::github_cli_token()?;
        let user = crate::github::get_authenticated_user(&token)?;
        let repositories = crate::github::list_repositories(&token)?;
        println!(
            "PASS GitHub sign-in for @{} ({} repositories visible)",
            user.login,
            repositories.len()
        );
    }

    Ok(())
}

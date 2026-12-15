use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::time::Instant;

use eframe::egui;

use crate::config::{self, Config, GitHubUser, ThemePreference};
use crate::git_ops::{self, CommitDetails, DiffView, FileChange, RepoSnapshot};
use crate::github::{self, GitHubRepo};
use crate::theme::{self, Palette};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Changes,
    History,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncAction {
    PublishRepository,
    PublishBranch,
    Push,
    Pull,
    Fetch,
}

pub fn sync_action(
    has_remote: bool,
    has_upstream: bool,
    detached: bool,
    ahead: usize,
    behind: usize,
) -> SyncAction {
    if !has_remote {
        SyncAction::PublishRepository
    } else if !has_upstream && !detached {
        SyncAction::PublishBranch
    } else if ahead > 0 {
        SyncAction::Push
    } else if behind > 0 {
        SyncAction::Pull
    } else {
        SyncAction::Fetch
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogKind {
    SignIn,
    Clone,
    NewRepo,
    Options,
    Publish,
}

#[derive(Clone, Debug)]
pub enum Action {
    OpenRepo(PathBuf),
    ToggleStage(FileChange),
    ToggleStageAll,
    SelectFile(String),
    SelectTab(Tab),
    Commit,
    SelectCommit(String),
    SelectCommitFile(String),
    Fetch,
    Pull,
    Push,
    SwitchBranch(String),
    CreateBranch(String),
    OpenDialog(DialogKind),
    CloseDialog,
    SignInToken,
    SignInGh,
    SignOut,
    SaveOptions,
    BrowseAddExisting,
    BrowseCloneParent,
    BrowseNewRepoParent,
    CloneRepository,
    CreateNewRepo,
    PublishRepository,
    LoadRepos,
    OpenUrl(String),
    DismissBanner,
    Refresh,
}

pub enum JobDone {
    VerifyToken(Result<(String, GitHubUser), String>),
    LoadRepos(Result<Vec<GitHubRepo>, String>),
    Fetch(Result<(), String>),
    Pull(Result<(), String>),
    Push(Result<(), String>),
    Clone(Result<PathBuf, String>),
    Publish(Result<String, String>),
}

#[derive(Clone)]
pub struct Toast {
    pub message: String,
    pub created: Instant,
}

pub struct App {
    pub config: Config,
    pub palette: Palette,
    pub applied_dark: Option<bool>,
    pub system_dark: bool,
    pub logo_texture: egui::TextureHandle,

    pub repo: Option<RepoSnapshot>,
    pub tab: Tab,
    pub selected_file: Option<String>,
    pub diff: DiffView,
    pub commit_summary: String,
    pub commit_description: String,
    pub file_filter: String,
    pub file_filter_open: bool,

    pub history_selected: Option<String>,
    pub commit_details: Option<CommitDetails>,
    pub history_selected_file: Option<String>,
    pub history_diff: DiffView,

    pub show_repo_menu: bool,
    pub show_branch_menu: bool,
    pub show_account_menu: bool,
    pub branch_filter: String,
    pub repo_filter: String,
    pub new_branch_name: String,

    pub active_dialog: Option<DialogKind>,
    pub dialog_error: Option<String>,
    pub signin_token: String,

    pub clone_url: String,
    pub clone_parent: String,
    pub clone_filter: String,
    pub clone_selected_repo: Option<String>,

    pub new_repo_name: String,
    pub new_repo_parent: String,
    pub new_repo_readme: bool,

    pub opt_name: String,
    pub opt_email: String,
    pub opt_theme: ThemePreference,

    pub publish_name: String,
    pub publish_description: String,
    pub publish_private: bool,

    pub github_repos: Vec<GitHubRepo>,
    pub github_repos_loaded: bool,
    pub github_repos_loading: bool,
    pub github_repos_error: Option<String>,

    pub tx: Sender<JobDone>,
    pub rx: Receiver<JobDone>,
    pub busy: Option<String>,
    pub banner: Option<String>,
    pub toast: Option<Toast>,
    pub pending: Vec<Action>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_repo: Option<PathBuf>) -> Self {
        let config = Config::load();
        let system_dark = config::system_prefers_dark();
        let dark = match config.theme {
            ThemePreference::Dark => true,
            ThemePreference::Light => false,
            ThemePreference::System => system_dark,
        };
        let palette = if dark {
            Palette::dark()
        } else {
            Palette::light()
        };
        theme::install_fonts(&cc.egui_ctx);
        theme::apply_style(&cc.egui_ctx, &palette);
        let logo_texture = theme::load_logo_texture(&cc.egui_ctx);
        let (tx, rx) = channel();
        let default_parent = config::default_clone_parent();

        let mut app = Self {
            config,
            palette,
            applied_dark: Some(dark),
            system_dark,
            logo_texture,
            repo: None,
            tab: Tab::Changes,
            selected_file: None,
            diff: DiffView::default(),
            commit_summary: String::new(),
            commit_description: String::new(),
            file_filter: String::new(),
            file_filter_open: false,
            history_selected: None,
            commit_details: None,
            history_selected_file: None,
            history_diff: DiffView::default(),
            show_repo_menu: false,
            show_branch_menu: false,
            show_account_menu: false,
            branch_filter: String::new(),
            repo_filter: String::new(),
            new_branch_name: String::new(),
            active_dialog: None,
            dialog_error: None,
            signin_token: String::new(),
            clone_url: String::new(),
            clone_parent: default_parent.clone(),
            clone_filter: String::new(),
            clone_selected_repo: None,
            new_repo_name: String::new(),
            new_repo_parent: default_parent,
            new_repo_readme: true,
            opt_name: String::new(),
            opt_email: String::new(),
            opt_theme: ThemePreference::System,
            publish_name: String::new(),
            publish_description: String::new(),
            publish_private: true,
            github_repos: Vec::new(),
            github_repos_loaded: false,
            github_repos_loading: false,
            github_repos_error: None,
            tx,
            rx,
            busy: None,
            banner: None,
            toast: None,
            pending: Vec::new(),
        };

        if let Some(path) = initial_repo {
            app.open_repo_now(&path, &cc.egui_ctx);
        } else if let Some(path) = app.config.recent_repos.first().cloned() {
            let path = PathBuf::from(path);
            if path.is_dir() && git_ops::snapshot(&path).is_ok() {
                app.open_repo_now(&path, &cc.egui_ctx);
            }
        }
        app
    }

    pub fn set_error(&mut self, message: impl Into<String>) {
        self.banner = Some(message.into());
    }

    pub fn set_toast(&mut self, message: impl Into<String>) {
        self.toast = Some(Toast {
            message: message.into(),
            created: Instant::now(),
        });
    }

    pub fn update_theme_if_needed(&mut self, ctx: &egui::Context) {
        let dark = match self.config.theme {
            ThemePreference::Dark => true,
            ThemePreference::Light => false,
            ThemePreference::System => self.system_dark,
        };
        if self.applied_dark != Some(dark) {
            self.palette = if dark {
                Palette::dark()
            } else {
                Palette::light()
            };
            theme::apply_style(ctx, &self.palette);
            self.applied_dark = Some(dark);
        }
    }

    fn reset_history_selection(&mut self) {
        self.history_selected = None;
        self.commit_details = None;
        self.history_selected_file = None;
        self.history_diff = DiffView::default();
    }

    fn clear_commit_form(&mut self) {
        self.commit_summary.clear();
        self.commit_description.clear();
    }

    fn git_token_for_url(&self, url: Option<&str>) -> Option<String> {
        let token = self.config.token.clone()?;
        let url = url?;
        if url.starts_with("https://") && url.contains("github.com") {
            Some(token)
        } else {
            None
        }
    }

    pub fn load_selected_file_diff(&mut self) {
        let path = match &self.selected_file {
            Some(path) => path.clone(),
            None => {
                self.diff = DiffView::default();
                return;
            }
        };
        let Some(repo) = &self.repo else {
            self.diff = DiffView::default();
            return;
        };
        let Some(change) = repo.changes.iter().find(|change| change.path == path) else {
            self.diff = DiffView::default();
            return;
        };
        let view = git_ops::file_diff(&repo.root, change, repo.has_commits);
        self.diff = view;
    }

    fn load_commit_details(&mut self, oid: &str, keep_file: bool) {
        let Some(root) = self.repo.as_ref().map(|repo| repo.root.clone()) else {
            return;
        };
        match git_ops::commit_details(&root, oid) {
            Ok(details) => {
                let previous_file = if keep_file {
                    self.history_selected_file.clone()
                } else {
                    None
                };
                let selected_file = previous_file
                    .filter(|path| details.files.iter().any(|file| &file.path == path))
                    .or_else(|| details.files.first().map(|file| file.path.clone()));
                let diff = match &selected_file {
                    Some(path) => git_ops::commit_file_diff(&root, oid, path),
                    None => DiffView::default(),
                };
                self.history_selected = Some(oid.to_string());
                self.history_selected_file = selected_file;
                self.history_diff = diff;
                self.commit_details = Some(details);
            }
            Err(error) => self.set_error(format!("Could not load commit: {error}")),
        }
    }

    fn ensure_history_selection(&mut self) {
        let Some(history) = self.repo.as_ref().map(|repo| repo.history.clone()) else {
            return;
        };
        if history.is_empty() {
            self.reset_history_selection();
            return;
        }
        let selected = self
            .history_selected
            .clone()
            .filter(|oid| history.iter().any(|commit| &commit.oid == oid))
            .or_else(|| history.first().map(|commit| commit.oid.clone()));
        if let Some(oid) = selected {
            let already_loaded = self
                .commit_details
                .as_ref()
                .map(|details| details.oid == oid)
                .unwrap_or(false);
            if !already_loaded {
                self.load_commit_details(&oid, true);
            } else {
                self.history_selected = Some(oid);
            }
        }
    }

    pub fn refresh_repo(&mut self, selected_override: Option<String>) {
        let Some(root) = self.repo.as_ref().map(|repo| repo.root.clone()) else {
            return;
        };
        match git_ops::snapshot(&root) {
            Ok(snapshot) => {
                let previous_file = selected_override.or_else(|| self.selected_file.clone());
                self.repo = Some(snapshot);
                let valid_file = previous_file.filter(|path| {
                    self.repo
                        .as_ref()
                        .map(|repo| repo.changes.iter().any(|change| &change.path == path))
                        .unwrap_or(false)
                });
                self.selected_file = valid_file.or_else(|| {
                    self.repo
                        .as_ref()
                        .and_then(|repo| repo.changes.first().map(|change| change.path.clone()))
                });
                self.load_selected_file_diff();
                if self.tab == Tab::History {
                    self.ensure_history_selection();
                }
            }
            Err(error) => self.set_error(format!("Could not refresh repository: {error}")),
        }
    }

    pub fn open_repo_now(&mut self, path: &Path, ctx: &egui::Context) {
        match git_ops::snapshot(path) {
            Ok(snapshot) => {
                let name = snapshot.name.clone();
                let root_string = snapshot.root.to_string_lossy().into_owned();
                self.repo = Some(snapshot);
                self.tab = Tab::Changes;
                self.selected_file = self
                    .repo
                    .as_ref()
                    .and_then(|repo| repo.changes.first().map(|change| change.path.clone()));
                self.load_selected_file_diff();
                self.clear_commit_form();
                self.file_filter.clear();
                self.file_filter_open = false;
                self.reset_history_selection();
                self.show_repo_menu = false;
                self.show_branch_menu = false;
                self.show_account_menu = false;
                self.active_dialog = None;
                self.dialog_error = None;
                self.banner = None;
                self.config.add_recent(&root_string);
                let _ = self.config.save();
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
                    "{name} — GitHub Desktop"
                )));
                self.set_toast(format!("Opened {name}"));
            }
            Err(error) => self.set_error(format!("Could not open repository: {error}")),
        }
    }

    pub fn poll_jobs(&mut self, ctx: &egui::Context) {
        loop {
            match self.rx.try_recv() {
                Ok(done) => {
                    self.busy = None;
                    self.handle_job_done(done, ctx);
                }
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
    }

    fn handle_job_done(&mut self, done: JobDone, ctx: &egui::Context) {
        match done {
            JobDone::VerifyToken(Ok((token, user))) => {
                self.config.token = Some(token);
                self.config.user = Some(user.clone());
                if self.config.git_name.trim().is_empty() {
                    self.config.git_name = user.display_name().to_string();
                }
                if self.config.git_email.trim().is_empty() {
                    self.config.git_email = user.noreply_email();
                }
                let _ = self.config.save();
                self.signin_token.clear();
                self.dialog_error = None;
                self.active_dialog = None;
                let display = user.display_name().to_string();
                self.set_toast(format!("Signed in as {display}"));
                self.spawn_load_repos(ctx);
            }
            JobDone::VerifyToken(Err(error)) => {
                if self.active_dialog == Some(DialogKind::SignIn) {
                    self.dialog_error = Some(error);
                } else {
                    self.set_error(error);
                }
            }
            JobDone::LoadRepos(Ok(repos)) => {
                self.github_repos = repos;
                self.github_repos_loaded = true;
                self.github_repos_loading = false;
                self.github_repos_error = None;
            }
            JobDone::LoadRepos(Err(error)) => {
                self.github_repos_loading = false;
                self.github_repos_error = Some(error.clone());
                if self.active_dialog == Some(DialogKind::Clone) {
                    self.dialog_error = Some(error);
                }
            }
            JobDone::Fetch(Ok(())) => {
                self.refresh_repo(None);
                self.set_toast("Fetched the latest changes");
            }
            JobDone::Fetch(Err(error)) => self.set_error(format!("Fetch failed: {error}")),
            JobDone::Pull(Ok(())) => {
                self.refresh_repo(None);
                self.set_toast("Pulled the latest changes");
            }
            JobDone::Pull(Err(error)) => self.set_error(format!("Pull failed: {error}")),
            JobDone::Push(Ok(())) => {
                self.refresh_repo(None);
                self.set_toast("Pushed the branch to the remote");
            }
            JobDone::Push(Err(error)) => self.set_error(format!("Push failed: {error}")),
            JobDone::Clone(Ok(path)) => {
                self.active_dialog = None;
                self.dialog_error = None;
                self.open_repo_now(&path, ctx);
            }
            JobDone::Clone(Err(error)) => {
                if self.active_dialog == Some(DialogKind::Clone) {
                    self.dialog_error = Some(error);
                } else {
                    self.set_error(format!("Clone failed: {error}"));
                }
            }
            JobDone::Publish(Ok(full_name)) => {
                self.active_dialog = None;
                self.dialog_error = None;
                self.refresh_repo(None);
                self.set_toast(format!("Published {full_name} to GitHub"));
            }
            JobDone::Publish(Err(error)) => {
                if self.active_dialog == Some(DialogKind::Publish) {
                    self.dialog_error = Some(error);
                } else {
                    self.set_error(format!("Publish failed: {error}"));
                }
            }
        }
    }

    pub fn spawn_load_repos(&mut self, ctx: &egui::Context) {
        if self.busy.is_some() || self.github_repos_loading {
            return;
        }
        let Some(token) = self.config.token.clone() else {
            return;
        };
        self.github_repos_loading = true;
        self.github_repos_error = None;
        self.busy = Some("Loading repositories...".to_string());
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = github::list_repositories(&token);
            let _ = tx.send(JobDone::LoadRepos(result));
            ctx.request_repaint();
        });
    }

    fn spawn_verify_token(&mut self, ctx: &egui::Context, token: Option<String>) {
        if self.busy.is_some() {
            return;
        }
        self.dialog_error = None;
        self.busy = Some(
            if token.is_some() {
                "Signing in to GitHub..."
            } else {
                "Checking GitHub CLI session..."
            }
            .to_string(),
        );
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = match token {
                Some(token) => github::get_authenticated_user(&token).map(|user| (token, user)),
                None => github::github_cli_token().and_then(|token| {
                    let user = github::get_authenticated_user(&token)?;
                    Ok((token, user))
                }),
            };
            let _ = tx.send(JobDone::VerifyToken(result));
            ctx.request_repaint();
        });
    }

    fn start_fetch(&mut self, ctx: &egui::Context) {
        if self.busy.is_some() {
            return;
        }
        let Some((root, remote_name, remote_url)) = self.repo.as_ref().map(|repo| {
            (
                repo.root.clone(),
                repo.remote_name.clone(),
                repo.remote_url.clone(),
            )
        }) else {
            return;
        };
        let Some(remote) = remote_name else {
            self.set_error("This repository has no remote to fetch from.");
            return;
        };
        let token = self.git_token_for_url(remote_url.as_deref());
        self.busy = Some("Fetching from remote...".to_string());
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = git_ops::fetch(&root, &remote, token.as_deref());
            let _ = tx.send(JobDone::Fetch(result));
            ctx.request_repaint();
        });
    }

    fn start_pull(&mut self, ctx: &egui::Context) {
        if self.busy.is_some() {
            return;
        }
        let Some((root, has_upstream, remote_url)) = self.repo.as_ref().map(|repo| {
            (
                repo.root.clone(),
                repo.has_upstream,
                repo.remote_url.clone(),
            )
        }) else {
            return;
        };
        if !has_upstream {
            self.set_error("This branch has no upstream branch. Push it first, then pull.");
            return;
        }
        let token = self.git_token_for_url(remote_url.as_deref());
        self.busy = Some("Pulling changes...".to_string());
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = git_ops::pull(&root, token.as_deref());
            let _ = tx.send(JobDone::Pull(result));
            ctx.request_repaint();
        });
    }

    fn start_push(&mut self, ctx: &egui::Context) {
        if self.busy.is_some() {
            return;
        }
        let Some((root, remote_name, remote_url, branch, has_upstream, detached)) =
            self.repo.as_ref().map(|repo| {
                (
                    repo.root.clone(),
                    repo.remote_name.clone(),
                    repo.remote_url.clone(),
                    repo.branch.clone(),
                    repo.has_upstream,
                    repo.detached,
                )
            })
        else {
            return;
        };
        let Some(remote) = remote_name else {
            self.set_error("Publish the repository before pushing.");
            return;
        };
        if detached {
            self.set_error("Switch to a branch before pushing.");
            return;
        }
        let token = self.git_token_for_url(remote_url.as_deref());
        self.busy = Some("Pushing changes...".to_string());
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = git_ops::push(&root, &remote, &branch, has_upstream, token.as_deref());
            let _ = tx.send(JobDone::Push(result));
            ctx.request_repaint();
        });
    }

    fn spawn_clone(&mut self, ctx: &egui::Context) {
        if self.busy.is_some() {
            return;
        }
        let url = self.clone_url.trim().to_string();
        if url.is_empty() {
            self.dialog_error =
                Some("Enter a repository URL or choose a repository from the list.".to_string());
            return;
        }
        let parent = config::expand_home(&self.clone_parent);
        let name = git_ops::repo_name_from_url(&url);
        let token = self.git_token_for_url(Some(&url));
        self.dialog_error = None;
        self.busy = Some("Cloning repository...".to_string());
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = git_ops::clone_repo(&url, &parent, &name, token.as_deref());
            let _ = tx.send(JobDone::Clone(result));
            ctx.request_repaint();
        });
    }

    fn spawn_publish(&mut self, ctx: &egui::Context) {
        if self.busy.is_some() {
            return;
        }
        let Some(token) = self.config.token.clone() else {
            self.dialog_error = Some("Sign in to GitHub before publishing.".to_string());
            return;
        };
        let Some((root, branch, has_commits, detached)) = self.repo.as_ref().map(|repo| {
            (
                repo.root.clone(),
                repo.branch.clone(),
                repo.has_commits,
                repo.detached,
            )
        }) else {
            return;
        };
        if !has_commits {
            self.dialog_error =
                Some("Make at least one commit before publishing the repository.".to_string());
            return;
        }
        if detached {
            self.dialog_error = Some("Switch to a branch before publishing.".to_string());
            return;
        }
        let name = self.publish_name.trim().to_string();
        if name.is_empty() {
            self.dialog_error = Some("Enter a repository name first.".to_string());
            return;
        }
        let description = self.publish_description.trim().to_string();
        let private = self.publish_private;
        self.dialog_error = None;
        self.busy = Some("Publishing repository...".to_string());
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<String, String> {
                let created = github::create_repository(&token, &name, private, &description)?;
                git_ops::add_remote(&root, "origin", &created.clone_url)?;
                if let Err(error) = git_ops::push(&root, "origin", &branch, false, Some(&token)) {
                    let _ = git_ops::remove_remote(&root, "origin");
                    return Err(format!(
                        "GitHub created the repository, but the first push failed: {error}"
                    ));
                }
                Ok(if created.full_name.is_empty() {
                    name
                } else {
                    created.full_name
                })
            })();
            let _ = tx.send(JobDone::Publish(result));
            ctx.request_repaint();
        });
    }

    pub fn process_pending(&mut self, ctx: &egui::Context) {
        let actions = std::mem::take(&mut self.pending);
        if actions.is_empty() {
            return;
        }
        for action in actions {
            self.handle_action(action, ctx);
        }
        ctx.request_repaint();
    }

    fn close_menus(&mut self) {
        self.show_repo_menu = false;
        self.show_branch_menu = false;
        self.show_account_menu = false;
    }

    fn handle_action(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::OpenRepo(path) => self.open_repo_now(&path, ctx),
            Action::ToggleStage(change) => {
                let Some((root, has_commits)) = self
                    .repo
                    .as_ref()
                    .map(|repo| (repo.root.clone(), repo.has_commits))
                else {
                    return;
                };
                let result = if change.staged {
                    git_ops::unstage_file(&root, &change, has_commits)
                } else {
                    git_ops::stage_file(&root, &change)
                };
                match result {
                    Ok(()) => self.refresh_repo(Some(change.path.clone())),
                    Err(error) => self.set_error(error),
                }
            }
            Action::ToggleStageAll => {
                let Some((root, has_commits, all_staged)) = self.repo.as_ref().map(|repo| {
                    (
                        repo.root.clone(),
                        repo.has_commits,
                        !repo.changes.is_empty() && repo.changes.iter().all(|change| change.staged),
                    )
                }) else {
                    return;
                };
                let result = if all_staged {
                    git_ops::unstage_all(&root, has_commits)
                } else {
                    git_ops::stage_all(&root)
                };
                match result {
                    Ok(()) => self.refresh_repo(None),
                    Err(error) => self.set_error(error),
                }
            }
            Action::SelectFile(path) => {
                self.selected_file = Some(path);
                self.load_selected_file_diff();
            }
            Action::SelectTab(tab) => {
                self.tab = tab;
                match tab {
                    Tab::Changes => self.load_selected_file_diff(),
                    Tab::History => self.ensure_history_selection(),
                }
            }
            Action::Commit => {
                let Some(root) = self.repo.as_ref().map(|repo| repo.root.clone()) else {
                    return;
                };
                let summary = self.commit_summary.clone();
                let description = self.commit_description.clone();
                match git_ops::commit_changes(
                    &root,
                    &summary,
                    &description,
                    &self.config.git_name,
                    &self.config.git_email,
                ) {
                    Ok(short) => {
                        self.clear_commit_form();
                        self.file_filter.clear();
                        self.file_filter_open = false;
                        self.reset_history_selection();
                        self.refresh_repo(None);
                        self.set_toast(format!("Committed {short}"));
                    }
                    Err(error) => self.set_error(error),
                }
            }
            Action::SelectCommit(oid) => {
                self.load_commit_details(&oid, false);
            }
            Action::SelectCommitFile(path) => {
                self.history_selected_file = Some(path.clone());
                if let (Some(root), Some(oid)) = (
                    self.repo.as_ref().map(|repo| repo.root.clone()),
                    self.history_selected.clone(),
                ) {
                    self.history_diff = git_ops::commit_file_diff(&root, &oid, &path);
                }
            }
            Action::Fetch => self.start_fetch(ctx),
            Action::Pull => self.start_pull(ctx),
            Action::Push => self.start_push(ctx),
            Action::SwitchBranch(name) => {
                self.show_branch_menu = false;
                let Some(root) = self.repo.as_ref().map(|repo| repo.root.clone()) else {
                    return;
                };
                match git_ops::checkout_branch(&root, &name) {
                    Ok(()) => {
                        self.clear_commit_form();
                        self.reset_history_selection();
                        self.refresh_repo(None);
                        self.set_toast(format!("Switched to {name}"));
                    }
                    Err(error) => self.set_error(error),
                }
            }
            Action::CreateBranch(name) => {
                self.show_branch_menu = false;
                let Some(root) = self.repo.as_ref().map(|repo| repo.root.clone()) else {
                    return;
                };
                match git_ops::create_branch(&root, &name) {
                    Ok(()) => {
                        self.new_branch_name.clear();
                        self.branch_filter.clear();
                        self.clear_commit_form();
                        self.reset_history_selection();
                        self.refresh_repo(None);
                        self.set_toast(format!("Created and switched to {}", name.trim()));
                    }
                    Err(error) => self.set_error(error),
                }
            }
            Action::OpenDialog(kind) => {
                self.close_menus();
                self.dialog_error = None;
                self.active_dialog = Some(kind);
                match kind {
                    DialogKind::SignIn => {
                        self.signin_token.clear();
                    }
                    DialogKind::Clone => {
                        self.clone_filter.clear();
                        if self.config.token.is_some()
                            && !self.github_repos_loaded
                            && !self.github_repos_loading
                            && self.github_repos_error.is_none()
                        {
                            self.spawn_load_repos(ctx);
                        }
                    }
                    DialogKind::NewRepo => {
                        if self.new_repo_parent.trim().is_empty() {
                            self.new_repo_parent = config::default_clone_parent();
                        }
                    }
                    DialogKind::Options => {
                        self.opt_name = self.config.git_name.clone();
                        self.opt_email = self.config.git_email.clone();
                        self.opt_theme = self.config.theme;
                    }
                    DialogKind::Publish => {
                        if let Some(repo) = &self.repo {
                            self.publish_name = repo.name.clone();
                        }
                        self.publish_description.clear();
                        self.publish_private = true;
                    }
                }
            }
            Action::CloseDialog => {
                self.active_dialog = None;
                self.dialog_error = None;
            }
            Action::SignInToken => {
                let token = self.signin_token.trim().to_string();
                if token.is_empty() {
                    self.dialog_error =
                        Some("Paste a personal access token before signing in.".to_string());
                } else {
                    self.spawn_verify_token(ctx, Some(token));
                }
            }
            Action::SignInGh => self.spawn_verify_token(ctx, None),
            Action::SignOut => {
                self.config.token = None;
                self.config.user = None;
                let _ = self.config.save();
                self.github_repos.clear();
                self.github_repos_loaded = false;
                self.github_repos_error = None;
                if self.active_dialog == Some(DialogKind::Publish) {
                    self.active_dialog = None;
                }
                self.set_toast("Signed out of GitHub");
            }
            Action::SaveOptions => {
                self.config.git_name = self.opt_name.trim().to_string();
                self.config.git_email = self.opt_email.trim().to_string();
                self.config.theme = self.opt_theme;
                self.system_dark = config::system_prefers_dark();
                match self.config.save() {
                    Ok(()) => {
                        self.update_theme_if_needed(ctx);
                        self.active_dialog = None;
                        self.dialog_error = None;
                        self.set_toast("Preferences saved");
                    }
                    Err(error) => self.dialog_error = Some(error),
                }
            }
            Action::BrowseAddExisting => {
                let mut dialog = rfd::FileDialog::new().set_title("Add an Existing Repository");
                if let Some(repo) = &self.repo {
                    dialog = dialog.set_directory(&repo.root);
                } else if let Some(home) = dirs::home_dir() {
                    dialog = dialog.set_directory(home);
                }
                if let Some(folder) = dialog.pick_folder() {
                    self.open_repo_now(&folder, ctx);
                }
            }
            Action::BrowseCloneParent => {
                let mut start = config::expand_home(&self.clone_parent);
                if !start.is_dir() {
                    start = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
                }
                if let Some(folder) = rfd::FileDialog::new()
                    .set_title("Choose Clone Location")
                    .set_directory(start)
                    .pick_folder()
                {
                    self.clone_parent = folder.to_string_lossy().into_owned();
                }
            }
            Action::BrowseNewRepoParent => {
                let mut start = config::expand_home(&self.new_repo_parent);
                if !start.is_dir() {
                    start = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
                }
                if let Some(folder) = rfd::FileDialog::new()
                    .set_title("Choose Repository Location")
                    .set_directory(start)
                    .pick_folder()
                {
                    self.new_repo_parent = folder.to_string_lossy().into_owned();
                }
            }
            Action::CloneRepository => self.spawn_clone(ctx),
            Action::CreateNewRepo => {
                if self.busy.is_some() {
                    return;
                }
                let name = self.new_repo_name.trim().to_string();
                let parent = config::expand_home(&self.new_repo_parent);
                match git_ops::create_repository(
                    &parent,
                    &name,
                    self.new_repo_readme,
                    &self.config.git_name,
                    &self.config.git_email,
                ) {
                    Ok(path) => {
                        self.new_repo_name.clear();
                        self.open_repo_now(&path, ctx);
                        self.set_toast(format!("Created repository {name}"));
                    }
                    Err(error) => self.dialog_error = Some(error),
                }
            }
            Action::PublishRepository => self.spawn_publish(ctx),
            Action::LoadRepos => {
                self.github_repos_error = None;
                self.github_repos_loading = false;
                self.dialog_error = None;
                self.spawn_load_repos(ctx);
            }
            Action::OpenUrl(url) => github::open_in_browser(&url),
            Action::DismissBanner => self.banner = None,
            Action::Refresh => self.refresh_repo(None),
        }
    }
}

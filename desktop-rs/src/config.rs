use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::PathBuf;

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GitHubUser {
    pub id: u64,
    pub login: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
}

impl GitHubUser {
    pub fn display_name(&self) -> &str {
        self.name
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(&self.login)
    }

    pub fn noreply_email(&self) -> String {
        format!("{}+{}@users.noreply.github.com", self.id, self.login)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub recent_repos: Vec<String>,
    pub token: Option<String>,
    pub user: Option<GitHubUser>,
    pub theme: ThemePreference,
    pub git_name: String,
    pub git_email: String,
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("github-desktop-rs")
}

fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

impl Config {
    pub fn load() -> Self {
        let path = config_path();
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = config_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("Could not create config folder: {e}"))?;
        let path = config_path();
        let tmp = dir.join("config.json.tmp");
        let data = serde_json::to_vec_pretty(self)
            .map_err(|e| format!("Could not encode settings: {e}"))?;

        let mut options = fs::OpenOptions::new();
        options.create(true).truncate(true).write(true);
        #[cfg(unix)]
        options.mode(0o600);

        let mut file = options
            .open(&tmp)
            .map_err(|e| format!("Could not write settings: {e}"))?;
        file.write_all(&data)
            .and_then(|_| file.sync_all())
            .map_err(|e| format!("Could not write settings: {e}"))?;
        fs::rename(&tmp, &path).map_err(|e| format!("Could not save settings: {e}"))?;
        Ok(())
    }

    pub fn add_recent(&mut self, path: &str) {
        self.recent_repos.retain(|item| item != path);
        self.recent_repos.insert(0, path.to_string());
        self.recent_repos.truncate(10);
    }
}

pub fn expand_home(input: &str) -> PathBuf {
    let trimmed = input.trim();
    if trimmed == "~" {
        if let Some(home) = dirs::home_dir() {
            return home;
        }
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(trimmed)
}

pub fn default_clone_parent() -> String {
    dirs::home_dir()
        .map(|home| home.join("GitHub").to_string_lossy().into_owned())
        .unwrap_or_else(|| "~/GitHub".to_string())
}

pub fn ensure_askpass() -> Result<PathBuf, String> {
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create config folder: {e}"))?;
    let path = dir.join("askpass.sh");
    let script = r#"#!/bin/sh
case "$1" in
  Username*) printf '%s\n' "${GH_DESKTOP_USER:-x-access-token}" ;;
  Password*) printf '%s\n' "${GH_DESKTOP_TOKEN:-}" ;;
  *) printf '\n' ;;
esac
"#;
    fs::write(&path, script).map_err(|e| format!("Could not prepare git credentials: {e}"))?;
    #[cfg(unix)]
    {
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
            .map_err(|e| format!("Could not secure git credentials: {e}"))?;
    }
    Ok(path)
}

pub fn system_prefers_dark() -> bool {
    if let Ok(output) = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .output()
    {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout);
            if text.contains("prefer-dark") {
                return true;
            }
            if text.contains("default") || text.contains("prefer-light") {
                return false;
            }
        }
    }
    if let Ok(theme) = std::env::var("GTK_THEME") {
        if theme.to_ascii_lowercase().contains("dark") {
            return true;
        }
    }
    false
}

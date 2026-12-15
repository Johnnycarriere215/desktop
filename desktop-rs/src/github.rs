use crate::config::GitHubUser;
use serde::Deserialize;
use serde_json::json;
use std::process::Command;
use std::time::Duration;

#[derive(Clone, Debug, Deserialize)]
pub struct GitHubRepo {
    pub full_name: String,
    #[serde(default)]
    pub name: String,
    pub clone_url: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub private: bool,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(20))
        .timeout_write(Duration::from_secs(20))
        .build()
}

fn friendly_error(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(code, response) => {
            let body = response.into_string().unwrap_or_default();
            let message = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|value| {
                    value
                        .get("message")
                        .and_then(|m| m.as_str())
                        .map(|m| m.to_string())
                })
                .unwrap_or_else(|| body.trim().to_string());
            match code {
                401 => "GitHub did not accept this sign-in. The token may be expired or missing the repo scope.".to_string(),
                403 => format!("GitHub denied this request.{}{}", if message.is_empty() { "" } else { " " }, message),
                404 => "GitHub could not find this resource.".to_string(),
                422 => format!("GitHub rejected this request: {message}"),
                _ => format!("GitHub API error {code}: {message}"),
            }
        }
        ureq::Error::Transport(transport) => format!("Could not reach GitHub: {transport}"),
    }
}

fn api_get(agent: &ureq::Agent, token: &str, url: &str) -> Result<serde_json::Value, String> {
    let response = agent
        .get(url)
        .set("Authorization", &format!("Bearer {token}"))
        .set("Accept", "application/vnd.github+json")
        .set("X-GitHub-Api-Version", "2022-11-28")
        .set("User-Agent", "GitHub-Desktop-RS/0.1")
        .call()
        .map_err(friendly_error)?;
    response
        .into_json::<serde_json::Value>()
        .map_err(|e| format!("GitHub returned invalid data: {e}"))
}

fn api_post(
    agent: &ureq::Agent,
    token: &str,
    url: &str,
    body: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    let response = agent
        .post(url)
        .set("Authorization", &format!("Bearer {token}"))
        .set("Accept", "application/vnd.github+json")
        .set("X-GitHub-Api-Version", "2022-11-28")
        .set("User-Agent", "GitHub-Desktop-RS/0.1")
        .send_json(body.clone())
        .map_err(friendly_error)?;
    response
        .into_json::<serde_json::Value>()
        .map_err(|e| format!("GitHub returned invalid data: {e}"))
}

pub fn get_authenticated_user(token: &str) -> Result<GitHubUser, String> {
    let agent = agent();
    let value = api_get(&agent, token, "https://api.github.com/user")?;
    let id = value.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
    let login = value
        .get("login")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    if id == 0 || login.is_empty() {
        return Err("GitHub returned an incomplete account profile.".to_string());
    }
    Ok(GitHubUser {
        id,
        login,
        name: value
            .get("name")
            .and_then(|v| v.as_str())
            .map(|v| v.to_string()),
        email: value
            .get("email")
            .and_then(|v| v.as_str())
            .map(|v| v.to_string()),
    })
}

pub fn list_repositories(token: &str) -> Result<Vec<GitHubRepo>, String> {
    let agent = agent();
    let value = api_get(
        &agent,
        token,
        "https://api.github.com/user/repos?per_page=100&sort=updated&direction=desc&affiliation=owner,collaborator,organization_member",
    )?;
    let array = value
        .as_array()
        .ok_or_else(|| "GitHub returned an unexpected repository list.".to_string())?;
    let mut repos: Vec<GitHubRepo> = array
        .iter()
        .filter_map(|item| serde_json::from_value::<GitHubRepo>(item.clone()).ok())
        .filter(|repo| !repo.clone_url.is_empty())
        .collect();
    for repo in &mut repos {
        if repo.name.is_empty() {
            repo.name = repo
                .full_name
                .rsplit('/')
                .next()
                .unwrap_or(&repo.full_name)
                .to_string();
        }
    }
    repos.sort_by(|a, b| a.full_name.to_lowercase().cmp(&b.full_name.to_lowercase()));
    Ok(repos)
}

pub fn create_repository(
    token: &str,
    name: &str,
    private: bool,
    description: &str,
) -> Result<GitHubRepo, String> {
    let agent = agent();
    let body = json!({
        "name": name,
        "private": private,
        "description": description,
        "auto_init": false,
    });
    let value = api_post(&agent, token, "https://api.github.com/user/repos", &body)?;
    let repo: GitHubRepo = serde_json::from_value(value)
        .map_err(|e| format!("GitHub returned an incomplete repository: {e}"))?;
    if repo.clone_url.is_empty() {
        return Err("GitHub did not return a clone URL for the new repository.".to_string());
    }
    Ok(repo)
}

pub fn github_cli_token() -> Result<String, String> {
    let output = Command::new("gh")
        .args(["auth", "token", "--hostname", "github.com"])
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "GitHub CLI (gh) is not installed on this computer.".to_string()
            } else {
                format!("Could not run GitHub CLI: {e}")
            }
        })?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(if err.trim().is_empty() {
            "GitHub CLI is not signed in. Run `gh auth login` first.".to_string()
        } else {
            format!("GitHub CLI is not signed in: {}", err.trim())
        });
    }
    let token = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if token.is_empty() {
        return Err("GitHub CLI did not return a token.".to_string());
    }
    Ok(token)
}

pub fn open_in_browser(url: &str) {
    if !url.starts_with("https://") {
        return;
    }
    #[cfg(target_os = "windows")]
    let _ = Command::new("cmd").args(["/C", "start", "", url]).spawn();
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = Command::new("xdg-open").arg(url).spawn();
}

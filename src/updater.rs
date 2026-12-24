use std::time::Duration;

use serde::Deserialize;

/// Placeholder GitHub repository (`owner/repo`). Update this once you publish the repo on GitHub!
pub const GITHUB_REPO: &str = "YOUR_USERNAME/lite-browser";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub html_url: String,
}

#[derive(Debug, Deserialize)]
struct ReleasePayload {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// Parses a semantic version string like `"v0.2.1"` or `"0.2.1"` into `(major, minor, patch)`.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches('v').trim_start_matches('V');
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

/// Returns `true` strictly when `latest` is a newer semantic version than `current`.
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

/// Checks GitHub Releases once in a detached thread without sending any user data or cookies.
/// Skips silently if `GITHUB_REPO` is still the placeholder or if offline.
pub fn spawn_startup_check(
    current_version: &'static str,
    on_update: impl FnOnce(UpdateInfo) + Send + 'static,
) {
    if GITHUB_REPO.starts_with("YOUR_USERNAME/") {
        return;
    }
    let repo = GITHUB_REPO.to_string();
    std::thread::spawn(move || {
        // Let the browser finish painting first so startup speed is completely unaffected.
        std::thread::sleep(Duration::from_secs(4));
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return;
        };
        let result = rt.block_on(async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(6))
                .user_agent(format!("lite-browser/{current_version}"))
                .build()
                .ok()?;
            let url = format!("https://api.github.com/repos/{repo}/releases/latest");
            let resp = client.get(url).send().await.ok()?;
            if !resp.status().is_success() {
                return None;
            }
            let body = resp.text().await.ok()?;
            let payload: ReleasePayload = serde_json::from_str(&body).ok()?;
            if payload.draft || payload.prerelease {
                return None;
            }
            if !payload.html_url.starts_with("https://github.com/") {
                return None;
            }
            if is_newer_version(current_version, &payload.tag_name) {
                Some(UpdateInfo {
                    version: payload.tag_name,
                    html_url: payload.html_url,
                })
            } else {
                None
            }
        });
        if let Some(info) = result {
            on_update(info);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_v_prefix_and_prerelease() {
        assert!(is_newer_version("0.1.0", "v0.1.1"));
        assert!(is_newer_version("0.1.0", "0.2.0"));
        assert!(is_newer_version("v0.1.9", "v1.0.0"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
        assert!(!is_newer_version("0.1.0", "v0.1.0"));
        assert!(!is_newer_version("0.1.0", "invalid"));
    }
}

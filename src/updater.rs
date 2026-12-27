use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};

/// GitHub repository (`owner/repo`) used for quiet startup update checks and in-place self-updates.
pub const GITHUB_REPO: &str = "Muhamde21/sifttab";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub html_url: String,
}

#[derive(Debug, Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct ReleasePayload {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

fn path_with_suffix(path: &std::path::Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

/// Removes any `<exe>.old` left behind after a Windows in-place self-update.
pub fn cleanup_old_binary() {
    if let Ok(cur) = std::env::current_exe() {
        let old = path_with_suffix(&cur, ".old");
        if old.exists() {
            let _ = fs::remove_file(old);
        }
    }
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

/// Extracts the expected hex SHA-256 checksum for `asset_name` from a `SHA256SUMS.txt` file.
pub fn extract_sha256_for_asset(sums_text: &str, asset_name: &str) -> Option<String> {
    for line in sums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let (Some(hash), Some(name)) = (parts.next(), parts.next()) else {
            continue;
        };
        let clean_name = name.trim_start_matches('*');
        if clean_name == asset_name && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn platform_asset_name() -> &'static str {
    #[cfg(windows)]
    {
        "sifttab.exe"
    }
    #[cfg(not(windows))]
    {
        "sifttab-linux-x86_64"
    }
}

/// Checks GitHub Releases once in a detached thread without sending any user data or cookies.
pub fn spawn_startup_check(
    current_version: &'static str,
    on_update: impl FnOnce(UpdateInfo) + Send + 'static,
) {
    if GITHUB_REPO.starts_with("YOUR_USERNAME/") {
        return;
    }
    let repo = GITHUB_REPO.to_string();
    std::thread::spawn(move || {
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
                .user_agent(format!("sifttab/{current_version}"))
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

/// Downloads the latest release binary, verifies its SHA-256 against `SHA256SUMS.txt`,
/// replaces the running executable atomically, spawns the updated binary, and calls `on_done(Ok(()))`.
pub fn spawn_self_update(
    current_version: &'static str,
    on_done: impl FnOnce(Result<(), String>) + Send + 'static,
) {
    let repo = GITHUB_REPO.to_string();
    std::thread::spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            on_done(Err(String::from("Failed to initialize updater runtime")));
            return;
        };
        let res = rt.block_on(async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(120))
                .user_agent(format!("sifttab/{current_version}"))
                .build()
                .map_err(|e| format!("HTTP client error: {e}"))?;

            let api_url = format!("https://api.github.com/repos/{repo}/releases/latest");
            let body = client
                .get(&api_url)
                .send()
                .await
                .map_err(|e| format!("Update check failed: {e}"))?
                .error_for_status()
                .map_err(|e| format!("GitHub API error: {e}"))?
                .text()
                .await
                .map_err(|e| format!("Failed reading release info: {e}"))?;

            let payload: ReleasePayload = serde_json::from_str(&body)
                .map_err(|e| format!("Invalid release JSON: {e}"))?;
            if payload.draft || payload.prerelease {
                return Err(String::from("Latest release is a draft or prerelease; update aborted"));
            }
            if !is_newer_version(current_version, &payload.tag_name) {
                return Err(String::from("Already running the latest version"));
            }
            let asset_name = platform_asset_name();
            let bin_asset = payload
                .assets
                .iter()
                .find(|a| a.name == asset_name)
                .ok_or_else(|| format!("Release missing {asset_name}"))?;
            let sums_asset = payload
                .assets
                .iter()
                .find(|a| a.name == "SHA256SUMS.txt")
                .ok_or_else(|| String::from("Release missing SHA256SUMS.txt"))?;

            let allowed_prefix = format!("https://github.com/{repo}/releases/download/");
            if !bin_asset.browser_download_url.starts_with(&allowed_prefix)
                || !sums_asset.browser_download_url.starts_with(&allowed_prefix)
            {
                return Err(String::from("Refusing unexpected update download URL"));
            }

            let sums_text = client
                .get(&sums_asset.browser_download_url)
                .send()
                .await
                .map_err(|e| format!("Failed downloading checksums: {e}"))?
                .error_for_status()
                .map_err(|e| format!("Checksums HTTP error: {e}"))?
                .text()
                .await
                .map_err(|e| format!("Failed reading checksums: {e}"))?;

            let expected_hash = extract_sha256_for_asset(&sums_text, asset_name)
                .ok_or_else(|| format!("Checksum not found for {asset_name}"))?;

            let cur_exe = std::env::current_exe()
                .map_err(|e| format!("Cannot locate current executable: {e}"))?;
            let new_exe = path_with_suffix(&cur_exe, ".new");
            let _ = fs::remove_file(&new_exe);

            let mut resp = client
                .get(&bin_asset.browser_download_url)
                .send()
                .await
                .map_err(|e| format!("Download failed: {e}"))?
                .error_for_status()
                .map_err(|e| format!("Download HTTP error: {e}"))?;

            let mut out = File::create(&new_exe)
                .map_err(|e| format!("Cannot write update (no write permission?): {e}"))?;
            let mut hasher = Sha256::new();
            while let Some(chunk) = resp
                .chunk()
                .await
                .map_err(|e| format!("Stream interrupted: {e}"))?
            {
                hasher.update(&chunk);
                out.write_all(&chunk)
                    .map_err(|e| format!("Write failed: {e}"))?;
            }
            out.sync_all().map_err(|e| format!("Flush failed: {e}"))?;
            drop(out);

            let actual_hash = format!("{:x}", hasher.finalize());
            if actual_hash != expected_hash {
                let _ = fs::remove_file(&new_exe);
                return Err(String::from("SHA-256 verification failed; update aborted"));
            }

            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let perms = fs::Permissions::from_mode(0o755);
                fs::set_permissions(&new_exe, perms)
                    .map_err(|e| format!("chmod failed: {e}"))?;
                fs::rename(&new_exe, &cur_exe)
                    .map_err(|e| format!("Replace failed: {e}"))?;
            }

            #[cfg(windows)]
            {
                let old_exe = path_with_suffix(&cur_exe, ".old");
                let _ = fs::remove_file(&old_exe);
                fs::rename(&cur_exe, &old_exe)
                    .map_err(|e| format!("Cannot stage old binary: {e}"))?;
                if let Err(e) = fs::rename(&new_exe, &cur_exe) {
                    let _ = fs::rename(&old_exe, &cur_exe);
                    return Err(format!("Cannot install new binary: {e}"));
                }
            }

            Command::new(&cur_exe)
                .spawn()
                .map_err(|e| format!("Updated, but failed to restart: {e}"))?;
            Ok(())
        });
        on_done(res);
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

    #[test]
    fn extracts_sha256_for_matching_asset() {
        let sample = "\n# checksums header\n\
                      malformed_line\n\
                      aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  sifttab.exe\n\
                      bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  sifttab-linux-x86_64\n";
        assert_eq!(
            extract_sha256_for_asset(sample, "sifttab.exe").as_deref(),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );
        assert_eq!(
            extract_sha256_for_asset(sample, "sifttab-linux-x86_64").as_deref(),
            Some("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")
        );
        assert!(extract_sha256_for_asset(sample, "missing.exe").is_none());
    }
}

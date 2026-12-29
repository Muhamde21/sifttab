use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SitePermission {
    pub origin: String,
    pub kind: String,
    pub allow: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub budget_mb: f64,
    pub soft_limit_mb: f64,
    pub hard_limit_mb: f64,
    pub resume_below_mb: f64,
    pub private_bytes_guard_mb: f64,
    pub max_live: usize,
    pub max_suspended: usize,
    pub idle_suspend_secs: u64,
    pub policy_tick_secs: u64,
    pub adblock_enabled: bool,
    pub adblock_whitelist: Vec<String>,
    pub experimental_flags: Vec<String>,
    pub search_engine: String,
    pub performance_mode: bool,
    pub download_connections: usize,
    pub max_concurrent_downloads: usize,
    pub download_speed_limit_kbps: u64,
    pub extensions_enabled: bool,
    pub sleep_whitelist: Vec<String>,
    pub sleep_blacklist: Vec<String>,
    pub ram_saver_mode: bool,
    pub clear_on_exit: bool,
    pub strip_tracking_params: bool,
    pub https_only: bool,
    pub auto_cache_cap_mb: u64,
    pub update_check_enabled: bool,
    pub skipped_update_version: Option<String>,
    pub ui_lang: String,
    pub theme: String,
    #[serde(default)]
    pub accent_color: Option<String>,
    pub site_permissions: Vec<SitePermission>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            budget_mb: 500.0,
            soft_limit_mb: 430.0,
            hard_limit_mb: 480.0,
            resume_below_mb: 350.0,
            private_bytes_guard_mb: 1536.0,
            max_live: 2,
            max_suspended: 5,
            idle_suspend_secs: 120,
            policy_tick_secs: 2,
            adblock_enabled: true,
            adblock_whitelist: Vec::new(),
            experimental_flags: vec![
                String::from("--autoplay-policy=document-user-activation-required"),
                String::from("--enable-quic"),
                String::from("--enable-features=BackForwardCache"),
                String::from("--media-cache-size=67108864"),
            ],
            search_engine: String::from("duckduckgo"),
            performance_mode: false,
            download_connections: 4,
            max_concurrent_downloads: 3,
            download_speed_limit_kbps: 0,
            extensions_enabled: false,
            sleep_whitelist: Vec::new(),
            sleep_blacklist: Vec::new(),
            ram_saver_mode: false,
            clear_on_exit: false,
            strip_tracking_params: true,
            https_only: true,
            auto_cache_cap_mb: 150,
            update_check_enabled: true,
            skipped_update_version: None,
            ui_lang: String::from("en"),
            theme: String::from("dark"),
            accent_color: None,
            site_permissions: Vec::new(),
        }
    }
}

impl Settings {
    pub fn save(&self, path: &Path) {
        match serde_json::to_vec_pretty(self) {
            Ok(bytes) => {
                if let Err(err) = crate::session::write_bytes_atomic(path, &bytes) {
                    log::warn!("Failed to save settings at {}: {err}", path.display());
                }
            }
            Err(err) => log::warn!("Failed to serialize settings: {err}"),
        }
    }

    pub fn load_or_create(path: &Path) -> Self {
        if path.exists() {
            match fs::read_to_string(path) {
                Ok(raw) => match serde_json::from_str::<Settings>(&raw) {
                    Ok(parsed) => return parsed,
                    Err(err) => {
                        log::warn!(
                            "Invalid settings.json at {} ({err}); backing up to .bak and using defaults",
                            path.display()
                        );
                        crate::session::backup_corrupt(path);
                    }
                },
                Err(err) => {
                    log::warn!(
                        "Failed to read settings.json at {} ({err}); backing up to .bak and using defaults",
                        path.display()
                    );
                    crate::session::backup_corrupt(path);
                }
            }
        }
        let defaults = Self::default();
        defaults.save(path);
        defaults
    }

    pub fn is_sleep_whitelisted(&self, url: &str) -> bool {
        host_matches_any(&self.sleep_whitelist, url)
    }

    pub fn is_sleep_blacklisted(&self, url: &str) -> bool {
        host_matches_any(&self.sleep_blacklist, url)
    }
}

fn host_matches_any(patterns: &[String], url: &str) -> bool {
    let Some(host) = extract_url_host(url) else {
        return false;
    };
    patterns.iter().any(|raw| {
        let pat = raw.trim().trim_start_matches('.').to_ascii_lowercase();
        !pat.is_empty() && (host == pat || host.ends_with(&format!(".{pat}")))
    })
}

fn extract_url_host(url: &str) -> Option<String> {
    let lower = url.trim().to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    let host = if let Some(after_open) = host_port.strip_prefix('[') {
        after_open.split(']').next().unwrap_or(after_open)
    } else {
        host_port.split(':').next().unwrap_or(host_port)
    };
    let clean = host.trim_end_matches('.');
    if clean.is_empty() {
        None
    } else {
        Some(clean.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sleep_list_matches_host_boundaries_not_substrings() {
        let s = Settings {
            sleep_whitelist: vec![String::from("mail.com")],
            ..Settings::default()
        };
        assert!(s.is_sleep_whitelisted("https://mail.com/inbox"));
        assert!(s.is_sleep_whitelisted("https://web.mail.com/inbox"));
        assert!(!s.is_sleep_whitelisted("https://evil.example/?ref=mail.com"));
        assert!(!s.is_sleep_whitelisted("https://gmail.com.attacker.test/"));
    }
}

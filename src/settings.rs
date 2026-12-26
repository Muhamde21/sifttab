use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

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
        }
    }
}

impl Settings {
    pub fn save(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }

    pub fn load_or_create(path: &Path) -> Self {
        if let Ok(raw) = fs::read_to_string(path) {
            if let Ok(parsed) = serde_json::from_str::<Settings>(&raw) {
                return parsed;
            }
            log::warn!(
                "Invalid settings.json at {}; using defaults",
                path.display()
            );
        }
        let defaults = Self::default();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&defaults) {
            let _ = fs::write(path, json);
        }
        defaults
    }

    pub fn is_sleep_whitelisted(&self, url: &str) -> bool {
        let lower = url.to_ascii_lowercase();
        self.sleep_whitelist
            .iter()
            .any(|d| !d.trim().is_empty() && lower.contains(&d.trim().to_ascii_lowercase()))
    }

    pub fn is_sleep_blacklisted(&self, url: &str) -> bool {
        let lower = url.to_ascii_lowercase();
        self.sleep_blacklist
            .iter()
            .any(|d| !d.trim().is_empty() && lower.contains(&d.trim().to_ascii_lowercase()))
    }
}

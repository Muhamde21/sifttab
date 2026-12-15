use serde::{Deserialize, Serialize};

use crate::memory_monitor::MemoryReport;
use crate::tab_manager::TabInfo;

/// Messages sent from the top chrome UI WebView to Rust.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiToRust {
    Ready,
    NewTab { url: Option<String> },
    CloseTab { id: u32 },
    SwitchTab { id: u32 },
    SwitchTabNumber { num: u8 },
    Navigate { input: String },
    Back,
    Forward,
    Reload,
    FocusAddress,
    ReopenClosed,
    NextTab,
    PrevTab,
    PrewakeHover { id: u32 },
    ClearCache,
    ToggleWhitelist,
    ToggleBookmark,
    FindInPage { query: String },
    Zoom { delta: f64, reset: bool },
    AddressQuery { query: String },
}

/// Messages sent from content pages (initialization script) to Rust.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PageToRust {
    PageMeta {
        tab_id: u32,
        title: String,
        url: String,
        favicon: Option<String>,
    },
    DomReady {
        tab_id: u32,
    },
    SleepState {
        tab_id: u32,
        sx: f64,
        sy: f64,
        has_password: bool,
        form_json: String,
    },
    Shortcut {
        action: String,
        num: Option<u8>,
    },
    SaveSettings {
        tab_id: u32,
        budget_mb: f64,
        soft_limit_mb: f64,
        hard_limit_mb: f64,
        max_live: usize,
        max_suspended: usize,
        idle_suspend_secs: u64,
        adblock_enabled: bool,
        search_engine: String,
    },
    ResetSettings {
        tab_id: u32,
    },
}

/// State sync payload sent from Rust to the top chrome UI WebView.
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RustToUi {
    SyncState {
        tabs: Vec<TabInfo>,
        active_url: String,
        active_blocked: u32,
        active_whitelisted: bool,
        active_bookmarked: bool,
    },
    FocusAddressBar,
    MemoryUpdate {
        report: MemoryReport,
        heavy_warning: bool,
    },
    Suggestions {
        items: Vec<(String, String)>,
    },
}

/// Converts user address-bar input into a navigable URL or search query.
pub fn normalize_address_input_with_engine(raw: &str, engine: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::from("lite://newtab");
    }
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("about:")
        || trimmed.starts_with("lite://")
    {
        return trimmed.to_string();
    }
    if trimmed.to_ascii_lowercase().starts_with("javascript:")
        || trimmed.to_ascii_lowercase().starts_with("file:")
    {
        return String::from("lite://newtab");
    }
    if !trimmed.contains(' ') && trimmed.contains('.') {
        return format!("https://{trimmed}");
    }
    let encoded: String = trimmed
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            b' ' => String::from("+"),
            _ => format!("%{b:02X}"),
        })
        .collect();
    match engine {
        "google" => format!("https://www.google.com/search?q={encoded}"),
        "bing" => format!("https://www.bing.com/search?q={encoded}"),
        "brave" => format!("https://search.brave.com/search?q={encoded}"),
        _ => format!("https://duckduckgo.com/?q={encoded}"),
    }
}

pub fn normalize_address_input(raw: &str) -> String {
    normalize_address_input_with_engine(raw, "duckduckgo")
}

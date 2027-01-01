use serde::{Deserialize, Serialize};

use crate::memory_monitor::MemoryReport;
use crate::tab_manager::TabInfo;

/// Messages sent from the top chrome UI WebView to Rust.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiToRust {
    Ready,
    NewTab { url: Option<String> },
    NewPrivateTab { url: Option<String> },
    PermissionDecision { id: u64, allow: bool },
    DownloadConfirmDecision { id: u64, allow: bool },
    PanicTrim,
    TogglePinTab { id: u32 },
    ToggleNeverSleepSite { id: u32 },
    SetTabGroup { id: u32, group: Option<String> },
    SleepGroup { group: String },
    ToggleReadingList,
    OpenDownloads,
    RequestDownloadsPopup,
    CloseDownloadsPopup,
    OpenDownloadFile { id: u64 },
    OpenDownloadFolder { id: u64 },
    OpenDownloadsFolder,
    DownloadControl { action: String, id: u64 },
    PrintToPdf,
    DismissUpdate { version: String },
    OpenUpdateUrl { url: String },
    ApplyUpdate,
    ReorderTabs { ids: Vec<u32> },
    ToggleMuteTab { id: u32 },
    TabAction { id: u32, action: String },
    ToggleFullscreen,
    ToggleZenMode,
    SetTheme { theme: String },
    OpenDevTools,
    SetChromeExtraHeight { extra_h: u32 },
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
    WinMinimize,
    WinMaximize,
    WinClose,
    WinDrag,
}

/// Messages sent from content pages (initialization script) to Rust.
/// Note: `tab_id` and `sender_uri` are bound natively on the Rust side in `with_ipc_handler`
/// so a webpage can never spoof another tab's ID or an internal `lite://` origin.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PageToRust {
    PageMeta {
        title: String,
        url: String,
        favicon: Option<String>,
    },
    DomReady,
    PagePainted,
    SleepState {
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
        budget_mb: f64,
        soft_limit_mb: f64,
        hard_limit_mb: f64,
        max_live: usize,
        max_suspended: usize,
        idle_suspend_secs: u64,
        adblock_enabled: bool,
        search_engine: String,
        performance_mode: bool,
        download_connections: usize,
        max_concurrent_downloads: usize,
        download_speed_limit_kbps: u64,
        #[serde(default)]
        ram_saver_mode: bool,
        #[serde(default)]
        clear_on_exit: bool,
        #[serde(default = "default_true")]
        strip_tracking_params: bool,
        #[serde(default = "default_true")]
        https_only: bool,
        #[serde(default = "default_cache_cap")]
        auto_cache_cap_mb: u64,
        #[serde(default = "default_true")]
        update_check_enabled: bool,
        #[serde(default)]
        sleep_whitelist: String,
        #[serde(default)]
        sleep_blacklist: String,
        #[serde(default = "default_lang")]
        ui_lang: String,
    },
    ResetSettings,
    DownloadCommand {
        action: String,
        id: Option<u64>,
        url: Option<String>,
        sha256: Option<String>,
    },
    ExtensionCommand {
        action: String,
        path: Option<String>,
        name: Option<String>,
    },
    BookmarkCommand {
        action: String,
        path: Option<String>,
    },
    SettingsCommand {
        action: String,
        path: Option<String>,
    },
    WorkspaceCommand {
        action: String,
        name: Option<String>,
    },
    NewTabSearch {
        query: String,
    },
    NewTabBgCommand {
        action: String,
        data_url: Option<String>,
        accent: Option<String>,
    },
    PermissionCommand {
        action: String,
        origin: Option<String>,
        kind: Option<String>,
    },
    PasswordVaultCommand {
        action: String,
        payload: Option<String>,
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
        performance_mode: bool,
        active_downloads: usize,
        ui_lang: String,
        bookmarks: Vec<(String, String)>,
    },
    FocusAddressBar,
    MemoryUpdate {
        report: MemoryReport,
        heavy_warning: bool,
    },
    Suggestions {
        items: Vec<(String, String)>,
    },
    PermissionPrompt {
        id: u64,
        tab_id: u32,
        origin: String,
        kind: String,
    },
    DownloadToast {
        kind: String,
        file_name: String,
        message: String,
    },
    DownloadConfirmPrompt {
        id: u64,
        file_name: String,
        site: String,
        url: String,
    },
    UpdateAvailable {
        version: String,
        url: String,
    },
    UpdateStatus {
        message: String,
        failed: bool,
    },
    ToggleQuickSwitcher,
    ToggleFindBar,
    ToggleBookmarksBar,
    SetTheme { theme: String },
    SetAccentColor { color: Option<String> },
}

/// Converts user address-bar input into a navigable URL or search query.
pub fn normalize_address_input_with_engine(raw: &str, engine: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::from("lite://newtab");
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("sift://") {
        let orig_rest = &trimmed["sift://".len()..];
        let _ = rest;
        return format!("lite://{orig_rest}");
    }
    for scheme in ["http://", "https://", "about:", "lite://"] {
        if lower.starts_with(scheme) {
            let orig_rest = &trimmed[scheme.len()..];
            return format!("{scheme}{orig_rest}");
        }
    }
    if lower.starts_with("javascript:")
        || lower.starts_with("file:")
        || lower.starts_with("vbscript:")
        || lower.starts_with("data:")
    {
        return String::from("lite://newtab");
    }
    // Support localhost, localhost:port, IPv6 loopback, and bare host:port without turning them into searches.
    let first_seg = trimmed.split('/').next().unwrap_or(trimmed);
    let first_lower = first_seg.to_ascii_lowercase();
    let is_local_or_hostport = !trimmed.contains(' ')
        && (first_lower == "localhost"
            || first_lower.starts_with("localhost:")
            || first_lower.starts_with("[::1]")
            || (first_lower.contains(':')
                && first_lower
                    .rsplit_once(':')
                    .map(|(_, p)| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
                    .unwrap_or(false)));
    if is_local_or_hostport {
        return format!("http://{trimmed}");
    }
    if !trimmed.contains(' ') && trimmed.contains('.') {
        return format!("https://{trimmed}");
    }
    // Lightweight address-bar Bangs (!gh, !yt, !w, !rs, !ddg)
    if let Some((bang, rest)) = trimmed.split_once(' ') {
        let q: String = rest
            .trim()
            .bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    (b as char).to_string()
                }
                b' ' => String::from("+"),
                _ => format!("%{b:02X}"),
            })
            .collect();
        if !q.is_empty() {
            match bang.to_ascii_lowercase().as_str() {
                "!gh" => return format!("https://github.com/search?q={q}"),
                "!yt" => return format!("https://www.youtube.com/results?search_query={q}"),
                "!w" => return format!("https://en.wikipedia.org/w/index.php?search={q}"),
                "!rs" => return format!("https://crates.io/search?q={q}"),
                "!ddg" => return format!("https://duckduckgo.com/?q={q}"),
                _ => {}
            }
        }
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

/// Validates URLs allowed for `window.open` / `target=_blank` from web pages.
/// Blocks dangerous schemes (`file:`, `javascript:`, `vbscript:`, `ms-msdt:`) and internal `lite://` pages.
pub fn is_allowed_external_new_tab(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

/// Checks whether `sender_uri` belongs to an internal `lite://<page>` origin.
/// On Windows WebView2, `wry` maps custom schemes like `lite://settings` to
/// `http://lite.settings/...` (or `https://lite.settings/...`).
/// Enforces a boundary delimiter (`/`, `?`, `#`, or end) so spoofed subdomains
/// like `http://lite.settings.evil.com` are strictly rejected.
pub fn is_lite_page_origin(sender_uri: &str, page: &str) -> bool {
    let lower = sender_uri.trim().to_ascii_lowercase();
    let page_lower = page.to_ascii_lowercase();
    for prefix in [
        format!("lite://{page_lower}"),
        format!("http://lite.{page_lower}"),
        format!("https://lite.{page_lower}"),
    ] {
        if let Some(rest) = lower.strip_prefix(&prefix) {
            if rest.is_empty()
                || rest.starts_with('/')
                || rest.starts_with('?')
                || rest.starts_with('#')
            {
                return true;
            }
        }
    }
    false
}

/// Allows shortcut IPC only from a browser-native accelerator or from the
/// matching internal lite page. The tab URL comes from Rust's navigation state;
/// requiring both values prevents an external page from borrowing an internal
/// page's authority while a tab is changing pages.
pub fn is_trusted_shortcut_source(sender_uri: &str, tab_url: &str) -> bool {
    if sender_uri == "lite://accel" {
        return true;
    }
    let lower_tab_url = tab_url.trim().to_ascii_lowercase();
    let Some(rest) = lower_tab_url.strip_prefix("lite://") else {
        return false;
    };
    let page = rest.split(['/', '?', '#']).next().unwrap_or("");
    !page.is_empty() && is_lite_page_origin(sender_uri, page)
}

/// Extracts the internal page route name from `lite://<page>...` or wry's Windows mapping
/// `http(s)://lite.<page>/...`. Returns `None` for ordinary external URLs.
pub fn extract_lite_page_route(uri: &str) -> Option<&str> {
    let trimmed = uri.trim();
    let rest = trimmed
        .strip_prefix("lite://")
        .or_else(|| trimmed.strip_prefix("http://lite."))
        .or_else(|| trimmed.strip_prefix("https://lite."))?;
    let page = rest.split(['/', '?', '#']).next().unwrap_or("");
    if page.is_empty() {
        None
    } else {
        Some(page)
    }
}

/// Returns `true` only for known built-in `lite://` internal pages (never external `lite.*` domains).
pub fn is_known_lite_origin(uri: &str) -> bool {
    let Some(page) = extract_lite_page_route(uri) else {
        return false;
    };
    matches!(
        page.to_ascii_lowercase().as_str(),
        "newtab"
            | "newtab-bg.jpg"
            | "error"
            | "downloads"
            | "history"
            | "bookmarks"
            | "settings"
            | "diagnostics"
            | "about"
            | "stats"
            | "workspaces"
            | "extensions"
            | "reading-list"
            | "permissions"
            | "passwords"
            | "whats-new"
            | "reader"
    )
}

/// Validates top-level navigation targets inside WebView2.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn is_safe_navigation_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("https://")
        || lower.starts_with("http://")
        || lower.starts_with("lite://")
        || lower.starts_with("sift://")
        || lower == "about:blank"
}

fn default_true() -> bool {
    true
}

fn default_cache_cap() -> u64 {
    150
}

fn default_lang() -> String {
    String::from("en")
}

/// Detects basic homograph / IDN spoofing (mixed ASCII + Cyrillic/Greek letters or `xn--` punycode).
pub fn is_homograph_spoof(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    let without_scheme = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .unwrap_or(&lower);
    let authority = without_scheme.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority
        .rsplit_once('@')
        .map(|(_, h)| h)
        .unwrap_or(authority);
    let host = if host_port.starts_with('[') {
        host_port
            .split(']')
            .next()
            .unwrap_or(host_port)
            .trim_start_matches('[')
    } else {
        host_port.split(':').next().unwrap_or(host_port)
    };
    if host.contains("xn--") {
        return true;
    }
    let has_ascii_alpha = host.chars().any(|c| c.is_ascii_alphabetic());
    let has_non_ascii_alpha = host.chars().any(|c| !c.is_ascii() && c.is_alphabetic());
    has_ascii_alpha && has_non_ascii_alpha
}

/// Validates a local file path submitted by internal `lite://` import UIs.
/// Rejects parent traversal (`..`), unexpected extensions, missing files, and oversized files.
pub fn validate_import_path(
    raw: &str,
    expected_ext: &str,
    max_bytes: u64,
) -> Result<std::path::PathBuf, &'static str> {
    let clean = raw.trim().trim_matches('"');
    if clean.is_empty() {
        return Err("empty_path");
    }
    let path = std::path::PathBuf::from(clean);
    if path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("path_traversal");
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != expected_ext.to_ascii_lowercase() {
        return Err("invalid_extension");
    }
    let meta = std::fs::metadata(&path).map_err(|_| "file_not_found")?;
    if !meta.is_file() {
        return Err("not_a_file");
    }
    if meta.len() > max_bytes {
        return Err("file_too_large");
    }
    Ok(path)
}

/// Returns `true` for blank/internal-error/data URLs that should never overwrite
/// the tab's real address bar URL or be recorded in history.
pub fn is_ephemeral_or_error_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.is_empty()
        || lower == "about:blank"
        || lower.starts_with("data:")
        || is_lite_page_origin(&lower, "error")
}

/// Percent-encodes a URL query component (UTF-8 safe).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn encode_query_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Decodes a percent-encoded URL query component (`+` treated as space).
pub fn decode_query_component(encoded: &str) -> String {
    let bytes = encoded.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Builds a `lite://error` URI carrying the attempted URL and human-readable reason.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn build_error_page_url(attempted_url: &str, reason: &str) -> String {
    format!(
        "lite://error?url={}&reason={}",
        encode_query_component(attempted_url),
        encode_query_component(reason)
    )
}

/// Extracts `(url, reason)` query parameters from a `lite://error?...` URI.
pub fn parse_error_page_query(uri: &str) -> (String, String) {
    let query = uri.split_once('?').map(|(_, q)| q).unwrap_or("");
    let query = query.split('#').next().unwrap_or(query);
    let mut url = String::new();
    let mut reason = String::new();
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            match k {
                "url" => url = decode_query_component(v),
                "reason" => reason = decode_query_component(v),
                _ => {}
            }
        }
    }
    (url, reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dangerous_schemes_are_blocked() {
        assert_eq!(
            normalize_address_input("javascript:alert(1)"),
            "lite://newtab"
        );
        assert_eq!(
            normalize_address_input("file:///C:/Windows/win.ini"),
            "lite://newtab"
        );
        assert_eq!(
            normalize_address_input("vbscript:msgbox(1)"),
            "lite://newtab"
        );
        assert!(!is_allowed_external_new_tab("lite://settings"));
        assert!(!is_allowed_external_new_tab("file:///C:/secret.txt"));
        assert!(!is_allowed_external_new_tab("javascript:void(0)"));
        assert!(is_allowed_external_new_tab("https://example.com"));
        assert!(!is_safe_navigation_url("file:///C:/Windows/System32"));
        assert!(!is_safe_navigation_url("ms-msdt:/id"));
        assert!(is_safe_navigation_url("lite://settings"));
        assert!(is_homograph_spoof("https://аpple.com")); // Cyrillic 'а'
        assert!(is_homograph_spoof("https://xn--pple-43d.com"));
        assert!(!is_homograph_spoof("https://github.com/Muhamde21/sifttab"));
    }

    #[test]
    fn bangs_and_sift_scheme_work() {
        assert_eq!(
            normalize_address_input("!gh sifttab"),
            "https://github.com/search?q=sifttab"
        );
        assert_eq!(
            normalize_address_input("!rs tokio"),
            "https://crates.io/search?q=tokio"
        );
        assert_eq!(
            normalize_address_input("!yt rust browser"),
            "https://www.youtube.com/results?search_query=rust+browser"
        );
        assert_eq!(normalize_address_input("sift://stats"), "lite://stats");
    }

    #[test]
    fn import_path_validation_blocks_traversal_and_bad_ext() {
        assert_eq!(
            validate_import_path("../secret.json", "json", 1024).unwrap_err(),
            "path_traversal"
        );
        assert_eq!(
            validate_import_path("C:\\temp\\bad.exe", "json", 1024).unwrap_err(),
            "invalid_extension"
        );
        assert_eq!(
            validate_import_path("", "html", 1024).unwrap_err(),
            "empty_path"
        );
    }

    #[test]
    fn lite_page_origin_accepts_wry_windows_and_blocks_spoofs() {
        assert!(is_lite_page_origin("lite://settings", "settings"));
        assert!(is_lite_page_origin("http://lite.settings/", "settings"));
        assert!(is_lite_page_origin(
            "https://lite.downloads/?a=1",
            "downloads"
        ));
        assert!(is_lite_page_origin("http://lite.workspaces", "workspaces"));
        assert!(!is_lite_page_origin(
            "http://lite.settings.evil.com/",
            "settings"
        ));
        assert!(!is_lite_page_origin(
            "https://example.com/lite://settings",
            "settings"
        ));
    }

    #[test]
    fn browser_shortcuts_require_native_or_matching_lite_origin() {
        assert!(is_trusted_shortcut_source(
            "lite://accel",
            "https://example.com"
        ));
        assert!(is_trusted_shortcut_source(
            "lite://settings",
            "lite://settings"
        ));
        assert!(is_trusted_shortcut_source(
            "http://lite.settings/",
            "lite://settings"
        ));
        assert!(!is_trusted_shortcut_source(
            "https://evil.example/",
            "https://evil.example/"
        ));
        assert!(!is_trusted_shortcut_source(
            "http://lite.downloads/",
            "lite://settings"
        ));
    }

    #[test]
    fn localhost_and_uppercase_schemes_work() {
        assert_eq!(
            normalize_address_input("localhost:3000"),
            "http://localhost:3000"
        );
        assert_eq!(normalize_address_input("localhost"), "http://localhost");
        assert_eq!(
            normalize_address_input("HTTPS://Site.COM/Path"),
            "https://Site.COM/Path"
        );
        assert_eq!(
            normalize_address_input("HTTP://192.168.1.1"),
            "http://192.168.1.1"
        );
    }

    #[test]
    fn data_html_blocked_and_homograph_ignores_query() {
        assert!(!is_safe_navigation_url(
            "data:text/html,<script>alert(1)</script>"
        ));
        assert!(!is_homograph_spoof("https://example.com?q=café"));
        assert!(!is_homograph_spoof("https://example.com#section-xn--test"));
        assert!(is_homograph_spoof("https://trusted.com@аpple.com/login"));
    }

    #[test]
    fn error_page_url_roundtrip_and_ephemeral_filter() {
        let orig = "https://example.invalid/path?a=1&b=two words";
        let reason = "Host name could not be resolved.";
        let err_uri = build_error_page_url(orig, reason);
        assert!(is_ephemeral_or_error_url(&err_uri));
        assert!(is_ephemeral_or_error_url("about:blank"));
        assert!(is_ephemeral_or_error_url("http://lite.error/?url=x"));
        assert!(is_ephemeral_or_error_url("data:text/html,hi"));
        assert!(!is_ephemeral_or_error_url(orig));
        let (parsed_url, parsed_reason) = parse_error_page_query(&err_uri);
        assert_eq!(parsed_url, orig);
        assert_eq!(parsed_reason, reason);
    }

    #[test]
    fn intensive_origin_and_scheme_spoof_resistance() {
        for spoof in [
            "http://lite.settings.evil.com/",
            "https://lite.settings@evil.com/",
            "http://lite.settings-evil.com/",
            "http://evil.com/lite://settings",
            "https://lite.downloads.attacker.net/x",
            "lite://settings.evil.com/",
            "javascript://lite.settings/%0aalert(1)",
        ] {
            assert!(
                !is_lite_page_origin(spoof, "settings"),
                "expected spoof rejected: {spoof}"
            );
            assert!(
                !is_lite_page_origin(spoof, "downloads"),
                "expected spoof rejected: {spoof}"
            );
        }
        assert!(is_lite_page_origin("lite://settings", "settings"));
        assert!(is_lite_page_origin("http://lite.settings/", "settings"));
        assert!(is_lite_page_origin("https://lite.settings/?tab=1", "settings"));
        assert!(is_lite_page_origin("http://lite.downloads/#top", "downloads"));

        for bad_nav in [
            "JAVASCRIPT:alert(1)",
            "VbScRiPt:msgbox(1)",
            "data:text/html;base64,PHNjcmlwdD5hbGVydCgxKTwvc2NyaXB0Pg==",
            "file:///C:/Windows/System32/cmd.exe",
            "file:///etc/passwd",
        ] {
            assert!(
                !is_safe_navigation_url(bad_nav),
                "expected unsafe nav blocked: {bad_nav}"
            );
        }
        assert!(is_homograph_spoof("https://www.gооgle.com/login"));
        assert!(!is_homograph_spoof("https://example.com/search?q=привет"));
    }

    #[test]
    fn lite_route_rejects_external_lite_subdomains() {
        assert!(is_known_lite_origin("lite://newtab"));
        assert!(is_known_lite_origin("http://lite.settings/"));
        assert!(is_known_lite_origin("https://lite.reader/?url=https://example.com/error"));
        assert_eq!(
            extract_lite_page_route("lite://reader?url=https://example.com/error"),
            Some("reader")
        );
        assert!(!is_known_lite_origin("https://lite.evil-ads.com/"));
        assert!(!is_known_lite_origin("http://lite.popunder.net/redirect"));
        assert!(!is_known_lite_origin("https://lite.settings.attacker.com/"));
    }
}

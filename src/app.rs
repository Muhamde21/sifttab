use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use tao::{event_loop::EventLoopProxy, window::Window};
use wry::{
    dpi::{LogicalPosition as WryPos, LogicalSize as WrySize, Position, Size},
    http::{header::CONTENT_TYPE, Response},
    Rect, WebContext, WebView, WebViewBuilder,
};

use crate::adblock::{self, Adblocker};
use crate::ipc::{
    normalize_address_input, normalize_address_input_with_engine, PageToRust, RustToUi, UiToRust,
};
use crate::memory_monitor::{self, MemoryReport};
use crate::session::{self, SavedSession, SavedTab, SESSION_VERSION};
use crate::settings::Settings;
use crate::snapshot;
use crate::storage::{self, Bookmark, HistoryEntry};
use crate::tab::{Tab, TabState};
use crate::tab_manager::TabManager;
use crate::webview2_ext::{self, MemoryTarget};

pub const CHROME_HEIGHT: u32 = 82;
const DEFAULT_HOME_URL: &str = "lite://newtab";

#[derive(Debug)]
pub enum UserEvent {
    UiMessage(UiToRust),
    PageMessage {
        tab_id: u32,
        sender_uri: String,
        msg: PageToRust,
    },
    OpenNewTab(String),
    MemorySnapshot(MemoryReport),
    SuspendResult {
        tab_id: u32,
        ok: bool,
    },
    AudioStateChanged {
        tab_id: u32,
        playing: bool,
    },
    SnapshotCaptured {
        tab_id: u32,
        ok: bool,
    },
    AdBlocked {
        tab_id: u32,
    },
    AdblockListsUpdated,
}

pub struct App {
    pub window: Window,
    pub web_context: WebContext,
    pub chrome_view: WebView,
    pub snapshot_view: Option<WebView>,
    pub tab_manager: TabManager,
    pub proxy: EventLoopProxy<UserEvent>,
    pub tab_count: Arc<AtomicUsize>,
    pub cache_dir: PathBuf,
    pub policy_log_path: PathBuf,
    pub session_path: PathBuf,
    pub session_dirty: bool,
    pub last_session_save: Instant,
    pub settings: Settings,
    pub settings_path: PathBuf,
    pub history_path: PathBuf,
    pub bookmarks_path: PathBuf,
    pub history: Vec<HistoryEntry>,
    pub bookmarks: Vec<Bookmark>,
    pub zoom_level: f64,
    pub runtime_version: String,
    pub adblocker: Adblocker,
    pub policy_cooldown: u8,
    pub last_private_ws_mb: f64,
    pub prewake_tab: Option<(u32, Instant)>,
    pub started_at: Instant,
    pub demo_suspend_after_secs: Option<u64>,
    pub demo_suspend_triggered: bool,
    pub demo_sleep_20_after_secs: Option<u64>,
    pub demo_sleep_20_triggered: bool,
    pub cli_theme: Option<String>,
    pub dark_mode: bool,
}

impl App {
    pub fn new(window: Window, proxy: EventLoopProxy<UserEvent>) -> wry::Result<Self> {
        let size = window.inner_size();
        let scale = window.scale_factor();
        let logical = size.to_logical::<u32>(scale);

        let data_root = resolve_data_root();
        let settings_path = data_root.join("settings.json");
        let history_path = data_root.join("history.json");
        let bookmarks_path = data_root.join("bookmarks.json");
        let history = storage::load_history(&history_path);
        let bookmarks = storage::load_bookmarks(&bookmarks_path);
        let settings = Settings::load_or_create(&settings_path);
        if !settings.experimental_flags.is_empty() {
            let joined = settings.experimental_flags.join(" ");
            std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", &joined);
            log::info!("WebView2 additional browser args: {joined}");
        }

        let user_data_dir = resolve_user_data_dir();
        log::info!(
            "Using shared WebView2 user data dir: {}",
            user_data_dir.display()
        );
        let mut web_context = WebContext::new(Some(user_data_dir));

        let chrome_html = build_chrome_html();
        let ui_proxy = proxy.clone();

        let args: Vec<String> = std::env::args().collect();
        let initial_dark = !args
            .windows(2)
            .any(|w| w[0] == "--theme" && w[1] == "light");
        webview2_ext::set_window_background(&window, initial_dark);
        let chrome_view = WebViewBuilder::with_web_context(&mut web_context)
            .with_bounds(chrome_rect(logical.width))
            .with_background_color(webview2_ext::theme_background_rgba(initial_dark))
            .with_html(chrome_html)
            .with_ipc_handler(
                move |req| match serde_json::from_str::<UiToRust>(req.body()) {
                    Ok(msg) => {
                        if let Err(err) = ui_proxy.send_event(UserEvent::UiMessage(msg)) {
                            log::warn!("Failed to forward UI IPC event: {err}");
                        }
                    }
                    Err(err) => log::warn!("Invalid UI IPC JSON: {err}"),
                },
            )
            .build_as_child(&window)?;

        let tab_count = Arc::new(AtomicUsize::new(0));
        let adblocker = Adblocker::init(
            data_root.join("adblock"),
            settings.adblock_whitelist.clone(),
            settings.adblock_enabled,
            Some(proxy.clone()),
        );
        let cache_dir = data_root.join("cache");
        snapshot::cleanup_all_snapshots(&cache_dir);
        let csv_path = data_root.join("memory_log.csv");
        let policy_log_path = data_root.join("policy_log.txt");
        let session_path = data_root.join("session.json");
        memory_monitor::start_monitor(proxy.clone(), Arc::clone(&tab_count), csv_path);

        let runtime_version =
            webview2_ext::browser_version(&chrome_view).unwrap_or_else(|| String::from("Unknown"));

        let mut app = Self {
            window,
            web_context,
            chrome_view,
            snapshot_view: None,
            tab_manager: TabManager::new(),
            proxy,
            tab_count,
            cache_dir,
            policy_log_path,
            session_path,
            session_dirty: false,
            last_session_save: Instant::now(),
            settings,
            settings_path,
            history_path,
            bookmarks_path,
            history,
            bookmarks,
            zoom_level: 1.0,
            runtime_version,
            adblocker,
            policy_cooldown: 0,
            last_private_ws_mb: 0.0,
            prewake_tab: None,
            started_at: Instant::now(),
            demo_suspend_after_secs: None,
            demo_suspend_triggered: false,
            demo_sleep_20_after_secs: None,
            demo_sleep_20_triggered: false,
            cli_theme: None,
            dark_mode: initial_dark,
        };

        if !app.restore_session() {
            app.create_tab(Some(DEFAULT_HOME_URL.to_string()), true)?;
        }
        log::info!("App initialized with {} tabs", app.tab_manager.tabs.len());
        Ok(app)
    }

    pub fn create_tab(&mut self, url: Option<String>, activate: bool) -> wry::Result<u32> {
        let target_url = url
            .map(|u| normalize_address_input(&u))
            .unwrap_or_else(|| DEFAULT_HOME_URL.to_string());

        let id = self.tab_manager.allocate_id();
        let view = self.build_tab_webview(id, &target_url, activate)?;

        let tab = Tab::new(id, target_url, Some(view));
        self.tab_manager.push_tab(tab, activate);
        self.tab_count
            .store(self.tab_manager.tabs.len(), Ordering::Relaxed);
        self.session_dirty = true;
        self.sync_ui();
        Ok(id)
    }

    fn build_tab_webview(
        &mut self,
        id: u32,
        target_url: &str,
        visible: bool,
    ) -> wry::Result<WebView> {
        let logical = self
            .window
            .inner_size()
            .to_logical::<u32>(self.window.scale_factor());

        let page_proxy = self.proxy.clone();
        let new_tab_proxy = self.proxy.clone();

        let init_script = r#"
            (function() {
                const post = window.ipc && window.ipc.postMessage
                    ? window.ipc.postMessage.bind(window.ipc)
                    : null;
                function getFavicon() {
                    const link = document.querySelector("link[rel~='icon']");
                    if (link && link.href) return link.href;
                    if (location.protocol === "http:" || location.protocol === "https:") {
                        return location.origin + "/favicon.ico";
                    }
                    return null;
                }
                function sendMeta() {
                    if (!post) return;
                    try {
                        post(JSON.stringify({
                            type: "page_meta",
                            title: document.title || location.href,
                            url: location.href,
                            favicon: getFavicon()
                        }));
                    } catch (_) {}
                }
                let paintedSent = false;
                function sendPainted() {
                    if (paintedSent || !post) return;
                    paintedSent = true;
                    const emit = () => {
                        try {
                            post(JSON.stringify({ type: "page_painted" }));
                        } catch (_) {}
                    };
                    // Hidden WebViews throttle rAF indefinitely until visible; emit directly when hidden.
                    if (document.hidden) {
                        emit();
                    } else {
                        requestAnimationFrame(() => requestAnimationFrame(emit));
                    }
                }
                window.addEventListener("DOMContentLoaded", () => {
                    sendMeta();
                    if (post) {
                        try {
                            post(JSON.stringify({ type: "dom_ready" }));
                        } catch (_) {}
                    }
                    const titleEl = document.querySelector("title");
                    if (titleEl) {
                        new MutationObserver(sendMeta).observe(titleEl, { childList: true, characterData: true, subtree: true });
                    }
                    setTimeout(sendPainted, 180);
                });
                window.addEventListener("load", () => {
                    sendMeta();
                    sendPainted();
                });
                window.addEventListener("keydown", (e) => {
                    let action = null;
                    let num = null;
                    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key >= "1" && e.key <= "9") {
                        action = "switch_num";
                        num = parseInt(e.key, 10);
                    }
                    else if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "t") action = "new_tab";
                    else if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "t") action = "reopen_closed";
                    else if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "w") action = "close_tab";
                    else if (e.ctrlKey && !e.shiftKey && e.key === "Tab") action = "next_tab";
                    else if (e.ctrlKey && e.shiftKey && e.key === "Tab") action = "prev_tab";
                    else if (e.ctrlKey && e.key.toLowerCase() === "l") action = "focus_address";
                    else if (e.key === "F5" || (e.ctrlKey && e.key.toLowerCase() === "r")) action = "reload";
                    else if (e.altKey && e.key === "ArrowLeft") action = "back";
                    else if (e.altKey && e.key === "ArrowRight") action = "forward";
                    if (action && post) {
                        e.preventDefault();
                        try {
                            post(JSON.stringify({ type: "shortcut", action, num }));
                        } catch (_) {}
                    }
                }, true);
            })();
            "#;

        let flags_snapshot = self.settings.experimental_flags.join(" ");
        let runtime_ver = self.runtime_version.clone();
        let cache_snapshot = self.tab_manager.tabs.len();
        let last_pws = self.last_private_ws_mb;
        let history_html = render_history_html(&self.history);
        let bookmarks_html = render_bookmarks_html(&self.bookmarks);
        let settings_html = render_settings_html(&self.settings, last_pws, cache_snapshot);
        let newtab_theme = if self.dark_mode { "dark" } else { "light" };

        let view = WebViewBuilder::with_web_context(&mut self.web_context)
            .with_bounds(content_rect(logical.width, logical.height))
            .with_custom_protocol("lite".into(), move |_webview_id, req| {
                let uri = req.uri().to_string();
                let body = if uri.contains("newtab") {
                    include_str!("../ui/newtab.html")
                        .replace(
                            "<html lang=\"en\">",
                            &format!("<html lang=\"en\" data-theme=\"{newtab_theme}\">"),
                        )
                        .replace("/*__TOKENS__*/", include_str!("../ui/tokens.css"))
                        .into_bytes()
                } else if uri.contains("history") {
                    history_html.as_bytes().to_vec()
                } else if uri.contains("bookmarks") {
                    bookmarks_html.as_bytes().to_vec()
                } else if uri.contains("settings") {
                    settings_html.as_bytes().to_vec()
                } else if uri.contains("diagnostics") {
                    format!(
                        "<!DOCTYPE html><html><head><meta charset='utf-8'><title>Lite Diagnostics</title>\
                        <style>body{{font-family:'Segoe UI',sans-serif;padding:24px;background:#1e2024;color:#f2f4f8;}}\
                        code{{background:#2b2d32;padding:2px 6px;border-radius:4px;}}</style></head><body>\
                        <h2>Lite Browser Diagnostics</h2>\
                        <p><b>WebView2 Runtime:</b> <code>{runtime_ver}</code></p>\
                        <p><b>Open Tabs:</b> {cache_snapshot}</p>\
                        <p><b>Last Private WS:</b> {last_pws:.1} MB</p>\
                        <p><b>Experimental Flags:</b> <code>{flags_snapshot}</code></p>\
                        <p><b>Tracking Prevention:</b> Balanced</p>\
                        </body></html>"
                    )
                    .into_bytes()
                } else {
                    b"<h1>Lite</h1><p>Unknown internal page.</p>".to_vec()
                };
                Response::builder()
                    .header(CONTENT_TYPE, "text/html; charset=utf-8")
                    .body(body.into())
                    .unwrap_or_else(|_| Response::new(Vec::new().into()))
            })
            .with_url(target_url)
            .with_visible(visible)
            .with_background_color(webview2_ext::theme_background_rgba(self.dark_mode))
            .with_initialization_script(init_script)
            .with_ipc_handler(move |req| {
                if req.body().len() > 32 * 1024 {
                    log::warn!("Dropped oversized page IPC payload ({} bytes)", req.body().len());
                    return;
                }
                let sender_uri = req.uri().to_string();
                match serde_json::from_str::<PageToRust>(req.body()) {
                    Ok(msg) => {
                        if let Err(err) = page_proxy.send_event(UserEvent::PageMessage {
                            tab_id: id,
                            sender_uri,
                            msg,
                        }) {
                            log::warn!("Failed to forward page IPC event: {err}");
                        }
                    }
                    Err(err) => log::warn!("Invalid page IPC JSON: {err}"),
                }
            })
            .with_new_window_req_handler(move |url| {
                if crate::ipc::is_allowed_external_new_tab(&url) {
                    if let Err(err) = new_tab_proxy.send_event(UserEvent::OpenNewTab(url)) {
                        log::warn!("Failed to open new tab from window.open: {err}");
                    }
                } else {
                    log::warn!("Blocked window.open to non-http(s) URL: {url}");
                }
                false
            })
            .build_as_child(&self.window)?;

        webview2_ext::set_default_background(&view, self.dark_mode);
        webview2_ext::apply_webview_settings(&view);
        webview2_ext::attach_navigation_guard(&view);
        webview2_ext::attach_audio_listener(&view, id, self.proxy.clone());
        webview2_ext::attach_adblock_filter(&view, id, self.adblocker.clone(), self.proxy.clone());
        Ok(view)
    }

    pub fn handle_ui_message(&mut self, msg: UiToRust) {
        match msg {
            UiToRust::Ready => {
                if let Some(theme) = &self.cli_theme {
                    let _ = self.chrome_view.evaluate_script(&format!(
                        "window.__onRustMessage({{\"type\":\"set_theme\",\"theme\":\"{theme}\"}});"
                    ));
                }
                self.sync_ui();
            }
            UiToRust::NewTab { url } => {
                let _ = self.create_tab(url, true);
            }
            UiToRust::CloseTab { id } => {
                self.close_tab_or_reopen(id);
            }
            UiToRust::SwitchTab { id } => {
                self.capture_leaving_active_snapshot(id);
                if self.tab_manager.switch_to(id) {
                    self.wake_if_sleeping(id);
                    self.session_dirty = true;
                    self.sync_ui();
                }
            }
            UiToRust::SwitchTabNumber { num } => {
                self.capture_leaving_active_snapshot(0);
                if let Some(id) = self.tab_manager.switch_to_number(num) {
                    self.wake_if_sleeping(id);
                    self.session_dirty = true;
                    self.sync_ui();
                }
            }
            UiToRust::Navigate { input } => {
                let url = normalize_address_input_with_engine(&input, &self.settings.search_engine);
                if let Some(active) = self
                    .tab_manager
                    .active_id
                    .and_then(|id| self.tab_manager.get_mut(id))
                {
                    active.url = url.clone();
                    active.blocked_count = 0;
                    if let Some(view) = &active.view {
                        let _ = view.load_url(&url);
                    }
                    self.session_dirty = true;
                    self.sync_ui();
                }
            }
            UiToRust::Back => {
                if let Some(view) = self.tab_manager.active().and_then(|t| t.view.as_ref()) {
                    let _ = view.evaluate_script("history.back()");
                }
            }
            UiToRust::Forward => {
                if let Some(view) = self.tab_manager.active().and_then(|t| t.view.as_ref()) {
                    let _ = view.evaluate_script("history.forward()");
                }
            }
            UiToRust::Reload => {
                if let Some(view) = self.tab_manager.active().and_then(|t| t.view.as_ref()) {
                    let _ = view.evaluate_script("location.reload()");
                }
            }
            UiToRust::FocusAddress => self.focus_address_bar(),
            UiToRust::ReopenClosed => {
                if let Some(url) = self.tab_manager.pop_closed_url() {
                    let _ = self.create_tab(Some(url), true);
                }
            }
            UiToRust::NextTab => {
                self.capture_leaving_active_snapshot(0);
                if let Some(id) = self.tab_manager.next_tab() {
                    self.wake_if_sleeping(id);
                    self.sync_ui();
                }
            }
            UiToRust::PrevTab => {
                self.capture_leaving_active_snapshot(0);
                if let Some(id) = self.tab_manager.prev_tab() {
                    self.wake_if_sleeping(id);
                    self.sync_ui();
                }
            }
            UiToRust::PrewakeHover { id } => {
                self.start_prewake(id);
            }
            UiToRust::ClearCache => {
                snapshot::cleanup_all_snapshots(&self.cache_dir);
                log::info!("Cleared snapshot cache at {}", self.cache_dir.display());
            }
            UiToRust::ToggleWhitelist => {
                self.toggle_active_whitelist();
            }
            UiToRust::ToggleBookmark => {
                self.toggle_active_bookmark();
            }
            UiToRust::FindInPage { query } => {
                if let Some(view) = self.tab_manager.active().and_then(|t| t.view.as_ref()) {
                    if let Ok(q_json) = serde_json::to_string(&query) {
                        let _ = view.evaluate_script(&format!("window.find({q_json});"));
                    }
                }
            }
            UiToRust::Zoom { delta, reset } => {
                if reset {
                    self.zoom_level = 1.0;
                } else {
                    self.zoom_level = (self.zoom_level + delta).clamp(0.5, 2.5);
                }
                if let Some(view) = self.tab_manager.active().and_then(|t| t.view.as_ref()) {
                    let _ = view.zoom(self.zoom_level);
                }
            }
            UiToRust::AddressQuery { query } => {
                let items = storage::suggest_local(&query, &self.bookmarks, &self.history);
                if let Ok(json) = serde_json::to_string(&RustToUi::Suggestions { items }) {
                    let _ = self
                        .chrome_view
                        .evaluate_script(&format!("window.__onRustMessage({json});"));
                }
            }
        }
    }

    pub fn handle_page_message(&mut self, tab_id: u32, sender_uri: &str, msg: PageToRust) {
        match msg {
            PageToRust::PageMeta {
                title,
                url,
                favicon,
            } => {
                let bounded_title: String = title.chars().take(512).collect();
                let bounded_url: String = url.chars().take(4096).collect();
                if let Some(tab) = self.tab_manager.get_mut(tab_id) {
                    if !bounded_title.is_empty() {
                        tab.title = bounded_title.clone();
                    }
                    if !bounded_url.is_empty() {
                        tab.url = bounded_url.clone();
                    }
                    if favicon.is_some() {
                        tab.favicon = favicon;
                    }
                    if !bounded_url.is_empty() {
                        storage::record_history(
                            &self.history_path,
                            &mut self.history,
                            &bounded_url,
                            &bounded_title,
                        );
                    }
                    self.sync_ui();
                }
            }
            PageToRust::DomReady => {
                self.apply_wake_restore(tab_id);
            }
            PageToRust::PagePainted => {
                if let Some(tab) = self.tab_manager.get_mut(tab_id) {
                    if tab.prewaking {
                        tab.prewake_painted = true;
                    }
                }
                self.finish_wake_tab(tab_id);
            }
            PageToRust::SleepState {
                sx,
                sy,
                has_password,
                form_json,
            } => {
                if let Some(tab) = self.tab_manager.get_mut(tab_id) {
                    tab.scroll_x = sx;
                    tab.scroll_y = sy;
                    tab.form_state_json = if has_password || form_json.len() > 16 * 1024 {
                        None
                    } else {
                        Some(form_json)
                    };
                }
            }
            PageToRust::Shortcut { action, num } => {
                if self.tab_manager.active_id != Some(tab_id) {
                    return;
                }
                match action.as_str() {
                    "switch_num" => {
                        if let Some(n) = num {
                            if let Some(id) = self.tab_manager.switch_to_number(n) {
                                self.wake_if_sleeping(id);
                                self.sync_ui();
                            }
                        }
                    }
                    "new_tab" => {
                        let _ = self.create_tab(None, true);
                    }
                    "reopen_closed" => {
                        if let Some(url) = self.tab_manager.pop_closed_url() {
                            let _ = self.create_tab(Some(url), true);
                        }
                    }
                    "close_tab" => {
                        if let Some(id) = self.tab_manager.active_id {
                            self.close_tab_or_reopen(id);
                        }
                    }
                    "next_tab" => {
                        if let Some(id) = self.tab_manager.next_tab() {
                            self.wake_if_sleeping(id);
                            self.sync_ui();
                        }
                    }
                    "prev_tab" => {
                        if let Some(id) = self.tab_manager.prev_tab() {
                            self.wake_if_sleeping(id);
                            self.sync_ui();
                        }
                    }
                    "focus_address" => self.focus_address_bar(),
                    "reload" => self.handle_ui_message(UiToRust::Reload),
                    "back" => self.handle_ui_message(UiToRust::Back),
                    "forward" => self.handle_ui_message(UiToRust::Forward),
                    _ => {}
                }
            }
            PageToRust::SaveSettings {
                budget_mb,
                soft_limit_mb,
                hard_limit_mb,
                max_live,
                max_suspended,
                idle_suspend_secs,
                adblock_enabled,
                search_engine,
                performance_mode,
            } => {
                let is_settings_origin = sender_uri.starts_with("lite://settings")
                    && self.tab_manager.active_id == Some(tab_id);
                if is_settings_origin {
                    self.settings.budget_mb = budget_mb.clamp(200.0, 4096.0);
                    self.settings.soft_limit_mb = soft_limit_mb.clamp(150.0, 3500.0);
                    self.settings.hard_limit_mb = hard_limit_mb.clamp(200.0, 4000.0);
                    self.settings.max_live = max_live.clamp(1, 10);
                    self.settings.max_suspended = max_suspended.clamp(0, 20);
                    self.settings.idle_suspend_secs = idle_suspend_secs.clamp(15, 3600);
                    self.settings.adblock_enabled = adblock_enabled;
                    self.settings.search_engine = search_engine;
                    self.settings.performance_mode = performance_mode;
                    *self.adblocker.enabled.borrow_mut() = adblock_enabled;
                    self.settings.save(&self.settings_path);
                    self.sync_ui();
                } else {
                    log::warn!(
                        "Blocked unauthorized save_settings IPC from tab {tab_id} ({sender_uri})"
                    );
                }
            }
            PageToRust::ResetSettings => {
                let is_settings_origin = sender_uri.starts_with("lite://settings")
                    && self.tab_manager.active_id == Some(tab_id);
                if is_settings_origin {
                    self.settings = Settings::default();
                    *self.adblocker.enabled.borrow_mut() = self.settings.adblock_enabled;
                    self.settings.save(&self.settings_path);
                    self.sync_ui();
                } else {
                    log::warn!(
                        "Blocked unauthorized reset_settings IPC from tab {tab_id} ({sender_uri})"
                    );
                }
            }
        }
    }

    pub fn apply_cli_args(&mut self) {
        let args: Vec<String> = std::env::args().collect();
        let demo_20 = args.iter().any(|a| a == "--demo-20-tabs");
        let demo_10 = args.iter().any(|a| a == "--demo-10-tabs");

        if demo_20 || demo_10 {
            let mut demo_urls = vec![
                "https://en.wikipedia.org/wiki/Rust_(programming_language)",
                "https://github.com/tauri-apps/wry",
                "https://www.rust-lang.org",
                "https://developer.mozilla.org/en-US/docs/Web/JavaScript",
                "https://news.ycombinator.com",
                "https://example.com",
                "https://www.python.org",
                "https://stackoverflow.com/questions",
                "https://www.bbc.com/news",
                "https://duckduckgo.com",
            ];
            if demo_20 {
                demo_urls.extend_from_slice(&[
                    "https://crates.io",
                    "https://docs.rs",
                    "https://www.wikipedia.org",
                    "https://httpbin.org/html",
                    "https://www.gnu.org",
                    "https://www.kernel.org",
                    "https://www.debian.org",
                    "https://www.mozilla.org",
                    "https://www.sqlite.org",
                    "https://www.postgresql.org",
                ]);
            }
            if let Some(first_id) = self.tab_manager.tabs.first().map(|t| t.id) {
                if let Some(tab) = self.tab_manager.get_mut(first_id) {
                    tab.url = demo_urls[0].to_string();
                    if let Some(v) = &tab.view {
                        let _ = v.load_url(demo_urls[0]);
                    }
                }
            }
            for url in &demo_urls[1..] {
                let _ = self.create_tab(Some((*url).to_string()), false);
            }
            self.save_session_now();
            self.sync_ui();
        }
        if let Some(pos) = args.iter().position(|a| a == "--theme") {
            if let Some(theme) = args.get(pos + 1) {
                if theme == "dark" || theme == "light" {
                    self.dark_mode = theme == "dark";
                    self.cli_theme = Some(theme.clone());
                    webview2_ext::set_window_background(&self.window, self.dark_mode);
                    webview2_ext::set_default_background(&self.chrome_view, self.dark_mode);
                    for t in &self.tab_manager.tabs {
                        if let Some(v) = &t.view {
                            webview2_ext::set_default_background(v, self.dark_mode);
                            if t.url.starts_with("lite://") {
                                let _ = v.evaluate_script(&format!(
                                    "document.documentElement.dataset.theme='{theme}';"
                                ));
                            }
                        }
                    }
                    let _ = self.chrome_view.evaluate_script(&format!(
                        "window.__onRustMessage({{\"type\":\"set_theme\",\"theme\":\"{theme}\"}});"
                    ));
                }
            }
        }
        if let Some(pos) = args.iter().position(|a| a == "--suspend-after") {
            if let Some(secs_str) = args.get(pos + 1) {
                if let Ok(secs) = secs_str.parse::<u64>() {
                    self.demo_suspend_after_secs = Some(secs);
                }
            }
        }
        if let Some(pos) = args.iter().position(|a| a == "--sleep-20-after") {
            if let Some(secs_str) = args.get(pos + 1) {
                if let Ok(secs) = secs_str.parse::<u64>() {
                    self.demo_sleep_20_after_secs = Some(secs);
                }
            }
        }
    }

    pub fn handle_memory_snapshot(&mut self, report: MemoryReport) {
        self.last_private_ws_mb = report.total_private_ws_mb;
        self.expire_stale_prewake();
        self.finish_stale_waking_tabs();
        let heavy_warning = self.evaluate_budget_policy(&report);

        // Periodic 30s session save + debounced save when dirty.
        if (self.session_dirty && self.last_session_save.elapsed().as_secs() >= 2)
            || self.last_session_save.elapsed().as_secs() >= 30
        {
            self.save_session_now();
        }

        if let Ok(json) = serde_json::to_string(&RustToUi::MemoryUpdate {
            report,
            heavy_warning,
        }) {
            let _ = self
                .chrome_view
                .evaluate_script(&format!("window.__onRustMessage({json});"));
        }
    }

    fn evaluate_budget_policy(&mut self, report: &MemoryReport) -> bool {
        if let Some(after) = self.demo_sleep_20_after_secs {
            if !self.demo_sleep_20_triggered && self.started_at.elapsed().as_secs() >= after {
                self.demo_sleep_20_triggered = true;
                self.apply_three_tier_demo();
                return false;
            }
        }

        if let Some(after) = self.demo_suspend_after_secs {
            if !self.demo_suspend_triggered && self.started_at.elapsed().as_secs() >= after {
                self.demo_suspend_triggered = true;
                let candidates: Vec<u32> = self
                    .tab_manager
                    .tabs
                    .iter()
                    .filter(|t| {
                        Some(t.id) != self.tab_manager.active_id
                            && Some(t.id) != self.tab_manager.previous_id
                            && t.state == TabState::Live
                            && !t.no_sleep
                    })
                    .take(8)
                    .map(|t| t.id)
                    .collect();
                for id in candidates {
                    self.suspend_tab(id);
                }
                return false;
            }
        }

        if self.policy_cooldown > 0 {
            self.policy_cooldown -= 1;
        }

        let pws = report.total_private_ws_mb;
        let pb = report.total_private_mb;

        if pws > self.settings.hard_limit_mb || pb > self.settings.private_bytes_guard_mb {
            let mut slept = 0usize;
            for _ in 0..2 {
                if let Some(id) = self.oldest_sleep_candidate() {
                    let reason = if pb > self.settings.private_bytes_guard_mb {
                        "HARD_LIMIT/PrivateBytesGuard"
                    } else {
                        "HARD_LIMIT/PrivateWS"
                    };
                    self.log_policy(report, id, "sleep", reason);
                    self.sleep_tab(id);
                    slept += 1;
                }
            }
            if slept > 0 {
                self.policy_cooldown = 1;
                return false;
            }
            return pws > self.settings.hard_limit_mb;
        }

        if pws > self.settings.soft_limit_mb {
            if self.policy_cooldown == 0 {
                if let Some(id) = self.oldest_demotable_live() {
                    self.log_policy(report, id, "suspend", "SOFT_LIMIT/PrivateWS");
                    self.suspend_tab(id);
                    self.policy_cooldown = 2;
                } else if let Some(id) = self.oldest_suspended_candidate() {
                    self.log_policy(report, id, "sleep", "SOFT_LIMIT/NoLiveToSuspend");
                    self.sleep_tab(id);
                    self.policy_cooldown = 2;
                }
            }
            return false;
        }

        // Hysteresis: only run normal idle checks; never proactively wake above resume_below_mb.
        let _ = self.settings.resume_below_mb;
        self.run_idle_policy();
        false
    }

    fn apply_three_tier_demo(&mut self) {
        // Keep active + previous Live (2), suspend up to max_suspended, sleep the rest.
        let max_susp = self.settings.max_suspended;
        let eligible: Vec<u32> = self
            .tab_manager
            .tabs
            .iter()
            .filter(|t| {
                Some(t.id) != self.tab_manager.active_id
                    && Some(t.id) != self.tab_manager.previous_id
                    && !t.no_sleep
            })
            .map(|t| t.id)
            .collect();

        for (idx, id) in eligible.into_iter().enumerate() {
            if idx < max_susp {
                self.suspend_tab(id);
            } else {
                self.sleep_tab(id);
            }
        }
    }

    fn run_idle_policy(&mut self) {
        let max_susp = self.settings.max_suspended;
        let idle_secs = self.settings.idle_suspend_secs;

        let suspended_ids: Vec<u32> = self
            .tab_manager
            .tabs
            .iter()
            .filter(|t| t.state == TabState::Suspended)
            .map(|t| t.id)
            .collect();

        if suspended_ids.len() > max_susp {
            if let Some(oldest_susp) = self.oldest_suspended_candidate() {
                self.sleep_tab(oldest_susp);
                return;
            }
        }

        let idle_live = self
            .tab_manager
            .tabs
            .iter()
            .filter(|t| {
                Some(t.id) != self.tab_manager.active_id
                    && Some(t.id) != self.tab_manager.previous_id
                    && t.state == TabState::Live
                    && !t.no_sleep
                    && !t.sleeping_pending
                    && t.last_active.elapsed().as_secs() >= idle_secs
            })
            .min_by_key(|t| t.last_active)
            .map(|t| t.id);

        if let Some(id) = idle_live {
            if suspended_ids.len() >= max_susp {
                self.sleep_tab(id);
            } else {
                self.suspend_tab(id);
            }
        }
    }

    fn oldest_demotable_live(&self) -> Option<u32> {
        self.tab_manager
            .tabs
            .iter()
            .filter(|t| {
                Some(t.id) != self.tab_manager.active_id
                    && Some(t.id) != self.tab_manager.previous_id
                    && t.state == TabState::Live
                    && !t.no_sleep
                    && !t.sleeping_pending
            })
            .min_by_key(|t| t.last_active)
            .map(|t| t.id)
    }

    fn oldest_suspended_candidate(&self) -> Option<u32> {
        self.tab_manager
            .tabs
            .iter()
            .filter(|t| {
                Some(t.id) != self.tab_manager.active_id
                    && Some(t.id) != self.tab_manager.previous_id
                    && t.state == TabState::Suspended
                    && !t.no_sleep
                    && !t.sleeping_pending
            })
            .min_by_key(|t| t.last_active)
            .map(|t| t.id)
    }

    fn oldest_sleep_candidate(&self) -> Option<u32> {
        self.oldest_suspended_candidate()
            .or_else(|| self.oldest_demotable_live())
    }

    fn log_policy(&self, report: &MemoryReport, tab_id: u32, action: &str, reason: &str) {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        log::info!(
            "Policy [{reason}] -> {action} tab {tab_id} (PWS={:.1}MB, PB={:.1}MB)",
            report.total_private_ws_mb,
            report.total_private_mb
        );
        if let Ok(mut f) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.policy_log_path)
        {
            let _ = writeln!(
                f,
                "{ts} | PWS={:.1}MB | PB={:.1}MB | tab={tab_id} | action={action} | reason={reason}",
                report.total_private_ws_mb, report.total_private_mb
            );
        }
    }

    fn suspend_tab(&mut self, id: u32) {
        let Some(tab) = self.tab_manager.get_mut(id) else {
            return;
        };
        if tab.state != TabState::Live || tab.no_sleep {
            return;
        }
        if let Some(view) = &tab.view {
            let _ = view.evaluate_script(
                "document.querySelectorAll('video,audio').forEach(m => { try { m.pause(); } catch(_){} });",
            );
            let _ = view.set_visible(false);
            webview2_ext::set_memory_target(view, MemoryTarget::Low);
            let started = webview2_ext::try_suspend(view, id, self.proxy.clone());
            if !started {
                log::warn!("Suspend fallback (hide + low memory target) for tab {id}");
            }
        }
    }

    fn sleep_tab(&mut self, id: u32) {
        let active_id = self.tab_manager.active_id;
        let previous_id = self.tab_manager.previous_id;
        let Some(tab) = self.tab_manager.get_mut(id) else {
            return;
        };
        if Some(id) == active_id
            || Some(id) == previous_id
            || tab.no_sleep
            || tab.state == TabState::Sleeping
            || tab.sleeping_pending
        {
            return;
        }
        tab.sleeping_pending = true;

        let sensitive = snapshot::is_sensitive_url(&tab.url);
        if let Some(view) = &tab.view {
            let extract_js = r#"(function() {
                    try {
                        const hasPwd = !!document.querySelector('input[type=password]');
                        const f = [...document.querySelectorAll('input,textarea,select')]
                            .filter(e => e.type !== 'password' && !(e.autocomplete || '').toLowerCase().startsWith('cc-'))
                            .slice(0, 60)
                            .map(e => ({ k: e.name || e.id || '', v: e.value || '', c: !!e.checked }))
                            .filter(x => x.k);
                        window.ipc.postMessage(JSON.stringify({
                            type: "sleep_state",
                            sx: window.scrollX || 0,
                            sy: window.scrollY || 0,
                            has_password: hasPwd,
                            form_json: JSON.stringify(f)
                        }));
                    } catch (_) {}
                })();"#;
            let _ = view.evaluate_script(extract_js);
        }

        let snap_exists = !sensitive && snapshot::snapshot_path(&self.cache_dir, id).exists();
        tab.view = None;
        tab.has_snapshot = snap_exists;
        tab.sleeping_pending = false;
        tab.state = TabState::Sleeping;
        self.sync_ui();
    }

    pub fn handle_snapshot_captured(&mut self, tab_id: u32, ok: bool) {
        if self.tab_manager.active_id == Some(tab_id) {
            if let Some(tab) = self.tab_manager.get_mut(tab_id) {
                tab.sleeping_pending = false;
            }
            snapshot::remove_snapshot(&self.cache_dir, tab_id);
            return;
        }
        if let Some(tab) = self.tab_manager.get_mut(tab_id) {
            let was_pending_sleep = tab.sleeping_pending;
            tab.sleeping_pending = false;
            tab.has_snapshot = ok;
            if was_pending_sleep && !tab.no_sleep {
                tab.view = None;
                tab.state = TabState::Sleeping;
                self.sync_ui();
            }
        }
    }

    fn start_prewake(&mut self, id: u32) {
        if self.last_private_ws_mb > self.settings.soft_limit_mb {
            return;
        }
        if let Some((existing_id, _)) = self.prewake_tab {
            if existing_id == id {
                return;
            }
            self.cancel_prewake(existing_id);
        }

        let (is_sleeping, url) = match self.tab_manager.get_mut(id) {
            Some(t) => (t.state == TabState::Sleeping, t.url.clone()),
            None => return,
        };
        if !is_sleeping || snapshot::is_sensitive_url(&url) {
            return;
        }

        if let Ok(view) = self.build_tab_webview(id, &url, false) {
            if let Some(tab) = self.tab_manager.get_mut(id) {
                tab.view = Some(view);
                tab.prewaking = true;
                tab.prewake_painted = false;
                self.prewake_tab = Some((id, Instant::now()));
                log::info!("Pre-waking sleeping tab {id} on hover");
            }
        }
    }

    fn cancel_prewake(&mut self, id: u32) {
        if self.tab_manager.active_id == Some(id) {
            self.prewake_tab = None;
            return;
        }
        if let Some(tab) = self.tab_manager.get_mut(id) {
            if tab.prewaking {
                tab.view = None;
                tab.prewaking = false;
                tab.prewake_painted = false;
                tab.state = TabState::Sleeping;
                log::info!("Cancelled unused pre-wake for tab {id}");
            }
        }
        if self.prewake_tab.map(|(pid, _)| pid) == Some(id) {
            self.prewake_tab = None;
        }
    }

    fn expire_stale_prewake(&mut self) {
        if let Some((id, started)) = self.prewake_tab {
            if started.elapsed().as_secs() >= 10 {
                self.cancel_prewake(id);
            }
        }
    }

    fn capture_leaving_active_snapshot(&mut self, next_id: u32) {
        let Some(old_id) = self.tab_manager.active_id else {
            return;
        };
        if old_id == next_id {
            return;
        }
        let Some(tab) = self.tab_manager.get_mut(old_id) else {
            return;
        };
        if tab.state != TabState::Live || snapshot::is_sensitive_url(&tab.url) {
            return;
        }
        if let Some(view) = &tab.view {
            let out_path = snapshot::snapshot_path(&self.cache_dir, old_id);
            snapshot::capture_tab_snapshot(view, old_id, out_path, self.proxy.clone());
        }
    }

    fn finish_stale_waking_tabs(&mut self) {
        let stale_ids: Vec<u32> = self
            .tab_manager
            .tabs
            .iter()
            .filter(|t| {
                t.waking
                    && t.waking_since
                        .map(|s| s.elapsed().as_secs() >= 3)
                        .unwrap_or(false)
            })
            .map(|t| t.id)
            .collect();
        for id in stale_ids {
            self.finish_wake_tab(id);
        }
    }

    fn wake_if_sleeping(&mut self, id: u32) {
        let (
            is_sleeping,
            is_prewaking,
            prewake_painted,
            is_waking,
            has_view,
            url,
            title,
            has_snapshot,
        ) = match self.tab_manager.get_mut(id) {
            Some(t) => (
                t.state == TabState::Sleeping,
                t.prewaking,
                t.prewake_painted,
                t.waking,
                t.view.is_some(),
                t.url.clone(),
                t.title.clone(),
                t.has_snapshot,
            ),
            None => return,
        };
        if is_prewaking {
            self.prewake_tab = None;
            if !prewake_painted {
                self.show_snapshot_overlay(id, has_snapshot, &title, &url);
                log::info!("Waking sleeping tab {id} ({url})");
                if let Some(tab) = self.tab_manager.get_mut(id) {
                    tab.prewaking = false;
                    tab.prewake_painted = false;
                    tab.state = TabState::Live;
                    tab.waking = true;
                    tab.waking_since = Some(Instant::now());
                }
                return;
            }
            if let Some(tab) = self.tab_manager.get_mut(id) {
                tab.prewaking = false;
                tab.prewake_painted = false;
                tab.state = TabState::Live;
                if let Some(view) = &tab.view {
                    let _ = view.set_visible(true);
                }
            }
            self.apply_wake_restore(id);
            self.snapshot_view = None;
            snapshot::remove_snapshot(&self.cache_dir, id);
            return;
        }
        if is_waking && has_view {
            if self.snapshot_view.is_none() {
                self.show_snapshot_overlay(id, has_snapshot, &title, &url);
                log::info!("Waking sleeping tab {id} ({url})");
            }
            return;
        }
        if !is_sleeping && has_view {
            self.snapshot_view = None;
            return;
        }

        self.show_snapshot_overlay(id, has_snapshot, &title, &url);
        log::info!("Waking sleeping tab {id} ({url})");

        match self.build_tab_webview(id, &url, false) {
            Ok(view) => {
                if let Some(tab) = self.tab_manager.get_mut(id) {
                    tab.view = Some(view);
                    tab.state = TabState::Live;
                    tab.waking = true;
                    tab.waking_since = Some(Instant::now());
                }
            }
            Err(err) => {
                log::warn!("Failed to wake sleeping tab {id}: {err}");
            }
        }
    }

    fn show_snapshot_overlay(&mut self, tab_id: u32, has_snapshot: bool, title: &str, url: &str) {
        let snap_path = snapshot::snapshot_path(&self.cache_dir, tab_id);
        let bg = if self.dark_mode { "#16181d" } else { "#eef1f5" };
        let html = if has_snapshot {
            if let Ok(bytes) = fs::read(&snap_path) {
                let b64 = base64_encode(&bytes);
                format!(
                    r#"<!DOCTYPE html><html><body style="margin:0;background:{bg};display:flex;align-items:flex-start;justify-content:center;overflow:hidden;">
                    <img src="data:image/jpeg;base64,{b64}" style="width:100%;height:auto;display:block;"/>
                    </body></html>"#
                )
            } else {
                render_waking_placeholder(title, url, self.dark_mode)
            }
        } else {
            render_waking_placeholder(title, url, self.dark_mode)
        };
        let logical = self
            .window
            .inner_size()
            .to_logical::<u32>(self.window.scale_factor());

        if let Ok(overlay) = WebViewBuilder::with_web_context(&mut self.web_context)
            .with_bounds(content_rect(logical.width, logical.height))
            .with_background_color(webview2_ext::theme_background_rgba(self.dark_mode))
            .with_html(html)
            .build_as_child(&self.window)
        {
            webview2_ext::set_default_background(&overlay, self.dark_mode);
            self.snapshot_view = Some(overlay);
        }
    }

    fn apply_wake_restore(&mut self, tab_id: u32) {
        let Some(tab) = self.tab_manager.get_mut(tab_id) else {
            return;
        };
        if !tab.waking {
            return;
        }
        let sx = tab.scroll_x;
        let sy = tab.scroll_y;
        let form_json = tab
            .form_state_json
            .clone()
            .unwrap_or_else(|| String::from("[]"));

        if let Some(view) = &tab.view {
            let restore_js = format!(
                r#"(function() {{
                    const sx = {sx}, sy = {sy};
                    const fields = {form_json};
                    function apply() {{
                        window.scrollTo(sx, sy);
                        for (const item of fields) {{
                            const el = document.getElementsByName(item.k)[0] || document.getElementById(item.k);
                            if (!el || el.type === 'password') continue;
                            if (el.type === 'checkbox' || el.type === 'radio') el.checked = !!item.c;
                            else el.value = item.v;
                        }}
                    }}
                    apply();
                    setTimeout(apply, 300);
                    setTimeout(apply, 600);
                }})();"#
            );
            let _ = view.evaluate_script(&restore_js);
        }
    }

    fn finish_wake_tab(&mut self, tab_id: u32) {
        let is_active = self.tab_manager.active_id == Some(tab_id);
        let Some(tab) = self.tab_manager.get_mut(tab_id) else {
            return;
        };
        if !tab.waking {
            return;
        }
        log::info!("Finished waking tab {tab_id} (active={is_active})");
        if let Some(view) = &tab.view {
            let _ = view.set_visible(is_active);
        }
        tab.waking = false;
        tab.waking_since = None;
        tab.prewaking = false;
        tab.prewake_painted = false;
        tab.has_snapshot = false;
        if is_active {
            self.snapshot_view = None;
        }
        snapshot::remove_snapshot(&self.cache_dir, tab_id);
        self.sync_ui();
    }

    pub fn handle_suspend_result(&mut self, tab_id: u32, ok: bool) {
        if !ok {
            return;
        }
        if self.tab_manager.active_id == Some(tab_id) {
            return;
        }
        if let Some(tab) = self.tab_manager.get_mut(tab_id) {
            tab.state = TabState::Suspended;
            self.sync_ui();
        }
    }

    pub fn handle_audio_changed(&mut self, tab_id: u32, playing: bool) {
        if let Some(tab) = self.tab_manager.get_mut(tab_id) {
            tab.no_sleep = playing;
            self.sync_ui();
        }
    }

    pub fn handle_ad_blocked(&mut self, tab_id: u32) {
        if let Some(tab) = self.tab_manager.get_mut(tab_id) {
            tab.blocked_count = tab.blocked_count.saturating_add(1);
            if self.tab_manager.active_id == Some(tab_id) {
                self.sync_ui();
            }
        }
    }

    fn toggle_active_bookmark(&mut self) {
        let Some((url, title)) = self
            .tab_manager
            .active()
            .map(|t| (t.url.clone(), t.title.clone()))
        else {
            return;
        };
        storage::toggle_bookmark(&self.bookmarks_path, &mut self.bookmarks, &url, &title);
        self.sync_ui();
    }

    fn toggle_active_whitelist(&mut self) {
        let Some(url) = self.tab_manager.active().map(|t| t.url.clone()) else {
            return;
        };
        let Some(host) = adblock::extract_host(&url) else {
            return;
        };
        if let Some(pos) = self
            .settings
            .adblock_whitelist
            .iter()
            .position(|h| h.eq_ignore_ascii_case(&host))
        {
            self.settings.adblock_whitelist.remove(pos);
        } else {
            self.settings.adblock_whitelist.push(host);
        }
        self.adblocker
            .set_whitelist(self.settings.adblock_whitelist.clone());
        self.settings.save(&self.settings_path);
        if let Some(view) = self.tab_manager.active().and_then(|t| t.view.as_ref()) {
            let _ = view.evaluate_script("location.reload()");
        }
        self.sync_ui();
    }

    fn restore_session(&mut self) -> bool {
        let Some(saved) = session::load_or_recover(&self.session_path) else {
            return false;
        };
        let active_target = saved
            .active_id
            .filter(|id| saved.tabs.iter().any(|t| t.id == *id))
            .or_else(|| saved.tabs.first().map(|t| t.id));

        let mut max_id = 0u32;
        for st in &saved.tabs {
            max_id = max_id.max(st.id);
            let is_active = Some(st.id) == active_target;
            let view = if is_active {
                match self.build_tab_webview(st.id, &st.url, true) {
                    Ok(v) => Some(v),
                    Err(err) => {
                        log::warn!("Failed to restore active tab {}: {err}", st.id);
                        None
                    }
                }
            } else {
                None
            };

            let mut tab = Tab::new(st.id, st.url.clone(), view);
            tab.title = st.title.clone();
            tab.favicon = st.favicon.clone();
            tab.scroll_x = st.scroll_x;
            tab.scroll_y = st.scroll_y;
            tab.state = if is_active {
                TabState::Live
            } else {
                TabState::Sleeping
            };
            self.tab_manager.push_tab(tab, is_active);
        }

        self.tab_manager.sync_next_id(max_id.saturating_add(1));
        self.tab_manager.set_closed_urls(saved.closed_urls);
        self.tab_count
            .store(self.tab_manager.tabs.len(), Ordering::Relaxed);
        self.sync_ui();
        log::info!(
            "Restored {} tabs from session (1 Live, {} Sleeping)",
            self.tab_manager.tabs.len(),
            self.tab_manager.tabs.len().saturating_sub(1)
        );
        true
    }

    pub fn shutdown(&mut self) {
        self.save_session_now();
        snapshot::cleanup_all_snapshots(&self.cache_dir);
    }

    pub fn save_session_now(&mut self) {
        let tabs: Vec<SavedTab> = self
            .tab_manager
            .tabs
            .iter()
            .map(|t| SavedTab {
                id: t.id,
                url: t.url.clone(),
                title: t.title.clone(),
                favicon: t.favicon.clone(),
                scroll_x: t.scroll_x,
                scroll_y: t.scroll_y,
                pinned: false,
            })
            .collect();

        let session = SavedSession {
            version: SESSION_VERSION,
            active_id: self.tab_manager.active_id,
            tabs,
            closed_urls: self.tab_manager.closed_urls().to_vec(),
        };
        if let Err(err) = session::save_atomic(&self.session_path, &session) {
            log::warn!("Failed to save session: {err}");
        } else {
            self.session_dirty = false;
            self.last_session_save = Instant::now();
        }
    }

    fn close_tab_or_reopen(&mut self, id: u32) {
        snapshot::remove_snapshot(&self.cache_dir, id);
        self.tab_manager.close_tab(id);
        self.tab_count
            .store(self.tab_manager.tabs.len(), Ordering::Relaxed);
        self.session_dirty = true;
        if self.tab_manager.tabs.is_empty() {
            let _ = self.create_tab(Some(DEFAULT_HOME_URL.to_string()), true);
        } else {
            if let Some(active) = self.tab_manager.active_id {
                self.wake_if_sleeping(active);
            }
            self.sync_ui();
        }
    }

    pub fn resize(&self) {
        let logical = self
            .window
            .inner_size()
            .to_logical::<u32>(self.window.scale_factor());
        let _ = self.chrome_view.set_bounds(chrome_rect(logical.width));
        let content = content_rect(logical.width, logical.height);
        if let Some(overlay) = &self.snapshot_view {
            let _ = overlay.set_bounds(content);
        }
        for tab in &self.tab_manager.tabs {
            if let Some(view) = &tab.view {
                let _ = view.set_bounds(content);
            }
        }
    }

    fn focus_address_bar(&self) {
        let _ = self.chrome_view.focus();
        if let Ok(json) = serde_json::to_string(&RustToUi::FocusAddressBar) {
            let _ = self
                .chrome_view
                .evaluate_script(&format!("window.__onRustMessage({json});"));
        }
    }

    fn sync_ui(&self) {
        let (active_url, active_blocked) = self
            .tab_manager
            .active()
            .map(|t| (t.url.clone(), t.blocked_count))
            .unwrap_or_default();
        let active_whitelisted = adblock::extract_host(&active_url)
            .map(|host| {
                self.settings
                    .adblock_whitelist
                    .iter()
                    .any(|w| w.eq_ignore_ascii_case(&host))
            })
            .unwrap_or(false);
        let active_bookmarked = self.bookmarks.iter().any(|b| b.url == active_url);
        let payload = RustToUi::SyncState {
            tabs: self.tab_manager.ui_state(),
            active_url,
            active_blocked,
            active_whitelisted,
            active_bookmarked,
            performance_mode: self.settings.performance_mode,
        };
        if let Ok(json) = serde_json::to_string(&payload) {
            let _ = self
                .chrome_view
                .evaluate_script(&format!("window.__onRustMessage({json});"));
        }
    }
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn chrome_rect(width: u32) -> Rect {
    Rect {
        position: Position::Logical(WryPos::new(0.0, 0.0)),
        size: Size::Logical(WrySize::new(width.max(1) as f64, CHROME_HEIGHT as f64)),
    }
}

fn content_rect(width: u32, height: u32) -> Rect {
    let content_h = height.saturating_sub(CHROME_HEIGHT).max(1);
    Rect {
        position: Position::Logical(WryPos::new(0.0, CHROME_HEIGHT as f64)),
        size: Size::Logical(WrySize::new(width.max(1) as f64, content_h as f64)),
    }
}

fn resolve_data_root() -> PathBuf {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local_app_data).join("LiteBrowser");
    }
    std::env::temp_dir().join("lite-browser")
}

fn resolve_user_data_dir() -> PathBuf {
    resolve_data_root().join("UserData")
}

fn render_settings_html(s: &Settings, last_pws: f64, open_tabs: usize) -> String {
    format!(
        r#"<!DOCTYPE html><html><head><meta charset='utf-8'><title>Lite Settings</title>
<style>
body{{font-family:'Segoe UI',sans-serif;padding:24px;background:#1e2024;color:#f2f4f8;max-width:680px;margin:auto;}}
h2{{margin-bottom:16px;}} .card{{background:#2b2d32;padding:16px;border-radius:10px;margin-bottom:16px;}}
label{{display:flex;justify-content:space-between;align-items:center;margin:8px 0;font-size:14px;}}
input,select{{background:#1e2024;color:#f2f4f8;border:1px solid #3d4048;border-radius:6px;padding:4px 8px;width:140px;}}
button{{padding:8px 16px;border:none;border-radius:6px;background:#0067c0;color:#fff;cursor:pointer;margin-right:8px;}}
button.sec{{background:#3d4048;}}
</style></head><body>
<h2>Lite Browser Settings</h2>
<div class='card'><b>Live Stats:</b> {open_tabs} open tabs | Private WS: {last_pws:.1} MB</div>
<div class='card'>
  <h3>Memory &amp; Performance</h3>
  <label>Budget (MB) <input id='budget' type='number' value='{}'></label>
  <label>Soft Limit (MB) <input id='soft' type='number' value='{}'></label>
  <label>Hard Limit (MB) <input id='hard' type='number' value='{}'></label>
  <label>Max Live Tabs <input id='max_live' type='number' value='{}'></label>
  <label>Max Suspended Tabs <input id='max_susp' type='number' value='{}'></label>
  <label>Idle Suspend (sec) <input id='idle' type='number' value='{}'></label>
</div>
<div class='card'>
  <h3>Privacy &amp; General</h3>
  <label>Performance Mode (no animations) <input id='perf' type='checkbox' {} style='width:auto'></label>
  <label>Adblock Enabled <input id='adblock' type='checkbox' {} style='width:auto'></label>
  <label>Search Engine <select id='engine'>
    <option value='duckduckgo'>DuckDuckGo</option>
    <option value='google'>Google</option>
    <option value='bing'>Bing</option>
    <option value='brave'>Brave</option>
  </select></label>
</div>
<button onclick='save()'>Save</button>
<button class='sec' onclick='reset()'>Restore Defaults</button>
<span id='msg'></span>
<script>
document.getElementById('engine').value = '{}';
function save() {{
  window.ipc.postMessage(JSON.stringify({{
    type:'save_settings',
    budget_mb: +document.getElementById('budget').value,
    soft_limit_mb: +document.getElementById('soft').value,
    hard_limit_mb: +document.getElementById('hard').value,
    max_live: +document.getElementById('max_live').value,
    max_suspended: +document.getElementById('max_susp').value,
    idle_suspend_secs: +document.getElementById('idle').value,
    adblock_enabled: document.getElementById('adblock').checked,
    search_engine: document.getElementById('engine').value,
    performance_mode: document.getElementById('perf').checked
  }}));
  document.getElementById('msg').textContent = 'Saved!';
}}
function reset() {{
  window.ipc.postMessage(JSON.stringify({{ type:'reset_settings' }}));
  location.reload();
}}
</script></body></html>"#,
        s.budget_mb,
        s.soft_limit_mb,
        s.hard_limit_mb,
        s.max_live,
        s.max_suspended,
        s.idle_suspend_secs,
        if s.performance_mode { "checked" } else { "" },
        if s.adblock_enabled { "checked" } else { "" },
        s.search_engine
    )
}

fn render_history_html(entries: &[HistoryEntry]) -> String {
    let mut rows = String::new();
    for e in entries.iter().rev().take(200) {
        rows.push_str(&format!(
            "<li><a href='{}'>{}</a> <small>{}</small></li>",
            escape_html(&e.url),
            escape_html(&e.title),
            escape_html(&e.url)
        ));
    }
    format!(
        "<!DOCTYPE html><html><head><meta charset='utf-8'><title>History</title>\
        <style>body{{font-family:'Segoe UI',sans-serif;padding:24px;background:#1e2024;color:#f2f4f8;}}\
        a{{color:#4cc2ff;text-decoration:none;}} li{{margin:8px 0;}} small{{color:#9aa0ab;}}</style></head>\
        <body><h2>History</h2><ul>{rows}</ul></body></html>"
    )
}

fn render_bookmarks_html(bookmarks: &[Bookmark]) -> String {
    let mut rows = String::new();
    for b in bookmarks.iter().rev() {
        rows.push_str(&format!(
            "<li><a href='{}'>{}</a> <small>{}</small></li>",
            escape_html(&b.url),
            escape_html(&b.title),
            escape_html(&b.url)
        ));
    }
    format!(
        "<!DOCTYPE html><html><head><meta charset='utf-8'><title>Bookmarks</title>\
        <style>body{{font-family:'Segoe UI',sans-serif;padding:24px;background:#1e2024;color:#f2f4f8;}}\
        a{{color:#4cc2ff;text-decoration:none;}} li{{margin:8px 0;}} small{{color:#9aa0ab;}}</style></head>\
        <body><h2>Bookmarks</h2><ul>{rows}</ul></body></html>"
    )
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn render_waking_placeholder(title: &str, url: &str, dark: bool) -> String {
    let t = escape_html(title);
    let u = escape_html(url);
    let (bg, fg) = if dark {
        ("#16181d", "#eef1f6")
    } else {
        ("#eef1f5", "#181b20")
    };
    format!(
        r#"<!DOCTYPE html><html><head><meta charset='utf-8'><style>
        *{{box-sizing:border-box;}}
        html,body{{margin:0;height:100vh;overflow:hidden;display:flex;flex-direction:column;align-items:center;justify-content:center;
        font-family:system-ui,'Segoe UI',sans-serif;background:{bg};color:{fg};padding:24px;text-align:center;}}
        .t{{font-size:16px;font-weight:600;margin-bottom:6px;}} .u{{font-size:12px;opacity:.7;word-break:break-all;max-width:520px;}}
        </style></head><body><div class='t'>Waking: {t}</div><div class='u'>{u}</div></body></html>"#
    )
}

fn build_chrome_html() -> String {
    let html = include_str!("../ui/index.html");
    let tokens = include_str!("../ui/tokens.css");
    let css = include_str!("../ui/style.css");
    let js = include_str!("../ui/app.js");
    html.replace("/*__TOKENS__*/", tokens)
        .replace("/*__STYLE__*/", css)
        .replace("/*__SCRIPT__*/", js)
}

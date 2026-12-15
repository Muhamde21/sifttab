use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

use tao::{event_loop::EventLoopProxy, window::Window};
use wry::{
    dpi::{LogicalPosition as WryPos, LogicalSize as WrySize, Position, Size},
    http::{header::CONTENT_TYPE, Response},
    Rect, WebContext, WebView, WebViewBuilder,
};

use crate::ipc::{normalize_address_input, PageToRust, RustToUi, UiToRust};
use crate::memory_monitor::{self, MemoryReport};
use crate::tab::{Tab, TabState};
use crate::tab_manager::TabManager;
use crate::webview2_ext::{self, MemoryTarget};

pub const CHROME_HEIGHT: u32 = 82;
const DEFAULT_HOME_URL: &str = "lite://newtab";
const IDLE_SUSPEND_SECS: u64 = 120;
const MAX_SUSPENDED: usize = 5;

#[derive(Debug)]
pub enum UserEvent {
    UiMessage(UiToRust),
    PageMessage(PageToRust),
    OpenNewTab(String),
    MemorySnapshot(MemoryReport),
    SuspendResult { tab_id: u32, ok: bool },
    AudioStateChanged { tab_id: u32, playing: bool },
}

pub struct App {
    pub window: Window,
    pub web_context: WebContext,
    pub chrome_view: WebView,
    pub tab_manager: TabManager,
    pub proxy: EventLoopProxy<UserEvent>,
    pub tab_count: Arc<AtomicUsize>,
    pub started_at: Instant,
    pub demo_suspend_after_secs: Option<u64>,
    pub demo_suspend_triggered: bool,
}

impl App {
    pub fn new(window: Window, proxy: EventLoopProxy<UserEvent>) -> wry::Result<Self> {
        let size = window.inner_size();
        let scale = window.scale_factor();
        let logical = size.to_logical::<u32>(scale);

        let user_data_dir = resolve_user_data_dir();
        log::info!(
            "Using shared WebView2 user data dir: {}",
            user_data_dir.display()
        );
        let mut web_context = WebContext::new(Some(user_data_dir));

        let chrome_html = build_chrome_html();
        let ui_proxy = proxy.clone();

        let chrome_view = WebViewBuilder::with_web_context(&mut web_context)
            .with_bounds(chrome_rect(logical.width))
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
        let csv_path = resolve_data_root().join("memory_log.csv");
        memory_monitor::start_monitor(proxy.clone(), Arc::clone(&tab_count), csv_path);

        let mut app = Self {
            window,
            web_context,
            chrome_view,
            tab_manager: TabManager::new(),
            proxy,
            tab_count,
            started_at: Instant::now(),
            demo_suspend_after_secs: None,
            demo_suspend_triggered: false,
        };

        app.create_tab(Some(DEFAULT_HOME_URL.to_string()), true)?;
        Ok(app)
    }

    pub fn create_tab(&mut self, url: Option<String>, activate: bool) -> wry::Result<u32> {
        let target_url = url
            .map(|u| normalize_address_input(&u))
            .unwrap_or_else(|| DEFAULT_HOME_URL.to_string());

        let id = self.tab_manager.allocate_id();
        let logical = self
            .window
            .inner_size()
            .to_logical::<u32>(self.window.scale_factor());

        let page_proxy = self.proxy.clone();
        let new_tab_proxy = self.proxy.clone();

        let init_script = format!(
            r#"
            (function() {{
                const TAB_ID = {id};
                function getFavicon() {{
                    const link = document.querySelector("link[rel~='icon']");
                    if (link && link.href) return link.href;
                    if (location.protocol === "http:" || location.protocol === "https:") {{
                        return location.origin + "/favicon.ico";
                    }}
                    return null;
                }}
                function sendMeta() {{
                    try {{
                        window.ipc.postMessage(JSON.stringify({{
                            type: "page_meta",
                            tab_id: TAB_ID,
                            title: document.title || location.href,
                            url: location.href,
                            favicon: getFavicon()
                        }}));
                    }} catch (_) {{}}
                }}
                window.addEventListener("DOMContentLoaded", () => {{
                    sendMeta();
                    const titleEl = document.querySelector("title");
                    if (titleEl) {{
                        new MutationObserver(sendMeta).observe(titleEl, {{ childList: true, characterData: true, subtree: true }});
                    }}
                }});
                window.addEventListener("load", sendMeta);
                window.addEventListener("keydown", (e) => {{
                    let action = null;
                    let num = null;
                    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key >= "1" && e.key <= "9") {{
                        action = "switch_num";
                        num = parseInt(e.key, 10);
                    }}
                    else if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "t") action = "new_tab";
                    else if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "t") action = "reopen_closed";
                    else if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "w") action = "close_tab";
                    else if (e.ctrlKey && !e.shiftKey && e.key === "Tab") action = "next_tab";
                    else if (e.ctrlKey && e.shiftKey && e.key === "Tab") action = "prev_tab";
                    else if (e.ctrlKey && e.key.toLowerCase() === "l") action = "focus_address";
                    else if (e.key === "F5" || (e.ctrlKey && e.key.toLowerCase() === "r")) action = "reload";
                    else if (e.altKey && e.key === "ArrowLeft") action = "back";
                    else if (e.altKey && e.key === "ArrowRight") action = "forward";
                    if (action) {{
                        e.preventDefault();
                        try {{
                            window.ipc.postMessage(JSON.stringify({{ type: "shortcut", action, num }}));
                        }} catch (_) {{}}
                    }}
                }}, true);
            }})();
            "#
        );

        let view = WebViewBuilder::with_web_context(&mut self.web_context)
            .with_bounds(content_rect(logical.width, logical.height))
            .with_custom_protocol("lite".into(), |_webview_id, req| {
                let uri = req.uri().to_string();
                let body = if uri.contains("newtab") {
                    include_str!("../ui/newtab.html").as_bytes().to_vec()
                } else {
                    b"<h1>Lite</h1><p>Unknown internal page.</p>".to_vec()
                };
                Response::builder()
                    .header(CONTENT_TYPE, "text/html; charset=utf-8")
                    .body(body.into())
                    .unwrap_or_else(|_| Response::new(Vec::new().into()))
            })
            .with_url(&target_url)
            .with_visible(activate)
            .with_initialization_script(&init_script)
            .with_ipc_handler(
                move |req| match serde_json::from_str::<PageToRust>(req.body()) {
                    Ok(msg) => {
                        if let Err(err) = page_proxy.send_event(UserEvent::PageMessage(msg)) {
                            log::warn!("Failed to forward page IPC event: {err}");
                        }
                    }
                    Err(err) => log::warn!("Invalid page IPC JSON: {err}"),
                },
            )
            .with_new_window_req_handler(move |url| {
                if let Err(err) = new_tab_proxy.send_event(UserEvent::OpenNewTab(url)) {
                    log::warn!("Failed to open new tab from window.open: {err}");
                }
                false
            })
            .build_as_child(&self.window)?;

        let tab = Tab::new(id, target_url, Some(view));
        if let Some(v) = &tab.view {
            webview2_ext::attach_audio_listener(v, id, self.proxy.clone());
        }
        self.tab_manager.push_tab(tab, activate);
        self.tab_count
            .store(self.tab_manager.tabs.len(), Ordering::Relaxed);
        self.sync_ui();
        Ok(id)
    }

    pub fn handle_ui_message(&mut self, msg: UiToRust) {
        match msg {
            UiToRust::Ready => self.sync_ui(),
            UiToRust::NewTab { url } => {
                let _ = self.create_tab(url, true);
            }
            UiToRust::CloseTab { id } => {
                self.close_tab_or_reopen(id);
            }
            UiToRust::SwitchTab { id } => {
                if self.tab_manager.switch_to(id) {
                    self.sync_ui();
                }
            }
            UiToRust::SwitchTabNumber { num } => {
                if self.tab_manager.switch_to_number(num).is_some() {
                    self.sync_ui();
                }
            }
            UiToRust::Navigate { input } => {
                let url = normalize_address_input(&input);
                if let Some(active) = self
                    .tab_manager
                    .active_id
                    .and_then(|id| self.tab_manager.get_mut(id))
                {
                    active.url = url.clone();
                    if let Some(view) = &active.view {
                        let _ = view.load_url(&url);
                    }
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
                if self.tab_manager.next_tab().is_some() {
                    self.sync_ui();
                }
            }
            UiToRust::PrevTab => {
                if self.tab_manager.prev_tab().is_some() {
                    self.sync_ui();
                }
            }
        }
    }

    pub fn handle_page_message(&mut self, msg: PageToRust) {
        match msg {
            PageToRust::PageMeta {
                tab_id,
                title,
                url,
                favicon,
            } => {
                if let Some(tab) = self.tab_manager.get_mut(tab_id) {
                    if !title.is_empty() {
                        tab.title = title;
                    }
                    if !url.is_empty() {
                        tab.url = url;
                    }
                    if favicon.is_some() {
                        tab.favicon = favicon;
                    }
                    self.sync_ui();
                }
            }
            PageToRust::Shortcut { action, num } => match action.as_str() {
                "switch_num" => {
                    if let Some(n) = num {
                        if self.tab_manager.switch_to_number(n).is_some() {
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
                    if self.tab_manager.next_tab().is_some() {
                        self.sync_ui();
                    }
                }
                "prev_tab" => {
                    if self.tab_manager.prev_tab().is_some() {
                        self.sync_ui();
                    }
                }
                "focus_address" => self.focus_address_bar(),
                "reload" => self.handle_ui_message(UiToRust::Reload),
                "back" => self.handle_ui_message(UiToRust::Back),
                "forward" => self.handle_ui_message(UiToRust::Forward),
                _ => {}
            },
        }
    }

    fn close_tab_or_reopen(&mut self, id: u32) {
        self.tab_manager.close_tab(id);
        self.tab_count
            .store(self.tab_manager.tabs.len(), Ordering::Relaxed);
        if self.tab_manager.tabs.is_empty() {
            let _ = self.create_tab(Some(DEFAULT_HOME_URL.to_string()), true);
        } else {
            self.sync_ui();
        }
    }

    pub fn apply_cli_args(&mut self) {
        let args: Vec<String> = std::env::args().collect();
        if args.iter().any(|a| a == "--demo-10-tabs") {
            let demo_urls = [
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
            // Replace initial tab with first URL, then open the remaining 9.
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
            self.sync_ui();
        }
        if let Some(pos) = args.iter().position(|a| a == "--suspend-after") {
            if let Some(secs_str) = args.get(pos + 1) {
                if let Ok(secs) = secs_str.parse::<u64>() {
                    self.demo_suspend_after_secs = Some(secs);
                }
            }
        }
    }

    pub fn handle_memory_snapshot(&mut self, report: MemoryReport) {
        if let Ok(json) = serde_json::to_string(&RustToUi::MemoryUpdate { report }) {
            let _ = self
                .chrome_view
                .evaluate_script(&format!("window.__onRustMessage({json});"));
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
            }
        } else {
            self.run_idle_suspend_policy();
        }
    }

    fn run_idle_suspend_policy(&mut self) {
        let suspended_count = self
            .tab_manager
            .tabs
            .iter()
            .filter(|t| t.state == TabState::Suspended)
            .count();
        if suspended_count >= MAX_SUSPENDED {
            return;
        }

        let candidate = self
            .tab_manager
            .tabs
            .iter()
            .filter(|t| {
                Some(t.id) != self.tab_manager.active_id
                    && Some(t.id) != self.tab_manager.previous_id
                    && t.state == TabState::Live
                    && !t.no_sleep
                    && t.last_active.elapsed().as_secs() >= IDLE_SUSPEND_SECS
            })
            .min_by_key(|t| t.last_active)
            .map(|t| t.id);

        if let Some(id) = candidate {
            self.suspend_tab(id);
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

    pub fn resize(&self) {
        let logical = self
            .window
            .inner_size()
            .to_logical::<u32>(self.window.scale_factor());
        let _ = self.chrome_view.set_bounds(chrome_rect(logical.width));
        let content = content_rect(logical.width, logical.height);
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
        let active_url = self
            .tab_manager
            .active()
            .map(|t| t.url.clone())
            .unwrap_or_default();
        let payload = RustToUi::SyncState {
            tabs: self.tab_manager.ui_state(),
            active_url,
        };
        if let Ok(json) = serde_json::to_string(&payload) {
            let _ = self
                .chrome_view
                .evaluate_script(&format!("window.__onRustMessage({json});"));
        }
    }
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

fn build_chrome_html() -> String {
    let html = include_str!("../ui/index.html");
    let css = include_str!("../ui/style.css");
    let js = include_str!("../ui/app.js");
    html.replace("/*__STYLE__*/", css)
        .replace("/*__SCRIPT__*/", js)
}

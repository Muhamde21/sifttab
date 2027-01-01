use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use tao::{event_loop::EventLoopProxy, window::Window};
#[cfg(windows)]
use wry::WebViewBuilderExtWindows;
use wry::{
    dpi::{LogicalPosition as WryPos, LogicalSize as WrySize, Position, Size},
    http::{header::CONTENT_TYPE, Response},
    PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder,
};

use crate::adblock::{self, Adblocker};
use crate::downloader::state::ProbeMetadata;
use crate::downloader::{DownloadManager, DownloadRequest, DownloaderConfig};
use crate::ipc::{
    normalize_address_input, normalize_address_input_with_engine, PageToRust, RustToUi, UiToRust,
};
use crate::memory_monitor::{self, MemoryReport};
use crate::pages;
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
#[cfg_attr(not(windows), allow(dead_code))]
pub enum UserEvent {
    Quit,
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
    AdBlocked {
        tab_id: u32,
    },
    AdblockListsUpdated,
    DownloadRequested {
        tab_id: u32,
        deferral_id: u64,
        url: String,
        suggested_name: Option<String>,
        mime_type: String,
        referrer: Option<String>,
        cookies: Option<String>,
    },
    DownloadProbeFinished {
        tab_id: u32,
        deferral_id: u64,
        url: String,
        suggested_name: Option<String>,
        mime_type: String,
        referrer: Option<String>,
        cookies: Option<String>,
        probe_result: Result<ProbeMetadata, String>,
    },
    DownloadsUpdated,
    BenchNativeDone {
        ok: bool,
    },
    FinishSleep(u32),
    PermissionRequested {
        id: u64,
        tab_id: u32,
        origin: String,
        kind: String,
    },
    UpdateFound {
        version: String,
        url: String,
    },
    UpdateFinished(Result<(), String>),
}

pub struct BenchDownloadState {
    pub mode: String,
    pub out_log: PathBuf,
    pub started: Instant,
    pub dl_id: Option<u64>,
    pub native_target: Option<PathBuf>,
    pub peak_total_pws_mb: f64,
    pub peak_main_pws_mb: f64,
}

pub struct LitePageCache {
    pub newtab_dark: Vec<u8>,
    pub newtab_light: Vec<u8>,
    pub downloads_dark: Vec<u8>,
    pub downloads_light: Vec<u8>,
    pub history: Vec<HistoryEntry>,
    pub bookmarks: Vec<Bookmark>,
    pub settings: Settings,
    pub open_tabs: usize,
    pub last_pws: f64,
    pub dark_mode: bool,
    pub runtime_ver: String,
    pub flags_snapshot: String,
}

pub struct App {
    pub window: Window,
    pub web_context: WebContext,
    pub chrome_view: WebView,
    pub tab_manager: TabManager,
    pub proxy: EventLoopProxy<UserEvent>,
    pub tab_count: Arc<AtomicUsize>,
    pub dl_active_count: Arc<AtomicUsize>,
    pub download_manager: DownloadManager,
    pub lite_cache: Arc<RwLock<LitePageCache>>,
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
    pub adblocker: Adblocker,
    pub policy_cooldown: u8,
    pub last_private_ws_mb: f64,
    pub prewake_tab: Option<(u32, Instant)>,
    pub last_adblock_sync: Instant,
    pub started_at: Instant,
    pub demo_suspend_after_secs: Option<u64>,
    pub demo_suspend_triggered: bool,
    pub demo_sleep_20_after_secs: Option<u64>,
    pub demo_sleep_20_triggered: bool,
    pub cli_theme: Option<String>,
    pub dark_mode: bool,
    pub bench_dl: Option<BenchDownloadState>,
    pub chrome_extra_h: u32,
    pub zen_mode: bool,
    pub dl_popup_view: Option<WebView>,
    pub dl_popup_height: u32,
    pub pending_permissions: std::collections::HashMap<u64, (String, String)>,
    pub pending_download_confirms: std::collections::HashMap<u64, PendingDownloadConfirm>,
    pub next_dl_confirm_id: u64,
}

pub struct PendingDownloadConfirm {
    pub tab_id: u32,
    pub deferral_id: u64,
    pub url: String,
    pub file_name: String,
    pub suggested_name: Option<String>,
    pub mime_type: String,
    pub referrer: Option<String>,
    pub cookies: Option<String>,
    pub probe: ProbeMetadata,
}

const TAB_INIT_SCRIPT: &str = r#"
(function() {
    // Lightweight anti-fingerprinting shield for external web pages (skips internal lite:// UI).
    if (!window.__siftAntiFp) {
        try {
            const proto = (location && location.protocol) || "";
            const host = (location && location.hostname) || "";
            const isInternal = proto === "lite:" || /^lite\./i.test(host);
            if (!isInternal) {
                window.__siftAntiFp = true;
                let seed = ((Math.random() * 0xFFFFFFFF) >>> 0) || 0x9E3779B9;
                for (let i = 0; i < host.length; i++) {
                    seed = (((seed << 5) - seed) + host.charCodeAt(i)) >>> 0;
                }
                const nextRand = function() {
                    seed ^= seed << 13; seed >>>= 0;
                    seed ^= seed >>> 17; seed >>>= 0;
                    seed ^= seed << 5; seed >>>= 0;
                    return seed;
                };
                const noiseByte = (nextRand() & 1) ? 1 : -1;
                const audioOffset = ((nextRand() & 255) - 128) * 1e-7;

                const defineVal = function(obj, prop, val) {
                    try {
                        Object.defineProperty(obj, prop, {
                            get: function() { return val; },
                            configurable: true
                        });
                    } catch (_) {}
                };
                if (typeof navigator === "object" && navigator) {
                    defineVal(navigator, "hardwareConcurrency", 4);
                    defineVal(navigator, "deviceMemory", 4);
                    defineVal(navigator, "globalPrivacyControl", true);
                    defineVal(navigator, "doNotTrack", "1");
                    if (typeof navigator.getBattery === "function") {
                        navigator.getBattery = function() {
                            return Promise.resolve({
                                charging: true,
                                chargingTime: 0,
                                dischargingTime: Infinity,
                                level: 1,
                                onchargingchange: null,
                                onchargingtimechange: null,
                                ondischargingtimechange: null,
                                onlevelchange: null,
                                addEventListener: function() {},
                                removeEventListener: function() {},
                                dispatchEvent: function() { return false; }
                            });
                        };
                    }
                }
                const patchWebGL = function(Ctor) {
                    if (!Ctor || !Ctor.prototype || !Ctor.prototype.getParameter) return;
                    const orig = Ctor.prototype.getParameter;
                    Ctor.prototype.getParameter = function(p) {
                        if (p === 0x9245) return "Google Inc. (Generic)";
                        if (p === 0x9246) return "ANGLE (Generic Renderer)";
                        return orig.apply(this, arguments);
                    };
                };
                if (typeof WebGLRenderingContext !== "undefined") patchWebGL(WebGLRenderingContext);
                if (typeof WebGL2RenderingContext !== "undefined") patchWebGL(WebGL2RenderingContext);

                if (typeof CanvasRenderingContext2D !== "undefined" && CanvasRenderingContext2D.prototype.getImageData) {
                    const origGet = CanvasRenderingContext2D.prototype.getImageData;
                    CanvasRenderingContext2D.prototype.getImageData = function(sx, sy, sw, sh) {
                        const img = origGet.apply(this, arguments);
                        try {
                            const d = img && img.data;
                            if (d && d.length >= 4 && d.length <= 262144) {
                                const step = Math.max(4, Math.floor(d.length / 64) & ~3);
                                for (let i = 0; i < d.length; i += step) {
                                    const v = d[i] + noiseByte;
                                    d[i] = v < 0 ? 0 : (v > 255 ? 255 : v);
                                }
                            }
                        } catch (_) {}
                        return img;
                    };
                }
                if (typeof HTMLCanvasElement !== "undefined" && HTMLCanvasElement.prototype.toDataURL) {
                    const origToData = HTMLCanvasElement.prototype.toDataURL;
                    const touchedCanvas = new WeakSet();
                    HTMLCanvasElement.prototype.toDataURL = function() {
                        try {
                            const w = this.width | 0, h = this.height | 0;
                            if (w > 0 && h > 0 && w * h <= 65536 && !touchedCanvas.has(this)) {
                                const ctx = this.getContext && this.getContext("2d");
                                if (ctx) {
                                    touchedCanvas.add(this);
                                    const px = ctx.getImageData(0, 0, 1, 1);
                                    ctx.putImageData(px, 0, 0);
                                }
                            }
                        } catch (_) {}
                        return origToData.apply(this, arguments);
                    };
                }
                if (typeof AudioBuffer !== "undefined" && AudioBuffer.prototype.getChannelData) {
                    const origChan = AudioBuffer.prototype.getChannelData;
                    const patched = new WeakSet();
                    AudioBuffer.prototype.getChannelData = function() {
                        const buf = origChan.apply(this, arguments);
                        try {
                            if (buf && buf.length > 0 && !patched.has(buf)) {
                                patched.add(buf);
                                const step = Math.max(1, Math.floor(buf.length / 64));
                                for (let i = 0; i < buf.length; i += step) {
                                    buf[i] = buf[i] + audioOffset;
                                }
                            }
                        } catch (_) {}
                        return buf;
                    };
                }
            }
        } catch (_) {}
    }
    // Throttle requestAnimationFrame on hidden background tabs to slash idle CPU/battery
    // while keeping the active tab at full native 60/120fps and never pausing audio/video.
    if (typeof window.requestAnimationFrame === "function" && !window.__siftRafWrapped) {
        window.__siftRafWrapped = true;
        const _origRaf = window.requestAnimationFrame.bind(window);
        window.requestAnimationFrame = function(cb) {
            if (window.__siftBg === true) {
                return window.setTimeout(function() { cb(performance.now()); }, 250);
            }
            return _origRaf(cb);
        };
    }
    const post = window.ipc && window.ipc.postMessage
        ? window.ipc.postMessage.bind(window.ipc)
        : null;
    let lastTitle = "";
    let lastUrl = "";
    let lastFavicon = "";
    let metaTimer = 0;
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
        const title = document.title || location.href;
        const url = location.href;
        const favicon = getFavicon();
        const favKey = favicon || "";
        if (title === lastTitle && url === lastUrl && favKey === lastFavicon) return;
        lastTitle = title;
        lastUrl = url;
        lastFavicon = favKey;
        try {
            post(JSON.stringify({
                type: "page_meta",
                title,
                url,
                favicon
            }));
        } catch (_) {}
    }
    function scheduleMeta() {
        if (metaTimer) return;
        metaTimer = setTimeout(() => {
            metaTimer = 0;
            sendMeta();
        }, 60);
    }
    // Essential-First Loading: keep 100% visual layout intact while deferring
    // offscreen images/iframes, heavy media preloads, and preconnecting hovered links.
    let essentialDone = false;
    function prioritizeEssential() {
        if (essentialDone) return;
        if (location.protocol !== "http:" && location.protocol !== "https:") return;
        essentialDone = true;
        try {
            // Always-on lightweight YouTube RAM trim: disable heavy GPU backdrop-filter
            // layers while keeping hover video previews and playback completely intact.
            const host = (location.hostname || "").toLowerCase();
            if ((host === "youtube.com" || host.endsWith(".youtube.com")) && !document.getElementById("sift-yt-ram")) {
                const st = document.createElement("style");
                st.id = "sift-yt-ram";
                st.textContent = "ytd-masthead,tp-yt-app-drawer,ytd-miniplayer,.ytp-popup{backdrop-filter:none!important;-webkit-backdrop-filter:none!important;}#cinematics,#cinematics-container,ytd-watch-flexy #cinematics,.ytp-gradient-top,.ytp-gradient-bottom{display:none!important;}ytd-rich-item-renderer,ytd-comment-thread-renderer,ytd-compact-video-renderer{content-visibility:auto;contain-intrinsic-size:auto 320px;}";
                (document.head || document.documentElement).appendChild(st);
            }
            const applyHints = () => {
                try {
                    const foldY = (window.innerHeight || 900) * 1.1;
                    // Batch DOM reads before writes to avoid synchronous layout thrashing.
                    const nodes = document.querySelectorAll("img:not([loading]),iframe:not([loading]),video:not([preload]),audio:not([preload])");
                    const lazyEls = [];
                    const asyncImgs = [];
                    const metaMedia = [];
                    for (let i = 0; i < nodes.length; i++) {
                        const el = nodes[i];
                        const tag = el.tagName;
                        if (tag === "IMG") {
                            if (el.getBoundingClientRect().top > foldY) lazyEls.push(el);
                            if (!el.hasAttribute("decoding")) asyncImgs.push(el);
                        } else if (tag === "IFRAME") {
                            if (el.getBoundingClientRect().top > foldY) lazyEls.push(el);
                        } else if (!el.autoplay) {
                            metaMedia.push(el);
                        }
                    }
                    for (let i = 0; i < lazyEls.length; i++) lazyEls[i].setAttribute("loading", "lazy");
                    for (let i = 0; i < asyncImgs.length; i++) asyncImgs[i].setAttribute("decoding", "async");
                    for (let i = 0; i < metaMedia.length; i++) metaMedia[i].setAttribute("preload", "metadata");
                } catch (_) {}
            };
            if (typeof requestAnimationFrame === "function") requestAnimationFrame(applyHints);
            else applyHints();
        } catch (_) {}
    }
    const preconnected = new Set();
    function onPointerEnter(e) {
        if (preconnected.size >= 16) {
            window.removeEventListener("pointerenter", onPointerEnter, true);
            return;
        }
        const a = e.target && e.target.closest ? e.target.closest("a[href]") : null;
        if (!a || !a.href) return;
        try {
            const u = new URL(a.href);
            if ((u.protocol === "http:" || u.protocol === "https:") && u.origin !== location.origin && !preconnected.has(u.origin)) {
                preconnected.add(u.origin);
                const link = document.createElement("link");
                link.rel = "preconnect";
                link.href = u.origin;
                link.crossOrigin = "anonymous";
                if (document.head) document.head.appendChild(link);
                if (preconnected.size >= 16) {
                    window.removeEventListener("pointerenter", onPointerEnter, true);
                }
            }
        } catch (_) {}
    }
    window.addEventListener("pointerenter", onPointerEnter, { capture: true, passive: true });
    window.addEventListener("DOMContentLoaded", () => {
        sendMeta();
        prioritizeEssential();
        if (post) {
            try {
                post(JSON.stringify({ type: "dom_ready" }));
            } catch (_) {}
        }
        const titleEl = document.querySelector("title");
        if (titleEl) {
            new MutationObserver(scheduleMeta).observe(titleEl, { childList: true, characterData: true, subtree: true });
        }
    });
    window.addEventListener("load", sendMeta);
    window.addEventListener("pageshow", sendMeta);
    window.addEventListener("popstate", scheduleMeta);
    window.addEventListener("hashchange", scheduleMeta);
    for (const fnName of ["pushState", "replaceState"]) {
        const orig = history[fnName];
        if (typeof orig === "function") {
            history[fnName] = function(...args) {
                const res = orig.apply(this, args);
                scheduleMeta();
                return res;
            };
        }
    }
    window.addEventListener("keydown", (e) => {
        const internalPage = location.protocol === "lite:" ||
            ((location.protocol === "http:" || location.protocol === "https:") &&
             location.hostname.toLowerCase().startsWith("lite."));
        if (!internalPage) return;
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
        else if (e.ctrlKey && e.key.toLowerCase() === "j") action = "downloads";
        else if (e.ctrlKey && e.key.toLowerCase() === "k") action = "quick_switcher";
        else if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "f") action = "find";
        else if (e.key === "F10") action = "zen_mode";
        else if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "b") action = "bookmarks_bar";
        else if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "n") action = "new_private_tab";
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

impl App {
    pub fn new(window: Window, proxy: EventLoopProxy<UserEvent>) -> wry::Result<Self> {
        let size = window.inner_size();
        let scale = window.scale_factor();
        let logical = size.to_logical::<u32>(scale);

        let startup_t0 = Instant::now();
        let data_root = resolve_data_root();
        let settings_path = data_root.join("settings.json");
        let history_path = data_root.join("history.json");
        let bookmarks_path = data_root.join("bookmarks.json");
        let settings = Settings::load_or_create(&settings_path);
        let mut browser_flags: Vec<String> = settings
            .experimental_flags
            .iter()
            .filter(|f| *f != "--enable-features=BackForwardCache")
            .cloned()
            .collect();
        if !browser_flags
            .iter()
            .any(|f| f.starts_with("--media-cache-size="))
        {
            browser_flags.push(String::from("--media-cache-size=67108864"));
        }
        if !browser_flags.is_empty() {
            let joined = browser_flags.join(" ");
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
        let cli_light = args
            .windows(2)
            .any(|w| w[0] == "--theme" && w[1] == "light");
        let cli_dark = args
            .windows(2)
            .any(|w| w[0] == "--theme" && w[1] == "dark");
        let initial_dark = if cli_light {
            false
        } else if cli_dark {
            true
        } else {
            settings.theme != "light"
        };
        webview2_ext::set_window_background(&window, initial_dark);
        webview2_ext::configure_frameless_window(&window);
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
        let dl_active_count = Arc::new(AtomicUsize::new(0));
        let downloads_dir = resolve_downloads_dir();
        let download_manager = DownloadManager::new(
            downloads_dir,
            DownloaderConfig {
                connections: settings.download_connections,
                max_concurrent: settings.max_concurrent_downloads,
                speed_limit_kbps: settings.download_speed_limit_kbps,
            },
            Some(proxy.clone()),
        )
        .map_err(|err| {
            log::error!("DownloadManager init failed: {err}");
            wry::Error::InitScriptError
        })?;
        dl_active_count.store(download_manager.active_count(), Ordering::Relaxed);
        let adblocker = Adblocker::init(
            data_root.join("adblock"),
            settings.adblock_whitelist.clone(),
            settings.adblock_enabled,
            Some(proxy.clone()),
        );
        let cache_dir = data_root.join("cache");
        let cache_dir_bg = cache_dir.clone();
        std::thread::Builder::new()
            .name(String::from("snapshot-cleanup"))
            .spawn(move || snapshot::cleanup_all_snapshots(&cache_dir_bg))
            .ok();
        let history = storage::load_history(&history_path);
        let bookmarks = storage::load_bookmarks(&bookmarks_path);
        let csv_path = data_root.join("memory_log.csv");
        let policy_log_path = data_root.join("policy_log.txt");
        let session_path = data_root.join("session.json");
        memory_monitor::start_monitor(
            proxy.clone(),
            Arc::clone(&tab_count),
            Arc::clone(&dl_active_count),
            csv_path,
        );

        let runtime_version =
            webview2_ext::browser_version(&chrome_view).unwrap_or_else(|| String::from("Unknown"));

        let tokens_css = include_str!("../ui/tokens.css");
        let newtab_tpl = include_str!("../ui/newtab.html").replace("/*__TOKENS__*/", tokens_css);
        let newtab_dark = newtab_tpl
            .replace(
                "<html lang=\"en\">",
                "<html lang=\"en\" data-theme=\"dark\">",
            )
            .into_bytes();
        let newtab_light = newtab_tpl
            .replace(
                "<html lang=\"en\">",
                "<html lang=\"en\" data-theme=\"light\">",
            )
            .into_bytes();

        let dl_tpl = include_str!("../ui/downloads.html").replace("/*__TOKENS__*/", tokens_css);
        let downloads_dark = dl_tpl
            .replace(
                "<html lang=\"en\">",
                "<html lang=\"en\" data-theme=\"dark\">",
            )
            .into_bytes();
        let downloads_light = dl_tpl
            .replace(
                "<html lang=\"en\">",
                "<html lang=\"en\" data-theme=\"light\">",
            )
            .into_bytes();

        let lite_cache = Arc::new(RwLock::new(LitePageCache {
            newtab_dark,
            newtab_light,
            downloads_dark,
            downloads_light,
            history: history.clone(),
            bookmarks: bookmarks.clone(),
            settings: settings.clone(),
            open_tabs: 1,
            last_pws: 0.0,
            dark_mode: initial_dark,
            runtime_ver: runtime_version.clone(),
            flags_snapshot: settings.experimental_flags.join(" "),
        }));

        let mut app = Self {
            window,
            web_context,
            chrome_view,
            tab_manager: TabManager::new(),
            proxy,
            tab_count,
            dl_active_count,
            download_manager,
            lite_cache,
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
            adblocker,
            policy_cooldown: 0,
            last_private_ws_mb: 0.0,
            prewake_tab: None,
            last_adblock_sync: Instant::now(),
            started_at: Instant::now(),
            demo_suspend_after_secs: None,
            demo_suspend_triggered: false,
            demo_sleep_20_after_secs: None,
            demo_sleep_20_triggered: false,
            cli_theme: None,
            dark_mode: initial_dark,
            bench_dl: None,
            chrome_extra_h: 0,
            zen_mode: false,
            dl_popup_view: None,
            dl_popup_height: 220,
            pending_permissions: std::collections::HashMap::new(),
            pending_download_confirms: std::collections::HashMap::new(),
            next_dl_confirm_id: 1,
        };

        if !app.restore_session() {
            app.create_tab(Some(DEFAULT_HOME_URL.to_string()), true)?;
        }
        log::info!(
            "App initialized with {} tabs in {} ms",
            app.tab_manager.tabs.len(),
            startup_t0.elapsed().as_millis()
        );
        Ok(app)
    }

    pub fn create_tab(&mut self, url: Option<String>, activate: bool) -> wry::Result<u32> {
        self.create_tab_with_mode(url, activate, false)
    }

    pub fn create_private_tab(&mut self, url: Option<String>, activate: bool) -> wry::Result<u32> {
        self.create_tab_with_mode(url, activate, true)
    }

    fn create_tab_with_mode(
        &mut self,
        url: Option<String>,
        activate: bool,
        is_private: bool,
    ) -> wry::Result<u32> {
        let target_url = url
            .map(|u| normalize_address_input(&u))
            .unwrap_or_else(|| DEFAULT_HOME_URL.to_string());

        let id = self.tab_manager.allocate_id();
        let view = self.build_tab_webview_mode(id, &target_url, activate, is_private)?;

        let mut tab = Tab::new(id, target_url, Some(view));
        tab.is_private = is_private;
        if is_private {
            tab.title = String::from("[Private] New Tab");
        }
        self.tab_manager.push_tab(tab, activate);
        self.tab_count
            .store(self.tab_manager.tabs.len(), Ordering::Relaxed);
        if !is_private {
            self.session_dirty = true;
        }
        self.sync_ui();
        Ok(id)
    }

    fn build_tab_webview(
        &mut self,
        id: u32,
        target_url: &str,
        visible: bool,
    ) -> wry::Result<WebView> {
        self.build_tab_webview_mode(id, target_url, visible, false)
    }

    fn build_tab_webview_mode(
        &mut self,
        id: u32,
        target_url: &str,
        visible: bool,
        is_private: bool,
    ) -> wry::Result<WebView> {
        let logical = self
            .window
            .inner_size()
            .to_logical::<u32>(self.window.scale_factor());

        let page_proxy = self.proxy.clone();
        let new_tab_proxy = self.proxy.clone();

        let init_script = TAB_INIT_SCRIPT;

        let lite_cache = Arc::clone(&self.lite_cache);

        #[cfg_attr(not(windows), allow(unused_mut))]
        let chrome_h = if self.zen_mode {
            0
        } else {
            CHROME_HEIGHT + self.chrome_extra_h
        };
        #[cfg_attr(not(windows), allow(unused_mut))]
        let mut builder = WebViewBuilder::with_web_context(&mut self.web_context)
            .with_bounds(content_rect_h(logical.width, logical.height, chrome_h))
            .with_incognito(is_private);
        #[cfg(windows)]
        if self.settings.extensions_enabled {
            let ext_dir = resolve_extensions_dir();
            let _ = std::fs::create_dir_all(&ext_dir);
            builder = builder
                .with_browser_extensions_enabled(true)
                .with_extensions_path(ext_dir);
        }

        let nav_adblocker = self.adblocker.clone();
        let nav_proxy = self.proxy.clone();
        let nav_source = target_url.to_string();
        let popup_adblocker = self.adblocker.clone();
        let popup_proxy = self.proxy.clone();
        let popup_source = target_url.to_string();
        let view = builder
            .with_navigation_handler(move |uri| {
                // Cross-platform scheme guard (protects Linux WebKitGTK as well as Windows).
                // Only known internal lite:// pages bypass the external URL / adblock checks.
                if crate::ipc::is_known_lite_origin(&uri) {
                    return true;
                }
                if !crate::ipc::is_safe_navigation_url(&uri) {
                    return false;
                }
                // Block forced ad/popunder top-level redirects (e.g. free streaming sites).
                if nav_adblocker.should_block(&uri, &nav_source, "document") {
                    log::info!("Blocked ad redirect on tab {id}: {uri}");
                    let _ = nav_proxy.send_event(UserEvent::AdBlocked { tab_id: id });
                    return false;
                }
                true
            })
            .with_custom_protocol("lite".into(), move |_webview_id, req| {
                let uri = req.uri().to_string();
                let route = crate::ipc::extract_lite_page_route(&uri)
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if route == "newtab-bg.jpg" || uri.ends_with("/newtab-bg.jpg") {
                    let bg_path = resolve_data_root().join("newtab_bg.jpg");
                    if let Ok(bytes) = std::fs::read(&bg_path) {
                        return Response::builder()
                            .header(CONTENT_TYPE, "image/jpeg")
                            .body(std::borrow::Cow::Owned(bytes))
                            .unwrap_or_else(|_| Response::new(std::borrow::Cow::Owned(Vec::new())));
                    }
                    return Response::builder()
                        .status(404)
                        .body(std::borrow::Cow::Owned(Vec::new()))
                        .unwrap_or_else(|_| Response::new(std::borrow::Cow::Owned(Vec::new())));
                }
                let body = if let Ok(c) = lite_cache.read() {
                    let ar = c.settings.ui_lang == "ar";
                    match route.as_str() {
                        "error" => {
                            let (target_url, reason) = crate::ipc::parse_error_page_query(&uri);
                            pages::render_error_html(&target_url, &reason, ar).into_bytes()
                        }
                        "newtab" => {
                            if c.dark_mode {
                                c.newtab_dark.clone()
                            } else {
                                c.newtab_light.clone()
                            }
                        }
                        "downloads" => {
                            if c.dark_mode {
                                c.downloads_dark.clone()
                            } else {
                                c.downloads_light.clone()
                            }
                        }
                        "history" => pages::render_history_html(&c.history, ar).into_bytes(),
                        "bookmarks" => pages::render_bookmarks_html(&c.bookmarks, ar).into_bytes(),
                        "settings" => {
                            pages::render_settings_html(&c.settings, c.last_pws, c.open_tabs)
                                .into_bytes()
                        }
                        "diagnostics" => pages::render_diagnostics_html(
                            &c.runtime_ver,
                            c.open_tabs,
                            c.last_pws,
                            &c.flags_snapshot,
                            ar,
                        )
                        .into_bytes(),
                        "about" => pages::render_about_html(ar).into_bytes(),
                        "stats" => {
                            pages::render_stats_html(c.open_tabs, c.last_pws, &c.settings)
                                .into_bytes()
                        }
                        "workspaces" => pages::render_workspaces_html(
                            &resolve_data_root().join("workspaces.json"),
                            ar,
                        )
                        .into_bytes(),
                        "extensions" => pages::render_extensions_html(
                            c.settings.extensions_enabled,
                            &resolve_extensions_dir(),
                            ar,
                        )
                        .into_bytes(),
                        "reading-list" => pages::render_reading_list_html(
                            &resolve_data_root().join("reading_list.json"),
                            ar,
                        )
                        .into_bytes(),
                        "permissions" => {
                            pages::render_permissions_html(&c.settings.site_permissions, ar)
                                .into_bytes()
                        }
                        "passwords" => {
                            let vault_path = resolve_data_root().join("vault.enc.json");
                            let blob = std::fs::read_to_string(vault_path).unwrap_or_default();
                            pages::render_passwords_html(&blob, ar).into_bytes()
                        }
                        "whats-new" => pages::render_whats_new_html(ar).into_bytes(),
                        "reader" => {
                            let target = uri.split("?url=").nth(1).unwrap_or("");
                            pages::render_reader_html(target, ar).into_bytes()
                        }
                        _ => b"<h1>SiftTab</h1><p>Unknown internal page.</p>".to_vec(),
                    }
                } else {
                    b"<h1>SiftTab</h1><p>Unavailable.</p>".to_vec()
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
            .with_on_page_load_handler({
                let load_proxy = self.proxy.clone();
                move |event, url| {
                    if matches!(event, PageLoadEvent::Started | PageLoadEvent::Finished)
                        && !crate::ipc::is_ephemeral_or_error_url(&url)
                    {
                        let _ = load_proxy.send_event(UserEvent::PageMessage {
                            tab_id: id,
                            sender_uri: url.clone(),
                            msg: PageToRust::PageMeta {
                                title: String::new(),
                                url,
                                favicon: None,
                            },
                        });
                    }
                }
            })
            .with_ipc_handler(move |req| {
                let sender_uri = req.uri().to_string();
                let max_bytes = if crate::ipc::is_lite_page_origin(&sender_uri, "newtab") {
                    2 * 1024 * 1024
                } else {
                    32 * 1024
                };
                if req.body().len() > max_bytes {
                    log::warn!(
                        "Dropped oversized page IPC payload ({} bytes)",
                        req.body().len()
                    );
                    return;
                }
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
                if !crate::ipc::is_allowed_external_new_tab(&url) {
                    log::warn!("Blocked window.open to non-http(s) URL: {url}");
                    return false;
                }
                // Block ad/popunder popups triggered by streaming sites.
                if popup_adblocker.should_block(&url, &popup_source, "document")
                    || popup_adblocker.should_block(&url, &popup_source, "popup")
                {
                    log::info!("Blocked ad popup on tab {id}: {url}");
                    let _ = popup_proxy.send_event(UserEvent::AdBlocked { tab_id: id });
                    return false;
                }
                if let Err(err) = new_tab_proxy.send_event(UserEvent::OpenNewTab(url)) {
                    log::warn!("Failed to open new tab from window.open: {err}");
                }
                false
            })
            .build_as_child(&self.window)?;

        webview2_ext::set_default_background(&view, self.dark_mode);
        webview2_ext::apply_webview_settings(&view);
        webview2_ext::attach_navigation_guard(&view);
        webview2_ext::attach_navigation_events(&view, id, self.proxy.clone());
        webview2_ext::attach_accelerator_guard(&view, id, self.proxy.clone());
        webview2_ext::attach_permission_handler(&view, id, self.proxy.clone());
        webview2_ext::attach_audio_listener(&view, id, self.proxy.clone());
        webview2_ext::attach_adblock_filter(&view, id, self.adblocker.clone(), self.proxy.clone());
        if let Some(target) = self.bench_dl.as_ref().and_then(|b| b.native_target.clone()) {
            webview2_ext::attach_native_download_bench(&view, target, self.proxy.clone());
        } else {
            webview2_ext::attach_download_interceptor(&view, id, self.proxy.clone());
        }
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
                if let Some(color) = &self.settings.accent_color {
                    if is_valid_hex_color(color) {
                        webview2_ext::set_window_accent_tint(
                            &self.window,
                            Some(color.as_str()),
                            self.dark_mode,
                        );
                        if let Ok(payload) = serde_json::to_string(&RustToUi::SetAccentColor {
                            color: Some(color.clone()),
                        }) {
                            let _ = self
                                .chrome_view
                                .evaluate_script(&format!("window.__onRustMessage({payload});"));
                        }
                    }
                } else {
                    webview2_ext::set_window_accent_tint(&self.window, None, self.dark_mode);
                }
                self.sync_ui();
            }
            UiToRust::NewTab { url } => {
                let _ = self.create_tab(url, true);
            }
            UiToRust::NewPrivateTab { url } => {
                let _ = self.create_private_tab(url, true);
            }
            UiToRust::PermissionDecision { id, allow } => {
                webview2_ext::complete_permission_deferral(id, allow);
                if let Some((origin, kind)) = self.pending_permissions.remove(&id) {
                    if !origin.is_empty() && !kind.is_empty() {
                        if let Some(existing) = self
                            .settings
                            .site_permissions
                            .iter_mut()
                            .find(|p| p.origin.eq_ignore_ascii_case(&origin) && p.kind == kind)
                        {
                            existing.allow = allow;
                        } else if self.settings.site_permissions.len() < 500 {
                            self.settings.site_permissions.push(
                                crate::settings::SitePermission {
                                    origin,
                                    kind,
                                    allow,
                                },
                            );
                        }
                        self.settings.save(&self.settings_path);
                        if let Ok(mut c) = self.lite_cache.write() {
                            c.settings = self.settings.clone();
                        }
                    }
                }
            }
            UiToRust::DownloadConfirmDecision { id, allow } => {
                if let Some(pending) = self.pending_download_confirms.remove(&id) {
                    if !allow {
                        webview2_ext::complete_download_deferral(pending.deferral_id, true);
                        self.emit_download_toast(
                            "cancelled",
                            &pending.file_name,
                            "Download cancelled",
                        );
                        self.sync_ui();
                    } else {
                        let req = DownloadRequest {
                            url: pending.url.clone(),
                            suggested_name: pending.suggested_name,
                            mime_type: pending.mime_type,
                            referrer: pending.referrer,
                            cookies: pending.cookies,
                            expected_sha256: None,
                            source_tab_id: Some(pending.tab_id),
                        };
                        match self
                            .download_manager
                            .enqueue_download(req, Some(pending.probe))
                        {
                            Ok(dl_id) => {
                                webview2_ext::complete_download_deferral(
                                    pending.deferral_id,
                                    true,
                                );
                                log::info!(
                                    "Confirmed & intercepted download #{dl_id} from tab {}: {}",
                                    pending.tab_id,
                                    crate::storage::sanitize_history_url(&pending.url)
                                );
                                self.emit_download_toast(
                                    "started",
                                    &pending.file_name,
                                    "Downloading now — click Downloads to view",
                                );
                                self.sync_ui();
                            }
                            Err(reason) if reason.starts_with("Blocked ") => {
                                webview2_ext::complete_download_deferral(
                                    pending.deferral_id,
                                    true,
                                );
                                log::warn!("AV/Safety blocked download: {reason}");
                                self.emit_download_toast("blocked", &pending.file_name, &reason);
                                self.sync_ui();
                            }
                            Err(reason) => {
                                log::warn!("Falling back to WebView2 download ({reason})");
                                webview2_ext::complete_download_deferral(
                                    pending.deferral_id,
                                    false,
                                );
                            }
                        }
                    }
                }
            }
            UiToRust::PanicTrim => {
                self.panic_trim_background_tabs();
            }
            UiToRust::TogglePinTab { id } => {
                if let Some(tab) = self.tab_manager.get_mut(id) {
                    tab.pinned = !tab.pinned;
                    tab.no_sleep = tab.pinned;
                    self.session_dirty = true;
                    self.sync_ui();
                }
            }
            UiToRust::ToggleNeverSleepSite { id } => {
                if let Some(url) = self
                    .tab_manager
                    .tabs
                    .iter()
                    .find(|t| t.id == id)
                    .map(|t| t.url.clone())
                {
                    let host = url
                        .strip_prefix("https://")
                        .or_else(|| url.strip_prefix("http://"))
                        .unwrap_or(&url)
                        .split('/')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_ascii_lowercase();
                    if !host.is_empty() && !url.starts_with("lite://") {
                        let added = if let Some(pos) = self
                            .settings
                            .sleep_whitelist
                            .iter()
                            .position(|x| x.eq_ignore_ascii_case(&host))
                        {
                            self.settings.sleep_whitelist.remove(pos);
                            false
                        } else {
                            self.settings.sleep_whitelist.push(host.clone());
                            true
                        };
                        self.settings.save(&self.settings_path);
                        if let Ok(mut c) = self.lite_cache.write() {
                            c.settings = self.settings.clone();
                        }
                        if let Some(tab) = self.tab_manager.get_mut(id) {
                            if added {
                                tab.no_sleep = true;
                            }
                        }
                        self.sync_ui();
                        self.emit_status_toast(
                            "started",
                            &host,
                            if added {
                                "Added to never-sleep whitelist"
                            } else {
                                "Removed from never-sleep whitelist"
                            },
                        );
                    }
                }
            }
            UiToRust::SetTabGroup { id, group } => {
                if let Some(tab) = self.tab_manager.get_mut(id) {
                    tab.group = group
                        .map(|g| g.trim().chars().take(16).collect::<String>())
                        .filter(|g| !g.is_empty());
                    self.session_dirty = true;
                    self.sync_ui();
                }
            }
            UiToRust::SleepGroup { group } => {
                let target = group.trim().to_string();
                let active_id = self.tab_manager.active_id;
                let mut changed = false;
                let ids: Vec<u32> = self
                    .tab_manager
                    .tabs
                    .iter()
                    .filter(|t| {
                        t.group.as_deref() == Some(target.as_str())
                            && Some(t.id) != active_id
                            && !t.pinned
                            && !t.no_sleep
                            && t.view.is_some()
                    })
                    .map(|t| t.id)
                    .collect();
                for id in ids {
                    self.sleep_tab(id);
                    changed = true;
                }
                if changed {
                    self.sync_ui();
                }
            }
            UiToRust::ToggleReadingList => {
                if let Some(active) = self.tab_manager.active() {
                    let rl_path = resolve_data_root().join("reading_list.json");
                    let mut items = storage::load_reading_list(&rl_path);
                    let added = storage::add_or_remove_reading_list(
                        &rl_path,
                        &mut items,
                        &active.url,
                        &active.title,
                    );
                    self.emit_status_toast(
                        "started",
                        &active.title,
                        if added {
                            "Saved to Reading List"
                        } else {
                            "Removed from Reading List"
                        },
                    );
                }
            }
            UiToRust::OpenDownloads => {
                let _ = self.create_tab(Some(String::from("lite://downloads")), true);
            }
            UiToRust::RequestDownloadsPopup => {
                self.toggle_or_open_dl_popup(true);
            }
            UiToRust::CloseDownloadsPopup => {
                self.close_dl_popup();
            }
            UiToRust::OpenDownloadFile { id } => {
                let _ = self.download_manager.open_file(id);
            }
            UiToRust::OpenDownloadFolder { id } => {
                let _ = self.download_manager.open_folder(id);
            }
            UiToRust::OpenDownloadsFolder => {
                let dir = resolve_downloads_dir();
                #[cfg(windows)]
                {
                    let _ = std::process::Command::new("explorer.exe").arg(&dir).spawn();
                }
                #[cfg(not(windows))]
                {
                    let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
                }
            }
            UiToRust::DownloadControl { action, id } => {
                if matches!(action.as_str(), "pause" | "resume" | "cancel") {
                    self.handle_download_command(&action, Some(id), None, None);
                    self.push_dl_popup_data();
                } else {
                    log::warn!("Rejected unsupported download_control action: {action}");
                }
            }
            UiToRust::DismissUpdate { version } => {
                self.settings.skipped_update_version = Some(version);
                self.settings.save(&self.settings_path);
            }
            UiToRust::OpenUpdateUrl { url } => {
                if url.starts_with("https://github.com/") {
                    let _ = self.create_tab(Some(url), true);
                }
            }
            UiToRust::ApplyUpdate => {
                let proxy = self.proxy.clone();
                crate::updater::spawn_self_update(env!("CARGO_PKG_VERSION"), move |res| {
                    let _ = proxy.send_event(UserEvent::UpdateFinished(res));
                });
            }
            UiToRust::ReorderTabs { ids } => {
                let mut reordered = Vec::with_capacity(self.tab_manager.tabs.len());
                for id in ids {
                    if let Some(pos) = self.tab_manager.tabs.iter().position(|t| t.id == id) {
                        reordered.push(self.tab_manager.tabs.remove(pos));
                    }
                }
                reordered.append(&mut self.tab_manager.tabs);
                self.tab_manager.tabs = reordered;
                self.session_dirty = true;
                self.sync_ui();
            }
            UiToRust::SetChromeExtraHeight { extra_h } => {
                self.chrome_extra_h = extra_h.min(380);
                self.resize();
            }
            UiToRust::ToggleMuteTab { id } => {
                if let Some(tab) = self.tab_manager.get_mut(id) {
                    tab.muted = !tab.muted;
                    let muted = tab.muted;
                    if let Some(ref view) = tab.view {
                        let _ = webview2_ext::set_muted(view, muted);
                    }
                    self.sync_ui();
                }
            }
            UiToRust::TabAction { id, action } => {
                const ACTIONS: &[&str] = &[
                    "duplicate",
                    "move_first",
                    "move_last",
                    "close_right",
                    "close_others",
                    "close_site",
                    "close_duplicates",
                    "close_group",
                    "close_other_groups",
                    "reload_group",
                    "mute_group",
                    "unmute_group",
                    "sleep_others",
                    "close_sleeping",
                    "close_unpinned",
                    "pin_all",
                    "unpin_all",
                    "sort_title",
                    "sort_site",
                    "reverse",
                    "group_site",
                ];
                if !ACTIONS.contains(&action.as_str()) {
                    log::warn!("Rejected unknown tab action");
                    return;
                }
                let Some(context) = self.tab_manager.tabs.iter().find(|t| t.id == id) else {
                    return;
                };
                let context_url = context.url.clone();
                let context_group = context.group.clone();
                let context_private = context.is_private;
                let site = extract_origin(&context_url).map(|(_, host)| host);

                match action.as_str() {
                    "duplicate" => {
                        let result = if context_private {
                            self.create_private_tab(Some(context_url), true)
                        } else {
                            self.create_tab(Some(context_url), true)
                        };
                        if let Ok(new_id) = result {
                            if let Some(new_tab) = self.tab_manager.get_mut(new_id) {
                                new_tab.group = context_group;
                            }
                            if !context_private {
                                self.session_dirty = true;
                            }
                        }
                    }
                    "move_first" | "move_last" => {
                        if let Some(pos) = self.tab_manager.tabs.iter().position(|t| t.id == id) {
                            let tab = self.tab_manager.tabs.remove(pos);
                            if action == "move_first" {
                                self.tab_manager.tabs.insert(0, tab);
                            } else {
                                self.tab_manager.tabs.push(tab);
                            }
                        }
                    }
                    "close_right" => {
                        if let Some(pos) = self.tab_manager.tabs.iter().position(|t| t.id == id) {
                            let ids: Vec<u32> = self.tab_manager.tabs[pos + 1..]
                                .iter()
                                .map(|t| t.id)
                                .collect();
                            for close_id in ids {
                                self.close_tab_or_reopen(close_id);
                            }
                        }
                    }
                    "close_others" => {
                        let ids: Vec<u32> = self
                            .tab_manager
                            .tabs
                            .iter()
                            .filter(|t| t.id != id)
                            .map(|t| t.id)
                            .collect();
                        for close_id in ids {
                            self.close_tab_or_reopen(close_id);
                        }
                    }
                    "close_site" => {
                        if let Some(site) = site.as_deref() {
                            let ids: Vec<u32> = self
                                .tab_manager
                                .tabs
                                .iter()
                                .filter(|t| {
                                    t.id != id
                                        && t.is_private == context_private
                                        && extract_origin_parts(&t.url)
                                            .is_some_and(|(_, host)| host.eq_ignore_ascii_case(site))
                                })
                                .map(|t| t.id)
                                .collect();
                            for close_id in ids {
                                self.close_tab_or_reopen(close_id);
                            }
                        }
                    }
                    "close_duplicates" => {
                        let key = duplicate_url_key(&context_url);
                        let ids: Vec<u32> = self
                            .tab_manager
                            .tabs
                            .iter()
                            .filter(|t| {
                                t.id != id
                                    && !t.is_private
                                    && !context_private
                                    && duplicate_url_key(&t.url) == key
                            })
                            .map(|t| t.id)
                            .collect();
                        for close_id in ids {
                            self.close_tab_or_reopen(close_id);
                        }
                    }
                    "close_group" | "close_other_groups" => {
                        if let Some(group) = context_group.as_deref() {
                            let ids: Vec<u32> = self
                                .tab_manager
                                .tabs
                                .iter()
                                .filter(|t| {
                                    if action == "close_group" {
                                        t.is_private == context_private
                                            && t.group.as_deref() == Some(group)
                                    } else {
                                        t.is_private == context_private
                                            && t.group.as_deref().is_some_and(|g| g != group)
                                    }
                                })
                                .map(|t| t.id)
                                .collect();
                            for close_id in ids {
                                self.close_tab_or_reopen(close_id);
                            }
                        }
                    }
                    "reload_group" => {
                        if let Some(group) = context_group.as_deref() {
                            for tab in self
                                .tab_manager
                                .tabs
                                .iter()
                                .filter(|t| {
                                    t.is_private == context_private
                                        && t.group.as_deref() == Some(group)
                                })
                            {
                                if let Some(view) = tab.view.as_ref() {
                                    let _ = view.evaluate_script("location.reload()");
                                }
                            }
                        }
                    }
                    "mute_group" | "unmute_group" => {
                        if let Some(group) = context_group.as_deref() {
                            let muted = action == "mute_group";
                            for tab in self
                                .tab_manager
                                .tabs
                                .iter_mut()
                                .filter(|t| {
                                    t.is_private == context_private
                                        && t.group.as_deref() == Some(group)
                                })
                            {
                                tab.muted = muted;
                                if let Some(view) = tab.view.as_ref() {
                                    let _ = webview2_ext::set_muted(view, muted);
                                }
                            }
                        }
                    }
                    "sleep_others" => {
                        if self.tab_manager.switch_to(id) {
                            self.wake_if_sleeping(id);
                            self.tab_manager.previous_id = None;
                            let ids: Vec<u32> = self
                                .tab_manager
                                .tabs
                                .iter()
                                .filter(|t| t.id != id)
                                .map(|t| t.id)
                                .collect();
                            for sleep_id in ids {
                                self.sleep_tab(sleep_id);
                            }
                        }
                    }
                    "close_sleeping" | "close_unpinned" => {
                        let ids: Vec<u32> = self
                            .tab_manager
                            .tabs
                            .iter()
                            .filter(|t| {
                                if action == "close_sleeping" {
                                    t.state == TabState::Sleeping
                                } else {
                                    !t.pinned
                                }
                            })
                            .map(|t| t.id)
                            .collect();
                        for close_id in ids {
                            self.close_tab_or_reopen(close_id);
                        }
                    }
                    "pin_all" | "unpin_all" => {
                        let pin = action == "pin_all";
                        for tab in &mut self.tab_manager.tabs {
                            tab.pinned = pin;
                            tab.no_sleep = pin || self.settings.is_sleep_whitelisted(&tab.url);
                        }
                    }
                    "sort_title" => self
                        .tab_manager
                        .tabs
                        .sort_by_cached_key(|tab| tab.title.to_lowercase()),
                    "sort_site" => self.tab_manager.tabs.sort_by_cached_key(|tab| {
                        extract_origin(&tab.url)
                            .map(|(_, h)| h)
                            .unwrap_or_default()
                    }),
                    "reverse" => self.tab_manager.tabs.reverse(),
                    "group_site" => {
                        for tab in &mut self.tab_manager.tabs {
                            tab.group = extract_origin(&tab.url)
                                .map(|(_, host)| host.chars().take(16).collect());
                        }
                    }
                    _ => unreachable!(),
                }
                self.session_dirty = true;
                self.tab_count
                    .store(self.tab_manager.tabs.len(), Ordering::Relaxed);
                self.sync_ui();
            }
            UiToRust::ToggleFullscreen => {
                let next = self.window.fullscreen().is_none();
                if next {
                    self.window
                        .set_fullscreen(Some(tao::window::Fullscreen::Borderless(None)));
                } else {
                    self.window.set_fullscreen(None);
                }
            }
            UiToRust::WinMinimize => {
                self.window.set_minimized(true);
            }
            UiToRust::WinMaximize => {
                let next = !self.window.is_maximized();
                self.window.set_maximized(next);
            }
            UiToRust::WinClose => {
                let _ = self.proxy.send_event(UserEvent::Quit);
            }
            UiToRust::WinDrag => {
                let _ = self.window.drag_window();
            }
            UiToRust::ToggleZenMode => {
                self.zen_mode = !self.zen_mode;
                let _ = self.chrome_view.set_visible(!self.zen_mode);
                self.resize();
            }
            UiToRust::SetTheme { theme } => {
                let norm = if theme == "light" { "light" } else { "dark" };
                self.dark_mode = norm == "dark";
                self.settings.theme = norm.to_string();
                self.settings.save(&self.settings_path);
                if let Ok(mut c) = self.lite_cache.write() {
                    c.dark_mode = self.dark_mode;
                }
                webview2_ext::set_window_background(&self.window, self.dark_mode);
                webview2_ext::set_window_accent_tint(
                    &self.window,
                    self.settings.accent_color.as_deref(),
                    self.dark_mode,
                );
                webview2_ext::set_default_background(&self.chrome_view, self.dark_mode);
                for t in &self.tab_manager.tabs {
                    if let Some(v) = &t.view {
                        webview2_ext::set_default_background(v, self.dark_mode);
                        if t.url.starts_with("lite://") {
                            let _ = v.evaluate_script(&format!(
                                "document.documentElement.dataset.theme='{norm}';"
                            ));
                        }
                    }
                }
                if let Ok(payload) = serde_json::to_string(&RustToUi::SetTheme {
                    theme: norm.to_string(),
                }) {
                    let _ = self
                        .chrome_view
                        .evaluate_script(&format!("window.__onRustMessage({payload});"));
                }
            }
            UiToRust::OpenDevTools => {
                if let Some(active) = self.tab_manager.active() {
                    if let Some(ref view) = active.view {
                        webview2_ext::open_devtools(view);
                    }
                }
            }
            UiToRust::PrintToPdf => {
                if let Some(active) = self.tab_manager.active() {
                    if let Some(ref view) = active.view {
                        let safe = crate::downloader::state::sanitize_filename(&active.title);
                        let pdf_name = if safe.ends_with(".pdf") {
                            safe
                        } else {
                            format!("{safe}.pdf")
                        };
                        let out = resolve_downloads_dir().join(&pdf_name);
                        if webview2_ext::print_page_to_pdf(view, &out) {
                            self.emit_status_toast(
                                "started",
                                &pdf_name,
                                "Saving page as PDF to Downloads...",
                            );
                        } else {
                            self.emit_status_toast(
                                "blocked",
                                "Save as PDF",
                                "Save as PDF is not supported on this platform yet.",
                            );
                        }
                    }
                }
            }
            UiToRust::CloseTab { id } => {
                self.close_tab_or_reopen(id);
            }
            UiToRust::SwitchTab { id } => {
                let prev_id = self.tab_manager.active_id;
                if self.tab_manager.switch_to(id) {
                    if let Some(pid) = prev_id.filter(|p| *p != id) {
                        let (should_sleep, prev_view_exists) = self
                            .tab_manager
                            .tabs
                            .iter()
                            .find(|t| t.id == pid)
                            .map(|t| {
                                let sleep = !t.no_sleep
                                    && !self.settings.is_sleep_whitelisted(&t.url)
                                    && self.settings.is_sleep_blacklisted(&t.url)
                                    && !self.download_manager.is_tab_active_download(pid);
                                (sleep, t.view.is_some())
                            })
                            .unwrap_or((false, false));
                        if should_sleep {
                            self.force_sleep_tab_state(pid);
                        } else if prev_view_exists {
                            if let Some(prev_tab) = self.tab_manager.tabs.iter().find(|t| t.id == pid) {
                                if let Some(view) = &prev_tab.view {
                                    webview2_ext::set_memory_target(view, MemoryTarget::Low);
                                    let _ = view.evaluate_script("window.__siftBg=true;");
                                }
                            }
                        }
                    }
                    self.wake_if_sleeping(id);
                    if let Some(active_tab) = self.tab_manager.active() {
                        if let Some(view) = &active_tab.view {
                            webview2_ext::set_memory_target(view, MemoryTarget::Normal);
                            let _ = view.evaluate_script("window.__siftBg=false;");
                        }
                    }
                    if !self
                        .tab_manager
                        .active()
                        .map(|t| t.is_private)
                        .unwrap_or(false)
                    {
                        self.session_dirty = true;
                    }
                    self.sync_ui();
                }
            }
            UiToRust::SwitchTabNumber { num } => {
                if let Some(id) = self.tab_manager.switch_to_number(num) {
                    self.wake_if_sleeping(id);
                    self.session_dirty = true;
                    self.sync_ui();
                }
            }
            UiToRust::Navigate { input } => {
                let mut url =
                    normalize_address_input_with_engine(&input, &self.settings.search_engine);
                if self.settings.https_only {
                    url = storage::upgrade_to_https(&url);
                }
                if self.settings.strip_tracking_params {
                    url = storage::strip_tracking_params(&url);
                }
                if crate::ipc::is_homograph_spoof(&url) {
                    self.emit_status_toast(
                        "blocked",
                        "Possible Phishing / Homograph URL",
                        "This domain uses mixed-script or punycode characters.",
                    );
                }
                let tab_info = self.tab_manager.active_id.and_then(|id| {
                    self.tab_manager.get_mut(id).map(|active| {
                        active.url = url.clone();
                        active.blocked_count = 0;
                        (id, active.view.is_some(), active.is_private)
                    })
                });
                if let Some((active_id, has_view, is_private)) = tab_info {
                    if has_view {
                        if let Some(view) = self
                            .tab_manager
                            .get_mut(active_id)
                            .and_then(|t| t.view.as_ref())
                        {
                            let _ = view.load_url(&url);
                        }
                    } else {
                        self.wake_if_sleeping(active_id);
                    }
                    if !is_private {
                        self.session_dirty = true;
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
                if let Some(active) = self.tab_manager.active() {
                    if let Some(view) = active.view.as_ref() {
                        if active.title == ERROR_PAGE_TITLE
                            && crate::ipc::is_safe_navigation_url(&active.url)
                        {
                            let _ = view.load_url(&active.url);
                        } else {
                            let _ = view.evaluate_script("location.reload()");
                        }
                    }
                }
            }
            UiToRust::FocusAddress => self.focus_address_bar(),
            UiToRust::ReopenClosed => {
                if let Some(url) = self.tab_manager.pop_closed_url() {
                    let _ = self.create_tab(Some(url), true);
                }
            }
            UiToRust::NextTab => {
                if let Some(id) = self.tab_manager.next_tab() {
                    self.wake_if_sleeping(id);
                    self.sync_ui();
                }
            }
            UiToRust::PrevTab => {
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
                mut title,
                mut url,
                favicon,
            } => {
                truncate_chars(&mut title, 512);
                truncate_chars(&mut url, 4096);
                let mut ui_dirty = false;
                let mut record_hist = false;
                if let Some(tab) = self.tab_manager.get_mut(tab_id) {
                    let mut title_changed = false;
                    if !title.is_empty() && tab.title != title {
                        tab.title = title.clone();
                        title_changed = true;
                        ui_dirty = true;
                    }
                    let ephemeral = crate::ipc::is_ephemeral_or_error_url(&url);
                    let url_trusted = !url.is_empty()
                        && !ephemeral
                        && is_page_meta_url_trusted(sender_uri, &url);
                    let mut url_changed = false;
                    if url_trusted && tab.url != url {
                        tab.url = url.clone();
                        url_changed = true;
                        ui_dirty = true;
                    }
                    if favicon.is_some() && tab.favicon != favicon {
                        tab.favicon = favicon;
                        ui_dirty = true;
                    }
                    record_hist = url_trusted
                        && !tab.is_private
                        && (url_changed || (title_changed && !title.is_empty()));
                }
                if record_hist {
                    storage::record_history(&self.history_path, &mut self.history, &url, &title);
                    if let Ok(mut c) = self.lite_cache.try_write() {
                        c.history = self.history.clone();
                    }
                }
                if ui_dirty {
                    self.sync_ui();
                }
            }
            PageToRust::DomReady => {
                if let Some(tab) = self.tab_manager.get_mut(tab_id) {
                    if tab.prewaking {
                        tab.prewake_painted = true;
                    }
                }
                self.apply_wake_restore(tab_id);
            }
            PageToRust::PagePainted => {}
            PageToRust::SleepState {
                sx,
                sy,
                has_password,
                form_json,
            } => {
                let mut should_finalize = false;
                if let Some(tab) = self.tab_manager.get_mut(tab_id) {
                    tab.scroll_x = if sx.is_finite() { sx.max(0.0) } else { 0.0 };
                    tab.scroll_y = if sy.is_finite() { sy.max(0.0) } else { 0.0 };
                    tab.form_state_json = if has_password || form_json.len() > 16 * 1024 {
                        None
                    } else {
                        sanitize_form_state_json(&form_json)
                    };
                    should_finalize = tab.sleeping_pending;
                }
                if should_finalize {
                    self.finalize_sleep_tab(tab_id);
                }
            }
            PageToRust::Shortcut { action, num } => {
                if self.tab_manager.active_id != Some(tab_id) {
                    return;
                }
                let current_url = self
                    .tab_manager
                    .tabs
                    .iter()
                    .find(|tab| tab.id == tab_id)
                    .map(|tab| tab.url.as_str())
                    .unwrap_or("");
                if !crate::ipc::is_trusted_shortcut_source(sender_uri, current_url) {
                    log::warn!(
                        "Blocked browser shortcut IPC from web content in tab {tab_id} ({sender_uri})"
                    );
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
                    "downloads" => {
                        let _ = self.create_tab(Some(String::from("lite://downloads")), true);
                    }
                    "new_private_tab" => {
                        let _ = self.create_private_tab(None, true);
                    }
                    "quick_switcher" => {
                        if let Ok(p) = serde_json::to_string(&RustToUi::ToggleQuickSwitcher) {
                            let _ = self
                                .chrome_view
                                .evaluate_script(&format!("window.__onRustMessage({p});"));
                        }
                    }
                    "find" => {
                        if let Ok(p) = serde_json::to_string(&RustToUi::ToggleFindBar) {
                            let _ = self
                                .chrome_view
                                .evaluate_script(&format!("window.__onRustMessage({p});"));
                        }
                    }
                    "fullscreen" => self.handle_ui_message(UiToRust::ToggleFullscreen),
                    "zen_mode" => self.handle_ui_message(UiToRust::ToggleZenMode),
                    "devtools" => self.handle_ui_message(UiToRust::OpenDevTools),
                    "bookmarks_bar" => {
                        if let Ok(p) = serde_json::to_string(&RustToUi::ToggleBookmarksBar) {
                            let _ = self
                                .chrome_view
                                .evaluate_script(&format!("window.__onRustMessage({p});"));
                        }
                    }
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
                download_connections,
                max_concurrent_downloads,
                download_speed_limit_kbps,
                ram_saver_mode,
                clear_on_exit,
                strip_tracking_params,
                https_only,
                auto_cache_cap_mb,
                update_check_enabled,
                sleep_whitelist,
                sleep_blacklist,
                ui_lang,
            } => {
                let is_settings_origin = crate::ipc::is_lite_page_origin(sender_uri, "settings")
                    && self.tab_manager.active_id == Some(tab_id);
                if is_settings_origin {
                    self.settings.budget_mb = budget_mb;
                    self.settings.soft_limit_mb = soft_limit_mb;
                    self.settings.hard_limit_mb = hard_limit_mb;
                    self.settings.max_live = max_live;
                    self.settings.max_suspended = max_suspended;
                    self.settings.idle_suspend_secs = idle_suspend_secs;
                    self.settings.adblock_enabled = adblock_enabled;
                    self.settings.search_engine = search_engine;
                    self.settings.performance_mode = performance_mode;
                    self.settings.download_connections = download_connections;
                    self.settings.max_concurrent_downloads = max_concurrent_downloads;
                    self.settings.download_speed_limit_kbps = download_speed_limit_kbps;
                    self.settings.ram_saver_mode = ram_saver_mode;
                    self.settings.clear_on_exit = clear_on_exit;
                    self.settings.strip_tracking_params = strip_tracking_params;
                    self.settings.https_only = https_only;
                    self.settings.auto_cache_cap_mb = auto_cache_cap_mb;
                    self.settings.update_check_enabled = update_check_enabled;
                    self.settings.sleep_whitelist = sleep_whitelist
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    self.settings.sleep_blacklist = sleep_blacklist
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    self.settings.ui_lang = ui_lang;
                    sanitize_settings(&mut self.settings);
                    webview2_ext::set_ram_saver_enabled(self.settings.ram_saver_mode);
                    self.download_manager.update_config(DownloaderConfig {
                        connections: self.settings.download_connections,
                        max_concurrent: self.settings.max_concurrent_downloads,
                        speed_limit_kbps: self.settings.download_speed_limit_kbps,
                    });
                    *self.adblocker.enabled.borrow_mut() = adblock_enabled;
                    self.settings.save(&self.settings_path);
                    if let Ok(mut c) = self.lite_cache.write() {
                        c.settings = self.settings.clone();
                    }
                    self.sync_ui();
                } else {
                    log::warn!(
                        "Blocked unauthorized save_settings IPC from tab {tab_id} ({sender_uri})"
                    );
                }
            }
            PageToRust::SettingsCommand { action, path } => {
                let is_settings_origin = crate::ipc::is_lite_page_origin(sender_uri, "settings")
                    && self.tab_manager.active_id == Some(tab_id);
                if is_settings_origin {
                    match action.as_str() {
                        "export" => {
                            let out = resolve_downloads_dir().join("sifttab-settings.json");
                            if let Ok(json) = serde_json::to_string_pretty(&self.settings) {
                                if crate::session::write_bytes_atomic(&out, json.as_bytes()).is_ok()
                                {
                                    self.emit_status_toast(
                                        "started",
                                        "sifttab-settings.json",
                                        "Exported settings to Downloads",
                                    );
                                }
                            }
                        }
                        "import" => {
                            if let Some(p) = path {
                                if let Ok(valid) =
                                    crate::ipc::validate_import_path(&p, "json", 1_048_576)
                                {
                                    if let Ok(raw) = std::fs::read_to_string(&valid) {
                                        match serde_json::from_str::<Settings>(&raw) {
                                            Ok(mut parsed) => {
                                                sanitize_settings(&mut parsed);
                                                self.settings = parsed;
                                                webview2_ext::set_ram_saver_enabled(
                                                    self.settings.ram_saver_mode,
                                                );
                                                self.download_manager.update_config(
                                                    DownloaderConfig {
                                                        connections: self
                                                            .settings
                                                            .download_connections,
                                                        max_concurrent: self
                                                            .settings
                                                            .max_concurrent_downloads,
                                                        speed_limit_kbps: self
                                                            .settings
                                                            .download_speed_limit_kbps,
                                                    },
                                                );
                                                *self.adblocker.enabled.borrow_mut() =
                                                    self.settings.adblock_enabled;
                                                self.settings.save(&self.settings_path);
                                                if let Ok(mut c) = self.lite_cache.write() {
                                                    c.settings = self.settings.clone();
                                                }
                                                self.sync_ui();
                                                self.emit_status_toast(
                                                    "started",
                                                    "sifttab-settings.json",
                                                    "Settings imported successfully",
                                                );
                                            }
                                            Err(_) => {
                                                self.emit_status_toast(
                                                    "blocked",
                                                    "sifttab-settings.json",
                                                    "Invalid settings JSON file",
                                                );
                                            }
                                        }
                                    }
                                } else {
                                    self.emit_status_toast(
                                        "blocked",
                                        "sifttab-settings.json",
                                        "Blocked invalid or oversized import path",
                                    );
                                }
                            }
                        }
                        _ => {}
                    }
                } else {
                    log::warn!(
                        "Blocked unauthorized settings_command IPC from tab {tab_id} ({sender_uri})"
                    );
                }
            }
            PageToRust::WorkspaceCommand { action, name } => {
                let is_ws_origin = crate::ipc::is_lite_page_origin(sender_uri, "workspaces")
                    && self.tab_manager.active_id == Some(tab_id);
                if is_ws_origin {
                    let ws_path = resolve_data_root().join("workspaces.json");
                    match action.as_str() {
                        "save" => {
                            if let Some(n) = name {
                                let urls: Vec<String> = self
                                    .tab_manager
                                    .tabs
                                    .iter()
                                    .filter(|t| !t.is_private)
                                    .map(|t| t.url.clone())
                                    .collect();
                                if storage::save_workspace(&ws_path, &n, urls) {
                                    self.emit_status_toast("started", &n, "Workspace saved");
                                }
                            }
                        }
                        "open" => {
                            if let Some(n) = name {
                                if let Some(ws) = storage::load_workspaces(&ws_path)
                                    .into_iter()
                                    .find(|w| w.name.eq_ignore_ascii_case(n.trim()))
                                {
                                    for (i, url) in ws.urls.into_iter().enumerate() {
                                        if let Ok(new_id) = self.create_tab(Some(url), i == 0) {
                                            if i > 0 {
                                                self.sleep_tab(new_id);
                                            }
                                        }
                                    }
                                    self.sync_ui();
                                }
                            }
                        }
                        "delete" => {
                            if let Some(n) = name {
                                let _ = storage::delete_workspace(&ws_path, &n);
                            }
                        }
                        _ => {}
                    }
                } else {
                    log::warn!(
                        "Blocked unauthorized workspace_command IPC from tab {tab_id} ({sender_uri})"
                    );
                }
            }
            PageToRust::NewTabSearch { query } => {
                let is_nt_origin = crate::ipc::is_lite_page_origin(sender_uri, "newtab")
                    && self.tab_manager.active_id == Some(tab_id);
                if is_nt_origin {
                    let q = query.trim();
                    if !q.is_empty() {
                        self.handle_ui_message(UiToRust::Navigate {
                            input: q.to_string(),
                        });
                    }
                } else {
                    log::warn!(
                        "Blocked unauthorized new_tab_search IPC from tab {tab_id} ({sender_uri})"
                    );
                }
            }
            PageToRust::NewTabBgCommand {
                action,
                data_url,
                accent,
            } => {
                let is_nt_origin = crate::ipc::is_lite_page_origin(sender_uri, "newtab")
                    && self.tab_manager.active_id == Some(tab_id);
                if !is_nt_origin {
                    log::warn!(
                        "Blocked unauthorized new_tab_bg_command IPC from tab {tab_id} ({sender_uri})"
                    );
                    return;
                }
                let bg_path = resolve_data_root().join("newtab_bg.jpg");
                match action.as_str() {
                    "set" => {
                        if let Some(url) = data_url {
                            if let Some(b64) = url.strip_prefix("data:image/jpeg;base64,") {
                                if let Some(bytes) = decode_base64_simple(b64) {
                                    if bytes.len() <= 1_500_000
                                        && bytes.starts_with(&[0xFF, 0xD8, 0xFF])
                                    {
                                        let _ = crate::session::write_bytes_atomic(&bg_path, &bytes);
                                    }
                                }
                            }
                        }
                        let clean_accent = accent.filter(|c| is_valid_hex_color(c));
                        webview2_ext::set_window_accent_tint(
                            &self.window,
                            clean_accent.as_deref(),
                            self.dark_mode,
                        );
                        self.settings.accent_color = clean_accent.clone();
                        self.settings.save(&self.settings_path);
                        if let Ok(mut c) = self.lite_cache.write() {
                            c.settings = self.settings.clone();
                        }
                        if let Ok(payload) = serde_json::to_string(&RustToUi::SetAccentColor {
                            color: clean_accent,
                        }) {
                            let _ = self
                                .chrome_view
                                .evaluate_script(&format!("window.__onRustMessage({payload});"));
                        }
                    }
                    "reset" => {
                        let _ = std::fs::remove_file(&bg_path);
                        self.settings.accent_color = None;
                        webview2_ext::set_window_accent_tint(&self.window, None, self.dark_mode);
                        self.settings.save(&self.settings_path);
                        if let Ok(mut c) = self.lite_cache.write() {
                            c.settings = self.settings.clone();
                        }
                        if let Ok(payload) =
                            serde_json::to_string(&RustToUi::SetAccentColor { color: None })
                        {
                            let _ = self
                                .chrome_view
                                .evaluate_script(&format!("window.__onRustMessage({payload});"));
                        }
                    }
                    _ => {}
                }
            }
            PageToRust::PermissionCommand {
                action,
                origin,
                kind,
            } => {
                let is_perm_origin = crate::ipc::is_lite_page_origin(sender_uri, "permissions")
                    && self.tab_manager.active_id == Some(tab_id);
                if is_perm_origin {
                    match action.as_str() {
                        "revoke" => {
                            if let (Some(o), Some(k)) = (origin, kind) {
                                self.settings
                                    .site_permissions
                                    .retain(|p| !(p.origin == o && p.kind == k));
                                self.settings.save(&self.settings_path);
                                if let Ok(mut c) = self.lite_cache.write() {
                                    c.settings = self.settings.clone();
                                }
                                self.sync_ui();
                            }
                        }
                        "clear_site_data" => {
                            if let Some(o) = origin {
                                let o_lc = o.trim().trim_end_matches('/').to_ascii_lowercase();
                                if o_lc.starts_with("http://") || o_lc.starts_with("https://") {
                                    let clear_js = r#"(function(){try{localStorage.clear();sessionStorage.clear();if(window.caches){caches.keys().then(ks=>ks.forEach(k=>caches.delete(k))).catch(()=>{});}document.cookie.split(';').forEach(c=>{const n=c.split('=')[0].trim();if(n){document.cookie=n+'=;expires=Thu, 01 Jan 1970 00:00:00 GMT;path=/';}});}catch(_){}})();"#;
                                    let mut cleared = 0usize;
                                    for t in &self.tab_manager.tabs {
                                        let u_lc = t.url.to_ascii_lowercase();
                                        if u_lc == o_lc
                                            || u_lc.starts_with(&format!("{o_lc}/"))
                                            || u_lc.starts_with(&format!("{o_lc}?"))
                                        {
                                            if let Some(view) = &t.view {
                                                let _ = view.evaluate_script(clear_js);
                                                cleared += 1;
                                            }
                                        }
                                    }
                                    let msg = if cleared > 0 {
                                        format!("Cleared storage/cookies on {cleared} open tab(s)")
                                    } else {
                                        "Open the site in a tab to clear active storage/cookies"
                                            .to_string()
                                    };
                                    self.emit_status_toast("started", &o, &msg);
                                }
                            }
                        }
                        "clear_all" => {
                            self.settings.site_permissions.clear();
                            self.settings.save(&self.settings_path);
                            if let Ok(mut c) = self.lite_cache.write() {
                                c.settings = self.settings.clone();
                            }
                            self.sync_ui();
                        }
                        _ => {}
                    }
                } else {
                    log::warn!(
                        "Blocked unauthorized permission_command IPC from tab {tab_id} ({sender_uri})"
                    );
                }
            }
            PageToRust::PasswordVaultCommand { action, payload } => {
                let is_pw_origin = crate::ipc::is_lite_page_origin(sender_uri, "passwords")
                    && self.tab_manager.active_id == Some(tab_id);
                if is_pw_origin {
                    let vault_path = resolve_data_root().join("vault.enc.json");
                    match action.as_str() {
                        "save" => {
                            if let Some(blob) = payload {
                                if is_valid_encrypted_vault_blob(&blob) {
                                    if let Err(err) = crate::session::write_bytes_atomic(
                                        &vault_path,
                                        blob.as_bytes(),
                                    ) {
                                        log::warn!("Failed to save encrypted vault: {err}");
                                    }
                                } else {
                                    log::warn!(
                                        "Rejected invalid or unencrypted vault payload from tab {tab_id}"
                                    );
                                }
                            }
                        }
                        "export_backup" => {
                            if let Ok(bytes) = std::fs::read(&vault_path) {
                                let out =
                                    resolve_downloads_dir().join("sifttab-vault-backup.enc.json");
                                if crate::session::write_bytes_atomic(&out, &bytes).is_ok() {
                                    self.emit_status_toast(
                                        "started",
                                        "sifttab-vault-backup.enc.json",
                                        "Exported encrypted vault backup to Downloads",
                                    );
                                }
                            } else {
                                self.emit_status_toast(
                                    "blocked",
                                    "Password Vault",
                                    "No saved vault yet — unlock & save an entry first",
                                );
                            }
                        }
                        "import_backup" => {
                            if let Some(p) = payload {
                                if let Ok(valid) =
                                    crate::ipc::validate_import_path(&p, "json", 2 * 1024 * 1024)
                                {
                                    if let Ok(raw) = std::fs::read_to_string(&valid) {
                                        if is_valid_encrypted_vault_blob(&raw)
                                            && crate::session::write_bytes_atomic(
                                                &vault_path,
                                                raw.as_bytes(),
                                            )
                                            .is_ok()
                                        {
                                            self.emit_status_toast(
                                                "started",
                                                "Password Vault",
                                                "Encrypted vault backup imported — reload page",
                                            );
                                        } else {
                                            self.emit_status_toast(
                                                "blocked",
                                                "Password Vault",
                                                "Blocked invalid or unencrypted vault backup",
                                            );
                                        }
                                    }
                                } else {
                                    self.emit_status_toast(
                                        "blocked",
                                        "Password Vault",
                                        "Blocked invalid backup file path",
                                    );
                                }
                            }
                        }
                        _ => {}
                    }
                } else {
                    log::warn!(
                        "Blocked unauthorized password_vault_command IPC from tab {tab_id} ({sender_uri})"
                    );
                }
            }
            PageToRust::ResetSettings => {
                let is_settings_origin = crate::ipc::is_lite_page_origin(sender_uri, "settings")
                    && self.tab_manager.active_id == Some(tab_id);
                if is_settings_origin {
                    self.settings = Settings::default();
                    self.download_manager.update_config(DownloaderConfig {
                        connections: self.settings.download_connections,
                        max_concurrent: self.settings.max_concurrent_downloads,
                        speed_limit_kbps: self.settings.download_speed_limit_kbps,
                    });
                    *self.adblocker.enabled.borrow_mut() = self.settings.adblock_enabled;
                    self.settings.save(&self.settings_path);
                    if let Ok(mut c) = self.lite_cache.write() {
                        c.settings = self.settings.clone();
                    }
                    self.sync_ui();
                } else {
                    log::warn!(
                        "Blocked unauthorized reset_settings IPC from tab {tab_id} ({sender_uri})"
                    );
                }
            }
            PageToRust::DownloadCommand {
                action,
                id,
                url,
                sha256,
            } => {
                let is_dl_origin = crate::ipc::is_lite_page_origin(sender_uri, "downloads")
                    && self.tab_manager.active_id == Some(tab_id);
                if is_dl_origin {
                    self.handle_download_command(&action, id, url, sha256);
                } else {
                    log::warn!(
                        "Blocked unauthorized download_command IPC from tab {tab_id} ({sender_uri})"
                    );
                }
            }
            PageToRust::ExtensionCommand { action, path, name } => {
                let is_ext_origin = crate::ipc::is_lite_page_origin(sender_uri, "extensions")
                    && self.tab_manager.active_id == Some(tab_id);
                if is_ext_origin {
                    self.handle_extension_command(&action, path, name);
                } else {
                    log::warn!(
                        "Blocked unauthorized extension_command IPC from tab {tab_id} ({sender_uri})"
                    );
                }
            }
            PageToRust::BookmarkCommand { action, path } => {
                let is_bm_origin = crate::ipc::is_lite_page_origin(sender_uri, "bookmarks")
                    && self.tab_manager.active_id == Some(tab_id);
                if is_bm_origin {
                    match action.as_str() {
                        "export" => {
                            let out = resolve_downloads_dir().join("sifttab-bookmarks.html");
                            let html = storage::export_bookmarks_html(&self.bookmarks);
                            if crate::session::write_bytes_atomic(&out, html.as_bytes()).is_ok() {
                                self.emit_status_toast(
                                    "started",
                                    "sifttab-bookmarks.html",
                                    "Exported bookmarks to Downloads",
                                );
                            }
                        }
                        "import" => {
                            if let Some(p) = path {
                                if let Ok(valid) =
                                    crate::ipc::validate_import_path(&p, "html", 10_485_760)
                                {
                                    if let Ok(raw) = std::fs::read_to_string(&valid) {
                                        let imported = storage::import_bookmarks_html(&raw);
                                        let mut added = 0usize;
                                        for b in imported {
                                            if !self.bookmarks.iter().any(|x| x.url == b.url) {
                                                self.bookmarks.push(b);
                                                added += 1;
                                            }
                                        }
                                        if let Ok(json) = serde_json::to_string(&self.bookmarks) {
                                            let _ = crate::session::write_bytes_atomic(
                                                &self.bookmarks_path,
                                                json.as_bytes(),
                                            );
                                        }
                                        if let Ok(mut c) = self.lite_cache.write() {
                                            c.bookmarks = self.bookmarks.clone();
                                        }
                                        self.sync_ui();
                                        self.emit_status_toast(
                                            "started",
                                            "Bookmarks Imported",
                                            &format!("Added {added} new bookmark(s)"),
                                        );
                                    }
                                } else {
                                    self.emit_status_toast(
                                        "blocked",
                                        "bookmarks.html",
                                        "Blocked invalid or oversized import path",
                                    );
                                }
                            }
                        }
                        _ => {}
                    }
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
                    if let Ok(mut c) = self.lite_cache.write() {
                        c.dark_mode = self.dark_mode;
                    }
                    webview2_ext::set_window_background(&self.window, self.dark_mode);
                webview2_ext::set_window_accent_tint(
                    &self.window,
                    self.settings.accent_color.as_deref(),
                    self.dark_mode,
                );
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
        if let Some(pos) = args.iter().position(|a| a == "--bench-dl") {
            if let (Some(url), Some(mode), Some(out_log)) =
                (args.get(pos + 1), args.get(pos + 2), args.get(pos + 3))
            {
                let out_path = PathBuf::from(out_log);
                if mode == "webview2" {
                    let native_target = resolve_data_root()
                        .join("bench_tmp")
                        .join("native_bench.bin");
                    let _ = std::fs::remove_file(&native_target);
                    self.bench_dl = Some(BenchDownloadState {
                        mode: mode.clone(),
                        out_log: out_path,
                        started: Instant::now(),
                        dl_id: None,
                        native_target: Some(native_target),
                        peak_total_pws_mb: 0.0,
                        peak_main_pws_mb: 0.0,
                    });
                    let first_id = self.tab_manager.tabs.first().map(|t| t.id).unwrap_or(1);
                    if let Ok(v) = self.build_tab_webview(first_id, url, true) {
                        if let Some(first) = self.tab_manager.tabs.first_mut() {
                            first.view = Some(v);
                            first.url = url.clone();
                        }
                    }
                } else if let Ok(conns) = mode.parse::<usize>() {
                    self.download_manager.update_config(DownloaderConfig {
                        connections: conns.clamp(1, 8),
                        max_concurrent: 1,
                        speed_limit_kbps: 0,
                    });
                    let req = DownloadRequest {
                        url: url.clone(),
                        suggested_name: Some(format!("bench_{conns}.bin")),
                        mime_type: String::from("application/octet-stream"),
                        referrer: None,
                        cookies: None,
                        expected_sha256: None,
                        source_tab_id: None,
                    };
                    if let Ok(dl_id) = self.download_manager.enqueue_download(req, None) {
                        self.bench_dl = Some(BenchDownloadState {
                            mode: mode.clone(),
                            out_log: out_path,
                            started: Instant::now(),
                            dl_id: Some(dl_id),
                            native_target: None,
                            peak_total_pws_mb: 0.0,
                            peak_main_pws_mb: 0.0,
                        });
                    }
                }
            }
        }

        // Open positional http/https URLs passed on the command line (e.g. OS link clicks / .desktop %U).
        let mut opened_first = false;
        let mut opened_count = 0usize;
        for arg in args.iter().skip(1) {
            if !crate::ipc::is_allowed_external_new_tab(arg) {
                continue;
            }
            if !opened_first {
                let first_id = self.tab_manager.tabs.first().map(|t| t.id).unwrap_or(1);
                if let Ok(v) = self.build_tab_webview(first_id, arg, true) {
                    if let Some(first) = self.tab_manager.tabs.first_mut() {
                        first.view = Some(v);
                        first.url = arg.clone();
                    }
                }
                opened_first = true;
                opened_count += 1;
            } else if opened_count < 20 {
                if let Ok(new_id) = self.create_tab(Some(arg.clone()), false) {
                    if let Some(t) = self.tab_manager.tabs.iter().find(|t| t.id == new_id) {
                        if let Some(view) = &t.view {
                            webview2_ext::set_memory_target(view, MemoryTarget::Low);
                            let _ = view.evaluate_script("window.__siftBg=true;");
                        }
                    }
                }
                opened_count += 1;
            }
        }
        if opened_first {
            self.sync_ui();
        }
    }

    pub fn handle_memory_snapshot(&mut self, report: MemoryReport) {
        if let Some(bench) = &mut self.bench_dl {
            bench.peak_total_pws_mb = bench.peak_total_pws_mb.max(report.total_private_ws_mb);
            bench.peak_main_pws_mb = bench.peak_main_pws_mb.max(report.main_private_ws_mb);
        }
        self.last_private_ws_mb = report.total_private_ws_mb;
        let open_tabs = self.tab_manager.tabs.len();
        if let Ok(mut c) = self.lite_cache.try_write() {
            if (c.last_pws - self.last_private_ws_mb).abs() >= 0.5 || c.open_tabs != open_tabs {
                c.last_pws = self.last_private_ws_mb;
                c.open_tabs = open_tabs;
            }
        }
        self.expire_stale_prewake();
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

        // RAM Saver starts reclaiming earlier than the normal budget to avoid waiting
        // for WebView2's working set to reach the hard stop.
        let soft_limit = if self.settings.ram_saver_mode {
            self.settings
                .soft_limit_mb
                .min(self.settings.budget_mb * 0.70)
        } else {
            self.settings.soft_limit_mb
        };
        let hard_limit = if self.settings.ram_saver_mode {
            self.settings
                .hard_limit_mb
                .min(self.settings.budget_mb * 0.85)
        } else {
            self.settings.hard_limit_mb
        };

        if pws > hard_limit || pb > self.settings.private_bytes_guard_mb {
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
            return pws > hard_limit;
        }

        if pws > soft_limit {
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
                    && !self.download_manager.is_tab_active_download(t.id)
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
        let idle_secs = if self.settings.ram_saver_mode {
            self.settings.idle_suspend_secs.min(60)
        } else {
            self.settings.idle_suspend_secs
        };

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
                    && !self.settings.is_sleep_whitelisted(&t.url)
                    && !self.download_manager.is_tab_active_download(t.id)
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
                    && !self.settings.is_sleep_whitelisted(&t.url)
                    && !self.download_manager.is_tab_active_download(t.id)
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
                    && !self.settings.is_sleep_whitelisted(&t.url)
                    && !self.download_manager.is_tab_active_download(t.id)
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

    fn force_sleep_tab_state(&mut self, id: u32) {
        if let Some(tab) = self.tab_manager.get_mut(id) {
            tab.view = None;
            tab.state = TabState::Sleeping;
            tab.waking = false;
            tab.waking_since = None;
            tab.prewaking = false;
            tab.prewake_painted = false;
            tab.has_snapshot = false;
            tab.sleeping_pending = false;
        }
        if self.prewake_tab.map(|(pid, _)| pid) == Some(id) {
            self.prewake_tab = None;
        }
    }

    fn suspend_tab(&mut self, id: u32) {
        let Some(tab) = self.tab_manager.get_mut(id) else {
            return;
        };
        if tab.state != TabState::Live
            || tab.no_sleep
            || self.settings.is_sleep_whitelisted(&tab.url)
            || self.download_manager.is_tab_active_download(id)
        {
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
            || self.settings.is_sleep_whitelisted(&tab.url)
            || self.download_manager.is_tab_active_download(id)
            || tab.state == TabState::Sleeping
            || tab.sleeping_pending
        {
            return;
        }
        tab.sleeping_pending = true;

        if !snapshot::is_sensitive_url(&tab.url) {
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
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(180));
                    let _ = proxy.send_event(UserEvent::FinishSleep(id));
                });
                return;
            }
        }

        self.finalize_sleep_tab(id);
    }

    pub fn finalize_sleep_tab(&mut self, id: u32) {
        let active_id = self.tab_manager.active_id;
        let previous_id = self.tab_manager.previous_id;
        let Some(tab) = self.tab_manager.get_mut(id) else {
            return;
        };
        if !tab.sleeping_pending {
            return;
        }
        // Abort sleep if the user switched back while waiting for SleepState IPC.
        if Some(id) == active_id || Some(id) == previous_id || tab.no_sleep {
            tab.sleeping_pending = false;
            return;
        }
        tab.view = None;
        tab.has_snapshot = false;
        tab.sleeping_pending = false;
        tab.state = TabState::Sleeping;
        if self.prewake_tab.map(|(pid, _)| pid) == Some(id) {
            self.prewake_tab = None;
        }
        self.sync_ui();
    }

    fn start_prewake(&mut self, id: u32) {
        if self.tab_manager.active_id == Some(id) {
            return;
        }
        if self.last_private_ws_mb > self.settings.soft_limit_mb {
            return;
        }
        if let Some((existing_id, _)) = self.prewake_tab {
            if existing_id == id {
                return;
            }
            self.cancel_prewake(existing_id);
        }

        let (is_sleeping, url, is_private) = match self.tab_manager.get_mut(id) {
            Some(t) => (t.state == TabState::Sleeping, t.url.clone(), t.is_private),
            None => return,
        };
        if !is_sleeping || snapshot::is_sensitive_url(&url) {
            return;
        }

        if let Ok(view) = self.build_tab_webview_mode(id, &url, false, is_private) {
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

    fn wake_if_sleeping(&mut self, id: u32) {
        let (is_sleeping, is_prewaking, prewake_painted, has_view, url, is_private) =
            match self.tab_manager.get_mut(id) {
                Some(t) => (
                    t.state == TabState::Sleeping,
                    t.prewaking,
                    t.prewake_painted,
                    t.view.is_some(),
                    t.url.clone(),
                    t.is_private,
                ),
                None => return,
            };
        if is_prewaking {
            self.prewake_tab = None;
            if let Some(tab) = self.tab_manager.get_mut(id) {
                tab.prewaking = false;
                tab.prewake_painted = false;
                tab.state = TabState::Live;
                tab.waking = true;
                tab.waking_since = Some(Instant::now());
                if let Some(view) = &tab.view {
                    let _ = view.set_visible(true);
                }
            }
            if prewake_painted {
                self.apply_wake_restore(id);
            }
            return;
        }
        if !is_sleeping && has_view {
            return;
        }

        log::info!("Waking sleeping tab {id} ({url}) directly");
        match self.build_tab_webview_mode(id, &url, true, is_private) {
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

    fn apply_wake_restore(&mut self, tab_id: u32) {
        let Some(tab) = self.tab_manager.get_mut(tab_id) else {
            return;
        };
        if !tab.waking {
            return;
        }
        tab.waking = false;
        tab.waking_since = None;
        let sx = if tab.scroll_x.is_finite() {
            tab.scroll_x
        } else {
            0.0
        };
        let sy = if tab.scroll_y.is_finite() {
            tab.scroll_y
        } else {
            0.0
        };
        let form_json = tab
            .form_state_json
            .as_deref()
            .and_then(sanitize_form_state_json)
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

    pub fn handle_suspend_result(&mut self, tab_id: u32, ok: bool) {
        if !ok {
            return;
        }
        if self.tab_manager.active_id == Some(tab_id) {
            if let Some(tab) = self.tab_manager.get_mut(tab_id) {
                if let Some(view) = &tab.view {
                    webview2_ext::resume(view);
                    webview2_ext::set_memory_target(view, MemoryTarget::Normal);
                }
            }
            return;
        }
        if let Some(tab) = self.tab_manager.get_mut(tab_id) {
            if tab.view.is_some() && tab.state == TabState::Live {
                tab.state = TabState::Suspended;
                self.sync_ui();
            }
        }
    }

    pub fn handle_audio_changed(&mut self, tab_id: u32, playing: bool) {
        if let Some(tab) = self.tab_manager.get_mut(tab_id) {
            let new_no_sleep =
                tab.pinned || playing || self.settings.is_sleep_whitelisted(&tab.url);
            if tab.no_sleep != new_no_sleep {
                tab.no_sleep = new_no_sleep;
                self.sync_ui();
            }
        }
    }

    pub fn handle_ad_blocked(&mut self, tab_id: u32) {
        if let Some(tab) = self.tab_manager.get_mut(tab_id) {
            tab.blocked_count = tab.blocked_count.saturating_add(1);
            if self.tab_manager.active_id == Some(tab_id)
                && self.last_adblock_sync.elapsed() >= std::time::Duration::from_millis(250)
            {
                self.last_adblock_sync = Instant::now();
                self.sync_ui();
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn handle_download_requested(
        &mut self,
        tab_id: u32,
        deferral_id: u64,
        url: String,
        suggested_name: Option<String>,
        mime_type: String,
        referrer: Option<String>,
        cookies: Option<String>,
    ) {
        let proxy = self.proxy.clone();
        let url_c = url.clone();
        let ref_c = referrer.clone();
        let cookies_c = cookies.clone();
        self.download_manager
            .probe_async(url, cookies, referrer, move |probe_result| {
                let _ = proxy.send_event(UserEvent::DownloadProbeFinished {
                    tab_id,
                    deferral_id,
                    url: url_c,
                    suggested_name,
                    mime_type,
                    referrer: ref_c,
                    cookies: cookies_c,
                    probe_result,
                });
            });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn handle_download_probe_finished(
        &mut self,
        tab_id: u32,
        deferral_id: u64,
        url: String,
        suggested_name: Option<String>,
        mime_type: String,
        referrer: Option<String>,
        cookies: Option<String>,
        probe_result: Result<ProbeMetadata, String>,
    ) {
        match probe_result {
            Ok(probe) => {
                let raw_name = suggested_name
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| {
                        url.rsplit('/')
                            .next()
                            .and_then(|s| s.split('?').next())
                            .filter(|s| !s.is_empty())
                    })
                    .unwrap_or("download")
                    .to_string();
                let safe_name = crate::downloader::state::sanitize_filename(&raw_name);
                if let crate::downloader::safety::PreDownloadVerdict::Block(reason) =
                    crate::downloader::safety::assess_pre_download(&url, &safe_name, &mime_type)
                {
                    webview2_ext::complete_download_deferral(deferral_id, true);
                    log::warn!("AV/Safety blocked download before prompt: {reason}");
                    self.emit_download_toast("blocked", &safe_name, &format!("Blocked: {reason}"));
                    self.sync_ui();
                    return;
                }
                let site = extract_origin_parts(&url)
                    .map(|(_, h)| h.to_string())
                    .or_else(|| {
                        referrer
                            .as_deref()
                            .and_then(extract_origin_parts)
                            .map(|(_, h)| h.to_string())
                    })
                    .unwrap_or_else(|| String::from("Unknown site"));
                let confirm_id = self.next_dl_confirm_id;
                self.next_dl_confirm_id += 1;
                self.pending_download_confirms.insert(
                    confirm_id,
                    PendingDownloadConfirm {
                        tab_id,
                        deferral_id,
                        url: url.clone(),
                        file_name: safe_name.clone(),
                        suggested_name,
                        mime_type,
                        referrer,
                        cookies,
                        probe,
                    },
                );
                let prompt = RustToUi::DownloadConfirmPrompt {
                    id: confirm_id,
                    file_name: safe_name,
                    site,
                    url,
                };
                if let Ok(payload) = serde_json::to_string(&prompt) {
                    let _ = self
                        .chrome_view
                        .evaluate_script(&format!("window.__onRustMessage({payload});"));
                }
            }
            Err(reason) => {
                log::info!(
                    "Probe failed ({reason}); falling back to native WebView2 download for {}",
                    crate::storage::sanitize_history_url(&url)
                );
                webview2_ext::complete_download_deferral(deferral_id, false);
            }
        }
    }

    fn dl_popup_rect(&self, popup_h: u32) -> Rect {
        let logical = self
            .window
            .inner_size()
            .to_logical::<u32>(self.window.scale_factor());
        let base_chrome = if self.zen_mode {
            0
        } else {
            CHROME_HEIGHT + self.chrome_extra_h
        };
        let w = 332u32.min(logical.width.saturating_sub(16).max(200));
        let h = popup_h.clamp(110, 330);
        let x = if self.settings.ui_lang == "ar" {
            12
        } else {
            logical.width.saturating_sub(w + 12)
        };
        Rect {
            position: Position::Logical(WryPos::new(x as f64, (base_chrome + 2) as f64)),
            size: Size::Logical(WrySize::new(w as f64, h as f64)),
        }
    }

    fn close_dl_popup(&mut self) {
        self.dl_popup_view = None;
    }

    fn push_dl_popup_data(&mut self) {
        let mut items = self.download_manager.list_views();
        items.reverse();
        items.truncate(10);
        let desired_h = if items.is_empty() {
            110
        } else {
            (46 + items.len() as u32 * 56).clamp(110, 330)
        };
        self.dl_popup_height = desired_h;
        let theme = if self.dark_mode { "dark" } else { "light" };
        let dir = if self.settings.ui_lang == "ar" {
            "rtl"
        } else {
            "ltr"
        };
        let payload = serde_json::json!({
            "theme": theme,
            "dir": dir,
            "items": items,
        });
        if let Some(view) = &self.dl_popup_view {
            let _ = view.set_bounds(self.dl_popup_rect(desired_h));
            if let Ok(json) = serde_json::to_string(&payload) {
                let _ = view.evaluate_script(&format!(
                    "window.__onRustPopup && window.__onRustPopup({json});"
                ));
            }
        }
    }

    fn toggle_or_open_dl_popup(&mut self, toggle: bool) {
        if toggle && self.dl_popup_view.is_some() {
            self.close_dl_popup();
            return;
        }
        if self.dl_popup_view.is_none() {
            let proxy = self.proxy.clone();
            let rect = self.dl_popup_rect(self.dl_popup_height);
            let html = include_str!("../ui/dl_popup.html");
            let builder = WebViewBuilder::new()
                .with_bounds(rect)
                .with_background_color(webview2_ext::theme_background_rgba(self.dark_mode))
                .with_html(html)
                .with_ipc_handler(move |req| {
                    if let Ok(msg) = serde_json::from_str::<UiToRust>(req.body()) {
                        let _ = proxy.send_event(UserEvent::UiMessage(msg));
                    }
                });
            if let Ok(view) = builder.build_as_child(&self.window) {
                webview2_ext::set_default_background(&view, self.dark_mode);
                self.dl_popup_view = Some(view);
            }
        }
        self.push_dl_popup_data();
    }

    fn emit_downloads_popup(&mut self, auto_open: bool) {
        if auto_open {
            self.toggle_or_open_dl_popup(false);
        } else if self.dl_popup_view.is_some() {
            self.push_dl_popup_data();
        }
    }

    fn emit_toast(&self, kind: &str, file_name: &str, message: &str) {
        let msg = RustToUi::DownloadToast {
            kind: kind.to_string(),
            file_name: file_name.to_string(),
            message: message.to_string(),
        };
        if let Ok(payload) = serde_json::to_string(&msg) {
            let _ = self
                .chrome_view
                .evaluate_script(&format!("window.__onRustMessage({payload});"));
        }
    }

    fn emit_download_toast(&mut self, kind: &str, file_name: &str, message: &str) {
        self.emit_toast(kind, file_name, message);
        if kind == "started" || kind == "blocked" || kind == "threat" {
            self.emit_downloads_popup(true);
        }
    }

    fn emit_status_toast(&self, kind: &str, title: &str, message: &str) {
        self.emit_toast(kind, title, message);
    }

    fn panic_trim_background_tabs(&mut self) {
        let active_id = self.tab_manager.active_id;
        let ids_to_sleep: Vec<u32> = self
            .tab_manager
            .tabs
            .iter()
            .filter(|t| {
                Some(t.id) != active_id
                    && !t.no_sleep
                    && !self.settings.is_sleep_whitelisted(&t.url)
                    && t.state != TabState::Sleeping
                    && !self.download_manager.is_tab_active_download(t.id)
            })
            .map(|t| t.id)
            .collect();
        let count = ids_to_sleep.len();
        for id in ids_to_sleep {
            self.force_sleep_tab_state(id);
        }
        self.emit_status_toast(
            "started",
            "RAM Freed",
            &format!("Slept {count} background tab(s)."),
        );
        self.sync_ui();
    }

    pub fn handle_update_found(&mut self, version: String, url: String) {
        if self.settings.skipped_update_version.as_deref() == Some(version.as_str()) {
            return;
        }
        let msg = RustToUi::UpdateAvailable { version, url };
        if let Ok(payload) = serde_json::to_string(&msg) {
            let _ = self
                .chrome_view
                .evaluate_script(&format!("window.__onRustMessage({payload});"));
        }
    }

    pub fn handle_update_status(&self, message: String, failed: bool) {
        let msg = RustToUi::UpdateStatus { message, failed };
        if let Ok(payload) = serde_json::to_string(&msg) {
            let _ = self
                .chrome_view
                .evaluate_script(&format!("window.__onRustMessage({payload});"));
        }
    }

    pub fn handle_permission_requested(
        &mut self,
        id: u64,
        tab_id: u32,
        origin: String,
        kind: String,
    ) {
        if let Some(saved) = self
            .settings
            .site_permissions
            .iter()
            .find(|p| p.origin.eq_ignore_ascii_case(&origin) && p.kind == kind)
        {
            webview2_ext::complete_permission_deferral(id, saved.allow);
            return;
        }
        self.pending_permissions
            .insert(id, (origin.clone(), kind.clone()));
        let msg = RustToUi::PermissionPrompt {
            id,
            tab_id,
            origin,
            kind,
        };
        if let Ok(payload) = serde_json::to_string(&msg) {
            let _ = self
                .chrome_view
                .evaluate_script(&format!("window.__onRustMessage({payload});"));
        }
    }

    pub fn handle_extension_command(
        &mut self,
        action: &str,
        path: Option<String>,
        name: Option<String>,
    ) {
        let ext_root = resolve_extensions_dir();
        let _ = std::fs::create_dir_all(&ext_root);
        match action {
            "enable" | "disable" => {
                self.settings.extensions_enabled = action == "enable";
                self.settings.save(&self.settings_path);
                if let Ok(mut c) = self.lite_cache.write() {
                    c.settings = self.settings.clone();
                }
            }
            "open_folder" => {
                #[cfg(windows)]
                let _ = std::process::Command::new("explorer")
                    .arg(&ext_root)
                    .spawn();
                #[cfg(not(windows))]
                let _ = std::process::Command::new("xdg-open")
                    .arg(&ext_root)
                    .spawn();
            }
            "import" => {
                if let Some(raw_path) = path {
                    let src = PathBuf::from(raw_path.trim().trim_matches('"'));
                    if src.is_dir() && src.join("manifest.json").is_file() {
                        let raw_name = src
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| String::from("extension"));
                        let safe_name = crate::downloader::state::sanitize_filename(&raw_name);
                        if safe_name.is_empty() || safe_name == "." || safe_name == ".." {
                            log::warn!("Rejected invalid extension import name: {raw_name}");
                            return;
                        }
                        let dst = ext_root.join(safe_name);
                        if dst == ext_root || !dst.starts_with(&ext_root) {
                            log::warn!("Rejected unsafe extension import destination: {}", dst.display());
                            return;
                        }
                        if let Err(err) = copy_dir_recursive(&src, &dst) {
                            log::warn!("Failed to import extension from {}: {err}", src.display());
                        }
                    } else {
                        log::warn!(
                            "Extension import rejected (missing manifest.json): {}",
                            src.display()
                        );
                    }
                }
            }
            "remove" => {
                if let Some(raw_name) = name {
                    let safe_name = crate::downloader::state::sanitize_filename(&raw_name);
                    if safe_name.is_empty() || safe_name == "." || safe_name == ".." {
                        log::warn!("Rejected invalid extension remove name: {raw_name}");
                        return;
                    }
                    let target = ext_root.join(&safe_name);
                    if target != ext_root && target.starts_with(&ext_root) && target.is_dir() {
                        let _ = std::fs::remove_dir_all(&target);
                    }
                }
            }
            _ => {}
        }
    }

    pub fn handle_downloads_updated(&mut self) {
        self.dl_active_count
            .store(self.download_manager.active_count(), Ordering::Relaxed);
        let views = self.download_manager.list_views();
        if let Some(dl_id) = self.bench_dl.as_ref().and_then(|b| b.dl_id) {
            if let Some(item) = views.iter().find(|v| v.id == dl_id) {
                if matches!(
                    item.status,
                    crate::downloader::state::DownloadStatus::Completed
                        | crate::downloader::state::DownloadStatus::Failed
                ) {
                    let ok = item.status == crate::downloader::state::DownloadStatus::Completed;
                    let tp = PathBuf::from(&item.target_path);
                    self.finish_bench_dl(ok, tp);
                    return;
                }
            }
        }
        if let Ok(json) = serde_json::to_string(&views) {
            let script =
                format!("if (window.__onDownloadsUpdate) window.__onDownloadsUpdate({json});");
            for tab in &self.tab_manager.tabs {
                if tab.url.starts_with("lite://downloads") {
                    if let Some(view) = &tab.view {
                        let _ = view.evaluate_script(&script);
                    }
                }
            }
        }
        self.sync_ui();
    }

    pub fn handle_bench_native_done(&mut self, ok: bool) {
        if let Some(tp) = self.bench_dl.as_ref().and_then(|b| b.native_target.clone()) {
            self.finish_bench_dl(ok, tp);
        }
    }

    fn finish_bench_dl(&mut self, ok: bool, target_path: PathBuf) {
        let Some(bench) = self.bench_dl.take() else {
            return;
        };
        let elapsed_ms = bench.started.elapsed().as_millis().max(1);
        let bytes = std::fs::metadata(&target_path)
            .map(|m| m.len())
            .unwrap_or(0);
        let mbps = (bytes as f64 / (1024.0 * 1024.0)) / (elapsed_ms as f64 / 1000.0);
        let sha = if ok && target_path.exists() {
            crate::downloader::state::compute_file_sha256(&target_path)
                .unwrap_or_else(|_| String::from("err"))
        } else {
            String::from("failed")
        };
        let cur_tree = memory_monitor::sample_process_tree(std::process::id());
        let peak_total = bench.peak_total_pws_mb.max(cur_tree.total_private_ws_mb);
        let peak_main = bench.peak_main_pws_mb.max(cur_tree.main_private_ws_mb);
        if let Ok(mut f) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&bench.out_log)
        {
            let _ = writeln!(
                f,
                "mode={},ok={},bytes={},elapsed_ms={},mbps={:.2},peak_total_pws={:.1},peak_main_pws={:.1},sha256={}",
                bench.mode, ok, bytes, elapsed_ms, mbps, peak_total, peak_main, sha
            );
        }
        let _ = std::fs::remove_file(&target_path);
        self.shutdown();
        std::process::exit(0);
    }

    fn handle_download_command(
        &mut self,
        action: &str,
        id: Option<u64>,
        url: Option<String>,
        sha256: Option<String>,
    ) {
        match action {
            "start" => {
                if let Some(u) = url {
                    let req = DownloadRequest {
                        url: u,
                        suggested_name: None,
                        mime_type: String::from("application/octet-stream"),
                        referrer: None,
                        cookies: None,
                        expected_sha256: sha256,
                        source_tab_id: None,
                    };
                    if let Err(err) = self.download_manager.enqueue_download(req, None) {
                        log::warn!("Manual download failed to enqueue: {err}");
                    }
                }
            }
            "pause" => {
                if let Some(dl_id) = id {
                    self.download_manager.pause(dl_id);
                }
            }
            "resume" => {
                if let Some(dl_id) = id {
                    self.download_manager.resume(dl_id);
                }
            }
            "cancel" => {
                if let Some(dl_id) = id {
                    self.download_manager.cancel(dl_id);
                }
            }
            "open_file" => {
                if let Some(dl_id) = id {
                    if let Err(e) = self.download_manager.open_file(dl_id) {
                        log::warn!("Open file failed: {e}");
                    }
                }
            }
            "open_folder" => {
                if let Some(dl_id) = id {
                    if let Err(e) = self.download_manager.open_folder(dl_id) {
                        log::warn!("Open folder failed: {e}");
                    }
                }
            }
            "verify_sha256" => {
                if let (Some(dl_id), Some(h)) = (id, sha256) {
                    self.download_manager.verify_sha256(dl_id, h);
                }
            }
            "refresh" => {
                self.handle_downloads_updated();
            }
            _ => {}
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
        if let Ok(mut c) = self.lite_cache.write() {
            c.bookmarks = self.bookmarks.clone();
        }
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
            tab.pinned = st.pinned;
            tab.no_sleep = st.pinned;
            tab.group = st.group.clone();
            tab.state = if tab.view.is_some() {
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
        self.download_manager.shutdown();
        if self.settings.clear_on_exit {
            self.history.clear();
            let _ = std::fs::remove_file(&self.history_path);
        }
        enforce_cache_cap(&self.cache_dir, self.settings.auto_cache_cap_mb);
        self.save_session_now();
        snapshot::cleanup_all_snapshots(&self.cache_dir);
    }

    pub fn save_session_now(&mut self) {
        let tabs: Vec<SavedTab> = self
            .tab_manager
            .tabs
            .iter()
            .filter(|t| !t.is_private)
            .map(|t| SavedTab {
                id: t.id,
                url: t.url.clone(),
                title: t.title.clone(),
                favicon: t.favicon.clone(),
                scroll_x: t.scroll_x,
                scroll_y: t.scroll_y,
                pinned: t.pinned,
                group: t.group.clone(),
            })
            .collect();

        let active_id = self
            .tab_manager
            .active()
            .filter(|t| !t.is_private)
            .map(|t| t.id);
        let session = SavedSession {
            version: SESSION_VERSION,
            active_id,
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
        if self.prewake_tab.map(|(pid, _)| pid) == Some(id) {
            self.prewake_tab = None;
        }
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
        webview2_ext::update_window_rounded_corners(&self.window);
        let logical = self
            .window
            .inner_size()
            .to_logical::<u32>(self.window.scale_factor());
        let total_chrome = if self.zen_mode {
            0
        } else {
            CHROME_HEIGHT + self.chrome_extra_h
        };
        if !self.zen_mode {
            let _ = self
                .chrome_view
                .set_bounds(chrome_rect_h(logical.width, total_chrome));
        }
        let content = content_rect_h(logical.width, logical.height, total_chrome);
        for tab in &self.tab_manager.tabs {
            if let Some(view) = &tab.view {
                let _ = view.set_bounds(content);
            }
        }
        if let Some(popup) = &self.dl_popup_view {
            let _ = popup.set_bounds(self.dl_popup_rect(self.dl_popup_height));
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
        let active_downloads = self.download_manager.active_count();
        self.dl_active_count
            .store(active_downloads, Ordering::Relaxed);
        let mut ui_tabs = self.tab_manager.ui_state();
        if active_downloads > 0 {
            for t in &mut ui_tabs {
                if self.download_manager.is_tab_active_download(t.id) {
                    t.no_sleep = true;
                }
            }
        }
        let mut bookmarks = Vec::with_capacity(self.bookmarks.len().min(10));
        for b in self.bookmarks.iter().take(10) {
            bookmarks.push((b.title.clone(), b.url.clone()));
        }
        let payload = RustToUi::SyncState {
            tabs: ui_tabs,
            active_url,
            active_blocked,
            active_whitelisted,
            active_bookmarked,
            performance_mode: self.settings.performance_mode,
            active_downloads,
            ui_lang: self.settings.ui_lang.clone(),
            bookmarks,
        };
        if let Ok(json) = serde_json::to_string(&payload) {
            let _ = self
                .chrome_view
                .evaluate_script(&format!("window.__onRustMessage({json});"));
        }
    }
}

const ERROR_PAGE_TITLE: &str = "Can't reach this page";

fn chrome_rect_h(width: u32, chrome_h: u32) -> Rect {
    Rect {
        position: Position::Logical(WryPos::new(0.0, 0.0)),
        size: Size::Logical(WrySize::new(width.max(1) as f64, chrome_h as f64)),
    }
}

fn chrome_rect(width: u32) -> Rect {
    chrome_rect_h(width, CHROME_HEIGHT)
}

fn content_rect_h(width: u32, height: u32, chrome_h: u32) -> Rect {
    let content_h = height.saturating_sub(chrome_h).max(1);
    Rect {
        position: Position::Logical(WryPos::new(0.0, chrome_h as f64)),
        size: Size::Logical(WrySize::new(width.max(1) as f64, content_h as f64)),
    }
}

fn resolve_data_root() -> PathBuf {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local_app_data).join("SiftTab");
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("SiftTab");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".local/share/SiftTab");
    }
    std::env::temp_dir().join("lite-browser")
}

fn resolve_user_data_dir() -> PathBuf {
    resolve_data_root().join("UserData")
}

fn resolve_downloads_dir() -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let p = PathBuf::from(profile).join("Downloads");
        if p.exists() || std::fs::create_dir_all(&p).is_ok() {
            return p;
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let p = PathBuf::from(home).join("Downloads");
        if p.exists() || std::fs::create_dir_all(&p).is_ok() {
            return p;
        }
    }
    resolve_data_root().join("Downloads")
}

fn resolve_extensions_dir() -> PathBuf {
    resolve_data_root().join("Extensions")
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let dst_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &dst_path)?;
        } else {
            std::fs::copy(entry.path(), dst_path)?;
        }
    }
    Ok(())
}

fn enforce_cache_cap(cache_dir: &Path, cap_mb: u64) {
    let cap_bytes = cap_mb.saturating_mul(1024 * 1024);
    let Ok(entries) = std::fs::read_dir(cache_dir) else {
        return;
    };
    let mut files: Vec<(PathBuf, u64, std::time::SystemTime)> = entries
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            if meta.is_file() {
                Some((
                    e.path(),
                    meta.len(),
                    meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                ))
            } else {
                None
            }
        })
        .collect();
    let mut total: u64 = files.iter().map(|(_, len, _)| *len).sum();
    if total <= cap_bytes {
        return;
    }
    files.sort_by_key(|(_, _, m)| *m);
    for (p, len, _) in files {
        if total <= cap_bytes {
            break;
        }
        if std::fs::remove_file(&p).is_ok() {
            total = total.saturating_sub(len);
        }
    }
}

fn build_chrome_html() -> String {
    let html = include_str!("../ui/index.html");
    let tokens = include_str!("../ui/tokens.css");
    let css = include_str!("../ui/style.css");
    let js = include_str!("../ui/app.js");
    let mut out = String::with_capacity(html.len() + tokens.len() + css.len() + js.len());
    let mut rest = html;
    for (marker, replacement) in [
        ("/*__TOKENS__*/", tokens),
        ("/*__STYLE__*/", css),
        ("/*__SCRIPT__*/", js),
    ] {
        if let Some(pos) = rest.find(marker) {
            out.push_str(&rest[..pos]);
            out.push_str(replacement);
            rest = &rest[pos + marker.len()..];
        }
    }
    out.push_str(rest);
    out
}

fn truncate_chars(s: &mut String, max_chars: usize) {
    if let Some((idx, _)) = s.char_indices().nth(max_chars) {
        s.truncate(idx);
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct FormField {
    k: String,
    v: String,
    c: bool,
}

fn sanitize_form_state_json(raw: &str) -> Option<String> {
    let mut fields: Vec<FormField> = serde_json::from_str(raw).ok()?;
    fields.truncate(60);
    serde_json::to_string(&fields).ok()
}

fn sanitize_settings(s: &mut Settings) {
    s.budget_mb = if s.budget_mb.is_finite() {
        s.budget_mb.clamp(200.0, 4096.0)
    } else {
        500.0
    };
    s.soft_limit_mb = if s.soft_limit_mb.is_finite() {
        s.soft_limit_mb.clamp(150.0, 3500.0)
    } else {
        420.0
    };
    s.hard_limit_mb = if s.hard_limit_mb.is_finite() {
        s.hard_limit_mb.clamp(200.0, 4000.0)
    } else {
        490.0
    };
    s.max_live = s.max_live.clamp(1, 10);
    s.max_suspended = s.max_suspended.clamp(0, 20);
    s.idle_suspend_secs = s.idle_suspend_secs.clamp(15, 3600);
    s.download_connections = s.download_connections.clamp(1, 8);
    s.max_concurrent_downloads = s.max_concurrent_downloads.clamp(1, 6);
    s.auto_cache_cap_mb = s.auto_cache_cap_mb.clamp(50, 4096);
    s.search_engine = pages::allowed_search_engine(&s.search_engine).to_string();
    s.ui_lang = pages::allowed_ui_lang(&s.ui_lang).to_string();
}

fn extract_origin_parts(url: &str) -> Option<(&'static str, &str)> {
    let trimmed = url.trim();
    let (scheme, rest) = if trimmed
        .get(..8)
        .is_some_and(|s| s.eq_ignore_ascii_case("https://"))
    {
        ("https", &trimmed[8..])
    } else if trimmed
        .get(..7)
        .is_some_and(|s| s.eq_ignore_ascii_case("http://"))
    {
        ("http", &trimmed[7..])
    } else {
        return None;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority
        .rsplit_once('@')
        .map(|(_, h)| h)
        .unwrap_or(authority);
    if host_port.is_empty() {
        return None;
    }
    Some((scheme, host_port))
}

fn extract_origin(url: &str) -> Option<(String, String)> {
    let (scheme, host_port) = extract_origin_parts(url)?;
    Some((scheme.to_string(), host_port.to_ascii_lowercase()))
}

fn duplicate_url_key(url: &str) -> String {
    let normalized_url = url.trim();
    let Some((scheme, rest)) = normalized_url.split_once("://") else {
        return normalized_url.to_string();
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let suffix = &rest[authority_end..];
    let normalized_authority = if let Some((userinfo, host)) = authority.rsplit_once('@') {
        format!("{userinfo}@{}", host.to_ascii_lowercase())
    } else {
        authority.to_ascii_lowercase()
    };
    format!("{}://{normalized_authority}{suffix}", scheme.to_ascii_lowercase())
}

fn is_page_meta_url_trusted(sender_uri: &str, reported_url: &str) -> bool {
    if sender_uri.eq_ignore_ascii_case("about:blank") {
        return reported_url.eq_ignore_ascii_case("about:blank");
    }
    let Some((sender_scheme, sender_host)) = extract_origin_parts(sender_uri) else {
        return false;
    };
    let Some((reported_scheme, reported_host)) = extract_origin_parts(reported_url) else {
        return false;
    };
    sender_scheme == reported_scheme && sender_host.eq_ignore_ascii_case(reported_host)
}

fn decode_base64_simple(input: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some((b - b'A') as u32),
            b'a'..=b'z' => Some((b - b'a' + 26) as u32),
            b'0'..=b'9' => Some((b - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        if chunk.len() < 4 {
            return None;
        }
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        let c = if chunk[2] == b'=' { 0 } else { val(chunk[2])? };
        let d = if chunk[3] == b'=' { 0 } else { val(chunk[3])? };
        let n = (a << 18) | (b << 12) | (c << 6) | d;
        out.push(((n >> 16) & 0xFF) as u8);
        if chunk[2] != b'=' {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if chunk[3] != b'=' {
            out.push((n & 0xFF) as u8);
        }
    }
    Some(out)
}

fn is_valid_hex_color(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(|c| c.is_ascii_hexdigit())
}

/// Rejects plaintext or malformed payloads so `vault.enc.json` can only store
/// an encrypted AES-256-GCM + PBKDF2-SHA256 envelope (`v=1`, base64 `salt`/`iv`/`ct`).
fn is_valid_encrypted_vault_blob(blob: &str) -> bool {
    if blob.len() > 2 * 1024 * 1024 {
        return false;
    }
    let Ok(val) = serde_json::from_str::<serde_json::Value>(blob) else {
        return false;
    };
    let Some(obj) = val.as_object() else {
        return false;
    };
    if obj.get("v").and_then(|v| v.as_u64()) != Some(1) {
        return false;
    }
    let allowed = ["v", "salt", "iv", "ct", "kdf", "iters", "enc", "sha256"];
    if obj.keys().any(|k| !allowed.contains(&k.as_str())) {
        return false;
    }
    let is_b64 = |key: &str, min_len: usize| -> bool {
        obj.get(key)
            .and_then(|v| v.as_str())
            .is_some_and(|s| {
                s.len() >= min_len
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
            })
    };
    is_b64("salt", 20) && is_b64("iv", 16) && is_b64("ct", 20)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_form_state_blocks_js_injection() {
        assert!(sanitize_form_state_json("[]; alert(1);//").is_none());
        let ok = sanitize_form_state_json(r#"[{"k":"q","v":"rust","c":false}]"#).unwrap();
        assert_eq!(ok, r#"[{"k":"q","v":"rust","c":false}]"#);
    }

    #[test]
    fn sanitize_settings_clamps_and_allowlists() {
        let mut s = Settings {
            budget_mb: f64::NAN,
            soft_limit_mb: 10.0,
            hard_limit_mb: 99999.0,
            max_live: 99,
            download_connections: 0,
            search_engine: String::from("';alert(1);//"),
            ui_lang: String::from("xx"),
            ..Settings::default()
        };
        sanitize_settings(&mut s);
        assert_eq!(s.budget_mb, 500.0);
        assert_eq!(s.soft_limit_mb, 150.0);
        assert_eq!(s.hard_limit_mb, 4000.0);
        assert_eq!(s.max_live, 10);
        assert_eq!(s.download_connections, 1);
        assert_eq!(s.search_engine, "duckduckgo");
        assert_eq!(s.ui_lang, "en");
    }

    #[test]
    fn page_meta_origin_check_blocks_spoofing() {
        assert!(is_page_meta_url_trusted(
            "https://example.com/a",
            "https://example.com/b"
        ));
        assert!(!is_page_meta_url_trusted(
            "https://evil.com/",
            "https://bank.com/"
        ));
        assert!(!is_page_meta_url_trusted(
            "https://evil.com/",
            "javascript:alert(1)"
        ));
    }

    #[test]
    fn anti_fingerprint_shield_is_present_and_skips_lite() {
        assert!(TAB_INIT_SCRIPT.contains("__siftAntiFp"));
        assert!(TAB_INIT_SCRIPT.contains("proto === \"lite:\""));
        assert!(TAB_INIT_SCRIPT.contains("0x9245"));
        assert!(TAB_INIT_SCRIPT.contains("0x9246"));
        assert!(TAB_INIT_SCRIPT.contains("hardwareConcurrency"));
        assert!(TAB_INIT_SCRIPT.contains("deviceMemory"));
        assert!(TAB_INIT_SCRIPT.contains("globalPrivacyControl"));
        assert!(TAB_INIT_SCRIPT.contains("getBattery"));
        assert!(TAB_INIT_SCRIPT.contains("getImageData"));
        assert!(TAB_INIT_SCRIPT.contains("toDataURL"));
        assert!(TAB_INIT_SCRIPT.contains("getChannelData"));
        assert!(TAB_INIT_SCRIPT.contains("touchedCanvas"));
    }

    #[test]
    fn encrypted_vault_rejects_plaintext_and_bad_envelopes() {
        // Plaintext array of passwords must be rejected
        assert!(!is_valid_encrypted_vault_blob(
            r#"[{"site":"github.com","user":"a","pass":"secret"}]"#
        ));
        // Object with unexpected plaintext key must be rejected
        assert!(!is_valid_encrypted_vault_blob(
            r#"{"v":1,"salt":"AAAAAAAAAAAAAAAAAAAAAAAA","iv":"AAAAAAAAAAAAAAAA","ct":"BBBBBBBBBBBBBBBBBBBBBBBB","pass":"leak"}"#
        ));
        // Missing iv or short salt must be rejected
        assert!(!is_valid_encrypted_vault_blob(
            r#"{"v":1,"salt":"AAAA","iv":"AAAAAAAAAAAAAAAA","ct":"BBBBBBBBBBBBBBBBBBBBBBBB"}"#
        ));
        // Wrong version or non-base64 chars must be rejected
        assert!(!is_valid_encrypted_vault_blob(
            r#"{"v":2,"salt":"AAAAAAAAAAAAAAAAAAAAAAAA","iv":"AAAAAAAAAAAAAAAA","ct":"BBBBBBBBBBBBBBBBBBBBBBBB"}"#
        ));
        assert!(!is_valid_encrypted_vault_blob(
            r#"{"v":1,"salt":"AAAAAAAAAAAAAAAAAAAA<sc>","iv":"AAAAAAAAAAAAAAAA","ct":"BBBBBBBBBBBBBBBBBBBBBBBB"}"#
        ));
        // Valid AES-256-GCM + PBKDF2-SHA256 envelope passes
        assert!(is_valid_encrypted_vault_blob(
            r#"{"v":1,"kdf":"PBKDF2-SHA256","iters":200000,"enc":"AES-256-GCM","salt":"AAAAAAAAAAAAAAAAAAAAAAAA","iv":"AAAAAAAAAAAAAAAA","ct":"BBBBBBBBBBBBBBBBBBBBBBBB"}"#
        ));
    }
}

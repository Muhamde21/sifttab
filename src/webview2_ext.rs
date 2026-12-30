#[cfg(windows)]
mod platform_win {
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static RAM_SAVER_ENABLED: AtomicBool = AtomicBool::new(false);

pub fn set_ram_saver_enabled(enabled: bool) {
    RAM_SAVER_ENABLED.store(enabled, Ordering::Relaxed);
}

use tao::event_loop::EventLoopProxy;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2Controller2, ICoreWebView2Deferral,
    ICoreWebView2DownloadStartingEventArgs, ICoreWebView2PermissionRequestedEventArgs,
    ICoreWebView2Profile3, ICoreWebView2Settings4,
    ICoreWebView2_13, ICoreWebView2_19, ICoreWebView2_2, ICoreWebView2_3, ICoreWebView2_4,
    ICoreWebView2_8, COREWEBVIEW2_COLOR, COREWEBVIEW2_DOWNLOAD_STATE,
    COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED, COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED,
    COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
    COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    COREWEBVIEW2_PERMISSION_KIND, COREWEBVIEW2_PERMISSION_KIND_CAMERA,
    COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ, COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION,
    COREWEBVIEW2_PERMISSION_KIND_MICROPHONE, COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS,
    COREWEBVIEW2_PERMISSION_STATE_ALLOW, COREWEBVIEW2_PERMISSION_STATE_DENY,
    COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BALANCED, COREWEBVIEW2_WEB_ERROR_STATUS,
    COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT,
    COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET, COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED,
    COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED,
    COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED, COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST,
};
use webview2_com::{
    take_pwstr, AcceleratorKeyPressedEventHandler, DownloadStartingEventHandler,
    GetCookiesCompletedHandler, IsDocumentPlayingAudioChangedEventHandler,
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
    PermissionRequestedEventHandler, SourceChangedEventHandler, StateChangedEventHandler,
    TrySuspendCompletedHandler, WebResourceRequestedEventHandler,
};
use windows_core::{w, Interface, HSTRING, PWSTR};
use wry::{WebView, WebViewExtWindows};

use crate::adblock::Adblocker;
use crate::app::UserEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryTarget {
    Low,
    Normal,
}

fn core_webview2(view: &WebView) -> Option<ICoreWebView2> {
    let controller = view.controller();
    unsafe { controller.CoreWebView2().ok() }
}

/// Sets WebView2 memory usage target level (requires ICoreWebView2_19).
/// Falls back cleanly with a warning on older WebView2 runtimes.
pub fn set_memory_target(view: &WebView, target: MemoryTarget) -> bool {
    let Some(core) = core_webview2(view) else {
        return false;
    };
    let Ok(wv19) = core.cast::<ICoreWebView2_19>() else {
        log::warn!(
            "ICoreWebView2_19 not supported by this WebView2 Runtime; skipping memory target"
        );
        return false;
    };
    let level = match target {
        MemoryTarget::Low => COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
        MemoryTarget::Normal => COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    unsafe {
        if let Err(err) = wv19.SetMemoryUsageTargetLevel(level) {
            log::warn!("SetMemoryUsageTargetLevel failed: {err}");
            return false;
        }
    }
    true
}

/// Calls `ICoreWebView2_3::TrySuspend` asynchronously and notifies the event loop.
/// Note: WebView2 requires `IsVisible == false` before `TrySuspend` can succeed.
pub fn try_suspend(view: &WebView, tab_id: u32, proxy: EventLoopProxy<UserEvent>) -> bool {
    let Some(core) = core_webview2(view) else {
        return false;
    };
    let Ok(wv3) = core.cast::<ICoreWebView2_3>() else {
        log::warn!("ICoreWebView2_3 not supported; falling back to hide-only for tab {tab_id}");
        return false;
    };

    let handler = TrySuspendCompletedHandler::create(Box::new(move |hr, is_successful| {
        let ok = hr.is_ok() && is_successful;
        if !ok {
            log::warn!("TrySuspend did not suspend tab {tab_id}: hr={hr:?}, ok={is_successful}");
        }
        let _ = proxy.send_event(UserEvent::SuspendResult { tab_id, ok });
        Ok(())
    }));

    unsafe {
        if let Err(err) = wv3.TrySuspend(&handler) {
            log::warn!("TrySuspend call failed for tab {tab_id}: {err}");
            return false;
        }
    }
    true
}

/// Calls `ICoreWebView2_3::Resume` on a suspended WebView.
pub fn resume(view: &WebView) -> bool {
    let Some(core) = core_webview2(view) else {
        return false;
    };
    let Ok(wv3) = core.cast::<ICoreWebView2_3>() else {
        return false;
    };
    unsafe {
        if let Err(err) = wv3.Resume() {
            log::warn!("Resume failed: {err}");
            return false;
        }
    }
    true
}

/// Registers an `IsDocumentPlayingAudioChanged` listener so audio-playing tabs
/// are protected from suspension (`no_sleep = true`).
pub fn attach_audio_listener(view: &WebView, tab_id: u32, proxy: EventLoopProxy<UserEvent>) {
    let Some(core) = core_webview2(view) else {
        return;
    };
    let Ok(wv8) = core.cast::<ICoreWebView2_8>() else {
        return;
    };

    let handler =
        IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |sender, _args| {
            let playing = sender
                .as_ref()
                .and_then(|s| s.cast::<ICoreWebView2_8>().ok())
                .and_then(|s8| {
                    let mut val = windows_core::BOOL(0);
                    unsafe {
                        s8.IsDocumentPlayingAudio(&mut val)
                            .ok()
                            .map(|()| val.as_bool())
                    }
                })
                .unwrap_or(false);
            let _ = proxy.send_event(UserEvent::AudioStateChanged { tab_id, playing });
            Ok(())
        }));

    let mut token = 0i64;
    unsafe {
        let _ = wv8.add_IsDocumentPlayingAudioChanged(&handler, &mut token);
    }
}

/// Attaches a `WebResourceRequested` filter to block ads/trackers via `Adblocker`.
pub fn attach_adblock_filter(
    view: &WebView,
    tab_id: u32,
    adblocker: Adblocker,
    proxy: EventLoopProxy<UserEvent>,
) {
    let Some(core) = core_webview2(view) else {
        return;
    };

    unsafe {
        let r1 = core
            .AddWebResourceRequestedFilter(w!("http://*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL);
        let r2 = core
            .AddWebResourceRequestedFilter(w!("https://*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL);
        if let Err(err) = r1.and(r2) {
            log::warn!("AddWebResourceRequestedFilter failed: {err}");
            return;
        }
    }

    let handler = WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
        if !*adblocker.enabled.borrow() {
            return Ok(());
        }
        let (Some(core), Some(args)) = (sender.as_ref(), args.as_ref()) else {
            return Ok(());
        };
        let Ok(req) = (unsafe { args.Request() }) else {
            return Ok(());
        };

        let mut uri_ptr = PWSTR::null();
        if unsafe { req.Uri(&mut uri_ptr) }.is_err() {
            return Ok(());
        }
        let url = take_pwstr(uri_ptr);

        let mut src_ptr = PWSTR::null();
        let source_url = if unsafe { core.Source(&mut src_ptr) }.is_ok() {
            take_pwstr(src_ptr)
        } else {
            String::new()
        };

        let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT(0);
        let _ = unsafe { args.ResourceContext(&mut ctx) };
        let req_type = match ctx {
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST => "xmlhttprequest",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "document",
            _ => "other",
        };

        let ram_saver_block = RAM_SAVER_ENABLED.load(Ordering::Relaxed)
            && matches!(
                ctx,
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA
                    | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE
                    | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT
            );

        if ram_saver_block || adblocker.should_block(&url, &source_url, req_type) {
            if let Ok(wv2) = core.cast::<ICoreWebView2_2>() {
                if let Ok(env) = unsafe { wv2.Environment() } {
                    if let Ok(resp) =
                        unsafe { env.CreateWebResourceResponse(None, 403, w!("Blocked"), w!("")) }
                    {
                        let _ = unsafe { args.SetResponse(&resp) };
                        let _ = proxy.send_event(UserEvent::AdBlocked { tab_id });
                    }
                }
            }
        }
        Ok(())
    }));

    let mut token = 0i64;
    unsafe {
        let _ = core.add_WebResourceRequested(&handler, &mut token);
    }
}

/// Returns the themed RGBA background color tuple for `wry::WebViewBuilder::with_background_color`.
pub fn theme_background_rgba(dark: bool) -> (u8, u8, u8, u8) {
    if dark {
        (22, 24, 29, 255)
    } else {
        (238, 241, 245, 255)
    }
}

/// Paints the Win32 parent window background brush to match the active theme so
/// any uncovered area during resize or child WebView swaps never flashes white.
pub fn set_window_background(window: &tao::window::Window, dark: bool) {
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::Foundation::{COLORREF, HWND};
    use windows::Win32::Graphics::Gdi::{
        CreateSolidBrush, DeleteObject, InvalidateRect, HBRUSH, HGDIOBJ,
    };
    use windows::Win32::UI::WindowsAndMessaging::{SetClassLongPtrW, GCLP_HBRBACKGROUND};

    let (r, g, b, _) = theme_background_rgba(dark);
    let colorref = COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16));
    let hwnd = HWND(window.hwnd() as *mut core::ffi::c_void);
    unsafe {
        let brush: HBRUSH = CreateSolidBrush(colorref);
        if !brush.is_invalid() {
            windows::Win32::Foundation::SetLastError(windows::Win32::Foundation::WIN32_ERROR(0));
            let prev = SetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND, brush.0 as isize);
            if prev != 0 {
                let _ = DeleteObject(HGDIOBJ(prev as *mut core::ffi::c_void));
            } else if windows::Win32::Foundation::GetLastError().0 != 0 {
                let _ = DeleteObject(HGDIOBJ(brush.0));
            }
            let _ = InvalidateRect(Some(hwnd), None, true);
        }
    }
}

/// Tints the native Windows 11 title bar (`DWMWA_CAPTION_COLOR`), outer window border
/// (`DWMWA_BORDER_COLOR`), and background erase brush to harmonize the ENTIRE OS window
/// frame with the user's wallpaper accent color (`#RRGGBB`). Zero extra crates/RAM.
/// Enables native Windows 11 rounded corners on frameless windows without the Windows 10 white rim.
pub fn configure_frameless_window(window: &tao::window::Window) {
    use tao::platform::windows::WindowExtWindows;
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut core::ffi::c_void,
            dw_attribute: u32,
            pv_attribute: *const core::ffi::c_void,
            cb_attribute: u32,
        ) -> i32;
    }
    let raw_hwnd = window.hwnd() as *mut core::ffi::c_void;
    let corner_round: u32 = 2; // DWMWCP_ROUND
    unsafe {
        let _ = DwmSetWindowAttribute(raw_hwnd, 33, &corner_round as *const _ as *const _, 4);
    }
    update_window_rounded_corners(window);
}

/// Applies DPI-aware rounded corners to the frameless window using `SetWindowRgn`
/// measured against the window's full bounding rect (`GetWindowRect`) so corners are
/// cleanly rounded on both Windows 10 and Windows 11 with no white outer rim.
/// Resets to square corners when maximized or fullscreen.
pub fn update_window_rounded_corners(window: &tao::window::Window) {
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn, HGDIOBJ};
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

    let hwnd = HWND(window.hwnd() as *mut core::ffi::c_void);
    if window.is_maximized() || window.fullscreen().is_some() {
        unsafe {
            let _ = SetWindowRgn(hwnd, None, true);
        }
        return;
    }

    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
        return;
    }
    let w = rect.right - rect.left;
    let h = rect.bottom - rect.top;
    if w <= 0 || h <= 0 {
        return;
    }
    let scale = window.scale_factor();
    let diameter = ((20.0 * scale).round() as i32).clamp(12, 36);
    // Inset 1px? No — use exact window bounds (with +1 on right/bottom per GDI exclusive edge rule).
    let rgn = unsafe { CreateRoundRectRgn(0, 0, w + 1, h + 1, diameter, diameter) };
    if !rgn.is_invalid() {
        let res = unsafe { SetWindowRgn(hwnd, Some(rgn), true) };
        if res == 0 {
            unsafe {
                let _ = DeleteObject(HGDIOBJ(rgn.0));
            }
        }
    }
}

pub fn set_window_accent_tint(window: &tao::window::Window, hex: Option<&str>, dark: bool) {
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::Foundation::{COLORREF, HWND};
    use windows::Win32::Graphics::Gdi::{
        CreateSolidBrush, DeleteObject, InvalidateRect, HBRUSH, HGDIOBJ,
    };
    use windows::Win32::UI::WindowsAndMessaging::{SetClassLongPtrW, GCLP_HBRBACKGROUND};

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut core::ffi::c_void,
            dw_attribute: u32,
            pv_attribute: *const core::ffi::c_void,
            cb_attribute: u32,
        ) -> i32;
    }

    let parse_hex = |s: &str| -> Option<(u8, u8, u8)> {
        if s.len() != 7 || !s.starts_with('#') {
            return None;
        }
        let r = u8::from_str_radix(&s[1..3], 16).ok()?;
        let g = u8::from_str_radix(&s[3..5], 16).ok()?;
        let b = u8::from_str_radix(&s[5..7], 16).ok()?;
        Some((r, g, b))
    };

    let (base_r, base_g, base_b, _) = theme_background_rgba(dark);
    let (cap_r, cap_g, cap_b, brd_r, brd_g, brd_b) = match hex.and_then(parse_hex) {
        Some((ar, ag, ab)) => {
            let mix = if dark { 0.24_f32 } else { 0.14_f32 };
            let lerp = |a: u8, b: u8, t: f32| ((a as f32) * (1.0 - t) + (b as f32) * t).round() as u8;
            (
                lerp(base_r, ar, mix),
                lerp(base_g, ag, mix),
                lerp(base_b, ab, mix),
                lerp(base_r, ar, 0.58),
                lerp(base_g, ag, 0.58),
                lerp(base_b, ab, 0.58),
            )
        }
        None => (base_r, base_g, base_b, base_r, base_g, base_b),
    };

    let caption_colorref: u32 =
        (cap_r as u32) | ((cap_g as u32) << 8) | ((cap_b as u32) << 16);
    let border_colorref: u32 =
        (brd_r as u32) | ((brd_g as u32) << 8) | ((brd_b as u32) << 16);
    let text_colorref: u32 = if dark { 0x00F6_F1EE } else { 0x0020_1B18 };
    let dark_flag: i32 = if dark { 1 } else { 0 };
    let raw_hwnd = window.hwnd() as *mut core::ffi::c_void;
    let hwnd = HWND(raw_hwnd);

    unsafe {
        // 20 = DWMWA_USE_IMMERSIVE_DARK_MODE, 33 = WINDOW_CORNER_PREFERENCE (2 = ROUND),
        // 34 = BORDER_COLOR, 35 = CAPTION_COLOR, 36 = TEXT_COLOR
        let corner_round: u32 = 2;
        let _ = DwmSetWindowAttribute(raw_hwnd, 33, &corner_round as *const _ as *const _, 4);
        let _ = DwmSetWindowAttribute(raw_hwnd, 20, &dark_flag as *const _ as *const _, 4);
        let _ = DwmSetWindowAttribute(raw_hwnd, 35, &caption_colorref as *const _ as *const _, 4);
        let _ = DwmSetWindowAttribute(raw_hwnd, 34, &border_colorref as *const _ as *const _, 4);
        let _ = DwmSetWindowAttribute(raw_hwnd, 36, &text_colorref as *const _ as *const _, 4);

        let brush: HBRUSH = CreateSolidBrush(COLORREF(caption_colorref));
        if !brush.is_invalid() {
            windows::Win32::Foundation::SetLastError(windows::Win32::Foundation::WIN32_ERROR(0));
            let prev = SetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND, brush.0 as isize);
            if prev != 0 {
                let _ = DeleteObject(HGDIOBJ(prev as *mut core::ffi::c_void));
            } else if windows::Win32::Foundation::GetLastError().0 != 0 {
                let _ = DeleteObject(HGDIOBJ(brush.0));
            }
            let _ = InvalidateRect(Some(hwnd), None, true);
        }
    }
}

/// Sets the WebView2 controller's default background color so uninitialized
/// or loading views never flash pure `#FFFFFF` white.
pub fn set_default_background(view: &WebView, dark: bool) {
    let controller = view.controller();
    let Ok(ctrl2) = controller.cast::<ICoreWebView2Controller2>() else {
        return;
    };
    let (r, g, b, a) = theme_background_rgba(dark);
    let color = COREWEBVIEW2_COLOR {
        A: a,
        R: r,
        G: g,
        B: b,
    };
    unsafe {
        let _ = ctrl2.SetDefaultBackgroundColor(color);
    }
}

/// Applies Step 10 `ICoreWebView2Settings` and `TrackingPrevention` (Balanced).
pub fn apply_webview_settings(view: &WebView) {
    let Some(core) = core_webview2(view) else {
        return;
    };
    if let Ok(settings) = unsafe { core.Settings() } {
        unsafe {
            let _ = settings.SetIsStatusBarEnabled(false);
            let _ = settings.SetAreHostObjectsAllowed(false);
            let _ = settings.SetIsBuiltInErrorPageEnabled(true);
            let _ = settings.SetAreDevToolsEnabled(cfg!(debug_assertions));
            let _ = settings.SetIsZoomControlEnabled(true);
        }
        if let Ok(s4) = settings.cast::<ICoreWebView2Settings4>() {
            unsafe {
                let _ = s4.SetIsGeneralAutofillEnabled(false);
                let _ = s4.SetIsPasswordAutosaveEnabled(false);
            }
        }
    }
    if let Ok(wv13) = core.cast::<ICoreWebView2_13>() {
        if let Ok(profile) = unsafe { wv13.Profile() } {
            if let Ok(p3) = profile.cast::<ICoreWebView2Profile3>() {
                unsafe {
                    let _ = p3.SetPreferredTrackingPreventionLevel(
                        COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BALANCED,
                    );
                }
            }
        }
    }
}

/// Returns the WebView2 Runtime browser version string if available.
pub fn browser_version(view: &WebView) -> Option<String> {
    let core = core_webview2(view)?;
    let wv2 = core.cast::<ICoreWebView2_2>().ok()?;
    let env = unsafe { wv2.Environment().ok()? };
    let mut ptr = PWSTR::null();
    unsafe { env.BrowserVersionString(&mut ptr).ok()? };
    Some(take_pwstr(ptr))
}

static NEXT_DEFERRAL_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static PENDING_DEFERRALS: RefCell<HashMap<u64, (ICoreWebView2DownloadStartingEventArgs, ICoreWebView2Deferral)>> =
        RefCell::new(HashMap::new());
}

/// Completes a deferred WebView2 `DownloadStarting` event on the UI thread.
/// When `cancel` is `true`, cancels WebView2's built-in download & suppresses its UI
/// so Lite's segmented downloader takes over. When `cancel` is `false`, WebView2
/// runs its native download natively as full fallback.
pub fn complete_download_deferral(deferral_id: u64, cancel: bool) {
    let entry = PENDING_DEFERRALS.with(|m| m.borrow_mut().remove(&deferral_id));
    let Some((args, deferral)) = entry else {
        return;
    };
    unsafe {
        if cancel {
            let _ = args.SetCancel(true);
            let _ = args.SetHandled(true);
        } else {
            let _ = args.SetCancel(false);
        }
        let _ = deferral.Complete();
    }
}

/// Intercepts `ICoreWebView2_4::DownloadStarting`, reads URL, suggested filename,
/// MIME type, referrer, and in-memory cookies via `CookieManager`, and defers
/// decision to Rust's segmented downloader (with clean fallback to WebView2).
pub fn attach_download_interceptor(view: &WebView, tab_id: u32, proxy: EventLoopProxy<UserEvent>) {
    let Some(core) = core_webview2(view) else {
        return;
    };
    let Ok(wv4) = core.cast::<ICoreWebView2_4>() else {
        return;
    };

    let handler = DownloadStartingEventHandler::create(Box::new(move |sender, args| {
        let (Some(core), Some(args)) = (sender.as_ref(), args.as_ref()) else {
            return Ok(());
        };
        let Ok(op) = (unsafe { args.DownloadOperation() }) else {
            return Ok(());
        };

        let mut uri_ptr = PWSTR::null();
        let url = if unsafe { op.Uri(&mut uri_ptr) }.is_ok() {
            take_pwstr(uri_ptr)
        } else {
            String::new()
        };

        // Non-http(s) URLs (e.g. blob:, data:) fall back immediately to native WebView2
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return Ok(());
        }

        let mut path_ptr = PWSTR::null();
        let suggested_name = if unsafe { args.ResultFilePath(&mut path_ptr) }.is_ok() {
            let full = take_pwstr(path_ptr);
            Path::new(&full)
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.to_string())
                .filter(|s| !s.is_empty())
        } else {
            None
        };

        let mut mime_ptr = PWSTR::null();
        let mime_type = if unsafe { op.MimeType(&mut mime_ptr) }.is_ok() {
            take_pwstr(mime_ptr)
        } else {
            String::from("application/octet-stream")
        };

        let mut src_ptr = PWSTR::null();
        let referrer = if unsafe { core.Source(&mut src_ptr) }.is_ok() {
            let s = take_pwstr(src_ptr);
            if s.starts_with("http://") || s.starts_with("https://") {
                Some(s)
            } else {
                None
            }
        } else {
            None
        };

        let Ok(deferral) = (unsafe { args.GetDeferral() }) else {
            return Ok(());
        };

        let deferral_id = NEXT_DEFERRAL_ID.fetch_add(1, Ordering::Relaxed);
        PENDING_DEFERRALS.with(|m| {
            m.borrow_mut().insert(deferral_id, (args.clone(), deferral));
        });

        let cookie_mgr_opt = core
            .cast::<ICoreWebView2_2>()
            .ok()
            .and_then(|wv2| unsafe { wv2.CookieManager().ok() });

        if let Some(cookie_mgr) = cookie_mgr_opt {
            let url_h = HSTRING::from(&url);
            let url_c = url.clone();
            let mime_c = mime_type.clone();
            let sug_c = suggested_name.clone();
            let ref_c = referrer.clone();
            let proxy_c = proxy.clone();

            let cookie_handler = GetCookiesCompletedHandler::create(Box::new(move |hr, list| {
                let mut pairs = Vec::new();
                if hr.is_ok() {
                    if let Some(list) = list.as_ref() {
                        let mut count = 0u32;
                        if unsafe { list.Count(&mut count) }.is_ok() {
                            for idx in 0..count {
                                if let Ok(c) = unsafe { list.GetValueAtIndex(idx) } {
                                    let mut n_ptr = PWSTR::null();
                                    let mut v_ptr = PWSTR::null();
                                    if unsafe { c.Name(&mut n_ptr) }.is_ok()
                                        && unsafe { c.Value(&mut v_ptr) }.is_ok()
                                    {
                                        let n = take_pwstr(n_ptr);
                                        let v = take_pwstr(v_ptr);
                                        if !n.is_empty() {
                                            pairs.push(format!("{n}={v}"));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                let cookies = if pairs.is_empty() {
                    None
                } else {
                    Some(pairs.join("; "))
                };
                if proxy_c
                    .send_event(UserEvent::DownloadRequested {
                        tab_id,
                        deferral_id,
                        url: url_c.clone(),
                        suggested_name: sug_c.clone(),
                        mime_type: mime_c.clone(),
                        referrer: ref_c.clone(),
                        cookies,
                    })
                    .is_err()
                {
                    complete_download_deferral(deferral_id, false);
                }
                Ok(())
            }));

            if unsafe { cookie_mgr.GetCookies(&url_h, &cookie_handler) }.is_err()
                && proxy
                    .send_event(UserEvent::DownloadRequested {
                        tab_id,
                        deferral_id,
                        url,
                        suggested_name,
                        mime_type,
                        referrer,
                        cookies: None,
                    })
                    .is_err()
            {
                complete_download_deferral(deferral_id, false);
            }
        } else if proxy
            .send_event(UserEvent::DownloadRequested {
                tab_id,
                deferral_id,
                url,
                suggested_name,
                mime_type,
                referrer,
                cookies: None,
            })
            .is_err()
        {
            complete_download_deferral(deferral_id, false);
        }

        Ok(())
    }));

    let mut token = 0i64;
    unsafe {
        let _ = wv4.add_DownloadStarting(&handler, &mut token);
    }
}

/// Benchmark-only hook allowing native WebView2 download to save directly to `target_file`
/// and report completion via `UserEvent::BenchNativeDone`.
pub fn attach_native_download_bench(
    view: &WebView,
    target_file: PathBuf,
    proxy: EventLoopProxy<UserEvent>,
) {
    let Some(core) = core_webview2(view) else {
        return;
    };
    let Ok(wv4) = core.cast::<ICoreWebView2_4>() else {
        return;
    };

    let handler = DownloadStartingEventHandler::create(Box::new(move |_sender, args| {
        let Some(args) = args.as_ref() else {
            return Ok(());
        };
        let Ok(op) = (unsafe { args.DownloadOperation() }) else {
            return Ok(());
        };
        if let Some(parent) = target_file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let target_h = HSTRING::from(target_file.to_string_lossy().as_ref());
        unsafe {
            let _ = args.SetResultFilePath(&target_h);
            let _ = args.SetHandled(true);
            let _ = args.SetCancel(false);
        }

        let op_c = op.clone();
        let proxy_c = proxy.clone();
        let state_handler = StateChangedEventHandler::create(Box::new(move |_s, _a| {
            let mut st = COREWEBVIEW2_DOWNLOAD_STATE(0);
            if unsafe { op_c.State(&mut st) }.is_ok() {
                if st == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
                    let _ = proxy_c.send_event(UserEvent::BenchNativeDone { ok: true });
                } else if st == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED {
                    let _ = proxy_c.send_event(UserEvent::BenchNativeDone { ok: false });
                }
            }
            Ok(())
        }));
        let mut st_tok = 0i64;
        unsafe {
            let _ = op.add_StateChanged(&state_handler, &mut st_tok);
        }
        Ok(())
    }));
    let mut token = 0i64;
    unsafe {
        let _ = wv4.add_DownloadStarting(&handler, &mut token);
    }
}

/// Blocks navigation to unsafe schemes (`file:`, `vbscript:`, `ms-msdt:`, etc.) inside web pages.
pub fn attach_navigation_guard(view: &WebView) {
    let Some(core) = core_webview2(view) else {
        return;
    };
    let handler = NavigationStartingEventHandler::create(Box::new(move |_sender, args| {
        let Some(args) = args.as_ref() else {
            return Ok(());
        };
        let mut uri_ptr = PWSTR::null();
        if unsafe { args.Uri(&mut uri_ptr) }.is_ok() {
            let uri = take_pwstr(uri_ptr);
            if !crate::ipc::is_safe_navigation_url(&uri) {
                log::warn!("Blocked unsafe navigation to: {uri}");
                let _ = unsafe { args.SetCancel(true) };
            }
        }
        Ok(())
    }));
    let mut token = 0i64;
    unsafe {
        let _ = core.add_NavigationStarting(&handler, &mut token);
    }
}

fn web_error_status_message(status: COREWEBVIEW2_WEB_ERROR_STATUS) -> &'static str {
    if status == COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED {
        "The server's DNS address could not be found."
    } else if status == COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT {
        "Could not connect to the server (connection refused or unreachable)."
    } else if status == COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT {
        "The connection timed out before the server responded."
    } else if status == COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET {
        "The connection was reset by the server."
    } else if status == COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED {
        "You appear to be offline or disconnected from the network."
    } else {
        "This page failed to load."
    }
}

/// Syncs `tab.url` on native `SourceChanged` (Back/Forward, redirects, `pushState`)
/// and replaces failed HTTP(S) navigations with `lite://error` instead of `about:blank`.
pub fn attach_navigation_events(view: &WebView, tab_id: u32, proxy: EventLoopProxy<UserEvent>) {
    let Some(core) = core_webview2(view) else {
        return;
    };

    let src_proxy = proxy;
    let source_handler = SourceChangedEventHandler::create(Box::new(move |sender, _args| {
        let Some(core) = sender.as_ref() else {
            return Ok(());
        };
        let mut uri_ptr = PWSTR::null();
        if unsafe { core.Source(&mut uri_ptr) }.is_ok() {
            let uri = take_pwstr(uri_ptr);
            if !crate::ipc::is_ephemeral_or_error_url(&uri) {
                let _ = src_proxy.send_event(UserEvent::PageMessage {
                    tab_id,
                    sender_uri: uri.clone(),
                    msg: crate::ipc::PageToRust::PageMeta {
                        title: String::new(),
                        url: uri,
                        favicon: None,
                    },
                });
            }
        }
        Ok(())
    }));
    let mut src_tok = 0i64;
    unsafe {
        let _ = core.add_SourceChanged(&source_handler, &mut src_tok);
    }

    let nav_handler = NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
        let (Some(core), Some(args)) = (sender.as_ref(), args.as_ref()) else {
            return Ok(());
        };
        let mut ok = windows_core::BOOL(1);
        if unsafe { args.IsSuccess(&mut ok) }.is_err() || ok.as_bool() {
            return Ok(());
        }
        let mut status = COREWEBVIEW2_WEB_ERROR_STATUS(0);
        let _ = unsafe { args.WebErrorStatus(&mut status) };
        if status == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
            return Ok(());
        }
        let mut uri_ptr = PWSTR::null();
        if unsafe { core.Source(&mut uri_ptr) }.is_ok() {
            let uri = take_pwstr(uri_ptr);
            if !crate::ipc::is_ephemeral_or_error_url(&uri)
                && crate::ipc::is_allowed_external_new_tab(&uri)
            {
                let err_url =
                    crate::ipc::build_error_page_url(&uri, web_error_status_message(status));
                let err_h = HSTRING::from(err_url);
                let _ = unsafe { core.Navigate(&err_h) };
            }
        }
        Ok(())
    }));
    let mut nav_tok = 0i64;
    unsafe {
        let _ = core.add_NavigationCompleted(&nav_handler, &mut nav_tok);
    }
}

struct PendingPermission {
    args: ICoreWebView2PermissionRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
}

thread_local! {
    static PENDING_PERMISSIONS: RefCell<HashMap<u64, PendingPermission>> = RefCell::new(HashMap::new());
}
static NEXT_PERMISSION_ID: AtomicU64 = AtomicU64::new(1);

fn permission_kind_label(kind: COREWEBVIEW2_PERMISSION_KIND) -> &'static str {
    if kind == COREWEBVIEW2_PERMISSION_KIND_MICROPHONE {
        "Microphone"
    } else if kind == COREWEBVIEW2_PERMISSION_KIND_CAMERA {
        "Camera"
    } else if kind == COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION {
        "Location"
    } else if kind == COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS {
        "Notifications"
    } else if kind == COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ {
        "Clipboard"
    } else {
        "Device Permission"
    }
}

/// Intercepts WebView2 `PermissionRequested` events and defers them until the user decides in UI.
pub fn attach_permission_handler(
    view: &WebView,
    tab_id: u32,
    proxy: EventLoopProxy<UserEvent>,
) {
    let Some(core) = core_webview2(view) else {
        return;
    };
    let handler = PermissionRequestedEventHandler::create(Box::new(move |_sender, args| {
        let Some(args) = args.as_ref() else {
            return Ok(());
        };
        let mut uri_ptr = PWSTR::null();
        let origin = if unsafe { args.Uri(&mut uri_ptr) }.is_ok() {
            take_pwstr(uri_ptr)
        } else {
            String::from("Unknown site")
        };
        let mut kind = COREWEBVIEW2_PERMISSION_KIND(0);
        let _ = unsafe { args.PermissionKind(&mut kind) };
        let kind_label = permission_kind_label(kind).to_string();

        let Ok(deferral) = (unsafe { args.GetDeferral() }) else {
            let _ = unsafe { args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY) };
            return Ok(());
        };
        let perm_id = NEXT_PERMISSION_ID.fetch_add(1, Ordering::Relaxed);
        PENDING_PERMISSIONS.with(|m| {
            m.borrow_mut().insert(
                perm_id,
                PendingPermission {
                    args: args.clone(),
                    deferral,
                },
            );
        });
        if proxy
            .send_event(UserEvent::PermissionRequested {
                id: perm_id,
                tab_id,
                origin,
                kind: kind_label,
            })
            .is_err()
        {
            complete_permission_deferral(perm_id, false);
        }
        Ok(())
    }));
    let mut token = 0i64;
    unsafe {
        let _ = core.add_PermissionRequested(&handler, &mut token);
    }
}

/// Prints the active WebView2 page to PDF (`ICoreWebView2_7::PrintToPdf`) with zero extra crates.
pub fn print_page_to_pdf(view: &WebView, out_path: &Path) -> bool {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_7;
    let Some(core) = core_webview2(view) else {
        return false;
    };
    let Ok(wv7) = core.cast::<ICoreWebView2_7>() else {
        return false;
    };
    if let Some(parent) = out_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let path_h = HSTRING::from(out_path.to_string_lossy().as_ref());
    let handler = webview2_com::PrintToPdfCompletedHandler::create(Box::new(|err, ok| {
        if err.is_ok() && ok {
            log::info!("Saved page PDF successfully");
        } else {
            log::warn!("PrintToPdf failed");
        }
        Ok(())
    }));
    unsafe { wv7.PrintToPdf(&path_h, None, &handler).is_ok() }
}

/// Intercepts WebView2 native accelerator keys (`Ctrl+J`, `Ctrl+K`, `Ctrl+Shift+N`) so WebView2's
/// built-in downloads/shortcuts never hijack SiftTab's own UI.
pub fn attach_accelerator_guard(view: &WebView, tab_id: u32, proxy: EventLoopProxy<UserEvent>) {
    #[link(name = "user32")]
    extern "system" {
        fn GetKeyState(n_virt_key: i32) -> i16;
    }
    let controller = view.controller();
    let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_sender, args| {
        let Some(args) = args.as_ref() else {
            return Ok(());
        };
        let mut kind = COREWEBVIEW2_KEY_EVENT_KIND(0);
        if unsafe { args.KeyEventKind(&mut kind) }.is_err() {
            return Ok(());
        }
        if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
            && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
        {
            return Ok(());
        }
        let mut vk = 0u32;
        if unsafe { args.VirtualKey(&mut vk) }.is_err() {
            return Ok(());
        }
        let ctrl = unsafe { GetKeyState(0x11) } < 0;
        let shift = unsafe { GetKeyState(0x10) } < 0;
        let action = if vk == 0x7A {
            Some("fullscreen") // F11
        } else if vk == 0x7B {
            Some("devtools") // F12
        } else if ctrl {
            match (vk, shift) {
                (0x4A, false) => Some("downloads"),      // Ctrl+J
                (0x4B, false) => Some("quick_switcher"), // Ctrl+K
                (0x4E, true) => Some("new_private_tab"), // Ctrl+Shift+N
                (0x42, true) => Some("bookmarks_bar"),   // Ctrl+Shift+B
                _ => None,
            }
        } else {
            None
        };
        if let Some(act) = action {
            unsafe {
                let _ = args.SetHandled(true);
            }
            let _ = proxy.send_event(UserEvent::PageMessage {
                tab_id,
                sender_uri: String::from("lite://accel"),
                msg: crate::ipc::PageToRust::Shortcut {
                    action: String::from(act),
                    num: None,
                },
            });
        }
        Ok(())
    }));
    let mut token = 0i64;
    unsafe {
        let _ = controller.add_AcceleratorKeyPressed(&handler, &mut token);
    }
}

/// Mutes or unmutes audio playback for a WebView2 tab (`ICoreWebView2_8::SetIsMuted`).
pub fn set_muted(view: &WebView, muted: bool) -> bool {
    let Some(core) = core_webview2(view) else {
        return false;
    };
    let Ok(wv8) = core.cast::<ICoreWebView2_8>() else {
        return false;
    };
    unsafe { wv8.SetIsMuted(muted).is_ok() }
}

/// Opens WebView2's native DevTools window (`F12`).
pub fn open_devtools(view: &WebView) {
    if let Some(core) = core_webview2(view) {
        let _ = unsafe { core.OpenDevToolsWindow() };
    }
}

/// Resolves a deferred `PermissionRequested` prompt on the STA UI thread.
pub fn complete_permission_deferral(perm_id: u64, allow: bool) {
    let pending = PENDING_PERMISSIONS.with(|m| m.borrow_mut().remove(&perm_id));
    if let Some(p) = pending {
        let state = if allow {
            COREWEBVIEW2_PERMISSION_STATE_ALLOW
        } else {
            COREWEBVIEW2_PERMISSION_STATE_DENY
        };
        unsafe {
            let _ = p.args.SetState(state);
            let _ = p.deferral.Complete();
        }
    }
}

}
#[cfg(windows)]
pub use platform_win::*;

#[cfg(not(windows))]
mod platform_linux {
    use std::path::{Path, PathBuf};

    use tao::event_loop::EventLoopProxy;
    use wry::WebView;

    use crate::adblock::Adblocker;
    use crate::app::UserEvent;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MemoryTarget {
        Low,
        Normal,
    }

    pub fn set_memory_target(_view: &WebView, _target: MemoryTarget) -> bool {
        false
    }

    pub fn try_suspend(_view: &WebView, _tab_id: u32, _proxy: EventLoopProxy<UserEvent>) -> bool {
        false
    }

    pub fn resume(_view: &WebView) -> bool {
        false
    }

    pub fn attach_audio_listener(_view: &WebView, _tab_id: u32, _proxy: EventLoopProxy<UserEvent>) {}

    pub fn attach_adblock_filter(
        _view: &WebView,
        _tab_id: u32,
        _adblocker: Adblocker,
        _proxy: EventLoopProxy<UserEvent>,
    ) {
    }

    pub fn theme_background_rgba(dark: bool) -> (u8, u8, u8, u8) {
        if dark {
            (20, 22, 26, 255)
        } else {
            (248, 249, 251, 255)
        }
    }

    pub fn set_window_background(_window: &tao::window::Window, _dark: bool) {}

    pub fn configure_frameless_window(window: &tao::window::Window) {
        update_window_rounded_corners(window);
    }

    #[cfg(target_os = "linux")]
    pub fn update_window_rounded_corners(window: &tao::window::Window) {
        use core::ffi::{c_int, c_ulong, c_void};
        use tao::rwh_06::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};

        #[repr(C)]
        #[derive(Clone, Copy)]
        struct XRectangle {
            x: i16,
            y: i16,
            width: u16,
            height: u16,
        }

        #[link(name = "Xext")]
        extern "C" {
            fn XShapeCombineRectangles(
                dpy: *mut c_void,
                dest: c_ulong,
                dest_kind: c_int,
                x_off: c_int,
                y_off: c_int,
                rects: *const XRectangle,
                n_rects: c_int,
                op: c_int,
                ordering: c_int,
            );
        }
        #[link(name = "X11")]
        extern "C" {
            fn XFlush(dpy: *mut c_void) -> c_int;
        }

        let Ok(dh) = window.display_handle() else {
            return;
        };
        let Ok(wh) = window.window_handle() else {
            return;
        };
        let (RawDisplayHandle::Xlib(dpy_h), RawWindowHandle::Xlib(win_h)) =
            (dh.as_raw(), wh.as_raw())
        else {
            return;
        };
        let Some(dpy) = dpy_h.display else {
            return;
        };

        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        let w = size.width.min(u16::MAX as u32) as i32;
        let h = size.height.min(u16::MAX as u32) as i32;

        let mut rects: Vec<XRectangle> = Vec::new();
        if window.is_maximized() || window.fullscreen().is_some() {
            rects.push(XRectangle {
                x: 0,
                y: 0,
                width: w as u16,
                height: h as u16,
            });
        } else {
            let scale = window.scale_factor();
            let r = ((10.0 * scale).round() as i32).clamp(6, 18).min(w / 2).min(h / 2);
            let rf = r as f64;
            for row in 0..r {
                let dy = rf - (row as f64 + 0.5);
                let dx = (rf - (rf * rf - dy * dy).max(0.0).sqrt()).round() as i32;
                let rw = (w - dx * 2).max(0) as u16;
                if rw > 0 {
                    rects.push(XRectangle {
                        x: dx as i16,
                        y: row as i16,
                        width: rw,
                        height: 1,
                    });
                }
            }
            if h > r * 2 {
                rects.push(XRectangle {
                    x: 0,
                    y: r as i16,
                    width: w as u16,
                    height: (h - r * 2) as u16,
                });
            }
            for i in 0..r {
                let row = h - r + i;
                let dy = i as f64 + 0.5;
                let dx = (rf - (rf * rf - dy * dy).max(0.0).sqrt()).round() as i32;
                let rw = (w - dx * 2).max(0) as u16;
                if rw > 0 {
                    rects.push(XRectangle {
                        x: dx as i16,
                        y: row as i16,
                        width: rw,
                        height: 1,
                    });
                }
            }
        }

        // ShapeBounding = 0, ShapeSet = 0, YXBanded = 3
        unsafe {
            XShapeCombineRectangles(
                dpy.as_ptr(),
                win_h.window,
                0,
                0,
                0,
                rects.as_ptr(),
                rects.len() as c_int,
                0,
                3,
            );
            let _ = XFlush(dpy.as_ptr());
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub fn update_window_rounded_corners(_window: &tao::window::Window) {}

    pub fn set_window_accent_tint(_window: &tao::window::Window, _hex: Option<&str>, _dark: bool) {}

    pub fn set_default_background(_view: &WebView, _dark: bool) {}

    pub fn apply_webview_settings(_view: &WebView) {}

    pub fn browser_version(_view: &WebView) -> Option<String> {
        Some(String::from("WebKitGTK (Linux)"))
    }

    pub fn complete_download_deferral(_deferral_id: u64, _cancel: bool) {}

    pub fn attach_download_interceptor(
        _view: &WebView,
        _tab_id: u32,
        _proxy: EventLoopProxy<UserEvent>,
    ) {
    }

    pub fn attach_native_download_bench(
        _view: &WebView,
        _target_file: PathBuf,
        _proxy: EventLoopProxy<UserEvent>,
    ) {
    }

    pub fn attach_navigation_guard(_view: &WebView) {}

    pub fn attach_navigation_events(
        _view: &WebView,
        _tab_id: u32,
        _proxy: EventLoopProxy<UserEvent>,
    ) {
    }

    pub fn attach_permission_handler(
        _view: &WebView,
        _tab_id: u32,
        _proxy: EventLoopProxy<UserEvent>,
    ) {
    }

    pub fn print_page_to_pdf(view: &WebView, _out_path: &Path) -> bool {
        // WebKitGTK exposes printing/Save-as-PDF through the native print dialog.
        view.evaluate_script("window.print();").is_ok()
    }

    pub fn complete_permission_deferral(_perm_id: u64, _allow: bool) {}

    pub fn set_ram_saver_enabled(_enabled: bool) {}

    pub fn set_muted(view: &WebView, muted: bool) -> bool {
        let m = if muted { "true" } else { "false" };
        let js = format!(
            "(function(){{try{{window.__siftMuted={m};document.querySelectorAll('video,audio').forEach(el=>{{el.muted={m};}});if({m}&&!window.__siftMuteObs){{window.__siftMuteObs=new MutationObserver(()=>{{if(window.__siftMuted)document.querySelectorAll('video,audio').forEach(el=>{{if(!el.muted)el.muted=true;}});}});window.__siftMuteObs.observe(document.documentElement||document.body,{{childList:true,subtree:true}});}}}}catch(_){{}}}})();"
        );
        view.evaluate_script(&js).is_ok()
    }

    pub fn open_devtools(_view: &WebView) {}

    pub fn attach_accelerator_guard(
        _view: &WebView,
        _tab_id: u32,
        _proxy: EventLoopProxy<UserEvent>,
    ) {
    }
}

#[cfg(not(windows))]
pub use platform_linux::*;
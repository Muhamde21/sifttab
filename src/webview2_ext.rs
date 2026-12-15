use tao::event_loop::EventLoopProxy;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2Controller2, ICoreWebView2Profile3, ICoreWebView2Settings4,
    ICoreWebView2_13, ICoreWebView2_19, ICoreWebView2_2, ICoreWebView2_3, ICoreWebView2_8,
    COREWEBVIEW2_COLOR, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BALANCED,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST,
};
use webview2_com::{
    take_pwstr, IsDocumentPlayingAudioChangedEventHandler, NavigationStartingEventHandler,
    TrySuspendCompletedHandler, WebResourceRequestedEventHandler,
};
use windows_core::{w, Interface, PWSTR};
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

        if adblocker.should_block(&url, &source_url, req_type) {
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
            let prev = SetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND, brush.0 as isize);
            if prev != 0 {
                let _ = DeleteObject(HGDIOBJ(prev as *mut core::ffi::c_void));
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

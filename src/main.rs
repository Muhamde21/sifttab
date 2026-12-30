#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod adblock;
mod app;
mod downloader;
mod ipc;
mod memory_monitor;
mod pages;
mod session;
mod settings;
mod snapshot;
mod storage;
mod tab;
mod tab_manager;
mod updater;
mod webview2_ext;

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
#[cfg(windows)]
use windows::core::HSTRING;
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

use crate::app::{App, UserEvent};

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let mut path = if cfg!(windows) {
            std::env::var("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|_| std::env::temp_dir())
        } else {
            std::env::var("XDG_DATA_HOME")
                .map(PathBuf::from)
                .or_else(|_| std::env::var("HOME").map(|h| PathBuf::from(h).join(".local/share")))
                .unwrap_or_else(|_| std::env::temp_dir())
        };
        path.push("SiftTab");
        let _ = fs::create_dir_all(&path);
        path.push("crash.log");

        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
            let _ = writeln!(file, "[{ts}] PANIC: {info}");
        }
    }));
}

#[cfg(windows)]
fn show_error_dialog(title: &str, message: &str) {
    let t = HSTRING::from(title);
    let m = HSTRING::from(message);
    unsafe {
        let _ = MessageBoxW(None, &m, &t, MB_OK | MB_ICONERROR);
    }
}

#[cfg(not(windows))]
fn show_error_dialog(title: &str, message: &str) {
    eprintln!("{title}: {message}");
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // wry 0.50's build_as_child(&window) requires an X11 handle on Linux.
    // Default to X11 (XWayland) when DISPLAY is available so Wayland works out of the box.
    #[cfg(target_os = "linux")]
    if std::env::var_os("GDK_BACKEND").is_none() && std::env::var_os("DISPLAY").is_some() {
        std::env::set_var("GDK_BACKEND", "x11");
    }

    install_panic_hook();
    updater::cleanup_old_binary();
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let builder = WindowBuilder::new()
        .with_title("SiftTab")
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(1280.0, 820.0))
        .with_min_inner_size(LogicalSize::new(520.0, 360.0));
    #[cfg(windows)]
    let builder = {
        use tao::platform::windows::WindowBuilderExtWindows;
        builder.with_undecorated_shadow(false)
    };
    let window = builder.build(&event_loop)?;

    let mut app = match App::new(window, proxy) {
        Ok(a) => a,
        Err(err) => {
            log::error!("App::new failed: {err}");
            #[cfg(windows)]
            show_error_dialog(
                "SiftTab — WebView2 Error",
                &format!(
                    "Failed to initialize WebView2 Runtime:\n{err}\n\nPlease install Microsoft Edge WebView2 Runtime (Evergreen):\nhttps://developer.microsoft.com/en-us/microsoft-edge/webview2/"
                ),
            );
            #[cfg(not(windows))]
            show_error_dialog(
                "SiftTab — WebKitGTK Error",
                &format!(
                    "Failed to initialize WebKitGTK:\n{err}\n\nEnsure WebKitGTK 4.1 and GTK 3 are installed and a graphical display (DISPLAY or WAYLAND_DISPLAY) is available.\nOn Ubuntu/Debian: sudo apt install libwebkit2gtk-4.1-0 libgtk-3-0\nOn Fedora: sudo dnf install webkit2gtk4.1 gtk3"
                ),
            );
            return Err(err.into());
        }
    };
    app.apply_cli_args();
    if app.settings.update_check_enabled {
        let upd_proxy = event_loop.create_proxy();
        updater::spawn_startup_check(env!("CARGO_PKG_VERSION"), move |info| {
            let _ = upd_proxy.send_event(UserEvent::UpdateFound {
                version: info.version,
                url: info.html_url,
            });
        });
    }

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                app.shutdown();
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                app.resize();
            }
            Event::UserEvent(user_event) => match user_event {
                UserEvent::UiMessage(msg) => app.handle_ui_message(msg),
                UserEvent::PageMessage {
                    tab_id,
                    sender_uri,
                    msg,
                } => app.handle_page_message(tab_id, &sender_uri, msg),
                UserEvent::OpenNewTab(url) => {
                    let _ = app.create_tab(Some(url), true);
                }
                UserEvent::MemorySnapshot(report) => {
                    app.handle_memory_snapshot(report);
                }
                UserEvent::SuspendResult { tab_id, ok } => {
                    app.handle_suspend_result(tab_id, ok);
                }
                UserEvent::AudioStateChanged { tab_id, playing } => {
                    app.handle_audio_changed(tab_id, playing);
                }
                UserEvent::AdBlocked { tab_id } => {
                    app.handle_ad_blocked(tab_id);
                }
                UserEvent::AdblockListsUpdated => {
                    app.adblocker.reload_from_disk();
                }
                UserEvent::DownloadRequested {
                    tab_id,
                    deferral_id,
                    url,
                    suggested_name,
                    mime_type,
                    referrer,
                    cookies,
                } => {
                    app.handle_download_requested(
                        tab_id,
                        deferral_id,
                        url,
                        suggested_name,
                        mime_type,
                        referrer,
                        cookies,
                    );
                }
                UserEvent::DownloadProbeFinished {
                    tab_id,
                    deferral_id,
                    url,
                    suggested_name,
                    mime_type,
                    referrer,
                    cookies,
                    probe_result,
                } => {
                    app.handle_download_probe_finished(
                        tab_id,
                        deferral_id,
                        url,
                        suggested_name,
                        mime_type,
                        referrer,
                        cookies,
                        probe_result,
                    );
                }
                UserEvent::DownloadsUpdated => {
                    app.handle_downloads_updated();
                }
                UserEvent::BenchNativeDone { ok } => {
                    app.handle_bench_native_done(ok);
                }
                UserEvent::FinishSleep(tab_id) => {
                    app.finalize_sleep_tab(tab_id);
                }
                UserEvent::PermissionRequested {
                    id,
                    tab_id,
                    origin,
                    kind,
                } => {
                    app.handle_permission_requested(id, tab_id, origin, kind);
                }
                UserEvent::UpdateFound { version, url } => {
                    app.handle_update_found(version, url);
                }
                UserEvent::UpdateFinished(res) => match res {
                    Ok(()) => {
                        app.shutdown();
                        *control_flow = ControlFlow::Exit;
                    }
                    Err(err) => {
                        app.handle_update_status(format!("Update failed: {err}"), true);
                    }
                },
                UserEvent::Quit => {
                    app.shutdown();
                    *control_flow = ControlFlow::Exit;
                }
            },
            _ => {}
        }
    });
}

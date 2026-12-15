use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::ImageReader;
use tao::event_loop::EventLoopProxy;
use webview2_com::CapturePreviewCompletedHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG;
use windows::Win32::System::Com::{IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET};
use windows::Win32::UI::Shell::SHCreateMemStream;
use wry::{WebView, WebViewExtWindows};

use crate::app::UserEvent;

const MAX_SNAPSHOT_WIDTH: u32 = 1280;
const JPEG_QUALITY: u8 = 65;

pub fn snapshot_path(cache_dir: &Path, tab_id: u32) -> PathBuf {
    cache_dir.join(format!("tab-{tab_id}.jpg"))
}

pub fn is_sensitive_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("login")
        || lower.contains("signin")
        || lower.contains("bank")
        || lower.contains("pay")
        || lower.contains("checkout")
        || lower.contains("password")
}

/// Captures a preview PNG via WebView2, resizes to max 1280px width,
/// encodes as JPEG (quality 65) directly to disk, and notifies the event loop.
pub fn capture_tab_snapshot(
    view: &WebView,
    tab_id: u32,
    out_path: PathBuf,
    proxy: EventLoopProxy<UserEvent>,
) {
    let controller = view.controller();
    let Ok(core) = (unsafe { controller.CoreWebView2() }) else {
        let _ = proxy.send_event(UserEvent::SnapshotCaptured { tab_id, ok: false });
        return;
    };

    let stream: Option<IStream> = unsafe { SHCreateMemStream(None) };
    let Some(stream) = stream else {
        let _ = proxy.send_event(UserEvent::SnapshotCaptured { tab_id, ok: false });
        return;
    };

    let stream_for_cb = stream.clone();
    let cb_proxy = proxy.clone();
    let handler = CapturePreviewCompletedHandler::create(Box::new(move |hr| {
        let ok = if hr.is_ok() {
            save_stream_as_jpeg(&stream_for_cb, &out_path).is_ok()
        } else {
            false
        };
        let _ = cb_proxy.send_event(UserEvent::SnapshotCaptured { tab_id, ok });
        Ok(())
    }));

    unsafe {
        if core
            .CapturePreview(
                COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                &stream,
                &handler,
            )
            .is_err()
        {
            let _ = proxy.send_event(UserEvent::SnapshotCaptured { tab_id, ok: false });
        }
    }
}

fn save_stream_as_jpeg(stream: &IStream, out_path: &Path) -> Result<(), String> {
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let png_bytes = read_istream_bytes(stream)?;
    let img = ImageReader::new(Cursor::new(&png_bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .decode()
        .map_err(|e| e.to_string())?;

    let resized = if img.width() > MAX_SNAPSHOT_WIDTH {
        let ratio = MAX_SNAPSHOT_WIDTH as f32 / img.width() as f32;
        let new_h = ((img.height() as f32) * ratio).round().max(1.0) as u32;
        img.resize(MAX_SNAPSHOT_WIDTH, new_h, FilterType::Triangle)
    } else {
        img
    };

    let rgb = resized.to_rgb8();
    if is_mostly_blank(&rgb) {
        return Err(String::from("Captured frame was blank/white"));
    }
    let mut out_file = fs::File::create(out_path).map_err(|e| e.to_string())?;
    let mut encoder = JpegEncoder::new_with_quality(&mut out_file, JPEG_QUALITY);
    encoder.encode_image(&rgb).map_err(|e| e.to_string())?;
    Ok(())
}

fn is_mostly_blank(rgb: &image::RgbImage) -> bool {
    let total = (rgb.width() as usize) * (rgb.height() as usize);
    if total == 0 {
        return true;
    }
    let mut sampled = 0usize;
    let mut near_white = 0usize;
    for (idx, px) in rgb.pixels().enumerate() {
        if idx % 16 != 0 {
            continue;
        }
        sampled += 1;
        if px[0] >= 248 && px[1] >= 248 && px[2] >= 248 {
            near_white += 1;
        }
    }
    sampled > 0 && (near_white * 100 / sampled) >= 98
}

fn read_istream_bytes(stream: &IStream) -> Result<Vec<u8>, String> {
    unsafe {
        let mut stat: STATSTG = std::mem::zeroed();
        stream
            .Stat(&mut stat, STATFLAG_NONAME)
            .map_err(|e| e.to_string())?;
        let size = stat.cbSize as usize;
        if size == 0 || size > 64 * 1024 * 1024 {
            return Err(String::from("Invalid preview stream size"));
        }
        stream
            .Seek(0, STREAM_SEEK_SET, None)
            .map_err(|e| e.to_string())?;

        let mut buf = vec![0u8; size];
        let mut read = 0u32;
        let hr = stream.Read(buf.as_mut_ptr().cast(), size as u32, Some(&mut read));
        if hr.is_err() {
            return Err(format!("IStream::Read failed: {hr:?}"));
        }
        buf.truncate(read as usize);
        Ok(buf)
    }
}

pub fn remove_snapshot(cache_dir: &Path, tab_id: u32) {
    let p = snapshot_path(cache_dir, tab_id);
    if p.exists() {
        let _ = fs::remove_file(p);
    }
}

pub fn cleanup_all_snapshots(cache_dir: &Path) {
    if let Ok(entries) = fs::read_dir(cache_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("jpg") {
                let _ = fs::remove_file(path);
            }
        }
    }
}

use std::fs::OpenOptions;
#[cfg(unix)]
use std::os::unix::fs::FileExt;
#[cfg(windows)]
use std::os::windows::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use reqwest::header::{
    ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, COOKIE, ETAG,
    LAST_MODIFIED, RANGE, REFERER,
};
use reqwest::{Client, StatusCode};
use tokio::sync::Notify;
#[cfg(windows)]
use windows::core::HSTRING;
#[cfg(windows)]
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

use crate::downloader::segment::{
    plan_segments, steal_largest_remaining, SegmentState, IO_BUFFER_SIZE,
};
use crate::downloader::state::{
    compute_file_sha256, part_file_path, save_part_atomic, write_mark_of_the_web, DownloadStatus,
    PartState, ProbeMetadata,
};

const MAX_REDIRECTS: usize = 10;
const MAX_RETRIES: usize = 5;

#[derive(Debug)]
pub struct GlobalSpeedLimiter {
    limit_kbps: AtomicU64,
    bucket: Mutex<TokenBucket>,
}

#[derive(Debug)]
struct TokenBucket {
    available_bytes: f64,
    last_refill: Instant,
}

impl GlobalSpeedLimiter {
    pub fn new(limit_kbps: u64) -> Self {
        Self {
            limit_kbps: AtomicU64::new(limit_kbps),
            bucket: Mutex::new(TokenBucket {
                available_bytes: (limit_kbps * 1024) as f64,
                last_refill: Instant::now(),
            }),
        }
    }

    pub fn set_limit_kbps(&self, limit_kbps: u64) {
        self.limit_kbps.store(limit_kbps, Ordering::Relaxed);
    }

    pub async fn acquire(&self, bytes: usize) {
        let kbps = self.limit_kbps.load(Ordering::Relaxed);
        if kbps == 0 || bytes == 0 {
            return;
        }
        let rate_bytes_per_sec = (kbps as f64) * 1024.0;
        let wait_dur = {
            let mut b = self.bucket.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            let elapsed = now.duration_since(b.last_refill).as_secs_f64();
            b.last_refill = now;
            b.available_bytes =
                (b.available_bytes + elapsed * rate_bytes_per_sec).min(rate_bytes_per_sec);
            b.available_bytes -= bytes as f64;
            if b.available_bytes < 0.0 {
                Duration::from_secs_f64((-b.available_bytes) / rate_bytes_per_sec)
            } else {
                Duration::ZERO
            }
        };
        if !wait_dur.is_zero() {
            tokio::time::sleep(wait_dur).await;
        }
    }
}

/// Builds a `reqwest::Client` using `rustls-tls` with strict `http`/`https`-only
/// redirect filtering (up to 10 hops) so redirects can never jump to `file://`.
pub fn build_http_client() -> Result<Client, String> {
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= MAX_REDIRECTS {
            return attempt.error("Too many redirects (max 10)");
        }
        let scheme = attempt.url().scheme();
        if scheme != "http" && scheme != "https" {
            return attempt.error("Blocked redirect to disallowed URL scheme");
        }
        attempt.follow()
    });

    Client::builder()
        .user_agent("LiteBrowser/0.1 (Windows NT 10.0; Win64; x64)")
        .connect_timeout(Duration::from_secs(15))
        .redirect(policy)
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))
}

#[cfg(windows)]
pub fn check_disk_space(dir: &Path, required_bytes: u64) -> Result<(), String> {
    if required_bytes == 0 {
        return Ok(());
    }
    let dir_str = dir.to_string_lossy();
    let hdir = HSTRING::from(dir_str.as_ref());
    let mut free_to_caller = 0u64;
    let mut total_bytes = 0u64;
    let mut total_free = 0u64;
    unsafe {
        GetDiskFreeSpaceExW(
            &hdir,
            Some(&mut free_to_caller),
            Some(&mut total_bytes),
            Some(&mut total_free),
        )
        .map_err(|e| format!("Disk space check failed: {e}"))?;
    }
    if free_to_caller < required_bytes {
        return Err(format!(
            "Insufficient disk space: need {} MB, available {} MB",
            required_bytes / (1024 * 1024),
            free_to_caller / (1024 * 1024)
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn check_disk_space(_dir: &Path, _required_bytes: u64) -> Result<(), String> {
    Ok(())
}

pub fn parse_content_disposition_filename(header_val: &str) -> Option<String> {
    // Check RFC 5987 `filename*=UTF-8''...` first, then `filename="..."`
    for part in header_val.split(';') {
        let p = part.trim();
        if let Some(rest) = p
            .strip_prefix("filename*=")
            .or_else(|| p.strip_prefix("FILENAME*="))
        {
            let val = rest.trim().trim_matches('"');
            let encoded = val.split("''").nth(1).unwrap_or(val);
            let decoded = percent_decode(encoded);
            if !decoded.trim().is_empty() {
                return Some(decoded);
            }
        }
    }
    for part in header_val.split(';') {
        let p = part.trim();
        if let Some(rest) = p
            .strip_prefix("filename=")
            .or_else(|| p.strip_prefix("FILENAME="))
        {
            let val = rest.trim().trim_matches('"').trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn parse_content_range_total(val: &str) -> Option<u64> {
    let slash = val.split('/').nth(1)?.trim();
    if slash == "*" {
        None
    } else {
        slash.parse::<u64>().ok()
    }
}

/// Probes remote URL via `HEAD`, falling back to `GET` with `Range: bytes=0-0` if `HEAD`
/// fails or omits length/range headers. Never downloads the full body during probe.
pub async fn probe_url(
    client: &Client,
    url: &str,
    cookies: Option<&str>,
    referrer: Option<&str>,
) -> Result<ProbeMetadata, String> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(String::from("Only http and https URLs are allowed"));
    }

    let mut head_req = client.head(url);
    if let Some(c) = cookies.filter(|s| !s.is_empty()) {
        head_req = head_req.header(COOKIE, c);
    }
    if let Some(r) = referrer.filter(|s| s.starts_with("http://") || s.starts_with("https://")) {
        head_req = head_req.header(REFERER, r);
    }

    if let Ok(resp) = head_req.send().await {
        if resp.status().is_success() {
            let headers = resp.headers();
            let total_size = headers
                .get(CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.trim().parse::<u64>().ok());
            let accept_ranges = headers
                .get(ACCEPT_RANGES)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.to_ascii_lowercase().contains("bytes"))
                .unwrap_or(false);
            let etag = headers
                .get(ETAG)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.to_string());
            let last_modified = headers
                .get(LAST_MODIFIED)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.to_string());
            let disposition_name = headers
                .get(CONTENT_DISPOSITION)
                .and_then(|v| v.to_str().ok())
                .and_then(parse_content_disposition_filename);
            let content_type = headers
                .get(CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.to_string());
            let final_url = resp.url().to_string();

            if total_size.is_some() && accept_ranges {
                return Ok(ProbeMetadata {
                    final_url,
                    total_size,
                    supports_range: true,
                    etag,
                    last_modified,
                    disposition_name,
                    content_type,
                });
            }
        }
    }

    // Fallback: GET Range: bytes=0-0 (immediately drops stream without reading payload)
    let mut get_req = client.get(url).header(RANGE, "bytes=0-0");
    if let Some(c) = cookies.filter(|s| !s.is_empty()) {
        get_req = get_req.header(COOKIE, c);
    }
    if let Some(r) = referrer.filter(|s| s.starts_with("http://") || s.starts_with("https://")) {
        get_req = get_req.header(REFERER, r);
    }

    let resp = get_req
        .send()
        .await
        .map_err(|e| format!("Probe request failed: {e}"))?;
    let status = resp.status();
    if !status.is_success() && status != StatusCode::RANGE_NOT_SATISFIABLE {
        return Err(format!("Server returned HTTP {}", status.as_u16()));
    }

    let headers = resp.headers();
    let final_url = resp.url().to_string();
    let supports_range = status == StatusCode::PARTIAL_CONTENT
        || headers
            .get(ACCEPT_RANGES)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_ascii_lowercase().contains("bytes"))
            .unwrap_or(false);
    let content_range_total = headers
        .get(CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(parse_content_range_total);
    let total_size = content_range_total.or_else(|| {
        if status == StatusCode::OK {
            headers
                .get(CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.trim().parse::<u64>().ok())
        } else {
            None
        }
    });
    let etag = headers
        .get(ETAG)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let last_modified = headers
        .get(LAST_MODIFIED)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let disposition_name = headers
        .get(CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .and_then(parse_content_disposition_filename);
    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    drop(resp);

    Ok(ProbeMetadata {
        final_url,
        total_size,
        supports_range,
        etag,
        last_modified,
        disposition_name,
        content_type,
    })
}

pub struct SharedRunState {
    pub part: PartState,
    pub max_workers_allowed: usize,
    pub error: Option<String>,
    pub speed_bps: u64,
}

pub struct RunControls {
    pub paused: AtomicBool,
    pub cancelled: AtomicBool,
    pub notify: Notify,
}

impl RunControls {
    pub fn new() -> Self {
        Self {
            paused: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
            notify: Notify::new(),
        }
    }
}

/// Runs segmented download (or 1-connection stream) with work-stealing, 64 KB buffered
/// in-place writes, periodic `.lite-part` persistence, retries/backoff, MOTW, and optional SHA-256.
pub async fn run_download_job(
    client: Client,
    shared: Arc<Mutex<SharedRunState>>,
    controls: Arc<RunControls>,
    speed_limiter: Arc<GlobalSpeedLimiter>,
    cookies: Option<String>,
    connections: usize,
    on_finished_cb: impl FnOnce() + Send,
) {
    if controls.cancelled.load(Ordering::Relaxed) {
        let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
        st.part.status = DownloadStatus::Failed;
        st.part.error_message = Some(String::from("Cancelled by user"));
        st.speed_bps = 0;
        drop(st);
        on_finished_cb();
        return;
    }
    if controls.paused.load(Ordering::Relaxed) {
        let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
        st.part.status = DownloadStatus::Paused;
        st.speed_bps = 0;
        let part_to_save = st.part.clone();
        drop(st);
        let _ = save_part_atomic(&part_file_path(&PathBuf::from(&part_to_save.target_path)), &part_to_save);
        on_finished_cb();
        return;
    }

    let (target_path, total_size, resume_existing, url, referrer) = {
        let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
        st.part.status = DownloadStatus::Downloading;
        st.part.error_message = None;
        let tp = PathBuf::from(&st.part.target_path);
        let resume = !st.part.segments.is_empty() && tp.exists();
        if !resume {
            let (segs, next_id) =
                plan_segments(st.part.total_size, connections, st.part.supports_range);
            st.part.segments = segs;
            st.part.next_segment_id = next_id;
        }
        st.max_workers_allowed = if st.part.supports_range && st.part.total_size.is_some() {
            st.part.segments.len().clamp(1, connections)
        } else {
            1
        };
        (
            tp,
            st.part.total_size,
            resume,
            st.part.url.clone(),
            st.part.referrer.clone(),
        )
    };

    // Zero-byte known file completes cleanly at once.
    if total_size == Some(0) {
        if let Ok(f) = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&target_path)
        {
            let _ = f.sync_all();
            drop(f);
            write_mark_of_the_web(&target_path, &url, referrer.as_deref());
            finalize_completion(&shared, &controls, &target_path).await;
        } else {
            mark_failed(&shared, "Failed to create empty target file");
        }
        on_finished_cb();
        return;
    }

    let file = match OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(!resume_existing)
        .open(&target_path)
    {
        Ok(f) => {
            if !resume_existing {
                if let Some(sz) = total_size {
                    if let Err(err) = f.set_len(sz) {
                        mark_failed(&shared, &format!("Preallocation failed: {err}"));
                        on_finished_cb();
                        return;
                    }
                }
            }
            Arc::new(f)
        }
        Err(err) => {
            mark_failed(&shared, &format!("Cannot open output file: {err}"));
            on_finished_cb();
            return;
        }
    };

    let part_path = part_file_path(&target_path);
    {
        let st = shared.lock().unwrap_or_else(|e| e.into_inner());
        let _ = save_part_atomic(&part_path, &st.part);
    }

    let worker_count = {
        let st = shared.lock().unwrap_or_else(|e| e.into_inner());
        st.max_workers_allowed.max(1)
    };

    // Claim initial segments for each worker up front.
    let mut handles = Vec::with_capacity(worker_count);
    let mut initial_claims: Vec<Option<u32>> = vec![None; worker_count];
    {
        let st = shared.lock().unwrap_or_else(|e| e.into_inner());
        for (i, seg) in st.part.segments.iter().enumerate() {
            if i < worker_count && !seg.done {
                initial_claims[i] = Some(seg.id);
            }
        }
    }

    let cookies_arc = cookies.map(Arc::new);
    let in_flight = Arc::new(Mutex::new(Vec::<u32>::new()));
    {
        let mut inf = in_flight.lock().unwrap_or_else(|e| e.into_inner());
        for c in initial_claims.iter().flatten() {
            inf.push(*c);
        }
    }

    for slot in initial_claims {
        let client_c = client.clone();
        let shared_c = Arc::clone(&shared);
        let controls_c = Arc::clone(&controls);
        let limiter_c = Arc::clone(&speed_limiter);
        let file_c = Arc::clone(&file);
        let cookies_c = cookies_arc.clone();
        let in_flight_c = Arc::clone(&in_flight);

        handles.push(tokio::spawn(async move {
            worker_loop(
                slot,
                client_c,
                shared_c,
                controls_c,
                limiter_c,
                file_c,
                cookies_c,
                in_flight_c,
            )
            .await;
        }));
    }

    // Periodic atomic `.lite-part` save + speed sampling while workers run
    let shared_saver = Arc::clone(&shared);
    let controls_saver = Arc::clone(&controls);
    let part_saver = part_path.clone();
    let saver_stop = Arc::new(AtomicBool::new(false));
    let saver_stop_c = Arc::clone(&saver_stop);

    let saver_task = tokio::spawn(async move {
        let mut last_bytes = {
            let st = shared_saver.lock().unwrap_or_else(|e| e.into_inner());
            st.part.downloaded_bytes()
        };
        let mut last_tick = Instant::now();
        let mut ticks = 0u32;

        while !saver_stop_c.load(Ordering::Relaxed)
            && !controls_saver.cancelled.load(Ordering::Relaxed)
            && !controls_saver.paused.load(Ordering::Relaxed)
        {
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(500)) => {}
                _ = controls_saver.notify.notified() => break,
            }
            if saver_stop_c.load(Ordering::Relaxed) {
                break;
            }
            let now = Instant::now();
            let dt = now.duration_since(last_tick).as_secs_f64().max(0.1);
            last_tick = now;

            let snapshot = {
                let mut st = shared_saver.lock().unwrap_or_else(|e| e.into_inner());
                let cur = st.part.downloaded_bytes();
                let delta = cur.saturating_sub(last_bytes);
                last_bytes = cur;
                st.speed_bps = ((delta as f64) / dt) as u64;
                ticks += 1;
                if ticks.is_multiple_of(4) {
                    Some(st.part.clone())
                } else {
                    None
                }
            };
            if let Some(part) = snapshot {
                let _ = save_part_atomic(&part_saver, &part);
            }
        }
    });

    for h in handles {
        let _ = h.await;
    }
    saver_stop.store(true, Ordering::Relaxed);
    controls.notify.notify_waiters();
    let _ = saver_task.await;

    let _ = file.sync_all();
    drop(file);

    if controls.cancelled.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&part_path);
        let _ = std::fs::remove_file(&target_path);
        let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
        st.part.status = DownloadStatus::Failed;
        st.part.error_message = Some(String::from("Cancelled by user"));
        st.speed_bps = 0;
        on_finished_cb();
        return;
    }

    if controls.paused.load(Ordering::Relaxed) {
        let part_to_save = {
            let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
            st.part.status = DownloadStatus::Paused;
            st.speed_bps = 0;
            st.part.clone()
        };
        let _ = save_part_atomic(&part_path, &part_to_save);
        on_finished_cb();
        return;
    }

    let (all_done, err_msg) = {
        let st = shared.lock().unwrap_or_else(|e| e.into_inner());
        (
            !st.part.segments.is_empty() && st.part.segments.iter().all(|s| s.done),
            st.error.clone(),
        )
    };

    if all_done && err_msg.is_none() {
        write_mark_of_the_web(&target_path, &url, referrer.as_deref());
        let _ = std::fs::remove_file(&part_path);
        finalize_completion(&shared, &controls, &target_path).await;
    } else {
        let part_to_save = {
            let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
            st.part.status = DownloadStatus::Failed;
            st.speed_bps = 0;
            if st.part.error_message.is_none() {
                st.part.error_message = err_msg.or_else(|| Some(String::from("Download failed")));
            }
            st.part.clone()
        };
        let _ = save_part_atomic(&part_path, &part_to_save);
    }

    on_finished_cb();
}

fn mark_failed(shared: &Arc<Mutex<SharedRunState>>, msg: &str) {
    let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
    st.part.status = DownloadStatus::Failed;
    st.part.error_message = Some(msg.to_string());
    st.speed_bps = 0;
}

async fn finalize_completion(
    shared: &Arc<Mutex<SharedRunState>>,
    controls: &Arc<RunControls>,
    target_path: &Path,
) {
    let expected = {
        let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
        st.speed_bps = 0;
        let total = st.part.downloaded_bytes();
        if st.part.total_size.is_none() {
            st.part.total_size = Some(total);
        }
        st.part.expected_sha256.clone()
    };

    if controls.cancelled.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(target_path);
        let _ = std::fs::remove_file(part_file_path(target_path));
        let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
        st.part.status = DownloadStatus::Failed;
        st.part.error_message = Some(String::from("Cancelled by user"));
        return;
    }

    // Real Windows Defender scan before exposing the downloaded file to the user.
    let tp_scan = target_path.to_path_buf();
    let scan_res =
        tokio::task::spawn_blocking(move || crate::downloader::safety::scan_file_with_defender(&tp_scan))
            .await;
    if controls.cancelled.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(target_path);
        let _ = std::fs::remove_file(part_file_path(target_path));
        let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
        st.part.status = DownloadStatus::Failed;
        st.part.error_message = Some(String::from("Cancelled by user"));
        return;
    }
    if let Ok(crate::downloader::safety::ScanVerdict::Threat(detail)) = scan_res {
        let _ = std::fs::remove_file(target_path);
        let _ = std::fs::remove_file(part_file_path(target_path));
        let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
        st.error = Some(format!("Antivirus Blocked & Deleted: {detail}"));
        st.part.status = DownloadStatus::Failed;
        return;
    } else if let Ok(crate::downloader::safety::ScanVerdict::Clean) = scan_res {
        let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(prev) = st.part.notice.as_mut() {
            prev.push_str(" · Scanned clean by Windows Defender");
        } else {
            st.part.notice = Some(String::from("Scanned clean by Windows Defender"));
        }
    }

    if let Some(exp) = expected.filter(|s| !s.trim().is_empty()) {
        let tp = target_path.to_path_buf();
        let actual_res = tokio::task::spawn_blocking(move || compute_file_sha256(&tp)).await;
        let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
        match actual_res {
            Ok(Ok(hex)) => {
                let matches = hex.eq_ignore_ascii_case(exp.trim());
                st.part.sha256_actual = Some(hex);
                st.part.sha256_status = Some(if matches {
                    String::from("Verified")
                } else {
                    String::from("Mismatch")
                });
            }
            _ => {
                st.part.sha256_status = Some(String::from("Hash Error"));
            }
        }
        st.part.status = DownloadStatus::Completed;
    } else {
        let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
        st.part.status = DownloadStatus::Completed;
    }
}

#[allow(clippy::too_many_arguments)]
async fn worker_loop(
    initial_seg_id: Option<u32>,
    client: Client,
    shared: Arc<Mutex<SharedRunState>>,
    controls: Arc<RunControls>,
    limiter: Arc<GlobalSpeedLimiter>,
    file: Arc<std::fs::File>,
    cookies: Option<Arc<String>>,
    in_flight: Arc<Mutex<Vec<u32>>>,
) {
    let mut current_id = initial_seg_id;
    let mut buf = vec![0u8; IO_BUFFER_SIZE];

    loop {
        if controls.cancelled.load(Ordering::Relaxed) || controls.paused.load(Ordering::Relaxed) {
            break;
        }

        let seg_id = match current_id.take() {
            Some(id) => id,
            None => {
                // Acquire an unowned incomplete segment or steal half of the largest remaining one.
                let claimed = claim_or_steal_segment(&shared, &in_flight);
                match claimed {
                    Some(id) => id,
                    None => break,
                }
            }
        };

        let ok = download_single_segment(
            seg_id,
            &client,
            &shared,
            &controls,
            &limiter,
            &file,
            cookies.as_deref().map(|s| s.as_str()),
            &mut buf,
        )
        .await;

        {
            let mut inf = in_flight.lock().unwrap_or_else(|e| e.into_inner());
            inf.retain(|&id| id != seg_id);
        }

        if !ok {
            break;
        }
    }
}

fn claim_or_steal_segment(
    shared: &Arc<Mutex<SharedRunState>>,
    in_flight: &Arc<Mutex<Vec<u32>>>,
) -> Option<u32> {
    let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
    if st.error.is_some() {
        return None;
    }
    let mut inf = in_flight.lock().unwrap_or_else(|e| e.into_inner());
    if inf.len() >= st.max_workers_allowed {
        return None;
    }
    // 1. Any unfinished, unclaimed segment first
    for seg in &st.part.segments {
        if !seg.done && !inf.contains(&seg.id) {
            inf.push(seg.id);
            return Some(seg.id);
        }
    }
    // 2. Steal half of the largest remaining segment
    let mut next_id = st.part.next_segment_id;
    if let Some(new_seg) = steal_largest_remaining(&mut st.part.segments, &mut next_id) {
        st.part.next_segment_id = next_id;
        inf.push(new_seg.id);
        return Some(new_seg.id);
    }
    None
}

#[allow(clippy::too_many_arguments)]
async fn download_single_segment(
    seg_id: u32,
    client: &Client,
    shared: &Arc<Mutex<SharedRunState>>,
    controls: &Arc<RunControls>,
    limiter: &Arc<GlobalSpeedLimiter>,
    file: &Arc<std::fs::File>,
    cookies: Option<&str>,
    buf: &mut Vec<u8>,
) -> bool {
    let mut last_err = String::new();

    for attempt in 0..MAX_RETRIES {
        if controls.cancelled.load(Ordering::Relaxed) || controls.paused.load(Ordering::Relaxed) {
            return false;
        }

        if attempt > 0 {
            let secs = 1u64 << (attempt - 1).min(4); // 1, 2, 4, 8, 16s
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(secs)) => {}
                _ = controls.notify.notified() => return false,
            }
        }

        let (url, referrer, seg_opt) = {
            let st = shared.lock().unwrap_or_else(|e| e.into_inner());
            if st.error.is_some() {
                return false;
            }
            (
                st.part.url.clone(),
                st.part.referrer.clone(),
                st.part.segments.iter().find(|s| s.id == seg_id).cloned(),
            )
        };

        let Some(seg) = seg_opt else {
            return true;
        };
        if seg.done || (!seg.is_unbounded() && seg.current_offset() > seg.end) {
            mark_segment_done(shared, seg_id);
            return true;
        }

        let start_offset = seg.current_offset();
        let mut req = client.get(&url);
        if !seg.is_unbounded() {
            req = req.header(RANGE, format!("bytes={start_offset}-{}", seg.end));
        }
        if let Some(c) = cookies.filter(|s| !s.is_empty()) {
            req = req.header(COOKIE, c);
        }
        if let Some(r) = referrer
            .as_deref()
            .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
        {
            req = req.header(REFERER, r);
        }

        let mut resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                last_err = format!("Network error: {e}");
                continue;
            }
        };

        let status = resp.status();
        if status == StatusCode::TOO_MANY_REQUESTS || status == StatusCode::SERVICE_UNAVAILABLE {
            {
                let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
                st.max_workers_allowed = (st.max_workers_allowed / 2).max(1);
            }
            let retry_after = resp
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(1 << attempt)
                .min(10);
            last_err = format!("Server rate-limited (HTTP {})", status.as_u16());
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(retry_after)) => {}
                _ = controls.notify.notified() => return false,
            }
            continue;
        }

        if !status.is_success() {
            last_err = format!("HTTP {} while downloading", status.as_u16());
            continue;
        }

        // If server returned 200 OK instead of 206 Partial Content: handle single stream if from offset 0
        if !seg.is_unbounded() && status == StatusCode::OK {
            if start_offset > 0 {
                last_err = String::from("Server ignored Range header during resume");
                continue;
            }
            // Convert download to single unbounded segment safely
            let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
            if st.part.segments.len() > 1 {
                st.max_workers_allowed = 1;
                st.part.supports_range = false;
                st.part.segments = vec![SegmentState {
                    id: seg_id,
                    start: 0,
                    end: u64::MAX,
                    downloaded: 0,
                    done: false,
                }];
            }
        }

        buf.clear();
        let mut stream_err: Option<String> = None;
        let mut finished_segment = false;

        loop {
            if controls.cancelled.load(Ordering::Relaxed) || controls.paused.load(Ordering::Relaxed)
            {
                return false;
            }

            let chunk = tokio::select! {
                res = resp.chunk() => res,
                _ = controls.notify.notified() => return false,
            };

            match chunk {
                Ok(Some(bytes)) => {
                    limiter.acquire(bytes.len()).await;
                    let mut slice = bytes.as_ref();
                    while !slice.is_empty() {
                        let space = IO_BUFFER_SIZE - buf.len();
                        let take = slice.len().min(space);
                        buf.extend_from_slice(&slice[..take]);
                        slice = &slice[take..];

                        if buf.len() >= IO_BUFFER_SIZE {
                            match flush_segment_buf(shared, seg_id, file, buf) {
                                FlushOutcome::Continue => {}
                                FlushOutcome::Done => {
                                    finished_segment = true;
                                    break;
                                }
                                FlushOutcome::Error(e) => {
                                    stream_err = Some(e);
                                    break;
                                }
                            }
                        }
                    }
                    if finished_segment || stream_err.is_some() {
                        break;
                    }
                }
                Ok(None) => {
                    if !buf.is_empty() {
                        match flush_segment_buf(shared, seg_id, file, buf) {
                            FlushOutcome::Continue | FlushOutcome::Done => {
                                finished_segment = true;
                            }
                            FlushOutcome::Error(e) => {
                                stream_err = Some(e);
                            }
                        }
                    } else {
                        finished_segment = true;
                    }
                    break;
                }
                Err(e) => {
                    // Flush already-buffered bytes cleanly before retrying from new cursor
                    if !buf.is_empty() {
                        let _ = flush_segment_buf(shared, seg_id, file, buf);
                    }
                    stream_err = Some(format!("Stream interrupted: {e}"));
                    break;
                }
            }
        }

        if finished_segment {
            let complete_now = {
                let st = shared.lock().unwrap_or_else(|e| e.into_inner());
                let expected_total = st.part.total_size;
                st.part
                    .segments
                    .iter()
                    .find(|s| s.id == seg_id)
                    .map(|s| {
                        if s.is_unbounded() {
                            expected_total.is_none_or(|exp| s.downloaded >= exp)
                        } else {
                            s.current_offset() > s.end
                        }
                    })
                    .unwrap_or(true)
            };
            if complete_now {
                mark_segment_done(shared, seg_id);
                return true;
            }
            last_err = String::from("Segment ended before reaching expected end byte");
            continue;
        }

        if let Some(err) = stream_err {
            last_err = err;
            continue;
        }
    }

    let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
    if st.error.is_none() {
        st.error = Some(format!(
            "Segment {seg_id} failed after {MAX_RETRIES} attempts: {last_err}"
        ));
    }
    false
}

enum FlushOutcome {
    Continue,
    Done,
    Error(String),
}

fn flush_segment_buf(
    shared: &Arc<Mutex<SharedRunState>>,
    seg_id: u32,
    file: &Arc<std::fs::File>,
    buf: &mut Vec<u8>,
) -> FlushOutcome {
    if buf.is_empty() {
        return FlushOutcome::Continue;
    }

    let (write_offset, max_len, is_unbounded) = {
        let st = shared.lock().unwrap_or_else(|e| e.into_inner());
        let Some(seg) = st.part.segments.iter().find(|s| s.id == seg_id) else {
            buf.clear();
            return FlushOutcome::Done;
        };
        if seg.done {
            buf.clear();
            return FlushOutcome::Done;
        }
        let cur = seg.current_offset();
        if seg.is_unbounded() {
            (cur, buf.len(), true)
        } else if cur > seg.end {
            buf.clear();
            return FlushOutcome::Done;
        } else {
            let rem = (seg.end - cur + 1) as usize;
            (cur, buf.len().min(rem), false)
        }
    };

    if max_len == 0 {
        buf.clear();
        return FlushOutcome::Done;
    }

    let mut written_total = 0usize;
    while written_total < max_len {
        let slice = &buf[written_total..max_len];
        let offset = write_offset + written_total as u64;
        #[cfg(windows)]
        let write_res = file.seek_write(slice, offset);
        #[cfg(unix)]
        let write_res = file.write_at(slice, offset);
        match write_res {
            Ok(0) => return FlushOutcome::Error(String::from("Disk write returned 0 bytes")),
            Ok(n) => written_total += n,
            Err(e) => return FlushOutcome::Error(format!("Disk write error: {e}")),
        }
    }
    buf.clear();

    let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(seg) = st.part.segments.iter_mut().find(|s| s.id == seg_id) {
        seg.downloaded += max_len as u64;
        if !is_unbounded && seg.current_offset() > seg.end {
            seg.done = true;
            return FlushOutcome::Done;
        }
    }
    FlushOutcome::Continue
}

fn mark_segment_done(shared: &Arc<Mutex<SharedRunState>>, seg_id: u32) {
    let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(seg) = st.part.segments.iter_mut().find(|s| s.id == seg_id) {
        seg.done = true;
    }
}

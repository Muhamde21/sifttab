pub mod safety;
pub mod segment;
pub mod state;
pub mod worker;

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::Client;
use serde::Serialize;
use tao::event_loop::EventLoopProxy;

use crate::app::UserEvent;
use crate::downloader::segment::DEFAULT_CONNECTIONS;
use crate::downloader::state::{
    compute_file_sha256, filename_from_url, is_server_file_changed, load_incomplete_from_dir,
    part_file_path, resolve_safe_target_path, save_part_atomic, DownloadStatus, PartState,
    ProbeMetadata,
};
use crate::downloader::worker::{
    build_http_client, check_disk_space, probe_url, run_download_job, GlobalSpeedLimiter,
    RunControls, SharedRunState,
};

#[derive(Debug, Clone)]
pub struct DownloadRequest {
    pub url: String,
    pub suggested_name: Option<String>,
    pub mime_type: String,
    pub referrer: Option<String>,
    pub cookies: Option<String>,
    pub expected_sha256: Option<String>,
    pub source_tab_id: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadItemView {
    pub id: u64,
    pub file_name: String,
    pub display_url: String,
    pub target_path: String,
    pub mime_type: String,
    pub total_bytes: Option<u64>,
    pub downloaded_bytes: u64,
    pub speed_bps: u64,
    pub eta_secs: Option<u64>,
    pub status: DownloadStatus,
    pub error_message: Option<String>,
    pub notice: Option<String>,
    pub expected_sha256: Option<String>,
    pub sha256_actual: Option<String>,
    pub sha256_status: Option<String>,
    pub supports_range: bool,
    pub segments_count: usize,
    pub source_tab_id: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct DownloaderConfig {
    pub connections: usize,
    pub max_concurrent: usize,
    pub speed_limit_kbps: u64,
}

impl Default for DownloaderConfig {
    fn default() -> Self {
        Self {
            connections: DEFAULT_CONNECTIONS,
            max_concurrent: 3,
            speed_limit_kbps: 0,
        }
    }
}

struct ManagedItem {
    shared: Arc<Mutex<SharedRunState>>,
    controls: Option<Arc<RunControls>>,
    cookies_in_memory: Option<String>,
    host: String,
}

struct ManagerInner {
    items: Vec<ManagedItem>,
    queue: VecDeque<u64>,
    next_id: u64,
    config: DownloaderConfig,
    dirty: bool,
}

pub struct DownloadManager {
    pub downloads_dir: PathBuf,
    runtime: tokio::runtime::Runtime,
    client: Client,
    speed_limiter: Arc<GlobalSpeedLimiter>,
    inner: Arc<Mutex<ManagerInner>>,
    proxy: Option<EventLoopProxy<UserEvent>>,
    shutdown_flag: Arc<AtomicBool>,
}

impl DownloadManager {
    pub fn new(
        downloads_dir: PathBuf,
        config: DownloaderConfig,
        proxy: Option<EventLoopProxy<UserEvent>>,
    ) -> Result<Self, String> {
        std::fs::create_dir_all(&downloads_dir)
            .map_err(|e| format!("Failed to create Downloads dir: {e}"))?;

        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .thread_name("lite-downloader")
            .enable_all()
            .build()
            .map_err(|e| format!("Failed to build Tokio runtime: {e}"))?;

        let client = build_http_client()?;
        let speed_limiter = Arc::new(GlobalSpeedLimiter::new(config.speed_limit_kbps));

        let recovered = load_incomplete_from_dir(&downloads_dir);
        let mut items = Vec::with_capacity(recovered.len());
        let mut max_id = 0u64;
        for part in recovered {
            max_id = max_id.max(part.id);
            let host = crate::adblock::extract_host(&part.url).unwrap_or_default();
            items.push(ManagedItem {
                shared: Arc::new(Mutex::new(SharedRunState {
                    part,
                    max_workers_allowed: config.connections,
                    error: None,
                    speed_bps: 0,
                })),
                controls: None,
                cookies_in_memory: None,
                host,
            });
        }

        let inner = Arc::new(Mutex::new(ManagerInner {
            items,
            queue: VecDeque::new(),
            next_id: max_id + 1,
            config,
            dirty: false,
        }));

        let shutdown_flag = Arc::new(AtomicBool::new(false));
        if let Some(p) = proxy.clone() {
            let inner_t = Arc::clone(&inner);
            let sd = Arc::clone(&shutdown_flag);
            runtime.spawn(async move {
                let mut ticker = tokio::time::interval(Duration::from_millis(500));
                loop {
                    ticker.tick().await;
                    if sd.load(Ordering::Relaxed) {
                        break;
                    }
                    let has_active_or_dirty = {
                        let mut g = inner_t.lock().unwrap_or_else(|e| e.into_inner());
                        let active = g.items.iter().any(|it| {
                            let st = it.shared.lock().unwrap_or_else(|e| e.into_inner());
                            matches!(
                                st.part.status,
                                DownloadStatus::Downloading | DownloadStatus::Probing
                            )
                        });
                        let dirty = g.dirty;
                        g.dirty = false;
                        active || dirty
                    };
                    if has_active_or_dirty {
                        let _ = p.send_event(UserEvent::DownloadsUpdated);
                    }
                }
            });
        }

        Ok(Self {
            downloads_dir,
            runtime,
            client,
            speed_limiter,
            inner,
            proxy,
            shutdown_flag,
        })
    }

    pub fn update_config(&self, config: DownloaderConfig) {
        self.speed_limiter.set_limit_kbps(config.speed_limit_kbps);
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.config = config;
        }
        self.pump_queue();
    }

    /// Runs async probe asynchronously on Tokio runtime (used by WebView2 `DownloadStarting` deferral).
    pub fn probe_async(
        &self,
        url: String,
        cookies: Option<String>,
        referrer: Option<String>,
        on_done: impl FnOnce(Result<ProbeMetadata, String>) + Send + 'static,
    ) {
        let client = self.client.clone();
        self.runtime.spawn(async move {
            let res = tokio::time::timeout(
                Duration::from_secs(5),
                probe_url(&client, &url, cookies.as_deref(), referrer.as_deref()),
            )
            .await;
            let mapped = match res {
                Ok(r) => r,
                Err(_) => Err(String::from("Download probe timed out")),
            };
            on_done(mapped);
        });
    }

    /// Enqueues a download directly using an optional pre-probed `ProbeMetadata`.
    /// If `pre_probe` is `None`, probes automatically before starting.
    pub fn enqueue_download(
        &self,
        req: DownloadRequest,
        pre_probe: Option<ProbeMetadata>,
    ) -> Result<u64, String> {
        if !req.url.starts_with("http://") && !req.url.starts_with("https://") {
            return Err(String::from("Only http and https URLs are allowed"));
        }

        if let Some(ref probe) = pre_probe {
            if let Some(sz) = probe.total_size {
                check_disk_space(&self.downloads_dir, sz)?;
            }
        }

        let raw_name = pre_probe
            .as_ref()
            .and_then(|p| p.disposition_name.clone())
            .or_else(|| req.suggested_name.clone())
            .unwrap_or_else(|| filename_from_url(&req.url));

        if let safety::PreDownloadVerdict::Block(reason) =
            safety::assess_pre_download(&req.url, &raw_name, &req.mime_type)
        {
            return Err(reason);
        }

        let target_path = resolve_safe_target_path(&self.downloads_dir, &raw_name)?;
        let file_name = target_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("download.bin")
            .to_string();

        let (final_url, total_size, supports_range, etag, last_modified, mime_type) =
            if let Some(p) = pre_probe {
                (
                    p.final_url,
                    p.total_size,
                    p.supports_range,
                    p.etag,
                    p.last_modified,
                    p.content_type.unwrap_or_else(|| req.mime_type.clone()),
                )
            } else {
                (
                    req.url.clone(),
                    None,
                    false,
                    None,
                    None,
                    req.mime_type.clone(),
                )
            };

        let host = crate::adblock::extract_host(&final_url).unwrap_or_default();
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let id = {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let id = g.next_id;
            g.next_id += 1;

            let part = PartState {
                id,
                url: final_url,
                referrer: req.referrer,
                mime_type,
                target_path: target_path.display().to_string(),
                file_name,
                total_size,
                supports_range,
                etag,
                last_modified,
                expected_sha256: req.expected_sha256,
                sha256_actual: None,
                sha256_status: None,
                status: DownloadStatus::Queued,
                error_message: None,
                notice: None,
                had_cookies_in_session: req
                    .cookies
                    .as_deref()
                    .map(|c| !c.is_empty())
                    .unwrap_or(false),
                segments: Vec::new(),
                next_segment_id: 0,
                created_at_unix: now_unix,
                source_tab_id: req.source_tab_id,
            };

            let max_conn = g.config.connections;
            g.items.push(ManagedItem {
                shared: Arc::new(Mutex::new(SharedRunState {
                    part,
                    max_workers_allowed: max_conn,
                    error: None,
                    speed_bps: 0,
                })),
                controls: None,
                cookies_in_memory: req.cookies,
                host,
            });
            g.queue.push_back(id);
            g.dirty = true;
            id
        };

        self.notify_ui_now();
        self.pump_queue();
        Ok(id)
    }

    pub fn pause(&self, id: u64) {
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.queue.retain(|&qid| qid != id);
            if let Some(it) = g
                .items
                .iter_mut()
                .find(|i| i.shared.lock().unwrap_or_else(|e| e.into_inner()).part.id == id)
            {
                if let Some(ctrl) = &it.controls {
                    ctrl.paused.store(true, Ordering::Relaxed);
                    ctrl.notify.notify_waiters();
                } else {
                    let mut st = it.shared.lock().unwrap_or_else(|e| e.into_inner());
                    if st.part.status == DownloadStatus::Queued {
                        st.part.status = DownloadStatus::Paused;
                        let part_p = part_file_path(Path::new(&st.part.target_path));
                        let _ = save_part_atomic(&part_p, &st.part);
                    }
                }
            }
            g.dirty = true;
        }
        self.notify_ui_now();
        self.pump_queue();
    }

    pub fn resume(&self, id: u64) {
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let mut should_queue = false;
            if let Some(it) = g
                .items
                .iter()
                .find(|i| i.shared.lock().unwrap_or_else(|e| e.into_inner()).part.id == id)
            {
                let mut st = it.shared.lock().unwrap_or_else(|e| e.into_inner());
                if matches!(
                    st.part.status,
                    DownloadStatus::Paused | DownloadStatus::Failed
                ) {
                    st.part.status = DownloadStatus::Queued;
                    st.part.error_message = None;
                    st.error = None;
                    should_queue = true;
                }
            }
            if should_queue && !g.queue.contains(&id) {
                g.queue.push_back(id);
            }
            g.dirty = true;
        }
        self.notify_ui_now();
        self.pump_queue();
    }

    pub fn cancel(&self, id: u64) {
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.queue.retain(|&qid| qid != id);
            if let Some(idx) = g
                .items
                .iter()
                .position(|i| i.shared.lock().unwrap_or_else(|e| e.into_inner()).part.id == id)
            {
                if let Some(ctrl) = &g.items[idx].controls {
                    ctrl.cancelled.store(true, Ordering::Relaxed);
                    ctrl.notify.notify_waiters();
                } else {
                    let tp = {
                        let st = g.items[idx]
                            .shared
                            .lock()
                            .unwrap_or_else(|e| e.into_inner());
                        PathBuf::from(&st.part.target_path)
                    };
                    let _ = std::fs::remove_file(part_file_path(&tp));
                    if tp.exists() {
                        let _ = std::fs::remove_file(&tp);
                    }
                    g.items.remove(idx);
                }
            }
            g.dirty = true;
        }
        self.notify_ui_now();
        self.pump_queue();
    }

    pub fn verify_sha256(&self, id: u64, expected_hex: String) {
        let trimmed = expected_hex.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let target_opt = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.items.iter().find_map(|it| {
                let mut st = it.shared.lock().unwrap_or_else(|e| e.into_inner());
                if st.part.id == id {
                    st.part.expected_sha256 = Some(trimmed.clone());
                    if st.part.status == DownloadStatus::Completed {
                        st.part.sha256_status = Some(String::from("Verifying..."));
                        Some((Arc::clone(&it.shared), PathBuf::from(&st.part.target_path)))
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
        };
        self.notify_ui_now();

        if let Some((shared, tp)) = target_opt {
            let proxy = self.proxy.clone();
            self.runtime.spawn(async move {
                let res = tokio::task::spawn_blocking(move || compute_file_sha256(&tp)).await;
                {
                    let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
                    match res {
                        Ok(Ok(actual)) => {
                            let ok = actual.eq_ignore_ascii_case(&trimmed);
                            st.part.sha256_actual = Some(actual);
                            st.part.sha256_status = Some(if ok {
                                String::from("Verified")
                            } else {
                                String::from("Mismatch")
                            });
                        }
                        _ => {
                            st.part.sha256_status = Some(String::from("Hash Error"));
                        }
                    }
                }
                if let Some(p) = proxy {
                    let _ = p.send_event(UserEvent::DownloadsUpdated);
                }
            });
        }
    }

    pub fn open_file(&self, id: u64) -> Result<(), String> {
        let tp = self.completed_path_for(id)?;
        #[cfg(windows)]
        let res = Command::new("explorer.exe").arg(&tp).spawn();
        #[cfg(not(windows))]
        let res = Command::new("xdg-open").arg(&tp).spawn();
        res.map_err(|e| format!("Failed to open file: {e}"))?;
        Ok(())
    }

    pub fn open_folder(&self, id: u64) -> Result<(), String> {
        let tp = self.path_for(id)?;
        #[cfg(windows)]
        let res = Command::new("explorer.exe")
            .arg(format!("/select,{}", tp.display()))
            .spawn();
        #[cfg(not(windows))]
        let res = Command::new("xdg-open")
            .arg(tp.parent().unwrap_or_else(|| Path::new(".")))
            .spawn();
        res.map_err(|e| format!("Failed to open folder: {e}"))?;
        Ok(())
    }

    fn completed_path_for(&self, id: u64) -> Result<PathBuf, String> {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let it = g
            .items
            .iter()
            .find(|i| i.shared.lock().unwrap_or_else(|e| e.into_inner()).part.id == id)
            .ok_or_else(|| String::from("Download not found"))?;
        let st = it.shared.lock().unwrap_or_else(|e| e.into_inner());
        if st.part.status != DownloadStatus::Completed {
            return Err(String::from("Download not completed yet"));
        }
        let p = PathBuf::from(&st.part.target_path);
        if !p.exists() {
            return Err(String::from("Downloaded file no longer exists"));
        }
        Ok(p)
    }

    fn path_for(&self, id: u64) -> Result<PathBuf, String> {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let it = g
            .items
            .iter()
            .find(|i| i.shared.lock().unwrap_or_else(|e| e.into_inner()).part.id == id)
            .ok_or_else(|| String::from("Download not found"))?;
        let st = it.shared.lock().unwrap_or_else(|e| e.into_inner());
        Ok(PathBuf::from(&st.part.target_path))
    }

    pub fn list_views(&self) -> Vec<DownloadItemView> {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.items
            .iter()
            .rev()
            .map(|it| {
                let st = it.shared.lock().unwrap_or_else(|e| e.into_inner());
                let dl = st.part.downloaded_bytes();
                let eta_secs = match (st.part.total_size, st.speed_bps) {
                    (Some(total), bps) if bps > 0 && total > dl => Some((total - dl) / bps),
                    _ => None,
                };
                DownloadItemView {
                    id: st.part.id,
                    file_name: st.part.file_name.clone(),
                    display_url: crate::storage::sanitize_history_url(&st.part.url),
                    target_path: st.part.target_path.clone(),
                    mime_type: st.part.mime_type.clone(),
                    total_bytes: st.part.total_size,
                    downloaded_bytes: dl,
                    speed_bps: st.speed_bps,
                    eta_secs,
                    status: st.part.status,
                    error_message: st.part.error_message.clone(),
                    notice: st.part.notice.clone(),
                    expected_sha256: st.part.expected_sha256.clone(),
                    sha256_actual: st.part.sha256_actual.clone(),
                    sha256_status: st.part.sha256_status.clone(),
                    supports_range: st.part.supports_range,
                    segments_count: st.part.segments.len().max(1),
                    source_tab_id: st.part.source_tab_id,
                }
            })
            .collect()
    }

    pub fn is_tab_active_download(&self, tab_id: u32) -> bool {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.items.iter().any(|it| {
            let st = it.shared.lock().unwrap_or_else(|e| e.into_inner());
            st.part.source_tab_id == Some(tab_id)
                && matches!(
                    st.part.status,
                    DownloadStatus::Downloading | DownloadStatus::Probing | DownloadStatus::Queued
                )
        })
    }

    pub fn active_count(&self) -> usize {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.items
            .iter()
            .filter(|it| {
                let st = it.shared.lock().unwrap_or_else(|e| e.into_inner());
                matches!(
                    st.part.status,
                    DownloadStatus::Downloading | DownloadStatus::Probing
                )
            })
            .count()
    }

    /// Pumps queued downloads up to `max_concurrent` and enforces max 2 connections per domain
    /// whenever multiple concurrent downloads share the same host.
    pub fn pump_queue(&self) {
        let mut to_launch = Vec::new();

        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let max_conc = g.config.max_concurrent.max(1);
            let default_conns = g.config.connections.clamp(1, segment::MAX_CONNECTIONS);

            let mut host_active_counts: HashMap<String, usize> = HashMap::new();
            let mut total_active = 0usize;
            for it in &g.items {
                let st = it.shared.lock().unwrap_or_else(|e| e.into_inner());
                if matches!(
                    st.part.status,
                    DownloadStatus::Downloading | DownloadStatus::Probing
                ) {
                    total_active += 1;
                    *host_active_counts.entry(it.host.clone()).or_insert(0) += 1;
                }
            }

            while total_active < max_conc {
                let Some(next_id) = g.queue.pop_front() else {
                    break;
                };
                let Some(idx) = g.items.iter().position(|it| {
                    it.shared.lock().unwrap_or_else(|e| e.into_inner()).part.id == next_id
                }) else {
                    continue;
                };

                let host = g.items[idx].host.clone();
                let peers_on_host = host_active_counts.get(&host).copied().unwrap_or(0);
                // Server-respect rule: max 2 concurrent connections per domain when multiple downloads share a host.
                let allowed_conns = if peers_on_host >= 1 { 2 } else { default_conns };

                if peers_on_host >= 1 {
                    for it in &g.items {
                        if it.host == host {
                            let mut st = it.shared.lock().unwrap_or_else(|e| e.into_inner());
                            st.max_workers_allowed = st.max_workers_allowed.min(2);
                        }
                    }
                }

                let ctrl = Arc::new(RunControls::new());
                g.items[idx].controls = Some(Arc::clone(&ctrl));
                let shared = Arc::clone(&g.items[idx].shared);
                let cookies = g.items[idx].cookies_in_memory.clone();
                {
                    let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
                    st.part.status = DownloadStatus::Probing;
                    st.max_workers_allowed = allowed_conns;
                }

                total_active += 1;
                *host_active_counts.entry(host).or_insert(0) += 1;
                to_launch.push((next_id, shared, ctrl, cookies, allowed_conns));
            }
        }

        for (id, shared, ctrl, cookies, conns) in to_launch {
            self.spawn_job(id, shared, ctrl, cookies, conns);
        }
    }

    fn spawn_job(
        &self,
        id: u64,
        shared: Arc<Mutex<SharedRunState>>,
        controls: Arc<RunControls>,
        cookies: Option<String>,
        connections: usize,
    ) {
        spawn_job_with_handle(
            id,
            shared,
            controls,
            cookies,
            connections,
            Arc::clone(&self.inner),
            self.client.clone(),
            Arc::clone(&self.speed_limiter),
            self.downloads_dir.clone(),
            self.proxy.clone(),
            self.runtime.handle().clone(),
        );
    }

    fn notify_ui_now(&self) {
        if let Some(p) = &self.proxy {
            let _ = p.send_event(UserEvent::DownloadsUpdated);
        }
    }

    pub fn shutdown(&self) {
        self.shutdown_flag.store(true, Ordering::Relaxed);
        let paused_items: Vec<PartState> = {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.queue.clear();
            let mut out = Vec::new();
            for it in &g.items {
                if let Some(ctrl) = &it.controls {
                    ctrl.paused.store(true, Ordering::Relaxed);
                    ctrl.notify.notify_waiters();
                }
                let mut st = it.shared.lock().unwrap_or_else(|e| e.into_inner());
                if matches!(
                    st.part.status,
                    DownloadStatus::Downloading | DownloadStatus::Probing | DownloadStatus::Queued
                ) {
                    st.part.status = DownloadStatus::Paused;
                    out.push(st.part.clone());
                }
            }
            out
        };
        for p in paused_items {
            let _ = save_part_atomic(&part_file_path(Path::new(&p.target_path)), &p);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_job_with_handle(
    id: u64,
    shared: Arc<Mutex<SharedRunState>>,
    controls: Arc<RunControls>,
    cookies: Option<String>,
    connections: usize,
    inner_arc: Arc<Mutex<ManagerInner>>,
    client: Client,
    limiter: Arc<GlobalSpeedLimiter>,
    downloads_dir: PathBuf,
    proxy: Option<EventLoopProxy<UserEvent>>,
    handle: tokio::runtime::Handle,
) {
    let inner_done = Arc::clone(&inner_arc);
    let client_done = client.clone();
    let limiter_done = Arc::clone(&limiter);
    let dl_dir_done = downloads_dir.clone();
    let proxy_done = proxy.clone();
    let handle_done = handle.clone();

    handle.spawn(async move {
        let (url, referrer, has_existing_segs, had_cookies) = {
            let st = shared.lock().unwrap_or_else(|e| e.into_inner());
            (
                st.part.url.clone(),
                st.part.referrer.clone(),
                !st.part.segments.is_empty(),
                st.part.had_cookies_in_session,
            )
        };

        match probe_url(&client, &url, cookies.as_deref(), referrer.as_deref()).await {
            Ok(probe) => {
                let mut restarted_notice: Option<String> = None;
                let mut disk_err: Option<String> = None;
                {
                    let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
                    if has_existing_segs {
                        if is_server_file_changed(&st.part, &probe) {
                            let tp = PathBuf::from(&st.part.target_path);
                            let _ = std::fs::remove_file(part_file_path(&tp));
                            st.part.segments.clear();
                            st.part.next_segment_id = 0;
                            st.part.total_size = probe.total_size;
                            st.part.supports_range = probe.supports_range;
                            st.part.etag = probe.etag;
                            st.part.last_modified = probe.last_modified;
                            restarted_notice = Some(String::from(
                                "Server file changed (ETag/size mismatch); restarted from beginning.",
                            ));
                        } else if !probe.supports_range {
                            let tp = PathBuf::from(&st.part.target_path);
                            let _ = std::fs::remove_file(part_file_path(&tp));
                            st.part.segments.clear();
                            st.part.next_segment_id = 0;
                            st.part.supports_range = false;
                        }
                    } else {
                        st.part.url = probe.final_url.clone();
                        st.part.total_size = probe.total_size;
                        st.part.supports_range = probe.supports_range;
                        st.part.etag = probe.etag;
                        st.part.last_modified = probe.last_modified;
                    }
                    if let Some(sz) = st.part.total_size {
                        if let Err(e) = check_disk_space(&downloads_dir, sz) {
                            disk_err = Some(e);
                        }
                    }
                    if let Some(msg) = restarted_notice {
                        st.part.notice = Some(msg);
                    }
                }

                if let Some(err) = disk_err {
                    let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
                    st.part.status = DownloadStatus::Failed;
                    st.part.error_message = Some(err);
                } else {
                    run_download_job(
                        client,
                        Arc::clone(&shared),
                        controls,
                        limiter,
                        cookies,
                        connections,
                        || {},
                    )
                    .await;
                }
            }
            Err(err) => {
                let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
                st.part.status = DownloadStatus::Failed;
                if had_cookies && cookies.is_none() {
                    st.part.error_message = Some(format!(
                        "Authentication/cookies expired ({err}). Please retry download from the source page."
                    ));
                } else {
                    st.part.error_message = Some(err);
                }
            }
        }

        {
            let mut g = inner_arc.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(it) = g.items.iter_mut().find(|i| {
                i.shared
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .part
                    .id
                    == id
            }) {
                it.controls = None;
            }
            g.dirty = true;
        }
        if let Some(p) = proxy {
            let _ = p.send_event(UserEvent::DownloadsUpdated);
        }

        pump_queue_from_parts(
            inner_done,
            client_done,
            limiter_done,
            dl_dir_done,
            proxy_done,
            handle_done,
        );
    });
}

fn pump_queue_from_parts(
    inner: Arc<Mutex<ManagerInner>>,
    client: Client,
    limiter: Arc<GlobalSpeedLimiter>,
    downloads_dir: PathBuf,
    proxy: Option<EventLoopProxy<UserEvent>>,
    handle: tokio::runtime::Handle,
) {
    let next_job = {
        let mut g = inner.lock().unwrap_or_else(|e| e.into_inner());
        let max_conc = g.config.max_concurrent.max(1);
        let default_conns = g.config.connections.clamp(1, segment::MAX_CONNECTIONS);
        let active_total = g
            .items
            .iter()
            .filter(|it| {
                matches!(
                    it.shared
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .part
                        .status,
                    DownloadStatus::Downloading | DownloadStatus::Probing
                )
            })
            .count();
        if active_total >= max_conc {
            None
        } else {
            g.queue.pop_front().and_then(|next_id| {
                let idx = g.items.iter().position(|it| {
                    it.shared.lock().unwrap_or_else(|e| e.into_inner()).part.id == next_id
                })?;
                let host = g.items[idx].host.clone();
                let peers = g
                    .items
                    .iter()
                    .filter(|it| {
                        it.host == host
                            && matches!(
                                it.shared
                                    .lock()
                                    .unwrap_or_else(|e| e.into_inner())
                                    .part
                                    .status,
                                DownloadStatus::Downloading | DownloadStatus::Probing
                            )
                    })
                    .count();
                let conns = if peers >= 1 { 2 } else { default_conns };
                let ctrl = Arc::new(RunControls::new());
                g.items[idx].controls = Some(Arc::clone(&ctrl));
                let shared = Arc::clone(&g.items[idx].shared);
                let cookies = g.items[idx].cookies_in_memory.clone();
                {
                    let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
                    st.part.status = DownloadStatus::Probing;
                    st.max_workers_allowed = conns;
                }
                Some((next_id, shared, ctrl, cookies, conns))
            })
        }
    };

    if let Some((id, shared, ctrl, cookies, conns)) = next_job {
        spawn_job_with_handle(
            id,
            shared,
            ctrl,
            cookies,
            conns,
            inner,
            client,
            limiter,
            downloads_dir,
            proxy,
            handle,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[derive(Clone, Copy)]
    enum ServerMode {
        RangeNormal,
        NoRange,
        RateLimitAndDrop,
        RedirectToFile,
        VersionV2,
    }

    async fn spawn_test_server(
        payload: Arc<Vec<u8>>,
        mode: Arc<Mutex<ServerMode>>,
        drop_once: Arc<AtomicBool>,
        hits_429: Arc<AtomicUsize>,
    ) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let payload_c = Arc::clone(&payload);
                let mode_c = *mode.lock().unwrap();
                let drop_c = Arc::clone(&drop_once);
                let hits_c = Arc::clone(&hits_429);

                tokio::spawn(async move {
                    let mut req_buf = [0u8; 4096];
                    let n = sock.read(&mut req_buf).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    let req_str = String::from_utf8_lossy(&req_buf[..n]);
                    let mut lines = req_str.lines();
                    let first_line = lines.next().unwrap_or("");
                    let is_head = first_line.starts_with("HEAD ");
                    let range_hdr = lines
                        .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                        .map(|l| {
                            l.split_once(':')
                                .map(|x| x.1.trim())
                                .unwrap_or("")
                                .to_string()
                        });

                    match mode_c {
                        ServerMode::RedirectToFile => {
                            let resp = "HTTP/1.1 302 Found\r\nLocation: file:///C:/Windows/win.ini\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                            let _ = sock.write_all(resp.as_bytes()).await;
                            return;
                        }
                        ServerMode::RateLimitAndDrop => {
                            let hit = hits_c.fetch_add(1, Ordering::Relaxed);
                            if hit == 0 {
                                let resp = "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                                let _ = sock.write_all(resp.as_bytes()).await;
                                return;
                            }
                        }
                        _ => {}
                    }

                    let etag = match mode_c {
                        ServerMode::VersionV2 => "\"v2-changed\"",
                        _ => "\"v1-fixed\"",
                    };
                    let total = payload_c.len();

                    if matches!(mode_c, ServerMode::NoRange) {
                        let hdr = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nETag: {etag}\r\nContent-Disposition: attachment; filename=\"sample.bin\"\r\nConnection: close\r\n\r\n"
                        );
                        let _ = sock.write_all(hdr.as_bytes()).await;
                        if !is_head {
                            let _ = sock.write_all(&payload_c).await;
                        }
                        return;
                    }

                    if let Some(rh) = range_hdr {
                        if let Some(spec) = rh.strip_prefix("bytes=") {
                            let (s_str, e_str) = spec.split_once('-').unwrap_or(("0", ""));
                            let start = s_str
                                .parse::<usize>()
                                .unwrap_or(0)
                                .min(total.saturating_sub(1));
                            let end = if e_str.is_empty() {
                                total - 1
                            } else {
                                e_str.parse::<usize>().unwrap_or(total - 1).min(total - 1)
                            };
                            let slice_len = end - start + 1;
                            let hdr = format!(
                                "HTTP/1.1 206 Partial Content\r\nAccept-Ranges: bytes\r\nETag: {etag}\r\nContent-Range: bytes {start}-{end}/{total}\r\nContent-Length: {slice_len}\r\nContent-Disposition: attachment; filename=\"payload.bin\"\r\nConnection: close\r\n\r\n"
                            );
                            let _ = sock.write_all(hdr.as_bytes()).await;
                            if !is_head {
                                // Simulate a sudden mid-stream disconnect once on Range body
                                if matches!(mode_c, ServerMode::RateLimitAndDrop)
                                    && slice_len > 65536
                                    && drop_c.swap(false, Ordering::SeqCst)
                                {
                                    let _ = sock.write_all(&payload_c[start..start + 65536]).await;
                                    return;
                                }
                                let _ = sock.write_all(&payload_c[start..=end]).await;
                            }
                            return;
                        }
                    }

                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nAccept-Ranges: bytes\r\nETag: {etag}\r\nContent-Length: {total}\r\nContent-Disposition: attachment; filename=\"payload.bin\"\r\nConnection: close\r\n\r\n"
                    );
                    let _ = sock.write_all(hdr.as_bytes()).await;
                    if !is_head {
                        let _ = sock.write_all(&payload_c).await;
                    }
                });
            }
        });

        format!("http://{addr}/payload.bin")
    }

    fn wait_for_terminal(mgr: &DownloadManager, id: u64) -> DownloadItemView {
        for _ in 0..300 {
            if let Some(item) = mgr.list_views().into_iter().find(|v| v.id == id) {
                if matches!(
                    item.status,
                    DownloadStatus::Completed | DownloadStatus::Failed
                ) {
                    return item;
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("Download {id} timed out");
    }

    #[test]
    fn integration_range_no_range_429_disconnect_and_blocked_redirect() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();

        let size = 6 * 1024 * 1024usize;
        let payload = Arc::new(
            (0..size)
                .map(|i| ((i * 17 + (i >> 9)) & 0xff) as u8)
                .collect::<Vec<u8>>(),
        );
        let expected_sha = {
            use sha2::{Digest, Sha256};
            let mut h = Sha256::new();
            h.update(&*payload);
            let d = h.finalize();
            d.iter().map(|b| format!("{b:02x}")).collect::<String>()
        };

        let mode = Arc::new(Mutex::new(ServerMode::RangeNormal));
        let drop_once = Arc::new(AtomicBool::new(false));
        let hits_429 = Arc::new(AtomicUsize::new(0));

        let url = rt.block_on(spawn_test_server(
            Arc::clone(&payload),
            Arc::clone(&mode),
            Arc::clone(&drop_once),
            Arc::clone(&hits_429),
        ));

        let dl_dir = std::env::temp_dir().join("lite_dl_integ_tests");
        let _ = std::fs::remove_dir_all(&dl_dir);
        let mgr = DownloadManager::new(
            dl_dir.clone(),
            DownloaderConfig {
                connections: 4,
                max_concurrent: 3,
                speed_limit_kbps: 0,
            },
            None,
        )
        .unwrap();

        // 1) Multi-segment Range download + SHA-256 verify
        let id1 = mgr
            .enqueue_download(
                DownloadRequest {
                    url: url.clone(),
                    suggested_name: Some(String::from("range_test.bin")),
                    mime_type: String::from("application/octet-stream"),
                    referrer: None,
                    cookies: None,
                    expected_sha256: Some(expected_sha.clone()),
                    source_tab_id: None,
                },
                None,
            )
            .unwrap();
        let res1 = wait_for_terminal(&mgr, id1);
        assert_eq!(
            res1.status,
            DownloadStatus::Completed,
            "err={:?}",
            res1.error_message
        );
        assert_eq!(res1.sha256_status.as_deref(), Some("Verified"));
        assert_eq!(res1.downloaded_bytes, size as u64);

        // 2) No-Range server -> 1 connection fallback + exact SHA-256
        *mode.lock().unwrap() = ServerMode::NoRange;
        let id2 = mgr
            .enqueue_download(
                DownloadRequest {
                    url: url.clone(),
                    suggested_name: Some(String::from("norange_test.bin")),
                    mime_type: String::from("application/octet-stream"),
                    referrer: None,
                    cookies: None,
                    expected_sha256: Some(expected_sha.clone()),
                    source_tab_id: None,
                },
                None,
            )
            .unwrap();
        let res2 = wait_for_terminal(&mgr, id2);
        assert_eq!(res2.status, DownloadStatus::Completed);
        assert_eq!(res2.segments_count, 1);
        assert_eq!(res2.sha256_status.as_deref(), Some("Verified"));

        // 3) 429 rate-limit + mid-stream socket drop -> backoff, connection reduction, resume & pass
        *mode.lock().unwrap() = ServerMode::RateLimitAndDrop;
        drop_once.store(true, Ordering::SeqCst);
        hits_429.store(0, Ordering::SeqCst);
        let id3 = mgr
            .enqueue_download(
                DownloadRequest {
                    url: url.clone(),
                    suggested_name: Some(String::from("flaky_429.bin")),
                    mime_type: String::from("application/octet-stream"),
                    referrer: None,
                    cookies: None,
                    expected_sha256: Some(expected_sha.clone()),
                    source_tab_id: None,
                },
                None,
            )
            .unwrap();
        let res3 = wait_for_terminal(&mgr, id3);
        assert_eq!(
            res3.status,
            DownloadStatus::Completed,
            "err={:?}",
            res3.error_message
        );
        assert_eq!(res3.sha256_status.as_deref(), Some("Verified"));

        // 4) Redirect to file:// blocked!
        *mode.lock().unwrap() = ServerMode::RedirectToFile;
        let id4 = mgr
            .enqueue_download(
                DownloadRequest {
                    url: url.clone(),
                    suggested_name: Some(String::from("bad_redir.bin")),
                    mime_type: String::from("application/octet-stream"),
                    referrer: None,
                    cookies: None,
                    expected_sha256: None,
                    source_tab_id: None,
                },
                None,
            )
            .unwrap();
        let res4 = wait_for_terminal(&mgr, id4);
        assert_eq!(res4.status, DownloadStatus::Failed);

        // 5) ETag change on resume triggers clean restart from 0
        let stale_target = dl_dir.join("etag_resume.bin");
        let stale_part = PartState {
            id: 999,
            url,
            referrer: None,
            mime_type: String::from("application/octet-stream"),
            target_path: stale_target.display().to_string(),
            file_name: String::from("etag_resume.bin"),
            total_size: Some(size as u64),
            supports_range: true,
            etag: Some(String::from("\"v1-fixed\"")),
            last_modified: None,
            expected_sha256: Some(expected_sha),
            sha256_actual: None,
            sha256_status: None,
            status: DownloadStatus::Paused,
            error_message: None,
            notice: None,
            had_cookies_in_session: false,
            segments: vec![segment::SegmentState {
                id: 0,
                start: 0,
                end: (size as u64) - 1,
                downloaded: 1024,
                done: false,
            }],
            next_segment_id: 1,
            created_at_unix: 1,
            source_tab_id: None,
        };
        save_part_atomic(&part_file_path(&stale_target), &stale_part).unwrap();
        std::fs::write(&stale_target, vec![0u8; size]).unwrap();
        drop(mgr);

        *mode.lock().unwrap() = ServerMode::VersionV2;
        let mgr2 = DownloadManager::new(dl_dir.clone(), DownloaderConfig::default(), None).unwrap();
        mgr2.resume(999);
        let res5 = wait_for_terminal(&mgr2, 999);
        assert_eq!(res5.status, DownloadStatus::Completed);
        assert_eq!(res5.sha256_status.as_deref(), Some("Verified"));
        assert!(res5
            .notice
            .as_deref()
            .unwrap_or("")
            .contains("ETag/size mismatch"));

        mgr2.shutdown();
        let _ = std::fs::remove_dir_all(&dl_dir);
    }

    #[test]
    #[ignore]
    fn ram_peak_3_concurrent_512mb_downloads() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .build()
            .unwrap();

        let file_size: u64 = 512 * 1024 * 1024; // 512 MB per file (1.5 GB total across 3 concurrent)
        let block = Arc::new(vec![0x5Au8; 256 * 1024]);

        let url = rt.block_on(async move {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            tokio::spawn(async move {
                loop {
                    let Ok((mut sock, _)) = listener.accept().await else {
                        break;
                    };
                    let blk = Arc::clone(&block);
                    tokio::spawn(async move {
                        let mut req_buf = [0u8; 4096];
                        let n = sock.read(&mut req_buf).await.unwrap_or(0);
                        if n == 0 {
                            return;
                        }
                        let req_str = String::from_utf8_lossy(&req_buf[..n]);
                        let mut lines = req_str.lines();
                        let first = lines.next().unwrap_or("");
                        let is_head = first.starts_with("HEAD ");
                        let range_hdr = lines
                            .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                            .and_then(|l| l.split_once(':'))
                            .map(|x| x.1.trim().to_string());

                        if let Some(rh) = range_hdr.and_then(|s| s.strip_prefix("bytes=").map(str::to_string)) {
                            let (s_s, e_s) = rh.split_once('-').unwrap_or(("0", ""));
                            let start = s_s.parse::<u64>().unwrap_or(0).min(file_size - 1);
                            let end = if e_s.is_empty() {
                                file_size - 1
                            } else {
                                e_s.parse::<u64>().unwrap_or(file_size - 1).min(file_size - 1)
                            };
                            let len = end - start + 1;
                            let hdr = format!(
                                "HTTP/1.1 206 Partial Content\r\nAccept-Ranges: bytes\r\nETag: \"512m\"\r\nContent-Range: bytes {start}-{end}/{file_size}\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n"
                            );
                            if sock.write_all(hdr.as_bytes()).await.is_err() || is_head {
                                return;
                            }
                            let mut rem = len;
                            while rem > 0 {
                                let chunk = (rem as usize).min(blk.len());
                                if sock.write_all(&blk[..chunk]).await.is_err() {
                                    break;
                                }
                                rem -= chunk as u64;
                            }
                        } else {
                            let hdr = format!(
                                "HTTP/1.1 200 OK\r\nAccept-Ranges: bytes\r\nETag: \"512m\"\r\nContent-Length: {file_size}\r\nConnection: close\r\n\r\n"
                            );
                            let _ = sock.write_all(hdr.as_bytes()).await;
                        }
                    });
                }
            });
            format!("http://{addr}/large512.bin")
        });

        let dl_dir = std::env::temp_dir().join("lite_dl_ram_stress");
        let _ = std::fs::remove_dir_all(&dl_dir);

        let pid = std::process::id();
        let baseline = crate::memory_monitor::sample_process_tree(pid).main_private_ws_mb;

        let mgr = DownloadManager::new(
            dl_dir.clone(),
            DownloaderConfig {
                connections: 4,
                max_concurrent: 3,
                speed_limit_kbps: 0,
            },
            None,
        )
        .unwrap();

        let mut ids = Vec::new();
        for idx in 1..=3 {
            let id = mgr
                .enqueue_download(
                    DownloadRequest {
                        url: format!("{url}?f={idx}"),
                        suggested_name: Some(format!("stress_{idx}.bin")),
                        mime_type: String::from("application/octet-stream"),
                        referrer: None,
                        cookies: None,
                        expected_sha256: None,
                        source_tab_id: None,
                    },
                    None,
                )
                .unwrap();
            ids.push(id);
        }

        let mut peak_pws = baseline;
        let mut peak_pb = crate::memory_monitor::sample_process_tree(pid).main_private_mb;
        let started = std::time::Instant::now();

        loop {
            let sample = crate::memory_monitor::sample_process_tree(pid);
            peak_pws = peak_pws.max(sample.main_private_ws_mb);
            peak_pb = peak_pb.max(sample.main_private_mb);

            let views = mgr.list_views();
            let done_count = views
                .iter()
                .filter(|v| v.status == DownloadStatus::Completed)
                .count();
            let failed_count = views
                .iter()
                .filter(|v| v.status == DownloadStatus::Failed)
                .count();
            assert_eq!(failed_count, 0, "stress download failed: {views:?}");
            if done_count == 3 {
                break;
            }
            assert!(started.elapsed().as_secs() < 120, "stress timed out");
            std::thread::sleep(Duration::from_millis(100));
        }

        let after = crate::memory_monitor::sample_process_tree(pid).main_private_ws_mb;
        println!(
            "RAM_3X512MB: baseline_pws={baseline:.1}MB, peak_pws={peak_pws:.1}MB (delta=+{:.1}MB), peak_pb={peak_pb:.1}MB, after_pws={after:.1}MB, elapsed_ms={}",
            peak_pws - baseline,
            started.elapsed().as_millis()
        );
        // Must stay tiny (< 80 MB overhead for 1.5 GB concurrent downloads!)
        assert!(
            peak_pws - baseline < 80.0,
            "RAM grew too much: {baseline} -> {peak_pws}"
        );

        mgr.shutdown();
        let _ = std::fs::remove_dir_all(&dl_dir);
    }
}

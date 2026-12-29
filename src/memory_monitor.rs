#[cfg(windows)]
mod platform_win {
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tao::event_loop::EventLoopProxy;
use windows::Win32::Foundation::{CloseHandle, HANDLE, UNICODE_STRING};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
};

use crate::app::UserEvent;

#[link(name = "ntdll")]
extern "system" {
    fn NtQueryInformationProcess(
        process_handle: HANDLE,
        process_information_class: u32,
        process_information: *mut core::ffi::c_void,
        process_information_length: u32,
        return_length: *mut u32,
    ) -> i32;
}

const PROCESS_COMMAND_LINE_INFORMATION: u32 = 60;
const PROCESS_VM_COUNTERS_EX2: u32 = 91;

/// Matches Windows SDK `PROCESS_MEMORY_COUNTERS_EX2`.
#[repr(C)]
struct ProcessMemoryCountersEx2 {
    cb: u32,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
    private_usage: usize,
    private_working_set_size: usize,
    shared_commit_usage: u64,
}

/// Matches Windows `VM_COUNTERS_EX2` (subset up to PrivateWorkingSetSize) when available.
#[repr(C)]
struct VmCountersEx2 {
    counters_ex: [usize; 12],
    private_working_set_size: usize,
    shared_commit_usage: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct MemoryReport {
    pub main_private_ws_mb: f64,
    pub main_private_mb: f64,
    pub main_ws_mb: f64,
    pub browser_private_ws_mb: f64,
    pub gpu_private_ws_mb: f64,
    pub renderers_private_ws_mb: f64,
    pub utility_private_ws_mb: f64,
    pub total_private_ws_mb: f64,
    pub total_private_mb: f64,
    pub total_ws_mb: f64,
    /// Estimated paged/compressed commit delta (`max(0, PrivateBytes - PrivateWS)`).
    pub compressed_or_paged_mb: f64,
    pub renderer_count: usize,
    pub process_count: usize,
    pub downloader_active: usize,
    pub downloader_pws_mb: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChildRole {
    Browser,
    Gpu,
    Renderer,
    Utility,
}

struct ProcNode {
    pid: u32,
    parent_pid: u32,
    exe_name: String,
}

struct ProcMemSample {
    private_ws_mb: f64,
    private_bytes_mb: f64,
    working_set_mb: f64,
}

/// Spawns a background thread that samples memory every 2 seconds and logs to CSV.
pub fn start_monitor(
    proxy: EventLoopProxy<UserEvent>,
    tab_count: Arc<AtomicUsize>,
    dl_active_count: Arc<AtomicUsize>,
    csv_path: PathBuf,
) {
    if let Some(parent) = csv_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if !csv_path.exists() {
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&csv_path)
        {
            let _ = writeln!(
                file,
                "timestamp_unix,tabs,main_pws_mb,browser_pws_mb,gpu_pws_mb,renderers_pws_mb,utility_pws_mb,total_private_ws_mb,total_private_bytes_mb,total_ws_mb,compressed_or_paged_mb,dl_active,dl_pws_mb"
            );
        }
    }

    std::thread::Builder::new()
        .name(String::from("memory-monitor"))
        .spawn(move || {
            // Let the first window paint finish before walking the process tree and writing CSV.
            std::thread::sleep(Duration::from_millis(800));
            let root_pid = std::process::id();
            loop {
                let mut report = sample_process_tree(root_pid);
                let dl_active = dl_active_count.load(Ordering::Relaxed);
                report.downloader_active = dl_active;
                report.downloader_pws_mb = if dl_active > 0 {
                    report.main_private_ws_mb
                } else {
                    0.0
                };
                let tabs = tab_count.load(Ordering::Relaxed);
                append_csv(&csv_path, tabs, &report);

                if proxy.send_event(UserEvent::MemorySnapshot(report)).is_err() {
                    break;
                }
                let sleep_secs = if tabs <= 1 && dl_active == 0 { 8 } else { 2 };
                std::thread::sleep(Duration::from_secs(sleep_secs));
            }
        })
        .ok();
}

pub fn sample_process_tree(root_pid: u32) -> MemoryReport {
    let nodes = snapshot_processes();
    let mut children_by_parent: HashMap<u32, Vec<&ProcNode>> = HashMap::new();
    for node in &nodes {
        children_by_parent
            .entry(node.parent_pid)
            .or_default()
            .push(node);
    }

    let mut visited: HashSet<u32> = HashSet::new();
    let mut queue: VecDeque<u32> = VecDeque::new();
    visited.insert(root_pid);
    queue.push_back(root_pid);

    let mut report = MemoryReport {
        main_private_ws_mb: 0.0,
        main_private_mb: 0.0,
        main_ws_mb: 0.0,
        browser_private_ws_mb: 0.0,
        gpu_private_ws_mb: 0.0,
        renderers_private_ws_mb: 0.0,
        utility_private_ws_mb: 0.0,
        total_private_ws_mb: 0.0,
        total_private_mb: 0.0,
        total_ws_mb: 0.0,
        compressed_or_paged_mb: 0.0,
        renderer_count: 0,
        process_count: 0,
        downloader_active: 0,
        downloader_pws_mb: 0.0,
    };

    if let Some(m) = query_process_memory(root_pid) {
        report.main_private_ws_mb = m.private_ws_mb;
        report.main_private_mb = m.private_bytes_mb;
        report.main_ws_mb = m.working_set_mb;
        report.total_private_ws_mb += m.private_ws_mb;
        report.total_private_mb += m.private_bytes_mb;
        report.total_ws_mb += m.working_set_mb;
        report.process_count += 1;
    }

    while let Some(pid) = queue.pop_front() {
        if let Some(children) = children_by_parent.get(&pid) {
            for child in children {
                if !visited.insert(child.pid) {
                    continue;
                }
                queue.push_back(child.pid);

                if child.exe_name.eq_ignore_ascii_case("msedgewebview2.exe") {
                    if let Some(m) = query_process_memory(child.pid) {
                        report.total_private_ws_mb += m.private_ws_mb;
                        report.total_private_mb += m.private_bytes_mb;
                        report.total_ws_mb += m.working_set_mb;
                        report.process_count += 1;

                        match classify_webview_process(child.pid) {
                            ChildRole::Browser => report.browser_private_ws_mb += m.private_ws_mb,
                            ChildRole::Gpu => report.gpu_private_ws_mb += m.private_ws_mb,
                            ChildRole::Renderer => {
                                report.renderers_private_ws_mb += m.private_ws_mb;
                                report.renderer_count += 1;
                            }
                            ChildRole::Utility => report.utility_private_ws_mb += m.private_ws_mb,
                        }
                    }
                }
            }
        }
    }

    report.compressed_or_paged_mb =
        round1((report.total_private_mb - report.total_private_ws_mb).max(0.0));
    report.main_private_ws_mb = round1(report.main_private_ws_mb);
    report.main_private_mb = round1(report.main_private_mb);
    report.main_ws_mb = round1(report.main_ws_mb);
    report.browser_private_ws_mb = round1(report.browser_private_ws_mb);
    report.gpu_private_ws_mb = round1(report.gpu_private_ws_mb);
    report.renderers_private_ws_mb = round1(report.renderers_private_ws_mb);
    report.utility_private_ws_mb = round1(report.utility_private_ws_mb);
    report.total_private_ws_mb = round1(report.total_private_ws_mb);
    report.total_private_mb = round1(report.total_private_mb);
    report.total_ws_mb = round1(report.total_ws_mb);

    report
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn snapshot_processes() -> Vec<ProcNode> {
    let mut result = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return result;
        };
        let mut entry: PROCESSENTRY32W = zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;

        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let exe_name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                result.push(ProcNode {
                    pid: entry.th32ProcessID,
                    parent_pid: entry.th32ParentProcessID,
                    exe_name,
                });
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    result
}

fn query_process_memory(pid: u32) -> Option<ProcMemSample> {
    unsafe {
        let handle = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
            false,
            pid,
        )
        .or_else(|_| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid))
        .ok()?;

        let mb = 1024.0 * 1024.0;

        let mut ex2: ProcessMemoryCountersEx2 = zeroed();
        ex2.cb = size_of::<ProcessMemoryCountersEx2>() as u32;
        if GetProcessMemoryInfo(
            handle,
            (&mut ex2 as *mut ProcessMemoryCountersEx2).cast(),
            ex2.cb,
        )
        .is_ok()
        {
            let _ = CloseHandle(handle);
            return Some(ProcMemSample {
                private_ws_mb: ex2.private_working_set_size as f64 / mb,
                private_bytes_mb: ex2.private_usage as f64 / mb,
                working_set_mb: ex2.working_set_size as f64 / mb,
            });
        }

        // Fallback for older Windows builds: EX + NtQueryInformationProcess(ProcessVmCountersEx2)
        let mut pmc: PROCESS_MEMORY_COUNTERS_EX = zeroed();
        pmc.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ok = GetProcessMemoryInfo(
            handle,
            (&mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            pmc.cb,
        )
        .is_ok();

        let mut pws_bytes = pmc.WorkingSetSize;
        let mut vm2: VmCountersEx2 = zeroed();
        let mut ret_len = 0u32;
        if NtQueryInformationProcess(
            handle,
            PROCESS_VM_COUNTERS_EX2,
            (&mut vm2 as *mut VmCountersEx2).cast(),
            size_of::<VmCountersEx2>() as u32,
            &mut ret_len,
        ) == 0
            && vm2.private_working_set_size > 0
        {
            pws_bytes = vm2.private_working_set_size;
        }

        let _ = CloseHandle(handle);

        if ok {
            Some(ProcMemSample {
                private_ws_mb: pws_bytes as f64 / mb,
                private_bytes_mb: pmc.PrivateUsage as f64 / mb,
                working_set_mb: pmc.WorkingSetSize as f64 / mb,
            })
        } else {
            None
        }
    }
}

fn classify_webview_process(pid: u32) -> ChildRole {
    let Some(cmd) = query_command_line(pid) else {
        return ChildRole::Browser;
    };
    if let Some(idx) = cmd.find("--type=") {
        let rest = &cmd[idx + 7..];
        let role = rest.split_whitespace().next().unwrap_or("");
        if role.starts_with("renderer") {
            return ChildRole::Renderer;
        } else if role.starts_with("gpu-process") {
            return ChildRole::Gpu;
        } else if role.starts_with("utility") || role.starts_with("crashpad") {
            return ChildRole::Utility;
        }
    }
    ChildRole::Browser
}

fn query_command_line(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
            .or_else(|_| OpenProcess(PROCESS_QUERY_INFORMATION, false, pid))
            .ok()?;

        let mut needed: u32 = 0;
        let _ = NtQueryInformationProcess(
            handle,
            PROCESS_COMMAND_LINE_INFORMATION,
            core::ptr::null_mut(),
            0,
            &mut needed,
        );
        if needed == 0 || needed > 65536 {
            let _ = CloseHandle(handle);
            return None;
        }

        let buf_len = (needed as usize).div_ceil(size_of::<u64>());
        let mut buf = vec![0u64; buf_len];
        let buf_bytes = buf.len() * size_of::<u64>();
        if buf_bytes < size_of::<UNICODE_STRING>() {
            let _ = CloseHandle(handle);
            return None;
        }
        let status = NtQueryInformationProcess(
            handle,
            PROCESS_COMMAND_LINE_INFORMATION,
            buf.as_mut_ptr().cast(),
            buf_bytes as u32,
            &mut needed,
        );
        let _ = CloseHandle(handle);

        if status != 0 {
            return None;
        }

        let ustr = &*(buf.as_ptr().cast::<UNICODE_STRING>());
        if ustr.Buffer.is_null() || ustr.Length == 0 {
            return None;
        }
        let buf_start = buf.as_ptr() as usize;
        let buf_end = buf_start.saturating_add(buf_bytes);
        let str_start = ustr.Buffer.0 as usize;
        let str_len = ustr.Length as usize;
        let str_end = str_start.checked_add(str_len)?;
        if str_start < buf_start
            || str_end > buf_end
            || !str_start.is_multiple_of(core::mem::align_of::<u16>())
            || !str_len.is_multiple_of(2)
        {
            return None;
        }
        let slice = core::slice::from_raw_parts(ustr.Buffer.0, str_len / 2);
        Some(String::from_utf16_lossy(slice))
    }
}

fn append_csv(path: &PathBuf, tabs: usize, report: &MemoryReport) {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(
            file,
            "{ts},{tabs},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{},{:.1}",
            report.main_private_ws_mb,
            report.browser_private_ws_mb,
            report.gpu_private_ws_mb,
            report.renderers_private_ws_mb,
            report.utility_private_ws_mb,
            report.total_private_ws_mb,
            report.total_private_mb,
            report.total_ws_mb,
            report.compressed_or_paged_mb,
            report.downloader_active,
            report.downloader_pws_mb
        );
    }
}

}
#[cfg(windows)]
pub use platform_win::*;

#[cfg(not(windows))]
mod platform_linux {
    use std::fs::{self, OpenOptions};
    use std::io::Write;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use serde::Serialize;
    use tao::event_loop::EventLoopProxy;

    use crate::app::UserEvent;

    #[derive(Debug, Clone, Default, Serialize)]
    pub struct MemoryReport {
        pub main_private_ws_mb: f64,
        pub main_private_mb: f64,
        pub main_ws_mb: f64,
        pub browser_private_ws_mb: f64,
        pub gpu_private_ws_mb: f64,
        pub renderers_private_ws_mb: f64,
        pub utility_private_ws_mb: f64,
        pub total_private_ws_mb: f64,
        pub total_private_mb: f64,
        pub total_ws_mb: f64,
        pub compressed_or_paged_mb: f64,
        pub renderer_count: usize,
        pub process_count: usize,
        pub downloader_active: usize,
        pub downloader_pws_mb: f64,
    }

    pub fn start_monitor(
        proxy: EventLoopProxy<UserEvent>,
        _tab_count: Arc<AtomicUsize>,
        dl_active_count: Arc<AtomicUsize>,
        csv_path: PathBuf,
    ) {
        if let Some(parent) = csv_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        std::thread::spawn(move || loop {
            let mut report = sample_process_tree(std::process::id());
            report.downloader_active = dl_active_count.load(Ordering::Relaxed);
            if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&csv_path) {
                let ts = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let _ = writeln!(f, "{ts},{:.1},{:.1}", report.total_private_ws_mb, report.total_ws_mb);
            }
            if proxy.send_event(UserEvent::MemorySnapshot(report)).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_secs(2));
        });
    }

    pub fn sample_process_tree(_root_pid: u32) -> MemoryReport {
        let mut rss_kb = 0.0f64;
        let mut data_kb = 0.0f64;
        if let Ok(status) = fs::read_to_string("/proc/self/status") {
            for line in status.lines() {
                if let Some(rest) = line.strip_prefix("VmRSS:") {
                    rss_kb = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                } else if let Some(rest) = line.strip_prefix("VmData:") {
                    data_kb = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                }
            }
        }
        let rss_mb = (rss_kb / 1024.0 * 10.0).round() / 10.0;
        let data_mb = (data_kb / 1024.0 * 10.0).round() / 10.0;
        MemoryReport {
            main_private_ws_mb: rss_mb,
            main_private_mb: data_mb,
            main_ws_mb: rss_mb,
            total_private_ws_mb: rss_mb,
            total_private_mb: data_mb,
            total_ws_mb: rss_mb,
            process_count: 1,
            ..Default::default()
        }
    }
}

#[cfg(not(windows))]
pub use platform_linux::*;
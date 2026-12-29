#[cfg(windows)]
mod platform_win {
use std::collections::HashSet;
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

#[derive(Clone, Copy)]
struct ProcNode {
    pid: u32,
    parent_pid: u32,
    is_webview: bool,
}

#[derive(Default)]
struct SampleScratch {
    nodes: Vec<ProcNode>,
    visited: HashSet<u32>,
    stack: Vec<u32>,
    cmd_buf: Vec<u64>,
}

struct ProcMemSample {
    private_ws_mb: f64,
    private_bytes_mb: f64,
    working_set_mb: f64,
}

/// Pre-encoded UTF-16 lowercase `"msedgewebview2.exe"` for zero-alloc matching.
const WEBVIEW_EXE_UTF16: [u16; 18] = [
    b'm' as u16,
    b's' as u16,
    b'e' as u16,
    b'd' as u16,
    b'g' as u16,
    b'e' as u16,
    b'w' as u16,
    b'e' as u16,
    b'b' as u16,
    b'v' as u16,
    b'i' as u16,
    b'e' as u16,
    b'w' as u16,
    b'2' as u16,
    b'.' as u16,
    b'e' as u16,
    b'x' as u16,
    b'e' as u16,
];

const CMD_TYPE_FLAG_UTF16: [u16; 7] = [
    b'-' as u16,
    b'-' as u16,
    b't' as u16,
    b'y' as u16,
    b'p' as u16,
    b'e' as u16,
    b'=' as u16,
];

const ROLE_RENDERER_UTF16: [u16; 8] = [
    b'r' as u16,
    b'e' as u16,
    b'n' as u16,
    b'd' as u16,
    b'e' as u16,
    b'r' as u16,
    b'e' as u16,
    b'r' as u16,
];

const ROLE_GPU_UTF16: [u16; 11] = [
    b'g' as u16,
    b'p' as u16,
    b'u' as u16,
    b'-' as u16,
    b'p' as u16,
    b'r' as u16,
    b'o' as u16,
    b'c' as u16,
    b'e' as u16,
    b's' as u16,
    b's' as u16,
];

const ROLE_UTILITY_UTF16: [u16; 7] = [
    b'u' as u16,
    b't' as u16,
    b'i' as u16,
    b'l' as u16,
    b'i' as u16,
    b't' as u16,
    b'y' as u16,
];

const ROLE_CRASHPAD_UTF16: [u16; 8] = [
    b'c' as u16,
    b'r' as u16,
    b'a' as u16,
    b's' as u16,
    b'h' as u16,
    b'p' as u16,
    b'a' as u16,
    b'd' as u16,
];

#[inline]
fn utf16_eq_ascii_ignore_case(slice: &[u16], lower_ascii: &[u16]) -> bool {
    if slice.len() != lower_ascii.len() {
        return false;
    }
    slice
        .iter()
        .zip(lower_ascii.iter())
        .all(|(&a, &b)| {
            let la = if a >= b'A' as u16 && a <= b'Z' as u16 {
                a + 32
            } else {
                a
            };
            la == b
        })
}

#[inline]
fn utf16_starts_with(slice: &[u16], prefix: &[u16]) -> bool {
    slice.len() >= prefix.len() && slice[..prefix.len()] == *prefix
}

#[inline]
fn classify_from_cmdline_utf16(slice: &[u16]) -> ChildRole {
    let flag_len = CMD_TYPE_FLAG_UTF16.len();
    if slice.len() < flag_len {
        return ChildRole::Browser;
    }
    let mut i = 0;
    let limit = slice.len() - flag_len;
    while i <= limit {
        if slice[i..i + flag_len] == CMD_TYPE_FLAG_UTF16 {
            let rest = &slice[i + flag_len..];
            // Skip leading ASCII whitespace if any
            let start = rest
                .iter()
                .position(|&c| c != b' ' as u16 && c != b'\t' as u16)
                .unwrap_or(rest.len());
            let role = &rest[start..];
            if utf16_starts_with(role, &ROLE_RENDERER_UTF16) {
                return ChildRole::Renderer;
            } else if utf16_starts_with(role, &ROLE_GPU_UTF16) {
                return ChildRole::Gpu;
            } else if utf16_starts_with(role, &ROLE_UTILITY_UTF16)
                || utf16_starts_with(role, &ROLE_CRASHPAD_UTF16)
            {
                return ChildRole::Utility;
            }
            return ChildRole::Browser;
        }
        i += 1;
    }
    ChildRole::Browser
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
            let mut scratch = SampleScratch::default();
            loop {
                let mut report = sample_process_tree_with_scratch(root_pid, &mut scratch);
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
    let mut scratch = SampleScratch::default();
    sample_process_tree_with_scratch(root_pid, &mut scratch)
}

fn sample_process_tree_with_scratch(root_pid: u32, scratch: &mut SampleScratch) -> MemoryReport {
    snapshot_processes_into(&mut scratch.nodes);
    scratch.nodes.sort_unstable_by_key(|n| n.parent_pid);

    scratch.visited.clear();
    scratch.stack.clear();
    scratch.visited.insert(root_pid);
    scratch.stack.push(root_pid);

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

    if let Some((m, _)) = query_process_memory_and_role(root_pid, false, &mut scratch.cmd_buf) {
        report.main_private_ws_mb = m.private_ws_mb;
        report.main_private_mb = m.private_bytes_mb;
        report.main_ws_mb = m.working_set_mb;
        report.total_private_ws_mb += m.private_ws_mb;
        report.total_private_mb += m.private_bytes_mb;
        report.total_ws_mb += m.working_set_mb;
        report.process_count += 1;
    }

    while let Some(pid) = scratch.stack.pop() {
        let start = scratch.nodes.partition_point(|n| n.parent_pid < pid);
        let mut idx = start;
        while idx < scratch.nodes.len() && scratch.nodes[idx].parent_pid == pid {
            let child = scratch.nodes[idx];
            idx += 1;
            if !scratch.visited.insert(child.pid) {
                continue;
            }
            scratch.stack.push(child.pid);

            if child.is_webview {
                if let Some((m, role)) =
                    query_process_memory_and_role(child.pid, true, &mut scratch.cmd_buf)
                {
                    report.total_private_ws_mb += m.private_ws_mb;
                    report.total_private_mb += m.private_bytes_mb;
                    report.total_ws_mb += m.working_set_mb;
                    report.process_count += 1;

                    match role {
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

fn snapshot_processes_into(result: &mut Vec<ProcNode>) {
    result.clear();
    if result.capacity() < 256 {
        result.reserve(256 - result.capacity());
    }
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return;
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
                let is_webview =
                    utf16_eq_ascii_ignore_case(&entry.szExeFile[..len], &WEBVIEW_EXE_UTF16);
                result.push(ProcNode {
                    pid: entry.th32ProcessID,
                    parent_pid: entry.th32ParentProcessID,
                    is_webview,
                });
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
}

fn query_process_memory_and_role(
    pid: u32,
    need_role: bool,
    cmd_buf: &mut Vec<u64>,
) -> Option<(ProcMemSample, ChildRole)> {
    unsafe {
        let handle = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
            false,
            pid,
        )
        .or_else(|_| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid))
        .ok()?;

        let role = if need_role {
            classify_webview_with_handle(handle, pid, cmd_buf)
        } else {
            ChildRole::Browser
        };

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
            return Some((
                ProcMemSample {
                    private_ws_mb: ex2.private_working_set_size as f64 / mb,
                    private_bytes_mb: ex2.private_usage as f64 / mb,
                    working_set_mb: ex2.working_set_size as f64 / mb,
                },
                role,
            ));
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
            Some((
                ProcMemSample {
                    private_ws_mb: pws_bytes as f64 / mb,
                    private_bytes_mb: pmc.PrivateUsage as f64 / mb,
                    working_set_mb: pmc.WorkingSetSize as f64 / mb,
                },
                role,
            ))
        } else {
            None
        }
    }
}

fn classify_webview_with_handle(handle: HANDLE, pid: u32, cmd_buf: &mut Vec<u64>) -> ChildRole {
    if let Some(role) = query_role_from_handle(handle, cmd_buf) {
        return role;
    }
    unsafe {
        if let Ok(fallback) = OpenProcess(PROCESS_QUERY_INFORMATION, false, pid) {
            let role = query_role_from_handle(fallback, cmd_buf);
            let _ = CloseHandle(fallback);
            if let Some(role) = role {
                return role;
            }
        }
    }
    ChildRole::Browser
}

fn query_role_from_handle(handle: HANDLE, buf: &mut Vec<u64>) -> Option<ChildRole> {
    unsafe {
        if buf.len() < 256 {
            buf.resize(256, 0);
        }
        let mut needed: u32 = 0;
        let mut status = NtQueryInformationProcess(
            handle,
            PROCESS_COMMAND_LINE_INFORMATION,
            buf.as_mut_ptr().cast(),
            (buf.len() * size_of::<u64>()) as u32,
            &mut needed,
        );
        if status != 0 {
            if needed == 0 || needed > 65536 {
                return None;
            }
            let buf_len = (needed as usize).div_ceil(size_of::<u64>());
            if buf.len() < buf_len {
                buf.resize(buf_len, 0);
            }
            if buf.len() * size_of::<u64>() < size_of::<UNICODE_STRING>() {
                return None;
            }
            status = NtQueryInformationProcess(
                handle,
                PROCESS_COMMAND_LINE_INFORMATION,
                buf.as_mut_ptr().cast(),
                (buf.len() * size_of::<u64>()) as u32,
                &mut needed,
            );
            if status != 0 {
                return None;
            }
        }

        let buf_bytes = buf.len() * size_of::<u64>();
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
        Some(classify_from_cmdline_utf16(slice))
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
        std::thread::spawn(move || {
            let mut status_buf = String::with_capacity(4096);
            loop {
                let mut report = sample_process_tree_into(&mut status_buf);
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
            }
        });
    }

    pub fn sample_process_tree(_root_pid: u32) -> MemoryReport {
        let mut status_buf = String::with_capacity(4096);
        sample_process_tree_into(&mut status_buf)
    }

    fn sample_process_tree_into(status_buf: &mut String) -> MemoryReport {
        use std::io::Read;

        let mut rss_kb = 0.0f64;
        let mut data_kb = 0.0f64;
        status_buf.clear();
        if let Ok(mut file) = fs::File::open("/proc/self/status") {
            if file.read_to_string(status_buf).is_ok() {
                for line in status_buf.lines() {
                    if let Some(rest) = line.strip_prefix("VmRSS:") {
                        rss_kb = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    } else if let Some(rest) = line.strip_prefix("VmData:") {
                        data_kb = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    }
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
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

#[derive(Debug, Clone, Serialize)]
pub struct MemoryReport {
    pub main_private_mb: f64,
    pub main_ws_mb: f64,
    pub browser_private_mb: f64,
    pub gpu_private_mb: f64,
    pub renderers_private_mb: f64,
    pub utility_private_mb: f64,
    pub total_private_mb: f64,
    pub total_ws_mb: f64,
    pub renderer_count: usize,
    pub process_count: usize,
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

/// Spawns a background thread that samples memory every 2 seconds and logs to CSV.
pub fn start_monitor(
    proxy: EventLoopProxy<UserEvent>,
    tab_count: Arc<AtomicUsize>,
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
                "timestamp_unix,tabs,main_private_mb,browser_private_mb,gpu_private_mb,renderers_private_mb,utility_private_mb,total_private_mb,total_ws_mb"
            );
        }
    }

    std::thread::Builder::new()
        .name(String::from("memory-monitor"))
        .spawn(move || {
            let root_pid = std::process::id();
            loop {
                let report = sample_process_tree(root_pid);
                let tabs = tab_count.load(Ordering::Relaxed);
                append_csv(&csv_path, tabs, &report);

                if proxy.send_event(UserEvent::MemorySnapshot(report)).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        })
        .ok();
}

pub fn sample_process_tree(root_pid: u32) -> MemoryReport {
    let nodes = snapshot_processes();
    let mut children_by_parent: HashMap<u32, Vec<&ProcNode>> = HashMap::new();
    let mut by_pid: HashMap<u32, &ProcNode> = HashMap::new();

    for node in &nodes {
        by_pid.insert(node.pid, node);
        children_by_parent
            .entry(node.parent_pid)
            .or_default()
            .push(node);
    }

    // BFS from our own PID to collect only our descendants.
    let mut visited: HashSet<u32> = HashSet::new();
    let mut queue: VecDeque<u32> = VecDeque::new();
    visited.insert(root_pid);
    queue.push_back(root_pid);

    let mut report = MemoryReport {
        main_private_mb: 0.0,
        main_ws_mb: 0.0,
        browser_private_mb: 0.0,
        gpu_private_mb: 0.0,
        renderers_private_mb: 0.0,
        utility_private_mb: 0.0,
        total_private_mb: 0.0,
        total_ws_mb: 0.0,
        renderer_count: 0,
        process_count: 0,
    };

    if let Some((priv_mb, ws_mb)) = query_process_memory(root_pid) {
        report.main_private_mb = priv_mb;
        report.main_ws_mb = ws_mb;
        report.total_private_mb += priv_mb;
        report.total_ws_mb += ws_mb;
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
                    if let Some((priv_mb, ws_mb)) = query_process_memory(child.pid) {
                        report.total_private_mb += priv_mb;
                        report.total_ws_mb += ws_mb;
                        report.process_count += 1;

                        match classify_webview_process(child.pid) {
                            ChildRole::Browser => report.browser_private_mb += priv_mb,
                            ChildRole::Gpu => report.gpu_private_mb += priv_mb,
                            ChildRole::Renderer => {
                                report.renderers_private_mb += priv_mb;
                                report.renderer_count += 1;
                            }
                            ChildRole::Utility => report.utility_private_mb += priv_mb,
                        }
                    }
                }
            }
        }
    }

    report.main_private_mb = round1(report.main_private_mb);
    report.main_ws_mb = round1(report.main_ws_mb);
    report.browser_private_mb = round1(report.browser_private_mb);
    report.gpu_private_mb = round1(report.gpu_private_mb);
    report.renderers_private_mb = round1(report.renderers_private_mb);
    report.utility_private_mb = round1(report.utility_private_mb);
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

fn query_process_memory(pid: u32) -> Option<(f64, f64)> {
    unsafe {
        let handle = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
            false,
            pid,
        )
        .or_else(|_| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid))
        .ok()?;

        let mut pmc: PROCESS_MEMORY_COUNTERS_EX = zeroed();
        pmc.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ok = GetProcessMemoryInfo(
            handle,
            (&mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            pmc.cb,
        )
        .is_ok();
        let _ = CloseHandle(handle);

        if ok {
            let mb = 1024.0 * 1024.0;
            Some((pmc.PrivateUsage as f64 / mb, pmc.WorkingSetSize as f64 / mb))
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

        let mut buf = vec![0u8; needed as usize];
        let status = NtQueryInformationProcess(
            handle,
            PROCESS_COMMAND_LINE_INFORMATION,
            buf.as_mut_ptr().cast(),
            needed,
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
        let slice = core::slice::from_raw_parts(ustr.Buffer.0, (ustr.Length / 2) as usize);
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
            "{ts},{tabs},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1}",
            report.main_private_mb,
            report.browser_private_mb,
            report.gpu_private_mb,
            report.renderers_private_mb,
            report.utility_private_mb,
            report.total_private_mb,
            report.total_ws_mb
        );
    }
}

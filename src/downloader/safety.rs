use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreDownloadVerdict {
    Allow,
    Block(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanVerdict {
    Clean,
    Threat(String),
    Unavailable(String),
}

const BIDI_CHARS: &[char] = &[
    '\u{200E}', '\u{200F}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}', '\u{202E}', '\u{2066}',
    '\u{2067}', '\u{2068}', '\u{2069}',
];

const DANGEROUS_FINAL_EXTS: &[&str] = &[
    "scr", "pif", "hta", "vbs", "vbe", "jse", "wsf", "wsh", "reg", "scf", "lnk", "cpl", "com",
];

const DECOY_DOC_EXTS: &[&str] = &[
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "jpg", "jpeg", "png", "gif", "txt", "mp3",
    "mp4", "zip", "rar", "csv",
];

const EXEC_FINAL_EXTS: &[&str] = &[
    "exe", "msi", "bat", "cmd", "ps1", "scr", "pif", "hta", "vbs", "vbe", "js", "jse", "wsf",
    "wsh", "com", "cpl", "dll", "lnk",
];

/// Runs fast, zero-RAM static safety checks before downloading any bytes to disk.
pub fn assess_pre_download(url: &str, file_name: &str, _mime_type: &str) -> PreDownloadVerdict {
    let lower_url = url.trim().to_ascii_lowercase();
    if !lower_url.starts_with("http://") && !lower_url.starts_with("https://") {
        return PreDownloadVerdict::Block(String::from(
            "Blocked unsafe download scheme (only http/https allowed).",
        ));
    }

    if file_name.contains('\0') || url.contains('\0') {
        return PreDownloadVerdict::Block(String::from(
            "Blocked malformed download containing null byte.",
        ));
    }

    if file_name.chars().any(|c| BIDI_CHARS.contains(&c)) {
        return PreDownloadVerdict::Block(String::from(
            "Blocked spoofed filename containing hidden BiDi/RTL override characters.",
        ));
    }

    let sanitized = crate::downloader::state::sanitize_filename(file_name);
    let lower_name = sanitized.trim().to_ascii_lowercase();
    let parts: Vec<&str> = lower_name.split('.').collect();
    if parts.len() >= 2 {
        let last_ext = parts[parts.len() - 1];
        if DANGEROUS_FINAL_EXTS.contains(&last_ext) {
            return PreDownloadVerdict::Block(format!(
                "Blocked high-risk executable/script file type (.{last_ext})."
            ));
        }
        if parts.len() >= 3 && EXEC_FINAL_EXTS.contains(&last_ext) {
            let prev_ext = parts[parts.len() - 2];
            if DECOY_DOC_EXTS.contains(&prev_ext) {
                return PreDownloadVerdict::Block(format!(
                    "Blocked disguised double-extension file (.{prev_ext}.{last_ext})."
                ));
            }
        }
    }

    PreDownloadVerdict::Allow
}

#[cfg(windows)]
fn find_defender_mpcmdrun() -> Option<PathBuf> {
    if let Ok(pf) = std::env::var("ProgramFiles") {
        let p = PathBuf::from(pf).join("Windows Defender").join("MpCmdRun.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    let platform_root = PathBuf::from(r"C:\ProgramData\Microsoft\Windows Defender\Platform");
    if let Ok(entries) = std::fs::read_dir(platform_root) {
        let mut dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join("MpCmdRun.exe"))
            .filter(|p| p.is_file())
            .collect();
        dirs.sort();
        if let Some(latest) = dirs.pop() {
            return Some(latest);
        }
    }
    None
}

/// Scans a downloaded file with Windows Defender (`MpCmdRun.exe -Scan -ScanType 3`).
/// Zero extra resident RAM: runs only on completed files before exposing them to the user.
#[cfg(windows)]
pub fn scan_file_with_defender(path: &Path) -> ScanVerdict {
    let Some(exe) = find_defender_mpcmdrun() else {
        return ScanVerdict::Unavailable(String::from("Windows Defender CLI not found"));
    };
    let output = Command::new(exe)
        .args(["-Scan", "-ScanType", "3", "-File"])
        .arg(path)
        .arg("-DisableRemediation")
        .output();
    match output {
        Ok(out) => {
            let code = out.status.code().unwrap_or(-1);
            let text = String::from_utf8_lossy(&out.stdout);
            let lower = text.to_ascii_lowercase();
            if code == 2 || lower.contains("found 1 threat") || lower.contains("found ") && lower.contains("threat") && !lower.contains("found no threats") {
                let line = text
                    .lines()
                    .find(|l| l.to_ascii_lowercase().contains("threat"))
                    .unwrap_or("Threat detected by Windows Defender")
                    .trim()
                    .to_string();
                ScanVerdict::Threat(line)
            } else if code == 0 {
                ScanVerdict::Clean
            } else {
                ScanVerdict::Unavailable(format!("Defender scan exited with code {code}"))
            }
        }
        Err(e) => ScanVerdict::Unavailable(format!("Failed to invoke Defender: {e}")),
    }
}

/// On Linux, optionally scans completed downloads with ClamAV (`clamscan`) if installed.
#[cfg(not(windows))]
pub fn scan_file_with_defender(path: &Path) -> ScanVerdict {
    match Command::new("clamscan").args(["--no-summary"]).arg(path).output() {
        Ok(out) => match out.status.code() {
            Some(0) => ScanVerdict::Clean,
            Some(1) => {
                let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                ScanVerdict::Threat(if text.is_empty() {
                    String::from("Threat detected by ClamAV")
                } else {
                    text
                })
            }
            _ => ScanVerdict::Unavailable(String::from("clamscan returned an error")),
        },
        Err(_) => ScanVerdict::Unavailable(String::from("ClamAV (clamscan) not installed")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_double_extension_bidi_and_dangerous_scripts() {
        assert!(matches!(
            assess_pre_download("https://example.com/a", "invoice.pdf.exe", "application/octet-stream"),
            PreDownloadVerdict::Block(_)
        ));
        assert!(matches!(
            assess_pre_download("https://example.com/a", "invoice.pdf.exe.", "application/octet-stream"),
            PreDownloadVerdict::Block(_)
        ));
        assert!(matches!(
            assess_pre_download("https://example.com/a", "evil.scr.", "application/octet-stream"),
            PreDownloadVerdict::Block(_)
        ));
        assert!(matches!(
            assess_pre_download("https://example.com/a", "game.scr", "application/octet-stream"),
            PreDownloadVerdict::Block(_)
        ));
        assert!(matches!(
            assess_pre_download("https://example.com/a", "photo\u{202E}gpj.exe", "application/octet-stream"),
            PreDownloadVerdict::Block(_)
        ));
        assert!(matches!(
            assess_pre_download("file:///C:/a.exe", "a.exe", "application/octet-stream"),
            PreDownloadVerdict::Block(_)
        ));
        assert_eq!(
            assess_pre_download("https://example.com/report.pdf", "report.pdf", "application/pdf"),
            PreDownloadVerdict::Allow
        );
        assert_eq!(
            assess_pre_download("https://example.com/app.exe", "installer.exe", "application/octet-stream"),
            PreDownloadVerdict::Allow
        );
    }

    #[test]
    fn blocks_null_bytes_lrm_rlm_and_trailing_space_dot_tricks() {
        for bad_name in [
            "report.pdf\0.exe",
            "doc\u{200E}.pdf",
            "doc\u{200F}.exe",
            "photo\u{2066}.exe",
            "invoice.pdf.exe. .",
            "evil.hta   ",
            "notes.txt.vbs.",
            "sheet.xlsx.ps1",
            "archive.zip.lnk.",
        ] {
            assert!(
                matches!(
                    assess_pre_download("https://example.com/f", bad_name, "application/octet-stream"),
                    PreDownloadVerdict::Block(_)
                ),
                "expected block for filename: {bad_name:?}"
            );
        }
        for bad_url in [
            "javascript:alert(1)",
            "vbscript:msgbox(1)",
            "data:text/html,hi",
            "ftp://example.com/a.zip",
            "https://example.com/a\0b",
        ] {
            assert!(
                matches!(
                    assess_pre_download(bad_url, "safe.pdf", "application/pdf"),
                    PreDownloadVerdict::Block(_)
                ),
                "expected block for url: {bad_url:?}"
            );
        }
    }
}

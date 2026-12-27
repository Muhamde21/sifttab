use std::fs;
#[cfg(windows)]
use std::fs::OpenOptions;
#[cfg(windows)]
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::downloader::segment::{SegmentState, IO_BUFFER_SIZE};

const WINDOWS_RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DownloadStatus {
    Queued,
    Probing,
    Downloading,
    Paused,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeMetadata {
    pub final_url: String,
    pub total_size: Option<u64>,
    pub supports_range: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub disposition_name: Option<String>,
    pub content_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartState {
    pub id: u64,
    pub url: String,
    pub referrer: Option<String>,
    pub mime_type: String,
    pub target_path: String,
    pub file_name: String,
    pub total_size: Option<u64>,
    pub supports_range: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub expected_sha256: Option<String>,
    pub sha256_actual: Option<String>,
    pub sha256_status: Option<String>,
    pub status: DownloadStatus,
    pub error_message: Option<String>,
    #[serde(default)]
    pub notice: Option<String>,
    pub had_cookies_in_session: bool,
    pub segments: Vec<SegmentState>,
    pub next_segment_id: u32,
    pub created_at_unix: u64,
    pub source_tab_id: Option<u32>,
}

impl PartState {
    pub fn downloaded_bytes(&self) -> u64 {
        self.segments.iter().map(|s| s.downloaded).sum()
    }
}

pub fn part_file_path(target_path: &Path) -> PathBuf {
    let mut os = target_path.as_os_str().to_os_string();
    os.push(".lite-part");
    PathBuf::from(os)
}

/// Sanitizes an untrusted filename from URL / Content-Disposition / WebView2:
/// rejects path traversal, strips directories & drive letters, replaces invalid Windows characters,
/// guards Windows reserved device names (`CON`, `NUL`, `COM1`...), and clamps length to 180 chars.
pub fn sanitize_filename(raw: &str) -> String {
    let trimmed = raw.trim();
    // Split on both '/' and '\\' to defeat traversal/absolute/UNC paths.
    let base = trimmed.rsplit(['/', '\\']).next().unwrap_or("").trim();

    let mut clean = String::with_capacity(base.len());
    for ch in base.chars() {
        if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            clean.push('_');
        } else {
            clean.push(ch);
        }
    }

    let clean = clean.trim_matches(|c: char| c == ' ' || c == '.');
    if clean.is_empty() || clean == "." || clean == ".." {
        return String::from("download.bin");
    }

    let stem = clean.split('.').next().unwrap_or(clean);
    let mut safe = if WINDOWS_RESERVED
        .iter()
        .any(|r| r.eq_ignore_ascii_case(stem))
    {
        format!("_{clean}")
    } else {
        clean.to_string()
    };

    // Preserve extension while clamping length <= 180 chars.
    if safe.chars().count() > 180 {
        if let Some(dot_pos) = safe.rfind('.') {
            let ext = &safe[dot_pos..];
            if ext.chars().count() <= 16 {
                let keep = 180 - ext.chars().count();
                let prefix: String = safe.chars().take(keep).collect();
                safe = format!("{prefix}{ext}");
            } else {
                safe = safe.chars().take(180).collect();
            }
        } else {
            safe = safe.chars().take(180).collect();
        }
    }

    if safe.is_empty() {
        String::from("download.bin")
    } else {
        safe
    }
}

/// Resolves a collision-free output path strictly inside `downloads_dir`.
pub fn resolve_safe_target_path(downloads_dir: &Path, raw_name: &str) -> Result<PathBuf, String> {
    fs::create_dir_all(downloads_dir).map_err(|e| format!("Cannot create downloads dir: {e}"))?;
    let canon_dir = fs::canonicalize(downloads_dir)
        .map_err(|e| format!("Cannot resolve downloads dir: {e}"))?;

    let safe_name = sanitize_filename(raw_name);
    let (stem, ext) = match safe_name.rfind('.') {
        Some(idx) if idx > 0 => (&safe_name[..idx], Some(&safe_name[idx..])),
        _ => (safe_name.as_str(), None),
    };

    for counter in 0u32..1000 {
        let candidate_name = if counter == 0 {
            safe_name.clone()
        } else if let Some(e) = ext {
            format!("{stem} ({counter}){e}")
        } else {
            format!("{stem} ({counter})")
        };

        let candidate = canon_dir.join(&candidate_name);
        if candidate.parent() != Some(canon_dir.as_path()) {
            return Err(String::from(
                "Blocked unsafe download path outside downloads directory",
            ));
        }
        if !candidate.exists() && !part_file_path(&candidate).exists() {
            return Ok(candidate);
        }
    }

    Err(String::from(
        "Too many filename collisions in downloads folder",
    ))
}

pub fn filename_from_url(url: &str) -> String {
    let no_frag = url.split('#').next().unwrap_or(url);
    let no_query = no_frag.split('?').next().unwrap_or(no_frag);
    let last = no_query.rsplit('/').next().unwrap_or("download.bin");
    sanitize_filename(last)
}

pub fn save_part_atomic(part_path: &Path, state: &PartState) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?;
    crate::session::write_bytes_atomic(part_path, &json)
}

pub fn load_part_state(part_path: &Path) -> Result<PartState, String> {
    let raw = fs::read_to_string(part_path).map_err(|e| e.to_string())?;
    serde_json::from_str::<PartState>(&raw).map_err(|e| e.to_string())
}

/// Validates a persisted download target and returns its normalized path.
/// Download state files are untrusted input because they live in Downloads and
/// can be created by a remote server as an ordinary downloaded file.
pub fn validate_target_path(downloads_dir: &Path, target_path: &Path) -> Option<PathBuf> {
    if !target_path.is_absolute() {
        return None;
    }
    let file_name = target_path.file_name()?;
    let canonical_downloads = fs::canonicalize(downloads_dir).ok()?;
    let canonical_parent = fs::canonicalize(target_path.parent()?).ok()?;
    if canonical_parent != canonical_downloads {
        return None;
    }

    // If a target already exists, reject symlinks or other redirections that
    // resolve outside the Downloads directory.
    match fs::symlink_metadata(target_path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() {
                return None;
            }
            let canonical_target = fs::canonicalize(target_path).ok()?;
            if canonical_target.parent()? != canonical_downloads {
                return None;
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return None,
    }

    Some(canonical_downloads.join(file_name))
}

/// Scans `<downloads_dir>/*.lite-part` on startup to recover interrupted downloads.
pub fn load_incomplete_from_dir(downloads_dir: &Path) -> Vec<PartState> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(downloads_dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|s| s.to_str()) == Some("lite-part") {
            if let Ok(mut st) = load_part_state(&p) {
                let Some(safe_target) =
                    validate_target_path(downloads_dir, Path::new(&st.target_path))
                else {
                    log::warn!(
                        "Ignoring download state with unsafe target path: {}",
                        p.display()
                    );
                    continue;
                };
                st.target_path = safe_target.to_string_lossy().into_owned();
                if matches!(
                    st.status,
                    DownloadStatus::Downloading | DownloadStatus::Queued | DownloadStatus::Probing
                ) {
                    st.status = DownloadStatus::Paused;
                    if st.had_cookies_in_session {
                        st.error_message = Some(String::from(
                            "Session cookies were not saved on disk. If resume fails, retry from the source page.",
                        ));
                    }
                }
                out.push(st);
            }
        }
    }
    out
}

/// Returns `true` if remote ETag / Last-Modified / Content-Length indicates the server file changed.
pub fn is_server_file_changed(saved: &PartState, probe: &ProbeMetadata) -> bool {
    if let (Some(a), Some(b)) = (saved.total_size, probe.total_size) {
        if a != b {
            return true;
        }
    }
    if let (Some(a), Some(b)) = (&saved.etag, &probe.etag) {
        if a != b {
            return true;
        }
    }
    if let (Some(a), Some(b)) = (&saved.last_modified, &probe.last_modified) {
        if a != b {
            return true;
        }
    }
    false
}

/// Writes NTFS Mark-of-the-Web (`Zone.Identifier` Alternate Data Stream) so Windows SmartScreen
/// inspects downloaded files from the Internet zone (`ZoneId=3`). Never writes query tokens or cookies.
#[cfg(windows)]
pub fn write_mark_of_the_web(target_path: &Path, source_url: &str, referrer: Option<&str>) {
    let mut ads_os = target_path.as_os_str().to_os_string();
    ads_os.push(":Zone.Identifier");
    let ads_path = PathBuf::from(ads_os);

    let safe_host_url = crate::storage::sanitize_history_url(source_url);
    let safe_ref = referrer.map(crate::storage::sanitize_history_url);

    let mut content = format!("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl={safe_host_url}\r\n");
    if let Some(r) = safe_ref {
        content.push_str(&format!("ReferrerUrl={r}\r\n"));
    }

    match OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&ads_path)
    {
        Ok(mut f) => {
            if let Err(err) = f.write_all(content.as_bytes()) {
                log::warn!("Failed writing Zone.Identifier ADS: {err}");
            }
        }
        Err(err) => log::warn!("Could not open Zone.Identifier ADS: {err}"),
    }
}

#[cfg(not(windows))]
pub fn write_mark_of_the_web(_target_path: &Path, _source_url: &str, _referrer: Option<&str>) {}

/// Streams a file on disk in 64 KB chunks and returns its lowercase hex SHA-256 digest.
pub fn compute_file_sha256(path: &Path) -> Result<String, String> {
    use std::io::Read;
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; IO_BUFFER_SIZE];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malicious_filenames_are_sanitized_and_contained() {
        assert_eq!(sanitize_filename("../../x"), "x");
        assert_eq!(sanitize_filename(r"..\..\Windows\System32\CON"), "_CON");
        assert_eq!(sanitize_filename("CON"), "_CON");
        assert_eq!(sanitize_filename("nul.txt"), "_nul.txt");
        assert_eq!(sanitize_filename("LPT1.exe"), "_LPT1.exe");
        assert_eq!(sanitize_filename(r#"bad<name>:"/\|?*.zip"#), "___.zip");
        assert_eq!(
            sanitize_filename("bad<name>:test.zip"),
            "bad_name__test.zip"
        );
        assert_eq!(sanitize_filename("...  "), "download.bin");
        assert_eq!(sanitize_filename(".."), "download.bin");

        let long_name = format!("{}.tar.gz", "a".repeat(300));
        let sanitized = sanitize_filename(&long_name);
        assert!(sanitized.chars().count() <= 180);
        assert!(sanitized.ends_with(".gz"));

        let temp_dir = std::env::temp_dir().join("lite_dl_test_sanitize");
        let _ = fs::remove_dir_all(&temp_dir);
        let p = resolve_safe_target_path(&temp_dir, "../../evil/../../../CON.exe").unwrap();
        assert_eq!(p.parent().unwrap(), fs::canonicalize(&temp_dir).unwrap());
        assert_eq!(p.file_name().unwrap().to_string_lossy(), "_CON.exe");
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn part_state_atomic_roundtrip_and_etag_change_detection() {
        let temp_dir = std::env::temp_dir().join("lite_dl_test_part");
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();
        let target = temp_dir.join("archive.zip");
        let part_p = part_file_path(&target);

        let state = PartState {
            id: 7,
            url: String::from("https://example.com/archive.zip"),
            referrer: None,
            mime_type: String::from("application/zip"),
            target_path: target.display().to_string(),
            file_name: String::from("archive.zip"),
            total_size: Some(8 * 1024 * 1024),
            supports_range: true,
            etag: Some(String::from("\"v1\"")),
            last_modified: Some(String::from("Mon, 01 Jan 2026 00:00:00 GMT")),
            expected_sha256: None,
            sha256_actual: None,
            sha256_status: None,
            status: DownloadStatus::Paused,
            error_message: None,
            notice: None,
            had_cookies_in_session: true,
            segments: vec![SegmentState {
                id: 0,
                start: 0,
                end: 8 * 1024 * 1024 - 1,
                downloaded: 1024,
                done: false,
            }],
            next_segment_id: 1,
            created_at_unix: 100,
            source_tab_id: Some(1),
        };

        save_part_atomic(&part_p, &state).unwrap();
        let loaded = load_part_state(&part_p).unwrap();
        assert_eq!(loaded.id, 7);
        assert_eq!(loaded.downloaded_bytes(), 1024);

        let same = ProbeMetadata {
            final_url: state.url.clone(),
            total_size: Some(8 * 1024 * 1024),
            supports_range: true,
            etag: Some(String::from("\"v1\"")),
            last_modified: Some(String::from("Mon, 01 Jan 2026 00:00:00 GMT")),
            disposition_name: None,
            content_type: None,
        };
        assert!(!is_server_file_changed(&loaded, &same));

        let changed = ProbeMetadata {
            etag: Some(String::from("\"v2\"")),
            ..same
        };
        assert!(is_server_file_changed(&loaded, &changed));
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn recovery_rejects_targets_outside_downloads() {
        let temp_dir = std::env::temp_dir().join("sifttab_test_unsafe_recovery");
        let downloads_dir = temp_dir.join("Downloads");
        let outside_target = temp_dir.join("canary.txt");
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&downloads_dir).unwrap();

        let state = PartState {
            id: 9,
            url: String::from("https://example.com/file.bin"),
            referrer: None,
            mime_type: String::from("application/octet-stream"),
            target_path: outside_target.to_string_lossy().into_owned(),
            file_name: String::from("file.bin"),
            total_size: None,
            supports_range: false,
            etag: None,
            last_modified: None,
            expected_sha256: None,
            sha256_actual: None,
            sha256_status: None,
            status: DownloadStatus::Downloading,
            error_message: None,
            notice: None,
            had_cookies_in_session: false,
            segments: Vec::new(),
            next_segment_id: 0,
            created_at_unix: 0,
            source_tab_id: None,
        };
        save_part_atomic(&part_file_path(&downloads_dir.join("forged.bin")), &state).unwrap();

        assert!(load_incomplete_from_dir(&downloads_dir).is_empty());
        let _ = fs::remove_dir_all(&temp_dir);
    }
}

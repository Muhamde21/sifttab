use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub const SESSION_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SavedTab {
    pub id: u32,
    pub url: String,
    pub title: String,
    pub favicon: Option<String>,
    pub scroll_x: f64,
    pub scroll_y: f64,
    pub pinned: bool,
    #[serde(default)]
    pub group: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SavedSession {
    pub version: u32,
    pub active_id: Option<u32>,
    pub tabs: Vec<SavedTab>,
    pub closed_urls: Vec<String>,
}

/// Atomically replaces `dst` with `src` using `MoveFileExW` on Windows (`REPLACE_EXISTING | WRITE_THROUGH`)
/// and `fs::rename` on Unix.
pub fn replace_file_atomic(src: &Path, dst: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::{
            MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        };
        let src_w: Vec<u16> = src
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let dst_w: Vec<u16> = dst
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            MoveFileExW(
                PCWSTR(src_w.as_ptr()),
                PCWSTR(dst_w.as_ptr()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
            .map_err(|e| e.to_string())?;
        }
    }
    #[cfg(not(windows))]
    {
        fs::rename(src, dst).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Atomically writes raw `bytes` to `path` via a unique temporary file + `sync_all` + atomic replace.
pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut tmp_os = path.as_os_str().to_os_string();
    tmp_os.push(format!(".{}.{}.tmp", std::process::id(), seq));
    let tmp_path = PathBuf::from(tmp_os);

    let write_res = (|| -> Result<(), String> {
        let mut f = fs::File::create(&tmp_path).map_err(|e| e.to_string())?;
        std::io::Write::write_all(&mut f, bytes).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }

    if let Err(e) = replace_file_atomic(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    Ok(())
}

/// Atomically writes `session` to `path` via a unique temporary file + atomic replace.
/// Never deletes the existing session file before the replacement is committed.
pub fn save_atomic(path: &Path, session: &SavedSession) -> Result<(), String> {
    let json = serde_json::to_string_pretty(session).map_err(|e| e.to_string())?;
    write_bytes_atomic(path, json.as_bytes())
}

/// Loads `SavedSession` from `path`.
/// If the file is corrupt or has an unsupported version, renames it to `.bak` and returns `None`.
pub fn load_or_recover(path: &Path) -> Option<SavedSession> {
    if !path.exists() {
        return None;
    }
    let raw = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(err) => {
            log::warn!("Failed to read session file {}: {err}", path.display());
            backup_corrupt(path);
            return None;
        }
    };

    match serde_json::from_str::<SavedSession>(&raw) {
        Ok(session) if session.version == SESSION_VERSION && !session.tabs.is_empty() => {
            Some(session)
        }
        Ok(session) => {
            log::warn!(
                "Session version {} != {} or empty; backing up to .bak",
                session.version,
                SESSION_VERSION
            );
            backup_corrupt(path);
            None
        }
        Err(err) => {
            log::warn!("Corrupt session JSON ({err}); backing up to .bak");
            backup_corrupt(path);
            None
        }
    }
}

/// Atomically moves a corrupt file aside to `<path>.bak` (e.g. `session.json.bak`) without pre-deleting.
pub fn backup_corrupt(path: &Path) {
    let mut bak_os = path.as_os_str().to_os_string();
    bak_os.push(".bak");
    let bak = PathBuf::from(bak_os);
    if let Err(err) = replace_file_atomic(path, &bak) {
        log::warn!("Failed to back up corrupt file {}: {err}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_save_and_load_roundtrip() {
        let dir = std::env::temp_dir().join("lite_session_test_ok");
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("session.json");

        let session = SavedSession {
            version: SESSION_VERSION,
            active_id: Some(2),
            tabs: vec![
                SavedTab {
                    id: 1,
                    url: String::from("https://example.com"),
                    title: String::from("Example"),
                    favicon: None,
                    scroll_x: 0.0,
                    scroll_y: 120.0,
                    pinned: false,
                    group: None,
                },
                SavedTab {
                    id: 2,
                    url: String::from("https://www.rust-lang.org"),
                    title: String::from("Rust"),
                    favicon: Some(String::from("https://www.rust-lang.org/favicon.ico")),
                    scroll_x: 0.0,
                    scroll_y: 0.0,
                    pinned: true,
                    group: None,
                },
            ],
            closed_urls: vec![String::from("https://crates.io")],
        };

        save_atomic(&path, &session).expect("save_atomic succeeds");
        let loaded = load_or_recover(&path).expect("load_or_recover succeeds");
        assert_eq!(loaded, session);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_and_old_version_move_to_bak() {
        let dir = std::env::temp_dir().join("lite_session_test_corrupt");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("session.json");

        fs::write(&path, "{ invalid json !!!").unwrap();
        assert!(load_or_recover(&path).is_none());
        assert!(dir.join("session.json.bak").exists());

        let old = SavedSession {
            version: 999,
            active_id: Some(1),
            tabs: vec![SavedTab {
                id: 1,
                url: String::from("https://example.com"),
                title: String::from("Ex"),
                favicon: None,
                scroll_x: 0.0,
                scroll_y: 0.0,
                pinned: false,
                group: None,
            }],
            closed_urls: vec![],
        };
        save_atomic(&path, &old).unwrap();
        assert!(load_or_recover(&path).is_none());
        assert!(dir.join("session.json.bak").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}

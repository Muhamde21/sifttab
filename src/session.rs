use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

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

/// Atomically writes `session` to `path` via a temporary `.tmp` file + atomic replace.
/// Never deletes the existing session file before the replacement is committed.
pub fn save_atomic(path: &Path, session: &SavedSession) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp_path = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(session).map_err(|e| e.to_string())?;
    {
        let mut f = fs::File::create(&tmp_path).map_err(|e| e.to_string())?;
        std::io::Write::write_all(&mut f, json.as_bytes()).map_err(|e| e.to_string())?;
        let _ = f.sync_all();
    }

    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::{
            MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        };
        let src: Vec<u16> = tmp_path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let dst: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            MoveFileExW(
                PCWSTR(src.as_ptr()),
                PCWSTR(dst.as_ptr()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
            .map_err(|e| e.to_string())?;
        }
    }
    #[cfg(not(windows))]
    {
        fs::rename(&tmp_path, path).map_err(|e| e.to_string())?;
    }
    Ok(())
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

fn backup_corrupt(path: &Path) {
    let bak = path.with_extension("json.bak");
    if bak.exists() {
        let _ = fs::remove_file(&bak);
    }
    let _ = fs::rename(path, &bak);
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

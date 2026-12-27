use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const MAX_HISTORY_ENTRIES: usize = 2000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
    pub visited_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Bookmark {
    pub url: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReadingListItem {
    pub url: String,
    pub title: String,
    pub saved_at: u64,
}

pub fn load_reading_list(path: &Path) -> Vec<ReadingListItem> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn add_or_remove_reading_list(
    path: &Path,
    items: &mut Vec<ReadingListItem>,
    url: &str,
    title: &str,
) -> bool {
    let clean = url.trim().to_string();
    if let Some(pos) = items.iter().position(|i| i.url == clean) {
        items.remove(pos);
        save_json(path, items);
        false
    } else {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        items.push(ReadingListItem {
            url: clean.clone(),
            title: if title.is_empty() {
                clean
            } else {
                title.to_string()
            },
            saved_at: ts,
        });
        save_json(path, items);
        true
    }
}

/// Removes common marketing/tracking query parameters (`utm_*`, `fbclid`, `gclid`, etc.)
/// with zero RAM overhead before navigation.
pub fn strip_tracking_params(url: &str) -> String {
    let Some((before_frag, frag)) = url
        .split_once('#')
        .map(|(a, b)| (a, Some(b)))
        .or(Some((url, None)))
    else {
        return url.to_string();
    };
    let Some((base, query)) = before_frag.split_once('?') else {
        return url.to_string();
    };
    const TRACK_KEYS: &[&str] = &[
        "fbclid",
        "gclid",
        "dclid",
        "msclkid",
        "mc_cid",
        "mc_eid",
        "yclid",
        "igshid",
        "si",
        "spm",
    ];
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            let key = pair
                .split_once('=')
                .map(|(k, _)| k)
                .unwrap_or(pair)
                .to_ascii_lowercase();
            !key.starts_with("utm_") && !TRACK_KEYS.contains(&key.as_str())
        })
        .collect();
    let mut out = if kept.is_empty() {
        base.to_string()
    } else {
        format!("{base}?{}", kept.join("&"))
    };
    if let Some(f) = frag {
        out.push('#');
        out.push_str(f);
    }
    out
}

/// Upgrades plain `http://` URLs to `https://` when HTTPS-Only mode is enabled
/// (skips localhost, loopback, `.local`, and RFC1918 private LAN/router addresses).
pub fn upgrade_to_https(url: &str) -> String {
    let trimmed = url.trim();
    if let Some(rest) = trimmed.strip_prefix("http://") {
        let authority = rest.split('/').next().unwrap_or(rest).to_ascii_lowercase();
        let host = if authority.starts_with('[') {
            authority.split(']').next().unwrap_or(&authority).to_string() + "]"
        } else {
            authority.split(':').next().unwrap_or(&authority).to_string()
        };
        let is_private_rfc1918 = if let Ok(ip) = host.parse::<std::net::Ipv4Addr>() {
            let o = ip.octets();
            o[0] == 127
                || o[0] == 10
                || (o[0] == 192 && o[1] == 168)
                || (o[0] == 172 && (16..=31).contains(&o[1]))
        } else {
            false
        };
        let is_local = host == "localhost"
            || host == "[::1]"
            || host.ends_with(".local")
            || is_private_rfc1918;
        if !is_local {
            return format!("https://{rest}");
        }
    }
    trimmed.to_string()
}

pub fn load_history(path: &Path) -> Vec<HistoryEntry> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn record_history(path: &Path, entries: &mut Vec<HistoryEntry>, url: &str, title: &str) {
    if url.starts_with("lite://") || url.starts_with("about:") || url.starts_with("data:") {
        return;
    }
    let clean_url = sanitize_history_url(url);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Some(last) = entries.last_mut() {
        if last.url == clean_url {
            if !title.is_empty() {
                last.title = title.to_string();
            }
            last.visited_at = ts;
            save_json(path, entries);
            return;
        }
    }
    entries.push(HistoryEntry {
        url: clean_url.clone(),
        title: if title.is_empty() {
            clean_url
        } else {
            title.to_string()
        },
        visited_at: ts,
    });
    if entries.len() > MAX_HISTORY_ENTRIES {
        let drop_n = entries.len() - MAX_HISTORY_ENTRIES;
        entries.drain(0..drop_n);
    }
    save_json(path, entries);
}

/// Strips URL fragments and redacts sensitive query parameters (`token`, `code`, `auth`, `secret`, etc.)
/// before persisting URLs to disk history.
pub fn sanitize_history_url(url: &str) -> String {
    let no_frag = url.split('#').next().unwrap_or(url);
    let Some((base, query)) = no_frag.split_once('?') else {
        return no_frag.to_string();
    };
    const SENSITIVE_KEYS: &[&str] = &[
        "token",
        "access_token",
        "id_token",
        "refresh_token",
        "code",
        "auth",
        "key",
        "api_key",
        "apikey",
        "secret",
        "password",
        "passwd",
        "session",
        "sid",
        "jwt",
    ];
    let filtered: Vec<String> = query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let key = pair.split('=').next().unwrap_or("").to_ascii_lowercase();
            if SENSITIVE_KEYS.contains(&key.as_str()) {
                format!("{key}=[REDACTED]")
            } else {
                pair.to_string()
            }
        })
        .collect();
    if filtered.is_empty() {
        base.to_string()
    } else {
        format!("{base}?{}", filtered.join("&"))
    }
}

pub fn load_bookmarks(path: &Path) -> Vec<Bookmark> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn toggle_bookmark(path: &Path, bookmarks: &mut Vec<Bookmark>, url: &str, title: &str) -> bool {
    if let Some(pos) = bookmarks.iter().position(|b| b.url == url) {
        bookmarks.remove(pos);
        save_json(path, bookmarks);
        false
    } else {
        bookmarks.push(Bookmark {
            url: url.to_string(),
            title: if title.is_empty() {
                url.to_string()
            } else {
                title.to_string()
            },
        });
        save_json(path, bookmarks);
        true
    }
}

/// Exports bookmarks in standard Netscape HTML format (`bookmarks.html`) compatible with Chrome, Edge, and Firefox.
pub fn export_bookmarks_html(bookmarks: &[Bookmark]) -> String {
    let mut out = String::from(
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>SiftTab Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n",
    );
    for b in bookmarks {
        let u = b.url.replace('&', "&amp;").replace('"', "&quot;");
        let t = b
            .title
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        out.push_str(&format!("    <DT><A HREF=\"{u}\">{t}</A>\n"));
    }
    out.push_str("</DL><p>\n");
    out
}

/// Imports bookmarks from standard Netscape HTML (`bookmarks.html`) exported by Chrome, Edge, or Firefox.
pub fn import_bookmarks_html(html: &str) -> Vec<Bookmark> {
    let mut out = Vec::new();
    for line in html.lines() {
        let lower = line.to_ascii_lowercase();
        let Some(href_pos) = lower.find("href=\"") else {
            continue;
        };
        let rest = &line[href_pos + 6..];
        let Some(end_quote) = rest.find('"') else {
            continue;
        };
        let url = rest[..end_quote]
            .replace("&amp;", "&")
            .replace("&quot;", "\"");
        if !url.starts_with("http://") && !url.starts_with("https://") {
            continue;
        }
        let after = &rest[end_quote + 1..];
        let title = after
            .find('>')
            .and_then(|s| {
                let t = &after[s + 1..];
                t.find('<').map(|e| t[..e].trim())
            })
            .filter(|s| !s.is_empty())
            .map(|s| s.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">"))
            .unwrap_or_else(|| url.clone());
        if !out.iter().any(|b: &Bookmark| b.url == url) {
            out.push(Bookmark { url, title });
        }
    }
    out
}

pub fn suggest_local(
    query: &str,
    bookmarks: &[Bookmark],
    history: &[HistoryEntry],
) -> Vec<(String, String)> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for b in bookmarks.iter().rev() {
        if b.url.to_ascii_lowercase().contains(&q) || b.title.to_ascii_lowercase().contains(&q) {
            out.push((b.title.clone(), b.url.clone()));
            if out.len() >= 6 {
                return out;
            }
        }
    }
    for h in history.iter().rev() {
        if (h.url.to_ascii_lowercase().contains(&q) || h.title.to_ascii_lowercase().contains(&q))
            && !out.iter().any(|(_, u)| u == &h.url)
        {
            out.push((h.title.clone(), h.url.clone()));
            if out.len() >= 6 {
                return out;
            }
        }
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Workspace {
    pub name: String,
    pub urls: Vec<String>,
    pub saved_at: u64,
}

pub fn load_workspaces(path: &Path) -> Vec<Workspace> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_workspace(path: &Path, name: &str, urls: Vec<String>) -> bool {
    let clean_name: String = name.trim().chars().take(32).collect();
    if clean_name.is_empty() {
        return false;
    }
    let clean_urls: Vec<String> = urls
        .into_iter()
        .map(|u| u.trim().to_string())
        .filter(|u| {
            let l = u.to_ascii_lowercase();
            l.starts_with("http://") || l.starts_with("https://")
        })
        .take(30)
        .collect();
    if clean_urls.is_empty() {
        return false;
    }
    let mut list = load_workspaces(path);
    let saved_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Some(existing) = list
        .iter_mut()
        .find(|w| w.name.eq_ignore_ascii_case(&clean_name))
    {
        existing.urls = clean_urls;
        existing.saved_at = saved_at;
    } else {
        list.push(Workspace {
            name: clean_name,
            urls: clean_urls,
            saved_at,
        });
        if list.len() > 20 {
            list.remove(0);
        }
    }
    save_json(path, &list);
    true
}

pub fn delete_workspace(path: &Path, name: &str) -> bool {
    let target = name.trim();
    let mut list = load_workspaces(path);
    let before = list.len();
    list.retain(|w| !w.name.eq_ignore_ascii_case(target));
    if list.len() != before {
        save_json(path, &list);
        true
    } else {
        false
    }
}

fn save_json<T: Serialize>(path: &Path, data: &T) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(data) {
        let _ = fs::write(path, json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarks_history_and_suggestions_work() {
        let dir = std::env::temp_dir().join("lite_storage_test");
        let _ = fs::remove_dir_all(&dir);
        let h_path = dir.join("history.json");
        let b_path = dir.join("bookmarks.json");

        let mut hist = Vec::new();
        record_history(&h_path, &mut hist, "https://www.rust-lang.org", "Rust");
        record_history(&h_path, &mut hist, "lite://newtab", "New Tab");
        assert_eq!(hist.len(), 1);

        let mut bms = Vec::new();
        assert!(toggle_bookmark(
            &b_path,
            &mut bms,
            "https://docs.rs",
            "Docs.rs"
        ));
        assert_eq!(bms.len(), 1);

        let sugg = suggest_local("rust", &bms, &hist);
        assert_eq!(sugg.len(), 1);
        assert_eq!(sugg[0].1, "https://www.rust-lang.org");

        let clean =
            sanitize_history_url("https://app.example.com/cb?code=abc123&q=rust#access_token=xyz");
        assert_eq!(clean, "https://app.example.com/cb?code=[REDACTED]&q=rust");

        let exported = export_bookmarks_html(&bms);
        assert!(exported.contains("NETSCAPE-Bookmark-file-1"));
        let imported = import_bookmarks_html(&exported);
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].url, "https://docs.rs");
        assert_eq!(imported[0].title, "Docs.rs");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn workspaces_save_load_delete_roundtrip() {
        let dir = std::env::temp_dir().join("lite_workspaces_test");
        let _ = fs::remove_dir_all(&dir);
        let ws_path = dir.join("workspaces.json");

        assert!(save_workspace(
            &ws_path,
            "Dev",
            vec![
                "https://github.com/Muhamde21/sifttab".into(),
                "lite://settings".into(),
                "javascript:alert(1)".into(),
            ]
        ));
        let loaded = load_workspaces(&ws_path);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].name, "Dev");
        assert_eq!(loaded[0].urls.len(), 1);
        assert!(delete_workspace(&ws_path, "dev"));
        assert!(load_workspaces(&ws_path).is_empty());

        // Ensure query params are preserved (not replaced with [REDACTED]) in saved Workspaces/Reading List
        let keep_url = "https://example.com/doc?code=keepme&key=123";
        assert!(save_workspace(&ws_path, "Keep", vec![keep_url.into()]));
        assert_eq!(load_workspaces(&ws_path)[0].urls[0], keep_url);

        // Private LAN / router addresses must not be forced to https://
        assert_eq!(upgrade_to_https("http://192.168.1.1"), "http://192.168.1.1");
        assert_eq!(upgrade_to_https("http://10.0.0.1:8080/ui"), "http://10.0.0.1:8080/ui");
        assert_eq!(upgrade_to_https("http://router.local"), "http://router.local");
        assert_eq!(upgrade_to_https("http://example.com"), "https://example.com");

        let _ = fs::remove_dir_all(&dir);
    }
}

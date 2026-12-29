use std::cell::RefCell;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use adblock::request::Request;
use adblock::Engine;
use tao::event_loop::EventLoopProxy;

use crate::app::UserEvent;

const EASYLIST_URL: &str = "https://easylist.to/easylist/easylist.txt";
const EASYPRIVACY_URL: &str = "https://easylist.to/easylist/easyprivacy.txt";
const REFRESH_AGE: Duration = Duration::from_secs(7 * 24 * 3600);

const FALLBACK_RULES: &str = "\
||doubleclick.net^
||googlesyndication.com^
||googleadservices.com^
||google-analytics.com^
||googletagmanager.com^
||facebook.net^
||ads.yahoo.com^
||adnxs.com^
||taboola.com^
||outbrain.com^
";

#[derive(Clone)]
pub struct Adblocker {
    pub adblock_dir: PathBuf,
    pub engine: Rc<RefCell<Engine>>,
    pub whitelist: Rc<RefCell<HashSet<String>>>,
    pub enabled: Rc<RefCell<bool>>,
}

impl Adblocker {
    pub fn init(
        adblock_dir: PathBuf,
        initial_whitelist: Vec<String>,
        enabled: bool,
        proxy: Option<EventLoopProxy<UserEvent>>,
    ) -> Self {
        let _ = fs::create_dir_all(&adblock_dir);
        let engine_dat = adblock_dir.join("engine.dat");

        let has_serialized = engine_dat.exists();
        let engine = load_serialized_engine(&engine_dat)
            .unwrap_or_else(|| Engine::new_with_list_text(FALLBACK_RULES));

        if let Some(proxy) = proxy {
            let dir_clone = adblock_dir.clone();
            std::thread::Builder::new()
                .name(String::from("adblock-updater"))
                .spawn(move || {
                    let easylist = dir_clone.join("easylist.txt");
                    let easyprivacy = dir_clone.join("easyprivacy.txt");
                    let dat_path = dir_clone.join("engine.dat");
                    if !has_serialized
                        && (easylist.exists() || easyprivacy.exists())
                        && build_engine_from_cached_lists(&dir_clone, &dat_path).is_some()
                    {
                        let _ = proxy.send_event(UserEvent::AdblockListsUpdated);
                    }
                    if !is_stale(&easylist) && !is_stale(&easyprivacy) {
                        return;
                    }
                    let ok1 = download_https(EASYLIST_URL, &easylist);
                    let ok2 = download_https(EASYPRIVACY_URL, &easyprivacy);
                    if ok1 || ok2 {
                        let _ = proxy.send_event(UserEvent::AdblockListsUpdated);
                    }
                })
                .ok();
        }

        let whitelist_set: HashSet<String> = initial_whitelist
            .into_iter()
            .map(|w| w.trim().to_ascii_lowercase())
            .filter(|w| !w.is_empty())
            .collect();

        Self {
            adblock_dir,
            engine: Rc::new(RefCell::new(engine)),
            whitelist: Rc::new(RefCell::new(whitelist_set)),
            enabled: Rc::new(RefCell::new(enabled)),
        }
    }

    pub fn reload_from_disk(&self) {
        let engine_dat = self.adblock_dir.join("engine.dat");
        if let Some(new_engine) = build_engine_from_cached_lists(&self.adblock_dir, &engine_dat) {
            *self.engine.borrow_mut() = new_engine;
            log::info!("Adblock engine reloaded from updated EasyList/EasyPrivacy");
        }
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn should_block(&self, url: &str, source_url: &str, request_type: &str) -> bool {
        if !*self.enabled.borrow() {
            return false;
        }
        if !is_http_url(url) {
            return false;
        }
        {
            let whitelist = self.whitelist.borrow();
            if !whitelist.is_empty() {
                if let Some(host) = extract_host_slice(source_url) {
                    if contains_host_ignore_case(&whitelist, host) {
                        return false;
                    }
                }
            }
        }
        let Ok(req) = Request::new(url, source_url, request_type, "GET") else {
            return false;
        };
        let res = self.engine.borrow().check_network_request(&req);
        res.filter.is_some()
    }

    pub fn set_whitelist(&self, list: Vec<String>) {
        let mut set = self.whitelist.borrow_mut();
        set.clear();
        set.reserve(list.len());
        for w in list {
            let trimmed = w.trim();
            if !trimmed.is_empty() {
                set.insert(trimmed.to_ascii_lowercase());
            }
        }
    }
}

#[inline]
fn is_http_url(url: &str) -> bool {
    let bytes = url.as_bytes();
    if bytes.len() >= 8 && bytes[..8].eq_ignore_ascii_case(b"https://") {
        return true;
    }
    bytes.len() >= 7 && bytes[..7].eq_ignore_ascii_case(b"http://")
}

#[inline]
fn strip_http_scheme(url: &str) -> Option<&str> {
    let bytes = url.as_bytes();
    if bytes.len() >= 8 && bytes[..8].eq_ignore_ascii_case(b"https://") {
        Some(&url[8..])
    } else if bytes.len() >= 7 && bytes[..7].eq_ignore_ascii_case(b"http://") {
        Some(&url[7..])
    } else {
        None
    }
}

fn contains_host_ignore_case(whitelist: &HashSet<String>, host: &str) -> bool {
    if !host.bytes().any(|b| b.is_ascii_uppercase()) {
        return whitelist.contains(host);
    }
    const MAX_DNS_LEN: usize = 253;
    if host.len() <= MAX_DNS_LEN {
        let mut buf = [0u8; MAX_DNS_LEN];
        let out = &mut buf[..host.len()];
        out.copy_from_slice(host.as_bytes());
        out.make_ascii_lowercase();
        if let Ok(lower) = std::str::from_utf8(out) {
            return whitelist.contains(lower);
        }
    }
    whitelist.contains(&host.to_ascii_lowercase())
}

fn extract_host_slice(url: &str) -> Option<&str> {
    let rest = strip_http_scheme(url)?;
    let host_port = rest.split(['/', '?', '#']).next()?;
    let host = host_port.split(':').next()?.trim();
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

pub fn extract_host(url: &str) -> Option<String> {
    extract_host_slice(url).map(|h| h.to_ascii_lowercase())
}

fn load_serialized_engine(path: &Path) -> Option<Engine> {
    let bytes = fs::read(path).ok()?;
    let mut engine = Engine::default();
    if engine.deserialize(&bytes).is_ok() {
        log::info!(
            "Loaded serialized adblock engine ({} KB)",
            bytes.len() / 1024
        );
        Some(engine)
    } else {
        None
    }
}

fn build_engine_from_cached_lists(dir: &Path, engine_dat: &Path) -> Option<Engine> {
    use std::io::Read;

    let mut total_bytes = FALLBACK_RULES.len();
    for name in ["easylist.txt", "easyprivacy.txt"] {
        if let Ok(meta) = fs::metadata(dir.join(name)) {
            total_bytes = total_bytes.saturating_add(meta.len() as usize + 1);
        }
    }

    let mut combined = String::with_capacity(total_bytes);
    combined.push_str(FALLBACK_RULES);
    let mut loaded_any = false;
    for name in ["easylist.txt", "easyprivacy.txt"] {
        let p = dir.join(name);
        if let Ok(mut file) = fs::File::open(&p) {
            let before = combined.len();
            combined.push('\n');
            if file.read_to_string(&mut combined).is_ok() && combined.len() > before + 1 {
                loaded_any = true;
            } else {
                combined.truncate(before);
            }
        }
    }
    if !loaded_any {
        return None;
    }
    let engine = Engine::new_with_list_text(combined);
    let bytes = engine.serialize();
    if let Err(err) = crate::session::write_bytes_atomic(engine_dat, &bytes) {
        log::warn!("Failed to persist adblock engine {}: {err}", engine_dat.display());
    }
    Some(engine)
}

fn is_stale(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return true;
    };
    let Ok(modified) = meta.modified() else {
        return true;
    };
    SystemTime::now()
        .duration_since(modified)
        .map(|age| age > REFRESH_AGE)
        .unwrap_or(true)
}

fn download_https(url: &str, dest: &Path) -> bool {
    if !url.starts_with("https://") {
        return false;
    }
    let tmp = dest.with_extension("txt.tmp");
    #[cfg(windows)]
    let curl_bin = "curl.exe";
    #[cfg(not(windows))]
    let curl_bin = "curl";
    let status = Command::new(curl_bin)
        .args(["-fsSL", "--max-time", "20", "-o"])
        .arg(&tmp)
        .arg(url)
        .status();
    if matches!(status, Ok(s) if s.success()) {
        let non_empty = fs::metadata(&tmp).map(|m| m.len() > 0).unwrap_or(false);
        if non_empty && crate::session::replace_file_atomic(&tmp, dest).is_ok() {
            return true;
        }
    }
    let _ = fs::remove_file(&tmp);
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_ads_and_respects_whitelist() {
        let dir = std::env::temp_dir().join("lite_adblock_test");
        let _ = fs::remove_dir_all(&dir);
        let blocker = Adblocker::init(dir.clone(), vec![], true, None);

        assert!(blocker.should_block(
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            "https://example.com/news",
            "script"
        ));
        assert!(!blocker.should_block(
            "https://example.com/app.js",
            "https://example.com/news",
            "script"
        ));

        blocker.set_whitelist(vec![String::from("example.com")]);
        assert!(!blocker.should_block(
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            "https://example.com/news",
            "script"
        ));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn engine_serialize_deserialize_roundtrip() {
        let eng = Engine::new_with_list_text(FALLBACK_RULES);
        let bytes = eng.serialize();
        let mut restored = Engine::default();
        assert!(restored.deserialize(&bytes).is_ok());
        let req = Request::new(
            "https://doubleclick.net/pixel.gif",
            "https://example.com/",
            "image",
            "GET",
        )
        .expect("valid request");
        assert!(restored.check_network_request(&req).filter.is_some());
    }
}

use std::fs;
use std::path::Path;

pub fn is_sensitive_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("login")
        || lower.contains("signin")
        || lower.contains("bank")
        || lower.contains("pay")
        || lower.contains("checkout")
        || lower.contains("password")
}

pub fn cleanup_all_snapshots(cache_dir: &Path) {
    if let Ok(entries) = fs::read_dir(cache_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("jpg") {
                let _ = fs::remove_file(path);
            }
        }
    }
}

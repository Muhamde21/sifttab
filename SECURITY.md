# Lite Browser — Security & Privacy

## 1. Local Data Storage
All user data is stored locally under `%LOCALAPPDATA%\LiteBrowser\`:
- `UserData\`: WebView2 browser profile and HTTP disk cache.
- `session.json` (+ `.bak` on recovery): Open tab URLs, titles, scroll positions, and recently closed URLs. **Passwords and sensitive form fields (`input[type=password]`, `autocomplete=cc-*`) are never saved.**
- `history.json` & `bookmarks.json`: Local browsing history (max 2,000 entries) and bookmarks. Internal `lite://` pages are excluded from history.
- `cache\tab-<id>.jpg`: Temporary JPEG tab snapshots while sleeping. Deleted upon tab wake, tab close, and on browser startup. Sensitive pages (`login`, `signin`, `bank`, `pay`, `checkout`, `password`) are excluded.
- `adblock\`: Cached EasyList/EasyPrivacy filter lists (downloaded over HTTPS only) and serialized `engine.dat`.
- `settings.json`, `memory_log.csv`, `policy_log.txt`: Configuration and diagnostics.

## 2. IPC, Navigation & WebView2 Hardening
- The top chrome UI (`chrome_view`) enforces a strict Content Security Policy (`default-src 'none'`) and uses a dedicated `UiToRust` IPC channel.
- Web content tabs use a separate `PageToRust` IPC channel where `tab_id` and `sender_uri` (`req.uri()`) are bound natively by Rust, preventing cross-tab spoofing or unauthorized `lite://settings` changes. IPC payloads > 32 KB and form snapshots > 16 KB are dropped.
- `AreHostObjectsAllowed(false)`, `IsPasswordAutosaveEnabled(false)`, `IsGeneralAutofillEnabled(false)`, `IsBuiltInErrorPageEnabled(true)`, and `TrackingPrevention::Balanced` are enforced on every WebView.
- `NavigationStarting` and `window.open` handlers block unsafe schemes (`file:`, `javascript:`, `vbscript:`, `ms-msdt:`, etc.) and prevent web pages from opening internal `lite://` pages.
- Sensitive query parameters (`token`, `access_token`, `code`, `auth`, `secret`, `jwt`, etc.) and URL fragments are redacted before recording into `history.json`.
- All temporary `.jpg` tab snapshots are removed on wake, tab close, browser startup, and clean shutdown.

## 3. Clearing All Local Data
Close Lite Browser and delete `%LOCALAPPDATA%\LiteBrowser\`.

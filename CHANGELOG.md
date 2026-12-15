# Changelog

## v0.1.0 (2026-12-15)
- Multi-tab Rust browser built on `wry` (WebView2) and `tao` with lightweight HTML/CSS/JS chrome (`Lite` identity).
- 3-tier tab lifecycle (`Live`, `Suspended` via `ICoreWebView2_3::TrySuspend`, `Sleeping` with disk JPEG `CapturePreview` snapshots).
- Real-time Win32 memory monitor (`Private Working Set`, `Private Bytes`, `Working Set`, `memory_log.csv`) and automatic budget policy (`SOFT_LIMIT=430MB`, `HARD_LIMIT=480MB`, `PrivateBytesGuard=1536MB`).
- Hover `Pre-wake` (>150ms, 10s TTL), atomic `session.json` save/restore (with `.bak` recovery), and `adblock-rust` (EasyList + EasyPrivacy + whitelist).
- Core features: `lite://newtab`, `lite://history`, `lite://bookmarks`, `lite://settings`, `lite://diagnostics`, `Ctrl+F`, `Ctrl+D`, `Ctrl++/-/0`, and security hardening (strict CSP, bound `tab_id`/`sender_uri` IPC, navigation/scheme guards, sensitive query redaction).

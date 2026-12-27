# Changelog

All notable changes to **SiftTab** are documented here.

## [0.4.4] - 2026-12-27
### Fixed
- **Windows WebView2 internal page IPC origin check:** accepted `http://lite.<page>` and `https://lite.<page>` alongside `lite://<page>` with strict delimiter checks (`src/ipc.rs`, `src/app.rs`), fixing `Settings`, `Downloads`, `Workspaces`, `Bookmarks`, and `Extensions` actions on Windows while rejecting spoofed origins.
- **Preserved query parameters in saved links:** stopped running `sanitize_history_url()` on Reading List and Workspaces URLs (`src/storage.rs`) so `?code=`, `?key=`, and similar parameters remain intact when reopened (redaction remains active for history/logs).
- **Crash-safe atomic session writes:** stopped deleting `session.json` before replacing it (`src/session.rs`); writes and `sync_all()`s a temp file, then atomically replaces via `MoveFileExW` (`MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH`) on Windows and `fs::rename` elsewhere.
- **Address bar normalization & local HTTPS upgrades:** matched URL schemes case-insensitively (`HTTPS://` → `https://`), routed `localhost`, `localhost:<port>`, `[::1]`, and bare `host:<port>` to `http://` instead of web search (`src/ipc.rs`), and skipped forced HTTPS upgrades for `localhost`, `[::1]`, `.local`, and private LAN/router IP ranges (`src/storage.rs`).

## [0.4.3] - 2026-12-27
### Added
- **Downloads Dropdown Popup:** auto-opens right under the Downloads button when a download starts or is blocked, showing live progress, speed (`MB/s`), `Open file` / `Folder` actions, strikethrough status for blocked/removed files, folder shortcut, and `All` (`lite://downloads`) link.

## [0.4.2] - 2026-12-27
### Added
- **Workspaces (`lite://workspaces`):** save named groups of open tabs; restored background tabs start **sleeping** to keep RAM minimal.
- **Zen / Focus Mode (`F10`):** hide/show the entire top chrome for distraction-free reading or video.
- **Collapsible Bookmarks Bar (`Ctrl+Shift+B`):** quick-access top bookmarks strip directly under the address bar.
- **Wide 10s README Tour GIF** and updated **3-way Chrome / Edge / SiftTab** RAM comparison chart (`assets/ram-comparison.svg`).

### Fixed
- **Windows silent installer (`winget` compatibility):** added `skipifsilent runhidden` on WebView2 Bootstrapper and `HKLM64` / `WOW6432Node` detection in `NeedsWebView2()`.

## [0.4.1] - 2026-12-27
### Added
- **Tab Groups context menu & actions:** right-click any tab to pin/unpin, mute/unmute, assign a group (`Work`, `Dev`, `Read`), or sleep an entire group in one click.
- **In-page Find (`Ctrl+F`)** triggered from both the browser chrome and web pages.
- **Per-tab RAM estimate** in each tab's tooltip (`~XX MB` for live tabs, low for suspended, `~0 MB` for sleeping) with zero extra OS polling.
- **Export / Import Settings** (`lite://settings`) to back up and restore `sifttab-settings.json` with validation.
- **Package manager manifests:** ready-to-submit `Scoop` (`packaging/scoop/sifttab.json`) and `winget` (`packaging/winget/`) templates.

### Changed
- Delayed startup GitHub update check from `1s` to `4s` so initial window startup stays snappy.

## [0.4.0] - 2026-12-25
### Added
- Mute Tab (`ICoreWebView2_8::SetIsMuted` on Windows).
- Fullscreen (`F11`) and DevTools (`F12`).
- Homograph / IDN phishing URL warning guard (`is_homograph_spoof`).
- Bookmarks shortcut (`Ctrl+Shift+B`).
- Linux `.deb`, Fedora `.rpm`, and universal `AppImage` build targets in release CI.

## [0.3.2] - 2026-12-25
### Added
- In-place SHA-256 verified self-updater with auto-restart (`src/updater.rs`).

## [0.3.1] - 2026-12-25
### Fixed
- 20+ tab strip, drag-and-drop, RTL, private tab isolation, and sleep/wake race fixes.

## [0.3.0] - 2026-12-25
### Added
- Netscape HTML bookmark import/export (`lite://bookmarks`), CI frontend syntax check, and GitHub issue/PR templates.

## [0.2.0] - 2026-12-24
### Added
- Full rebrand to **SiftTab**, RAM Saver mode, sleep whitelist/blacklist, clear-on-exit, cache cap, Arabic/English UI direction toggle, and multi-size `.ico` icon.

## [0.1.0] - 2026-12-24
### Added
- Initial public release with 3-tier tab sleeping, `adblock-rust`, segmented parallel downloader, and pre-download AV guard.

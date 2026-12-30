# Changelog

All notable changes to **SiftTab** are documented here.

## [0.8.1] - 2026-12-30
### Security & Adblock
- **Blocked forced ad/popunder redirects & popups (PC & Android):**
  - On PC (`src/app.rs`), `with_navigation_handler` and `with_new_window_req_handler` now check the EasyList/EasyPrivacy `Adblocker` (`document` / `popup`) before navigating or opening new tabs, stopping streaming-site redirects and incrementing the shield counter.
  - On Android (`BrowserApp.kt`, `AdBlocker.kt`), `shouldOverrideUrlLoading` now blocks forced cross-site ad redirects and adds 35+ common streaming popunder/redirect domains.

## [0.8.0] - 2026-12-29
### Added
- **YouTube `Lite` Player (PC & Android & iOS scaffold):** 1-click button on YouTube `/watch`, `/shorts`, `/live`, and `youtu.be` URLs opens `youtube-nocookie.com/embed/{id}?autoplay=1` without YouTube's heavy sidebar/comments/Polymer shell.
- **Android TV D-Pad Focus Rings (`android/`):** visible teal focus border across toolbar icons and chips for smooth remote-control navigation on older and modern Android TVs.
- **Android Update SHA-256 Digest (`UpdateChecker.kt`):** parses GitHub Releases asset `digest` (`sha256:...`) and indicates verified digest status in the update banner.
- **iOS Early Scaffold (`ios/`):** added SwiftUI + `WKWebView` scaffold (HTTPS-Only, Private tabs, YouTube Lite Player) and `macos-latest` GitHub Actions `swiftc -typecheck` workflow.

### Changed
- **YouTube RAM cleanup (`src/app.rs`, `src/settings.rs`):** kept zero-risk `#cinematics` Ambient Mode hide and `content-visibility: auto`, dropped default `BackForwardCache`, and reverted `--js-flags=--max-old-space-size=384` after local testing showed no RAM win.

## [0.7.1] - 2026-12-29
### Added
- **Custom start page background & dynamic accent colors (`ui/newtab.html`, `ui/app.js`, `src/app.rs`, `src/ipc.rs`, `src/settings.rs`):** pick any PNG/JPEG/WebP wallpaper on `lite://newtab`; SiftTab samples a vibrant dominant color via a 48×48 canvas, saves the resized JPEG locally (`newtab_bg.jpg`, atomic write), and live-updates `--accent` across both the start page and chrome toolbar (with a `Reset` button).

## [0.6.1] - 2026-12-29
### Performance
- **Release binary & hot-path optimization (`Cargo.toml`, `src/adblock.rs`, `src/memory_monitor.rs`, `src/app.rs`, `ui/index.html`, `ui/app.js`):**
  - Enabled `panic = "abort"` (verified zero `catch_unwind` usage), `lto = "fat"`, `codegen-units = 1`, and `strip = "symbols"` → **`6.03 MB`** release binary.
  - Eliminated per-request whitelist `String` allocations in `adblock.rs` using ASCII byte checks and a 253-byte stack buffer; streamed EasyList/EasyPrivacy into a pre-sized buffer.
  - Eliminated 200–400 per-poll `String` allocations in `memory_monitor.rs` (direct UTF-16 matching for `msedgewebview2.exe` and `--type=`, reused `SampleScratch`/`cmd_buf`, single `OpenProcess` handle per WebView2 process).
  - Hoisted `TAB_INIT_SCRIPT` to `&'static str`, batched DOM reads in `requestAnimationFrame` (keeping YouTube hover previews intact), deduplicated `sendMeta()`/`record_history`/`lite_cache`/`sync_ui`, and bumped adblock UI sync throttle to `250ms`.
  - Added CSS `contain: layout style` across chrome containers, cached `closeBtn`/`activeTabId`, lazy `tab-mute` nodes, `DocumentFragment` batching, and `tabSyncGen` diffing in `ui/app.js`.

## [0.6.0] - 2026-12-29
### Performance
- **Always-on media & YouTube RAM optimization (`src/app.rs`, `src/settings.rs`):**
  - Added `--media-cache-size=67108864` (64 MB) to WebView2 flags by default (applied even for existing `settings.json` profiles unless overridden) so heavy video sites like YouTube don't accumulate hundreds of MB of cached video chunks.
  - Switched outgoing background tabs to `MemoryTarget::Low` immediately on tab switch (and back to `MemoryTarget::Normal` when active) without pausing audio or destroying the page.
  - Injected a tiny always-on stylesheet on `youtube.com` disabling heavy GPU `backdrop-filter` blur layers on masthead/drawers/popups while keeping **hover video previews and playback completely normal**.

## [0.5.9] - 2026-12-29
### Added
- **Password Vault upgrades (`lite://passwords`):** added live search/filter, Show/Hide password toggle, Edit existing entry, immediate **Lock** button (clears key and items from memory), encrypted backup export/import (`sifttab-vault-backup.enc.json`, strictly validated via `is_valid_encrypted_vault_blob`), and a 1-click toolbar shortcut (`#passwords-btn`) with EN/AR labels.
- **Per-site data clearing (`lite://permissions`):** added `Clear Site Data` button (`clear_site_data` IPC) to clear `localStorage`, `sessionStorage`, Cache API entries, and accessible cookies for matching open tabs without touching other sites.

### Fixed & Security
- **SleepState capture before teardown (`src/app.rs`, `src/main.rs`):** `sleep_tab()` now waits for the `sleep_state` IPC reply (with a 180ms fallback via `UserEvent::FinishSleep`) before destroying the WebView, preserving exact scroll position and safe form state across sleep/wake.
- **Strict vault envelope & atomic writes (`src/app.rs`, `src/pages.rs`):** enforced encrypted envelope validation (`v:1`, `salt`/`iv`/`ct` base64, no plaintext keys), escaped `</` before injecting `INITIAL_BLOB`, synced `lite_cache` on permission revoke/clear, and replaced `std::fs::write` in Settings/Bookmarks export and Bookmarks import save with `write_bytes_atomic`.

## [0.5.8] - 2026-12-29
### Added
- **Password Generator & Encrypted Vault (`lite://passwords`):** CSPRNG (`crypto.getRandomValues` with rejection sampling) generator with custom length (`8`–`64`), lowercase/uppercase/digits/symbols toggles, ambiguous-char exclusion (`0O1lI`), entropy readout, and local `vault.enc.json` encrypted client-side with **Web Crypto `AES-256-GCM` + `PBKDF2-SHA256` (200,000 iterations)**. Zero extra Rust crates, zero RAM when closed.
- **Site Permissions Manager (`lite://permissions`):** bilingual EN/AR view to inspect, revoke, or clear saved per-site permissions (`settings.site_permissions`) with origin-checked IPC.

## [0.5.7] - 2026-12-29
### Performance
- **Faster startup (`src/app.rs`, `src/memory_monitor.rs`):** moved `cleanup_all_snapshots` to a background thread, deferred `history.json`/`bookmarks.json` reads until after `chrome_view` creation, added an `800ms` initial settle delay before the first `memory_monitor` process-tree walk, and logged `App initialized ... in X ms`.

### Added
- **CLI URL opening (`src/app.rs`):** passing an `http://` or `https://` URL on the command line (validated via `is_allowed_external_new_tab`) now opens it in the first tab (supports OS link clicks / Linux `.desktop %U`).

## [0.5.6] - 2026-12-29
### Performance
- **Back/Forward Cache (`src/settings.rs`):** enabled `--enable-features=BackForwardCache` in default WebView2 flags for instant history navigation.
- **Throttled adblock UI sync (`src/app.rs`):** rate-limited `handle_ad_blocked` `sync_ui()` calls to at most once every `150ms` to avoid rebuilding the chrome DOM on every blocked tracker.
- **O(1) adblock whitelist & zero-alloc scheme check (`src/adblock.rs`):** switched whitelist storage to `HashSet<String>` and removed per-request `to_ascii_lowercase()` URL allocation in `should_block`.
- **Adaptive memory-monitor polling (`src/memory_monitor.rs`):** slowed polling from `2s` to `8s` when `<= 1` tab is open and no downloads are active to reduce idle CPU and battery drain.
- **Real-world benchmark script (`scripts/benchmark_perf.ps1`):** added reproducible cold-start, idle CPU delta, and Working Set logger (`perf_results.csv`).

## [0.5.5] - 2026-12-29
### Added
- **Start page IPC search (`ui/newtab.html`, `src/ipc.rs`, `src/app.rs`):** routed search submissions through origin-checked `PageToRust::NewTabSearch` so the configured search engine, bangs (`!gh`, `!yt`, `!w`, `!rs`, `!ddg`), `localhost`, `lite://`, and `HTTPS-Only` work from the start page.
- **Unified persistent theme (`src/settings.rs`, `src/ipc.rs`, `src/app.rs`, `ui/app.js`):** added `UiToRust::SetTheme` and persisted `settings.theme` (`dark`/`light`), syncing window background, chrome, `lite_cache`, and open `lite://` tabs.
- **CI checks (`.github/workflows/ci.yml`):** added PowerShell syntax validation for `scripts/install.ps1` and JSON validation for `packaging/scoop/sifttab.json`.

## [0.5.4] - 2026-12-29
### Added
- **Floating Downloads popup controls (`ui/dl_popup.html`, `src/ipc.rs`, `src/app.rs`):** added Pause, Resume, and Cancel buttons directly inside the floating Downloads overlay via allowlisted `UiToRust::DownloadControl`.
- **In-app changelog page (`lite://whats-new`):** bilingual EN/AR (`ltr`/`rtl`) release highlights linked from `lite://settings`.
- **Expanded security regression tests (`src/pages.rs`, `src/downloader/safety.rs`, `src/ipc.rs`):** adversarial coverage for XSS across internal `lite://*` pages, safe error-page retry links, null bytes, BiDi/LRM/RLM filename spoofing, trailing dot/space double-extensions, origin spoofing (`@`, subdomain, prefix tricks), unsafe navigation schemes, and Cyrillic homographs.

### Security
- **Null-byte & LRM/RLM download guard (`src/downloader/safety.rs`):** blocked `\0` in download URLs/filenames and added `\u{200E}`/`\u{200F}` to BiDi override detection.

## [0.5.3] - 2026-12-29
### Refactored (`ponytail`)
- Extracted all internal `lite://` HTML page renderers, `escape_html`, `allowed_search_engine`, and `allowed_ui_lang` into `src/pages.rs` (`-419` lines from `src/app.rs`, zero new dependencies).

### Added
- **Arabic RTL (`ui_lang = "ar"`) for internal `lite://*` pages (`src/pages.rs`):** translated `error`, `diagnostics`, `reading-list`, `reader`, `extensions`, `settings`, `history`, `bookmarks`, `workspaces`, `stats`, and `about` via a minimal `tr(ar, en, ar_s)` helper.
- **Cross-platform navigation scheme guard (`src/app.rs`):** added `wry`'s built-in `with_navigation_handler` so unsafe schemes are blocked on Linux WebKitGTK as well as Windows with zero extra crates.
- **Accessibility polish (`ui/style.css`, `ui/index.html`):** added `focus-visible` keyboard outlines, raised `.tab.sleeping` opacity to `0.72` for better light-mode contrast, and added `role="status" aria-live="polite"` to `#dl-toast`.
- **CI Linux smoke test (`.github/workflows/ci.yml`):** runs `xvfb-run` startup check on Ubuntu CI.

### Fixed
- **Linux Wayland startup (`src/main.rs`):** automatically defaults `GDK_BACKEND=x11` (XWayland) when `DISPLAY` is present and `GDK_BACKEND` is unset, fixing `the window handle kind is not supported` out of the box on Ubuntu/Fedora/WSL2.
- **Whitelist `no_sleep` drift (`src/app.rs`):** `handle_audio_changed` now preserves `no_sleep` for sites in `sleep_whitelist`.

## [0.5.1] - 2026-12-28
### Added
- **Redesigned Start Page & seasonal holiday theme (`ui/newtab.html`, `ui/index.html`, `ui/app.js`):** cleaner hero card, quick-links grid, keyboard shortcut bar, subtle `🎄` badge in the top chrome, and GPU-only CSS falling snow active automatically Dec 20 – Jan 2 (with Snow On/Off toggle and `prefers-reduced-motion` support; 0 canvas, 0 rAF).
- **Complete Arabic UI translations (`ui/app.js`):** full EN/AR `I18N` dictionary for toolbar, menus, downloads, permissions, and all 20 v0.5.0 tab management actions.
- **Visible Reading List toolbar button (`ui/index.html`, `ui/app.js`):** added `#reading-list-btn` wired to `toggle_reading_list`.
- **Roadmap (`docs/roadmap-to-v1.md`)** updated with published `v0.4.8` and `v0.5.0` status.

### Fixed
- **Linux startup error message (`src/main.rs`):** separated Windows `WebView2` error dialog from Linux `WebKitGTK 4.1` error output with `apt`/`dnf` install guidance.
- **Back/Forward address bar sync (`src/app.rs`, `src/webview2_ext.rs`):** added `pageshow`/`popstate`/`hashchange`/`pushState`/`replaceState` hooks, `PageLoadEvent`, and WebView2 `SourceChanged`.
- **Inline error page (`src/ipc.rs`, `src/app.rs`, `src/webview2_ext.rs`):** replaced blank `about:blank` failure screens with `lite://error` preserving the attempted URL and a **Try again** button.

### Removed
- Removed ~157 lines of dead inline `#dl-popup` HTML/CSS/JS in `ui/index.html` and `ui/app.js` (superseded by floating `ui/dl_popup.html`).

## [0.5.0] - 2026-12-27
### Added
- Added 20 tab tools to the tab context menu: duplicate; move first/last; close tabs to the right, others, same site, duplicates, group, or other groups; reload/mute/unmute a group; sleep all other tabs; close sleeping or unpinned tabs; pin/unpin all tabs; sort by title/site; reverse tab order; and group tabs by site.
- Tab actions retain private-tab isolation when duplicating, do not close the selected tab for close-right/close-others/site/duplicates actions, and skip persisted session data for private tabs.

### Improved
- RAM Saver now starts reclaiming memory at 70% of the configured budget and applies the hard limit at 85% of budget. Eligible idle background tabs are suspended or slept after at most 60 seconds while RAM Saver is enabled.
- The tab context menu now has a bounded scroll area so the expanded action list remains usable on short windows.

## [0.4.8] - 2026-12-27
### Security
- **Untrusted download recovery state (`src/downloader/state.rs`, `src/downloader/mod.rs`):** validate recovered target paths against the canonical Downloads directory, reject symlink targets, and recheck paths before resume or cancel so a crafted `.lite-part` file cannot delete or overwrite another file.
- **Page-to-browser IPC (`src/app.rs`, `src/ipc.rs`):** accept browser shortcut messages only from native accelerators or the matching internal `lite://` page, and remove the page-controlled background-tab IPC path.

### Fixed
- **Linux CI warnings (`src/downloader/state.rs`, `src/app.rs`):** cfg-gate the Windows-only `Write` import and mark the platform-conditional WebView builder mutability for non-Windows builds.

## [0.4.7] - 2026-12-27
### Improved
- **True floating Downloads popup (`ui/dl_popup.html`, `src/app.rs`, `src/ipc.rs`, `ui/app.js`):** moved the Downloads dropdown into a dedicated lazy-loaded floating child WebView anchored directly under the Downloads button. Opening Downloads no longer pushes the webpage down or leaves an empty strip across the window, and uses 0 MB extra RAM when closed.

## [0.4.6] - 2026-12-27
### Fixed
- **Settings dropdown contrast (`lite://settings`):** added `color-scheme: dark` and explicit dark `select option` styling so `UI Language` and `Search Engine` stay readable on Linux GTK/WebKitGTK and Windows.
- **Private tab indicator (`ui/app.js`, `ui/style.css`):** added distinct `.tab.private` dashed violet border, subtle tint, and lock prefix so private tabs are unmistakable from normal tabs.
- **Narrow window address bar (`ui/style.css`):** raised `.address-form` `min-width` to `140px` so the URL bar stays usable on 520px-wide windows.
- **Unsupported `Save as PDF` feedback (`src/app.rs`):** displays a clear status toast instead of failing silently on platforms without PDF printing support.

## [0.4.5] - 2026-12-27
### Security
- **Wake-restore JS injection fix (`src/app.rs`):** validated and re-serialized `SleepState` form fields via typed `FormField` + `serde_json::to_string`, and verified `sx`/`sy` are finite.
- **Privileged page XSS fixes (`src/app.rs`):** allowlisted `search_engine`/`ui_lang` with JSON escaping in `lite://settings`, moved `lite://extensions` remove names into HTML-escaped `data-name`, and escaped `runtime_ver`/`flags_snapshot` in diagnostics.
- **Extension delete traversal guard (`src/app.rs`):** blocked empty/`.`.`..` names and required `target != ext_root` before `remove_dir_all`.
- **Download safety bypass fix (`src/downloader/safety.rs`):** checked BiDi characters on raw filenames and ran extension/double-extension checks on sanitized filenames (blocks `evil.exe.`).
- **Installer & updater hardening (`scripts/install.ps1`, `scripts/install.sh`, `src/updater.rs`):** made SHA-256 verification fail closed with temp-file atomic swaps, rejected `draft`/`prerelease`/older versions in self-updater, skipped blank/comment lines in `SHA256SUMS.txt`, and pinned updater download URLs to the repo's release path.
- **Origin & navigation hardening (`src/app.rs`, `src/ipc.rs`):** enforced `PageMeta` origin matching, disallowed `data:text/html` top-level navigation, and fixed `is_homograph_spoof` host-only parsing.

### Fixed
- **RAM Saver resource filter (`src/webview2_ext.rs`):** fixed enum IDs to block `MEDIA | IMAGE | FONT` (`4 | 3 | 5`) instead of `STYLESHEET | IMAGE | SCRIPT`.
- **Memory monitor UB (`src/memory_monitor.rs`):** aligned `UNICODE_STRING` buffer using `Vec<u64>` with explicit bounds/alignment validation.
- **Linux adblock updater (`src/adblock.rs`):** switched from hardcoded `curl.exe` to platform `curl`, added atomic `engine.dat` writes, and case-insensitive scheme checks.
- **Atomic storage & `.bak` recovery (`src/storage.rs`, `src/session.rs`, `src/settings.rs`, `src/downloader/state.rs`):** wrote JSON/part files atomically with unique temp names and backed up corrupt files instead of silently wiping data.
- **Downloader reliability (`src/downloader/mod.rs`, `src/downloader/worker.rs`):** unified `pump_queue_shared` with per-host caps, added pause/cancel early-returns before disk writes/finalization, and verified EOF byte counts when `total_size` is known.
- **UI & chrome polish (`ui/app.js`, `ui/index.html`, `ui/downloads.html`, `ui/style.css`):** stopped clipping tab context menus, closed `#dl-popup` on outside click/blur, stacked popup offsets below open bars, tightened keyboard shortcuts, hid `Cancel` on terminal download states, added `.toolbar` horizontal scroll, GB formatting, RTL drag indicator, theme tokens, and light-mode badge contrast.
- **Windows installer, CI & scripts (`scripts/windows-installer.iss`, `scripts/benchmark_20_tabs.ps1`, `build.rs`, `.github/workflows/release.yml`, `.github/workflows/ci.yml`):** enabled silent WebView2 bootstrapper install, added `x64compatible` + `CloseApplications`, piped GitHub JSON via stdin in `install.sh`, updated `benchmark_20_tabs.ps1` to `sifttab`/`SiftTab`, enforced tag/version checks and lowercase `SHA256SUMS.txt` in `release.yml`, and added `permissions: contents: read` in `ci.yml`.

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

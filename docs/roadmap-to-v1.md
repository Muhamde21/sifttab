# SiftTab — Roadmap to v1.0

This document tracks shipped milestones and remaining work between **v0.5.0** and **v1.0**.

## Shipped Milestones

| Version | Commit | Status | Highlights |
| --- | --- | --- | --- |
| **v0.4.8** | `5e4b0ec` | **Published** | Security hardening for update paths, download state recovery target validation (`validate_target_path`), and page IPC shortcut origin checks (`is_trusted_shortcut_source`). |
| **v0.5.0** | `1d933c9` | **Published** | [Release notes](https://github.com/Muhamde21/sifttab/releases/tag/v0.5.0) — major update building on v0.4.8 hardening, expanded tab management tools, floating Downloads popup, and installer/CI reliability improvements. |

> [!NOTE]
> Verify current release artifacts and checksums from the [GitHub Releases](https://github.com/Muhamde21/sifttab/releases/tag/v0.5.0) `SHA256SUMS.txt`.

## Post-v0.5.0 Work Items

### 1. Media & Promo Videos
- Produce and publish updated showcase/promo videos (landscape and vertical) demonstrating v0.5.0 features, tab sleeping, downloads, and memory savings.
- Keep `README.md` media links and benchmarks aligned with published release assets.

### 2. Linux / Fedora QA
- Complete end-to-end QA on Fedora (Wayland and X11) covering:
  - Arabic RTL chrome translations and visible Reading List toolbar action.
  - WebKitGTK runtime stability, downloads, PDF/print behavior, and keyboard shortcuts.
  - `.rpm` and AppImage install, launch, desktop integration, and clean uninstall.
- Close remaining Linux parity gaps documented in `src/webview2_ext.rs` (navigation guard, adblock filtering, download interception, permission handler, and suspend/mute hooks) or clearly label unsupported features in UI/docs.

### 3. Controlled RAM Saver Benchmark
- Run a repeatable, controlled benchmark comparing Chrome, Edge, and SiftTab (with RAM Saver Mode off vs. on) on the same tab set, OS version, and duration using the updated `scripts/benchmark_20_tabs.ps1`.
- Record methodology, hardware/OS specs, raw CSV outputs, and peak/final Private Working Set in `docs/measurements.md`.

### 4. Security & Privacy Hardening
- Continue tightening IPC origin boundaries, URL normalization, and `lite://` page escaping across all platforms.
- Add CI validation for `scripts/install.ps1` (PowerShell parser), `packaging/scoop/sifttab.json`, and `packaging/winget/*.yaml`.
- Pin and checksum-verify `appimagetool` in `.github/workflows/release.yml` instead of using the mutable `continuous` tag.
- Pursue Windows code signing (see `docs/signpath-setup.md`).

### 5. Package Manager Distribution (Winget, Scoop, AUR)
- **Scoop:** `packaging/scoop/sifttab.json` updated to `0.5.0` with verified `SHA256SUMS.txt` hash and `autoupdate.hash.url`.
- **Winget:** PR `#518353` is still **OPEN** targeting `0.4.0`. Once merged (or after maintainer feedback), submit a follow-up manifest bump for the latest release and align `Publisher` with `scripts/windows-installer.iss`.
- **AUR:** `packaging/aur/` is currently untracked local packaging pinned to `0.4.7-2` with `sifttab-security.patch` (now superseded by `v0.4.8`/`v0.5.0`). Before publishing to AUR:
  - Bump `pkgver` to `0.5.0` (reset `pkgrel=1`), remove `sifttab-security.patch` from `source`/`sha256sums`/`prepare()`, update the source tarball SHA-256, verify `sifttab.desktop` (`Exec=sifttab %U`), regenerate `.SRCINFO` with `makepkg --printsrcinfo > .SRCINFO`, and test `makepkg -si` on Arch.

## v1.0 Exit Criteria
- Zero open critical/high security or data-loss issues on Windows and Linux.
- Repeatable, published RAM Saver benchmark backed by raw measurement logs.
- Green CI across Windows, Linux, and frontend checks plus signed Windows installer.
- Verified package manager installs via Scoop, Winget, `.deb`/`.rpm`/AppImage, and AUR.

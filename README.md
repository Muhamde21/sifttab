<p align="center">
  <img src="assets/sifttab-banner.svg" alt="SiftTab Banner" width="100%" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-12a594?style=flat-square" alt="Windows & Linux" />
  <img src="https://img.shields.io/badge/Language-Rust-000000?style=flat-square&logo=rust" alt="Rust" />
  <img src="https://img.shields.io/badge/Engine-WebView2-1e293b?style=flat-square" alt="WebView2" />
  <img src="https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-2ee6c5?style=flat-square" alt="License" />
</p>

<p align="center">
  <b>English</b> ·
  <a href="docs/i18n/README.ar.md">العربية</a> ·
  <a href="docs/i18n/README.es.md">Español</a> ·
  <a href="docs/i18n/README.fr.md">Français</a> ·
  <a href="docs/i18n/README.de.md">Deutsch</a> ·
  <a href="docs/i18n/README.zh.md">中文</a> ·
  <a href="docs/i18n/README.ja.md">日本語</a> ·
  <a href="docs/i18n/README.ru.md">Русский</a> ·
  <a href="docs/i18n/README.pt.md">Português</a> ·
  <a href="docs/i18n/README.tr.md">Türkçe</a>
</p>

**SiftTab** is an open-source web browser built with **Rust** (`wry` + `tao`) on top of **WebView2** (Windows) and **WebKitGTK** (Linux). It puts background tabs to sleep so 20 open tabs stay under **500 MB** of private RAM on Windows.

> **Disclosure:** SiftTab is an independent project directed, tested, and maintained by me, built with heavy help from AI coding tools. It uses system webviews (WebView2 on Windows, WebKitGTK on Linux) instead of a custom browser engine.

<p align="center">
  <img src="assets/sifttab-demo.gif?v=042" alt="SiftTab 20-tab demo" width="100%" />
</p>

---

## Features

- **3-Tier Tab Lifecycle:** `Live`, `Suspended` (`TrySuspend`), and `Sleeping` (drops the WebView completely), plus a **Free RAM Now** button and `Private Working Set` monitoring.
- **Built-in Adblock:** `adblock-rust` with **EasyList** and **EasyPrivacy** filter lists and a per-site whitelist (Windows; Linux hook pending).
- **Parallel Downloader (`Ctrl+J` / `lite://downloads`):** 4 to 8 connections, `.lite-part` resume, optional `SHA-256` verification, and a floating popup under the toolbar button.
- **Download Checks:** Blocks unsafe schemes, double extensions like `.pdf.exe`, dangerous script types, and `BiDi/RTL` spoofed names before writing bytes, then scans completed files with **Windows Defender (`MpCmdRun.exe`)** on Windows.
- **Privacy & Security:** Private tabs (`Ctrl+Shift+N`), permission prompt bar, `HTTPS-Only` upgrade (skips `localhost` and private LAN/router IPs), tracking-parameter stripping (`utm_*`, `fbclid`, `gclid`), and CSP headers.
- **Daily Tools:** 20 tab context-menu actions (duplicate, move, close right/others/site/duplicates, group actions, sort, reverse), Workspaces (`lite://workspaces`), Reading List (`lite://reading-list`), Reader Mode (`lite://reader`), Quick Switcher (`Ctrl+K`), `Print to PDF` (Windows), unpacked Chromium/Edge extensions (`lite://extensions`), and pinned tabs.
- **Update Check:** One anonymous request to GitHub Releases on startup (can be disabled in Settings) with a dismissible notice.

---

## Download & Run via CLI

### One-Line Installer (Recommended)

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/Muhamde21/sifttab/master/scripts/install.ps1 | iex
```

**Linux — Fedora / Ubuntu / Debian / Mint / Arch / openSUSE:**
```bash
curl -fsSL https://raw.githubusercontent.com/Muhamde21/sifttab/master/scripts/install.sh | bash
```
*(Or build from source on Linux: `curl -fsSL https://raw.githubusercontent.com/Muhamde21/sifttab/master/scripts/install.sh | bash -s -- --from-source`)*

### Option 1: Direct Release Binary + `SHA-256` Verification

```powershell
$repo = "Muhamde21/sifttab"
$dir  = "$env:LOCALAPPDATA\Programs\SiftTab"
New-Item -ItemType Directory -Force -Path $dir | Out-Null

Invoke-WebRequest "https://github.com/$repo/releases/latest/download/sifttab.exe" -OutFile "$dir\sifttab.exe"
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/SHA256SUMS.txt" -OutFile "$dir\SHA256SUMS.txt"

$line     = Get-Content "$dir\SHA256SUMS.txt" | Where-Object { $_ -match "\ssifttab\.exe$" } | Select-Object -First 1
$expected = ($line.Trim() -split '\s+')[0]
$actual   = (Get-FileHash "$dir\sifttab.exe" -Algorithm SHA256).Hash
if ($expected.ToUpper() -eq $actual.ToUpper()) { Write-Host "SHA-256 OK" -ForegroundColor Green } else { throw "SHA-256 MISMATCH!" }

Start-Process "$dir\sifttab.exe"
```

### Option 2: Clone & Build from Source

```powershell
git clone https://github.com/Muhamde21/sifttab.git
cd sifttab
cargo test
cargo clippy -- -D warnings
cargo build --release
.\target\release\sifttab.exe
```

## RAM Benchmark

<p align="center">
  <img src="assets/ram-comparison.svg?v=041" alt="SiftTab vs Google Chrome vs Microsoft Edge 20-Tab RAM Comparison" width="100%" />
</p>
<p align="center">
  <img src="assets/ram-progression.svg" alt="SiftTab UI and Downloader RAM Measurements" width="100%" />
</p>

Full tables and reports: [English](docs/edge_comparison_and_progress_en.md) · [العربية](docs/edge_comparison_and_progress_ar.md)

### 20-Tab RAM Benchmark (Windows)

| Browser | Processes | Private WS (Task Manager) | Private Bytes | Working Set |
|---|---:|---:|---:|---:|
| **Google Chrome `159.0.8154.113`** | 52 | 1,247.8 MB | 1,817.9 MB | 3,333.7 MB |
| **Microsoft Edge `159.0.4402.78`** | 43 | 1,134.2 MB | 1,623.9 MB | 2,814.7 MB |
| **SiftTab (3-tier sleeping)** | **10** | **419.4 MB (-66.4% vs Chrome)** | **541.0 MB** | **874.1 MB** |

*(63.0% less Private Working Set than Edge, 66.4% less than Chrome — strictly under the 500 MB Private WS target.)*

```powershell
.\scripts\benchmark_20_tabs.ps1
```

### Linux (Ubuntu / Debian / Mint / Fedora / Arch / openSUSE)

> **Status notice:** The Linux version targets **WebKitGTK 4.1** via GitHub Actions (`ubuntu-latest`). **It has NOT been tested on a real Linux system yet** — only automated build support is configured so far. Windows-only WebView2 features (`TrySuspend`, `PrintToPdf`, and Chromium extensions) are not yet available on Linux.

#### 1. Install dependencies & build from source by distro

**Ubuntu / Debian / Linux Mint / Pop!_OS:**
```bash
sudo apt update && sudo apt install -y libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev pkg-config git
git clone https://github.com/Muhamde21/sifttab.git && cd sifttab
cargo build --release && ./target/release/sifttab
```

**Fedora / Nobara:**
```bash
sudo dnf install -y webkit2gtk4.1-devel gtk3-devel libappindicator-gtk3-devel librsvg2-devel pkg-config git
git clone https://github.com/Muhamde21/sifttab.git && cd sifttab
cargo build --release && ./target/release/sifttab
```

**Arch Linux / Manjaro / EndeavourOS:**
```bash
sudo pacman -S --needed webkit2gtk-4.1 gtk3 libayatana-appindicator librsvg pkgconf git
git clone https://github.com/Muhamde21/sifttab.git && cd sifttab
cargo build --release && ./target/release/sifttab
```

**openSUSE Tumbleweed / Leap:**
```bash
sudo zypper install -y webkit2gtk3-devel gtk3-devel libayatana-appindicator3-devel librsvg-devel pkg-config git
git clone https://github.com/Muhamde21/sifttab.git && cd sifttab
cargo build --release && ./target/release/sifttab
```

#### 2. Download prebuilt Linux binary from GitHub Releases

```bash
mkdir -p ~/.local/bin
curl -L "https://github.com/Muhamde21/sifttab/releases/latest/download/sifttab-linux-x86_64" -o ~/.local/bin/sifttab
chmod +x ~/.local/bin/sifttab
~/.local/bin/sifttab
```

See also: [docs/linux-install.md](docs/linux-install.md)

---

## Repository Structure

```text
.
├── .github/workflows/       # CI checks (ci.yml) & automated Release builder (release.yml)
├── assets/                  # Original SVG app icon (lite-icon.svg) & banner (banner.svg)
├── docs/
│   ├── i18n/                # Translated README files (AR, ES, FR, DE, ZH, JA, RU, PT, TR)
│   ├── edge_comparison_and_progress_ar.md
│   └── edge_comparison_and_progress_en.md
├── scripts/                 # 20-tab benchmark script
├── src/                     # Rust core (app, tabs, adblock, memory_monitor, updater, downloader/)
├── ui/                      # Zero-framework HTML/CSS/JS chrome & lite://downloads
├── LICENSE-MIT              # MIT License
├── LICENSE-APACHE           # Apache-2.0 License
├── THIRD_PARTY_LICENSES.md  # Full attribution for all 194 Windows Rust dependencies
├── CONTRIBUTING.md          # Contribution & release guide
├── SECURITY.md              # Security architecture & reporting
└── CHANGELOG.md             # Release notes
```

---

## Attributions & Disclaimers

- **Independence & Trademarks:** SiftTab is an independent project and is **not** affiliated with, sponsored by, or endorsed by **Microsoft** or **DuckDuckGo**. All names and trademarks belong to their respective owners.
- **DuckDuckGo:** Default search provider (referenced in text only; no logo used). Results come from [DuckDuckGo](https://duckduckgo.com/).
- **Microsoft Edge WebView2 Runtime:** SiftTab uses Microsoft's WebView2 Runtime at runtime and does **not** bundle it in this repository. Official redistribution guide: [learn.microsoft.com/.../webview2/how-to/distribute](https://learn.microsoft.com/en-us/microsoft-edge/webview2/how-to/distribute) · Privacy docs: [data-and-privacy](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/data-and-privacy) · Download & license terms: [developer.microsoft.com/microsoft-edge/webview2](https://developer.microsoft.com/microsoft-edge/webview2/).
- **Filter Lists (EasyList & EasyPrivacy):** Authored by **The EasyList authors** ([easylist.to](https://easylist.to/)), dual-licensed under `GPL-3.0-or-later` or `CC BY-SA 3.0`, loaded unmodified.
- **Craft Anything:** Engine dual-licensed under `MIT` or `Apache-2.0` (ArtCraft branding is excluded and not used).
- **Third-Party Libraries:** See [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) or open `lite://about` inside the browser.

## Privacy

- **Local Storage:** Session (`session.json`), settings (`settings.json`), history, bookmarks, reading list, adblock cache (`engine.dat`), download states (`*.lite-part` without cookies), and WebView2 profile live inside `%LOCALAPPDATA%\SiftTab\UserData`.
- **DuckDuckGo:** Search queries are sent to `https://duckduckgo.com/?q=...` only when you search.
- **Microsoft WebView2:** Page rendering, runtime updates, and default runtime diagnostics are handled by Microsoft's WebView2 Runtime per its privacy docs.
- **Update Check:** Sends one anonymous `GET` request to GitHub Releases API on startup (can be disabled in `settings.json`).

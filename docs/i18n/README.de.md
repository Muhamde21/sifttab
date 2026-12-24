<p align="center">
  <img src="../../assets/banner.svg" alt="Lite Browser Banner" width="100%" />
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.ar.md">العربية</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <b>Deutsch</b> ·
  <a href="README.zh.md">中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.pt.md">Português</a> ·
  <a href="README.tr.md">Türkçe</a>
</p>

**Lite Browser** ist ein quelloffener, besonders speichersparender Windows-Webbrowser auf Basis von **Rust** (`wry` + `tao`) und **WebView2**, der mit 20 offenen Tabs dank 3-stufiger Tab-Verwaltung (`Live` / `Suspended` / `Sleeping`) unter **500 MB RAM** bleibt.

## Hauptfunktionen
- **3-stufige RAM-Verwaltung:** `Live` / `Suspended` / `Sleeping`, Sofort-Freigabe (`Panic Trim`) und `Private Working Set`-Anzeige.
- **Integrierter Werbeblocker:** `adblock-rust` mit **EasyList** und **EasyPrivacy**.
- **Paralleler Download-Manager (`Ctrl+J`):** 4–8 Verbindungen, `.lite-part`-Fortsetzung, `SHA-256`-Prüfung und dezenter Hinweis.
- **Download-Schutz:** Vorab-Sperre gefährlicher/doppelter Dateiendungen und `BiDi`-Zeichen + **Windows Defender (`MpCmdRun.exe`)**-Scan.
- **Datenschutz & Produktivität:** Private Tabs (`Ctrl+Shift+N`), Berechtigungsleiste, `HTTPS-Only`, Tracking-Parameter entfernen, `Ctrl+K`, `PDF`-Export und Chromium/Edge-Erweiterungen.
- **Unaufdringliche Updates:** Einmalige Prüfung von GitHub Releases beim Start ohne Nutzerdaten.

## Download per PowerShell
```powershell
$repo = "Muhamde21/lite-browser"
$dir  = "$env:LOCALAPPDATA\Programs\LiteBrowser"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/lite-browser.exe" -OutFile "$dir\lite-browser.exe"
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/lite-browser.exe.sha256" -OutFile "$dir\lite-browser.exe.sha256"
Start-Process "$dir\lite-browser.exe"
```

## Aus dem Quellcode bauen
```powershell
git clone https://github.com/Muhamde21/lite-browser.git
cd lite-browser
cargo build --release
.\target\release\lite-browser.exe
```

## Lizenz & Hinweise
- Dual-Lizenz: **`MIT OR Apache-2.0`**.
- Unabhängiges Projekt, nicht mit **Microsoft** oder **DuckDuckGo** verbunden.
- Siehe [THIRD_PARTY_LICENSES.md](../../THIRD_PARTY_LICENSES.md).

<p align="center">
  <img src="../../assets/banner.svg" alt="Lite Browser Banner" width="100%" />
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.ar.md">العربية</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.zh.md">中文</a> ·
  <b>日本語</b> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.pt.md">Português</a> ·
  <a href="README.tr.md">Türkçe</a>
</p>

**Lite Browser** は **Rust**（`wry` + `tao`）と **WebView2** で構築されたオープンソースの超軽量 Windows ブラウザです。3段階タブ管理（`Live` / `Suspended` / `Sleeping`）により、20タブを開いた状態でもメモリを **500 MB** 以下に抑えるよう設計されています。

## 主な機能
- **3段階メモリ管理：** `Live` / `Suspended` / `Sleeping`、ワンクリック解放（`Panic Trim`）、`Private Working Set` 表示。
- **広告ブロック内蔵：** `adblock-rust`（**EasyList** & **EasyPrivacy**）。
- **分割並列ダウンローダー（`Ctrl+J`）：** 4–8接続、`.lite-part` レジューム、`SHA-256` 検証、控えめな通知トースト。
- **二重ダウンロード保護：** 危険拡張子・二重拡張子・`BiDi` 偽装の事前ブロック + **Windows Defender (`MpCmdRun.exe`)** スキャン。
- **プライバシー & 生産性：** プライベートタブ（`Ctrl+Shift+N`）、権限バー、`HTTPS-Only`、トラッキングパラメータ除去、`Ctrl+K`、`PDF` 保存、Chromium/Edge 拡張機能読み込み。
- **控えめな更新通知：** 起動時に1回だけ GitHub Releases を匿名確認。

## PowerShell でダウンロード・起動
```powershell
$repo = "Muhamde21/lite-browser"
$dir  = "$env:LOCALAPPDATA\Programs\LiteBrowser"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/lite-browser.exe" -OutFile "$dir\lite-browser.exe"
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/lite-browser.exe.sha256" -OutFile "$dir\lite-browser.exe.sha256"
Start-Process "$dir\lite-browser.exe"
```

## ソースからビルド
```powershell
git clone https://github.com/Muhamde21/lite-browser.git
cd lite-browser
cargo build --release
.\target\release\lite-browser.exe
```

## ライセンスと免責事項
- デュアルライセンス：**`MIT OR Apache-2.0`**。
- **Microsoft** および **DuckDuckGo** とは無関係の独立プロジェクトです。
- 詳細は [THIRD_PARTY_LICENSES.md](../../THIRD_PARTY_LICENSES.md) を参照してください。

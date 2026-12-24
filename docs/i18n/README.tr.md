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
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.pt.md">Português</a> ·
  <b>Türkçe</b>
</p>

**Lite Browser**, **Rust** (`wry` + `tao`) ve **WebView2** üzerine kurulu, açık kaynaklı ve ultra hafif bir Windows web tarayıcısıdır. 3 kademeli sekme yönetimi (`Live` / `Suspended` / `Sleeping`) ile 20 açık sekmede belleği **500 MB** altında tutmayı hedefler.

## Öne Çıkan Özellikler
- **3 kademeli RAM yönetimi:** `Live` / `Suspended` / `Sleeping`, tek tıkla RAM boşaltma (`Panic Trim`) ve `Private Working Set` takibi.
- **Yerleşik reklam engelleyici:** **EasyList** ve **EasyPrivacy** ile `adblock-rust`.
- **Paralel indirme yöneticisi (`Ctrl+J`):** 4–8 bağlantı, `.lite-part` devam ettirme, `SHA-256` doğrulama ve köşe bildirimi.
- **Çift indirme koruması:** tehlikeli/çift uzantıların ve `BiDi` karakterlerinin önceden engellenmesi + **Windows Defender (`MpCmdRun.exe`)** taraması.
- **Gizlilik ve verimlilik:** gizli sekmeler (`Ctrl+Shift+N`), izin çubuğu, `HTTPS-Only`, izleme parametresi temizleme, `Ctrl+K`, `PDF` kaydetme ve Chromium/Edge uzantıları.
- **Sessiz güncelleme bildirimi:** açılışta bir kez GitHub Releases kontrolü (kişisel veri göndermez).

## PowerShell ile İndir ve Çalıştır
```powershell
$repo = "Muhamde21/lite-browser"
$dir  = "$env:LOCALAPPDATA\Programs\LiteBrowser"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/lite-browser.exe" -OutFile "$dir\lite-browser.exe"
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/lite-browser.exe.sha256" -OutFile "$dir\lite-browser.exe.sha256"
Start-Process "$dir\lite-browser.exe"
```

## Kaynak Koddan Derle
```powershell
git clone https://github.com/Muhamde21/lite-browser.git
cd lite-browser
cargo build --release
.\target\release\lite-browser.exe
```

## Lisans
- Çift lisans: **`MIT OR Apache-2.0`**.
- **Microsoft** veya **DuckDuckGo** ile bağlantısı olmayan bağımsız bir projedir.
- Bkz. [THIRD_PARTY_LICENSES.md](../../THIRD_PARTY_LICENSES.md).

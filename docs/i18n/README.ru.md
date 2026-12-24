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
  <b>Русский</b> ·
  <a href="README.pt.md">Português</a> ·
  <a href="README.tr.md">Türkçe</a>
</p>

**Lite Browser** — сверхлёгкий браузер с открытым исходным кодом для Windows на **Rust** (`wry` + `tao`) и **WebView2**, удерживающий потребление ОЗУ ниже **500 МБ** при 20 открытых вкладках благодаря 3-уровневому сну (`Live` / `Suspended` / `Sleeping`).

## Основные возможности
- **3-уровневое управление ОЗУ:** `Live` / `Suspended` / `Sleeping`, мгновенная очистка (`Panic Trim`) и мониторинг `Private Working Set`.
- **Встроенный блокировщик рекламы:** `adblock-rust` с **EasyList** и **EasyPrivacy**.
- **Многопоточный загрузчик (`Ctrl+J`):** 4–8 потоков, докачка `.lite-part`, проверка `SHA-256` и уведомление в углу.
- **Двойная защита загрузок:** предварительная блокировка опасных/двойных расширений и `BiDi`-символов + проверка **Windows Defender (`MpCmdRun.exe`)**.
- **Приватность и удобство:** приватные вкладки (`Ctrl+Shift+N`), панель разрешений, `HTTPS-Only`, очистка UTM-меток, `Ctrl+K`, сохранение в `PDF` и расширения Chromium/Edge.
- **Тихие обновления:** однократная проверка GitHub Releases при запуске без отправки личных данных.

## Скачивание через PowerShell
```powershell
$repo = "Muhamde21/lite-browser"
$dir  = "$env:LOCALAPPDATA\Programs\LiteBrowser"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/lite-browser.exe" -OutFile "$dir\lite-browser.exe"
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/lite-browser.exe.sha256" -OutFile "$dir\lite-browser.exe.sha256"
Start-Process "$dir\lite-browser.exe"
```

## Сборка из исходников
```powershell
git clone https://github.com/Muhamde21/lite-browser.git
cd lite-browser
cargo build --release
.\target\release\lite-browser.exe
```

## Лицензия
- Двойная лицензия: **`MIT OR Apache-2.0`**.
- Независимый проект, не связанный с **Microsoft** и **DuckDuckGo**.
- См. [THIRD_PARTY_LICENSES.md](../../THIRD_PARTY_LICENSES.md).

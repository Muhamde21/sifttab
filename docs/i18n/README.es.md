<p align="center">
  <img src="../../assets/sifttab-banner.svg" alt="SiftTab Banner" width="100%" />
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.ar.md">العربية</a> ·
  <b>Español</b> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.zh.md">中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.pt.md">Português</a> ·
  <a href="README.tr.md">Türkçe</a>
</p>

**SiftTab** es un navegador web ligero y de código abierto para Windows, construido en **Rust** (`wry` + `tao`) sobre **WebView2**, diseñado para mantener el uso de memoria por debajo de **500 MB** con 20 pestañas abiertas mediante suspensión en 3 niveles (`Live` / `Suspended` / `Sleeping`).

## Características principales
- **Gestión de RAM en 3 niveles:** `Live` / `Suspended` / `Sleeping` + botón para liberar RAM al instante y monitor `Private Working Set`.
- **Bloqueador de anuncios integrado:** `adblock-rust` con **EasyList** y **EasyPrivacy**.
- **Gestor de descargas paralelo (`Ctrl+J`):** 4–8 conexiones, reanudación `.lite-part`, verificación `SHA-256` y notificación en la esquina.
- **Protección antivirus dual:** bloqueo previo de extensiones peligrosas/dobles y caracteres `BiDi` + escaneo posterior con **Windows Defender (`MpCmdRun.exe`)**.
- **Privacidad y productividad:** pestañas privadas (`Ctrl+Shift+N`), barra de permisos, `HTTPS-Only`, eliminación de parámetros de rastreo, `Ctrl+K`, guardar como `PDF` y extensiones Chromium/Edge.
- **Actualizaciones discretas:** comprueba GitHub Releases una vez al iniciar sin enviar datos personales.

## Descarga y ejecución (PowerShell)
```powershell
$repo = "Muhamde21/sifttab"
$dir  = "$env:LOCALAPPDATA\Programs\SiftTab"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/sifttab.exe" -OutFile "$dir\sifttab.exe"
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/sifttab.exe.sha256" -OutFile "$dir\sifttab.exe.sha256"
Start-Process "$dir\sifttab.exe"
```

## Compilar desde el código fuente
```powershell
git clone https://github.com/Muhamde21/sifttab.git
cd sifttab
cargo build --release
.\target\release\sifttab.exe
```

## Licencia y avisos
- Licencia dual: **`MIT OR Apache-2.0`**.
- Proyecto independiente, no afiliado a **Microsoft** ni a **DuckDuckGo**.
- Consulta [THIRD_PARTY_LICENSES.md](../../THIRD_PARTY_LICENSES.md).

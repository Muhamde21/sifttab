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
  <b>Português</b> ·
  <a href="README.tr.md">Türkçe</a>
</p>

**Lite Browser** é um navegador web ultraleve e de código aberto para Windows, feito em **Rust** (`wry` + `tao`) sobre **WebView2**, projetado para manter o uso de memória abaixo de **500 MB** com 20 abas abertas usando gerenciamento em 3 níveis (`Live` / `Suspended` / `Sleeping`).

## Recursos Principais
- **Gestão de RAM em 3 níveis:** `Live` / `Suspended` / `Sleeping`, botão para liberar RAM na hora (`Panic Trim`) e monitor `Private Working Set`.
- **Bloqueador de anúncios integrado:** `adblock-rust` com **EasyList** e **EasyPrivacy**.
- **Gerenciador de downloads paralelo (`Ctrl+J`):** 4–8 conexões, retomada `.lite-part`, verificação `SHA-256` e aviso discreto no canto.
- **Proteção dupla de downloads:** bloqueio prévio de extensões perigosas/duplas e caracteres `BiDi` + verificação com **Windows Defender (`MpCmdRun.exe`)**.
- **Privacidade e produtividade:** abas privadas (`Ctrl+Shift+N`), barra de permissões, `HTTPS-Only`, remoção de rastreadores de URL, `Ctrl+K`, exportar `PDF` e extensões Chromium/Edge.
- **Atualizações discretas:** verifica o GitHub Releases uma vez ao abrir sem enviar dados do usuário.

## Baixar via PowerShell
```powershell
$repo = "Muhamde21/lite-browser"
$dir  = "$env:LOCALAPPDATA\Programs\LiteBrowser"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/lite-browser.exe" -OutFile "$dir\lite-browser.exe"
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/lite-browser.exe.sha256" -OutFile "$dir\lite-browser.exe.sha256"
Start-Process "$dir\lite-browser.exe"
```

## Compilar do código-fonte
```powershell
git clone https://github.com/Muhamde21/lite-browser.git
cd lite-browser
cargo build --release
.\target\release\lite-browser.exe
```

## Licença
- Licença dupla: **`MIT OR Apache-2.0`**.
- Projeto independente, sem vínculo com **Microsoft** ou **DuckDuckGo**.
- Veja [THIRD_PARTY_LICENSES.md](../../THIRD_PARTY_LICENSES.md).

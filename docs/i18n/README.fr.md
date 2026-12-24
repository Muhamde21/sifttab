<p align="center">
  <img src="../../assets/sifttab-banner.svg" alt="SiftTab Banner" width="100%" />
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.ar.md">العربية</a> ·
  <a href="README.es.md">Español</a> ·
  <b>Français</b> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.zh.md">中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.pt.md">Português</a> ·
  <a href="README.tr.md">Türkçe</a>
</p>

**SiftTab** est un navigateur web open source ultra-léger pour Windows, écrit en **Rust** (`wry` + `tao`) sur **WebView2**, conçu pour rester sous **500 Mo de RAM** avec 20 onglets ouverts grâce à la mise en veille à 3 niveaux (`Live` / `Suspended` / `Sleeping`).

## Fonctionnalités clés
- **Gestion RAM à 3 niveaux :** `Live` / `Suspended` / `Sleeping` + bouton de libération immédiate de la RAM et suivi `Private Working Set`.
- **Bloqueur de publicités intégré :** `adblock-rust` avec **EasyList** et **EasyPrivacy**.
- **Téléchargements parallèles (`Ctrl+J`) :** 4–8 connexions, reprise `.lite-part`, vérification `SHA-256` et notification discrète.
- **Sécurité des téléchargements :** blocage préalable des extensions dangereuses/doubles et caractères `BiDi` + analyse **Windows Defender (`MpCmdRun.exe`)**.
- **Confidentialité & productivité :** onglets privés (`Ctrl+Shift+N`), barre d’autorisations, `HTTPS-Only`, suppression des traceurs d’URL, `Ctrl+K`, export `PDF` et extensions Chromium/Edge.
- **Mises à jour discrètes :** vérification unique des releases GitHub au démarrage, sans collecte de données.

## Téléchargement (PowerShell)
```powershell
$repo = "Muhamde21/sifttab"
$dir  = "$env:LOCALAPPDATA\Programs\SiftTab"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/sifttab.exe" -OutFile "$dir\sifttab.exe"
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/sifttab.exe.sha256" -OutFile "$dir\sifttab.exe.sha256"
Start-Process "$dir\sifttab.exe"
```

## Compiler depuis les sources
```powershell
git clone https://github.com/Muhamde21/sifttab.git
cd sifttab
cargo build --release
.\target\release\sifttab.exe
```

## Licence et mentions
- Double licence : **`MIT OR Apache-2.0`**.
- Projet indépendant, non affilié à **Microsoft** ni à **DuckDuckGo**.
- Voir [THIRD_PARTY_LICENSES.md](../../THIRD_PARTY_LICENSES.md).

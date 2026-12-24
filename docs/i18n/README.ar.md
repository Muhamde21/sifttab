<p align="center">
  <img src="../../assets/sifttab-banner.svg" alt="SiftTab Banner" width="100%" />
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <b>العربية</b> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.zh.md">中文</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.pt.md">Português</a> ·
  <a href="README.tr.md">Türkçe</a>
</p>

**SiftTab** متصفح ويب مفتوح المصدر وخفيف الرام لنظام ويندوز، مبني بلغة **Rust** (`wry` + `tao`) فوق **WebView2**، مصمم لإبقاء استهلاك الذاكرة تحت **500 MB** مع 20 تبويباً مفتوحاً عبر إدارة تبويبات من 3 مستويات (`Live` / `Suspended` / `Sleeping`).

## الميزات الرئيسية
- **إدارة رام ذكية (3 مستويات):** `Live` / `Suspended` / `Sleeping` + زر تحرير الرام الفوري ومراقب `Private Working Set`.
- **مانع إعلانات مدمج:** `adblock-rust` بقوائم **EasyList** و**EasyPrivacy**.
- **مدير تنزيلات متوازي (`Ctrl+J`):** 4–8 اتصالات متزامنة مع استئناف `.lite-part` والتحقق بـ `SHA-256` وإشعار في الزاوية.
- **حماية مزدوجة للتنزيلات:** حظر الامتدادات الخطرة/المزدوجة ومحارف `BiDi` قبل التنزيل + فحص **Windows Defender (`MpCmdRun.exe`)** يحذف التهديدات فوراً.
- **خصوصية وإنتاجية:** تبويبات خاصة (`Ctrl+Shift+N`)، شريط أذونات، `HTTPS-Only`، إزالة معلمات التتبع، `Ctrl+K`، حفظ كـ `PDF`، قائمة القراءة، واستيراد إضافات Chromium/Edge.
- **تحديثات هادئة:** فحص GitHub Releases مرة واحدة عند الإقلاع مع شريط قابل للتجاهل.

## المثبّت التلقائي (أمر واحد)

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/Muhamde21/sifttab/master/scripts/install.ps1 | iex
```

**Linux (Fedora / Ubuntu / Debian / Mint / Arch / openSUSE):**
```bash
curl -fsSL https://raw.githubusercontent.com/Muhamde21/sifttab/master/scripts/install.sh | bash
```
*(أو للبناء من المصدر: `curl -fsSL https://raw.githubusercontent.com/Muhamde21/sifttab/master/scripts/install.sh | bash -s -- --from-source`)*

## التنزيل والتشغيل عبر PowerShell
```powershell
$repo = "Muhamde21/sifttab"
$dir  = "$env:LOCALAPPDATA\Programs\SiftTab"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/sifttab.exe" -OutFile "$dir\sifttab.exe"
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/sifttab.exe.sha256" -OutFile "$dir\sifttab.exe.sha256"
Start-Process "$dir\sifttab.exe"
```

## البناء من المصدر
```powershell
git clone https://github.com/Muhamde21/sifttab.git
cd sifttab
cargo build --release
.\target\release\sifttab.exe
```

## إثباتات وقياسات الرام الفعلية

<p align="center">
  <img src="../../assets/ram-comparison.svg" alt="مقارنة رام SiftTab مع Microsoft Edge عند 20 تبويباً" width="100%" />
</p>
<p align="center">
  <img src="../../assets/ram-progression.svg" alt="تطور رام الواجهة ومدير التنزيلات" width="100%" />
</p>

الجداول الكاملة: [تقرير الإنجاز ومقارنة Edge](../edge_comparison_and_progress_ar.md)

## التنزيل والبناء على Linux

> **ملاحظة صريحة:** نسخة Linux مبنية فوق **WebKitGTK 4.1** عبر GitHub Actions (`ubuntu-latest`)، و**لم يتم فحصها أو تجربتها على نظام Linux حقيقي بعد** (المتوفر حالياً هو دعم البناء فقط). ميزات WebView2 الخاصة بويندوز (`TrySuspend`، `PrintToPdf`، وإضافات Chromium) غير متوفرة على Linux حالياً.

**Ubuntu / Debian / Mint / Pop!_OS:**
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

**openSUSE:**
```bash
sudo zypper install -y webkit2gtk3-devel gtk3-devel libayatana-appindicator3-devel librsvg-devel pkg-config git
git clone https://github.com/Muhamde21/sifttab.git && cd sifttab
cargo build --release && ./target/release/sifttab
```

**تنزيل النسخة الجاهزة (GitHub Releases):**
```bash
mkdir -p ~/.local/bin
curl -L "https://github.com/Muhamde21/sifttab/releases/latest/download/sifttab-linux-x86_64" -o ~/.local/bin/sifttab
chmod +x ~/.local/bin/sifttab
~/.local/bin/sifttab
```

## الإسنادات والترخيص
- مرخّص بترخيص مزدوج: **`MIT OR Apache-2.0`** (`LICENSE-MIT` و`LICENSE-APACHE`).
- مشروع مستقل وغير تابع لـ **Microsoft** أو **DuckDuckGo**.
- راجع [THIRD_PARTY_LICENSES.md](../../THIRD_PARTY_LICENSES.md) و[تقرير الإنجاز ومقارنة Edge](../edge_comparison_and_progress_ar.md).

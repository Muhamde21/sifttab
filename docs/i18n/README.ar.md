<p align="center">
  <img src="../../assets/banner.svg" alt="Lite Browser Banner" width="100%" />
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

**Lite Browser** متصفح ويب مفتوح المصدر وخفيف الرام لنظام ويندوز، مبني بلغة **Rust** (`wry` + `tao`) فوق **WebView2**، مصمم لإبقاء استهلاك الذاكرة تحت **500 MB** مع 20 تبويباً مفتوحاً عبر إدارة تبويبات من 3 مستويات (`Live` / `Suspended` / `Sleeping`).

## الميزات الرئيسية
- **إدارة رام ذكية (3 مستويات):** `Live` / `Suspended` / `Sleeping` + زر تحرير الرام الفوري ومراقب `Private Working Set`.
- **مانع إعلانات مدمج:** `adblock-rust` بقوائم **EasyList** و**EasyPrivacy**.
- **مدير تنزيلات متوازي (`Ctrl+J`):** 4–8 اتصالات متزامنة مع استئناف `.lite-part` والتحقق بـ `SHA-256` وإشعار في الزاوية.
- **حماية مزدوجة للتنزيلات:** حظر الامتدادات الخطرة/المزدوجة ومحارف `BiDi` قبل التنزيل + فحص **Windows Defender (`MpCmdRun.exe`)** يحذف التهديدات فوراً.
- **خصوصية وإنتاجية:** تبويبات خاصة (`Ctrl+Shift+N`)، شريط أذونات، `HTTPS-Only`، إزالة معلمات التتبع، `Ctrl+K`، حفظ كـ `PDF`، قائمة القراءة، واستيراد إضافات Chromium/Edge.
- **تحديثات هادئة:** فحص GitHub Releases مرة واحدة عند الإقلاع مع شريط قابل للتجاهل.

## التنزيل والتشغيل عبر PowerShell
```powershell
$repo = "Muhamde21/lite-browser"
$dir  = "$env:LOCALAPPDATA\Programs\LiteBrowser"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/lite-browser.exe" -OutFile "$dir\lite-browser.exe"
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/lite-browser.exe.sha256" -OutFile "$dir\lite-browser.exe.sha256"
Start-Process "$dir\lite-browser.exe"
```

## البناء من المصدر
```powershell
git clone https://github.com/Muhamde21/lite-browser.git
cd lite-browser
cargo build --release
.\target\release\lite-browser.exe
```

## الإسنادات والترخيص
- مرخّص بترخيص مزدوج: **`MIT OR Apache-2.0`** (`LICENSE-MIT` و`LICENSE-APACHE`).
- مشروع مستقل وغير تابع لـ **Microsoft** أو **DuckDuckGo**.
- راجع [THIRD_PARTY_LICENSES.md](../../THIRD_PARTY_LICENSES.md) و[تقرير الإنجاز ومقارنة Edge](../edge_comparison_and_progress_ar.md).

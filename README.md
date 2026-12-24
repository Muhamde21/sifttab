<p align="center">
  <img src="assets/banner.svg" alt="Lite Browser Banner" width="100%" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11-12a594?style=flat-square" alt="Windows" />
  <img src="https://img.shields.io/badge/Language-Rust-000000?style=flat-square&logo=rust" alt="Rust" />
  <img src="https://img.shields.io/badge/Engine-WebView2-1e293b?style=flat-square" alt="WebView2" />
  <img src="https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-2ee6c5?style=flat-square" alt="License" />
</p>

**Lite Browser** متصفح ويب مفتوح المصدر وخفيف الرام لنظام ويندوز، مبني بلغة **Rust** (`wry` + `tao`) فوق **WebView2**، مصمم لإبقاء استهلاك الذاكرة تحت **500 MB** مع 20 تبويباً مفتوحاً عبر إدارة تبويبات من 3 مستويات (`Live` / `Suspended` / `Sleeping`).

---

## الميزات الرئيسية

- **إدارة رام ذكية (3 مستويات):** `Live` / `Suspended` (`TrySuspend`) / `Sleeping` (إزالة WebView بالكامل) + زر **تحرير الرام الفوري** (`Panic Trim`) ومراقب `Private Working Set`.
- **مانع إعلانات مدمج:** `adblock-rust` بقوائم **EasyList** و**EasyPrivacy** + قائمة بيضاء.
- **مدير تنزيلات متوازي بالأجزاء (`Ctrl+J` / `lite://downloads`):** 4–8 اتصالات متزامنة مع استئناف `.lite-part` والتحقق بـ `SHA-256` وإشعار عائم في الزاوية.
- **حماية مزدوجة للتنزيلات:** حظر مسبق للامتدادات الخطرة/المزدوجة ومحارف `BiDi` قبل كتابة أي بايت + فحص حقيقي بـ **Windows Defender (`MpCmdRun.exe`)** يحذف أي تهديد تلقائياً.
- **خصوصية وأمان يومي:** تبويبات خاصة (`Ctrl+Shift+N`)، شريط أذونات (`PermissionRequested`)، ترقية `HTTPS-Only`، إزالة معلمات التتبع (`utm_*`, `fbclid`, `gclid`)، و`CSP` صارمة.
- **إنتاجية خفيفة:** بحث/انتقال سريع (`Ctrl+K`)، حفظ الصفحة كـ `PDF`، قائمة قراءة (`lite://reading-list`)، وضع قراءة خفيف (`lite://reader`)، استيراد إضافات Chromium/Edge غير المضغوطة (`lite://extensions`)، وتثبيت التبويبات (`Pinned`).
- **تحديثات هادئة:** فحص GitHub Releases مرة واحدة عند الإقلاع مع شريط صغير قابل للتجاهل (لا يرسل أي بيانات مستخدم).

---

## التنزيل والتشغيل من GitHub عبر الأوامر (PowerShell)

### الطريقة 1: تنزيل ملف الإطلاق الجاهز مباشرة + التحقق من `SHA-256`

*(استبدل `<USERNAME>/<REPO>` باسم حسابك والمستودع بعد النشر على GitHub)*

```powershell
$repo = "Muhamde21/lite-browser"
$dir  = "$env:LOCALAPPDATA\Programs\LiteBrowser"
New-Item -ItemType Directory -Force -Path $dir | Out-Null

# تنزيل آخر نسخة exe وبصمة SHA-256
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/lite-browser.exe" -OutFile "$dir\lite-browser.exe"
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/lite-browser.exe.sha256" -OutFile "$dir\lite-browser.exe.sha256"

# التحقق من سلامة الملف
$expected = (Get-Content "$dir\lite-browser.exe.sha256").Split(" ")[0].Trim()
$actual   = (Get-FileHash "$dir\lite-browser.exe" -Algorithm SHA256).Hash
if ($expected -eq $actual) { Write-Host "SHA-256 OK" -ForegroundColor Green } else { throw "SHA-256 MISMATCH!" }

# تشغيل المتصفح
Start-Process "$dir\lite-browser.exe"
```

### الطريقة 2: الاستنساخ والبناء من المصدر (Rust)

```powershell
git clone https://github.com/Muhamde21/lite-browser.git
cd lite-browser
cargo test
cargo clippy -- -D warnings
cargo build --release
.\target\release\lite-browser.exe
```

### قياس الأداء (20 تبويباً)

```powershell
.\scripts\benchmark_20_tabs.ps1
```

---

## تصنيف ملفات المستودع

```text
.
├── .github/workflows/
│   ├── ci.yml                     # فحص clippy والاختبارات تلقائياً على Windows
│   └── release.yml                # بناء lite-browser.exe ونشر Release + SHA-256 تلقائياً
├── assets/
│   ├── lite-icon.svg              # أيقونة التطبيق الأصلية (SVG)
│   └── banner.svg                 # صورة العرض الرئيسية لـ README
├── docs/
│   ├── edge_comparison_and_progress_ar.md   # تقرير الإنجاز ومقارنة Edge (عربي)
│   └── edge_comparison_and_progress_en.md   # Progress & Edge comparison report (English)
├── scripts/
│   └── benchmark_20_tabs.ps1      # سكربت قياس الرام مع 20 تبويباً
├── src/
│   ├── main.rs                    # نقطة الدخول، فحص WebView2، وبدء فحص التحديثات
│   ├── app.rs                     # منطق المتصفح، الصفحات الداخلية lite://، والأحداث
│   ├── tab.rs / tab_manager.rs    # إدارة التبويبات والحالات الثلاث والتثبيت
│   ├── memory_monitor.rs          # مراقب Private Working Set وmemory_log.csv
│   ├── webview2_ext.rs            # TrySuspend/Resume، الأذونات، Adblock، PDF، والتنزيلات
│   ├── adblock.rs                 # محرك adblock-rust وإدارة القوائم
│   ├── session.rs / snapshot.rs   # حفظ واستعادة الجلسة الذرّي
│   ├── storage.rs                 # السجل، الإشارات، قائمة القراءة، وتنظيف الروابط
│   ├── settings.rs / ipc.rs       # الإعدادات وقنوات IPC المعزولة
│   ├── updater.rs                 # فحص التحديثات الهادئ من GitHub Releases
│   └── downloader/
│       ├── mod.rs                 # إدارة طابور التنزيلات وحدود الاتصالات
│       ├── segment.rs             # خوارزمية التقسيم وإعادة التقسيم الديناميكي
│       ├── state.rs               # حالة .lite-part وتعقيم أسماء الملفات وSHA-256
│       ├── worker.rs              # التحميل المتوازي وإعادة المحاولة وفحص Defender
│       └── safety.rs              # حارس ما قبل التنزيل وMpCmdRun.exe
├── ui/
│   ├── index.html                 # هيكل الواجهة، أيقونات SVG، الشريط، وإشعار الزاوية
│   ├── tokens.css / style.css     # متغيرات الألوان والوضع الفاتح/الداكن
│   ├── app.js                     # منطق الواجهة التزايدي والاختصارات (Ctrl+J / Ctrl+K)
│   ├── newtab.html                # صفحة التبويب الجديد المحلية
│   └── downloads.html             # لوحة إدارة التنزيلات (lite://downloads)
├── Cargo.toml / Cargo.lock        # إعدادات المشروع والاعتماديات
├── LICENSE-MIT / LICENSE-APACHE   # الترخيص المزدوج MIT OR Apache-2.0
├── THIRD_PARTY_LICENSES.md        # إسنادات الـ 194 مكتبة طرف ثالث
├── CONTRIBUTING.md                # دليل المساهمة والإصدارات
├── SECURITY.md                    # سياسة الأمان والحماية
└── CHANGELOG.md                   # سجل التغييرات
```

---

## نشر المشروع وإصدار التحديثات على GitHub

```powershell
# 1. حدّث السطر GITHUB_REPO في src/updater.rs إلى "USERNAME/REPO"
# 2. اربط المستودع وادفع الكود
git remote add origin https://github.com/Muhamde21/lite-browser.git
git push -u origin master

# 3. انشر أول إصدار (سيبني GitHub Actions ملف exe وينشره تلقائياً)
git tag v0.1.0
git push origin v0.1.0
```

---

## الإسنادات والإخلاء (Attributions & Disclaimers)

- **الاستقلالية والعلامات التجارية:** هذا المشروع مستقل تماماً، وغير تابع لـ **Microsoft** أو **DuckDuckGo** ولا مدعوم أو برعاية منهما. جميع الأسماء والعلامات التجارية مملوكة لأصحابها.
- **DuckDuckGo:** محرك البحث الافتراضي يُشار إليه نصياً فقط دون استخدام شعاره. نتائج البحث مصدرها [DuckDuckGo](https://duckduckgo.com/).
- **Microsoft Edge WebView2 Runtime:** يعتمد المتصفح على **WebView2 Runtime** من مايكروسوفت في وقت التشغيل ولا يتضمنه داخل هذا المستودع. أي مثبّت مستقبلي يجب أن يستخدم الـ Bootstrapper الرسمي أو الطرق المسموح بها في شروط إعادة التوزيع:
  - دليل التوزيع الرسمي: https://learn.microsoft.com/en-us/microsoft-edge/webview2/how-to/distribute
  - بيانات وخصوصية WebView2: https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/data-and-privacy
  - صفحة تنزيل WebView2 (تعرض شروط الترخيص القانونية): https://developer.microsoft.com/microsoft-edge/webview2/
- **قوائم الحظر (EasyList وEasyPrivacy):** من إعداد **The EasyList authors** ([easylist.to](https://easylist.to/)). مرخّصة بترخيص مزدوج: `GPL-3.0-or-later` أو `CC BY-SA 3.0` (أو أي إصدار أحدث)، وتُحمّل دون تعديل.
- **Craft Anything:** المحرك مفتوح المصدر بترخيص مزدوج `MIT` أو `Apache-2.0` (العلامة التجارية ArtCraft مستثناة وغير مستخدمة في المشروع).
- **مكتبات الطرف الثالث:** القائمة الكاملة لجميع الـ `194` اعتماداً وتراخيصها في [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) وداخل المتصفح في صفحة `lite://about`.

---

## الخصوصية (Privacy)

- **ما يخزّنه المتصفح محلياً:** بيانات الجلسة (`session.json`)، الإعدادات (`settings.json`)، السجل والإشارات المرجعية وقائمة القراءة، ذاكرة `adblock` (`engine.dat`)، حالة التنزيلات المؤقتة (`*.lite-part` بدون كوكيز)، وملفات تعريف WebView2 داخل `%LOCALAPPDATA%\LiteBrowser\UserData`. لا يحفظ المتصفح الكوكيز أو كلمات المرور داخل ملفات السجل أو التنزيل.
- **ما يُرسل إلى DuckDuckGo:** عند البحث من شريط العنوان أو صفحة `lite://newtab` يُرسل نص الاستعلام فقط عبر `https://duckduckgo.com/?q=...` وفق سياسة خصوصية DuckDuckGo.
- **ما يُرسل إلى مايكروسوفت:** يعالج `WebView2 Runtime` التابع لمايكروسوفت عرض الصفحات وتحديثات Runtime وبيانات التشخيص الافتراضية وفق [وثائق خصوصية WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/data-and-privacy).
- **التحديثات:** يرسل طلب `GET` واحد فقط إلى GitHub Releases API عند الإقلاع بدون أي بيانات مستخدم أو تتبع (ويمكن تعطيله من الإعدادات).
- **التنزيلات:** تُرسل طلبات `http`/`https` مباشرة إلى الخادم الهدف مع كوكيز النطاق في الذاكرة فقط عند الحاجة، دون خوادم وسيطة.

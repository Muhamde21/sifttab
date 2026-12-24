# Lite Browser (`lite-browser`) v0.1.0

متصفح ويب خفيف الرام لنظام ويندوز مبني بلغة **Rust** (`wry` + `tao`) فوق **WebView2**، مصمم لإبقاء استهلاك الذاكرة تحت **500 MB** مع 20 تبويباً مفتوحاً عبر إدارة التبويبات من 3 مستويات (`Live` / `Suspended` / `Sleeping`).

## البنية

- `src/main.rs`: نقطة الدخول، panic hook المحلي، فحص WebView2 Runtime، وحلقة الأحداث.
- `src/app.rs`: حالة التطبيق، سياسة الميزانية التلقائية، `Pre-wake`، والنوم/الإيقاظ.
- `src/tab.rs` & `src/tab_manager.rs`: هيكل التبويب (`Live`, `Suspended`, `Sleeping`) وإدارة التبديل والإغلاق.
- `src/memory_monitor.rs`: قياس `Private Working Set` (`PROCESS_MEMORY_COUNTERS_EX2`)، `Private Bytes`، و`Working Set` وتسجيل `memory_log.csv`.
- `src/webview2_ext.rs`: `TrySuspend`، `Resume`، `MemoryUsageTargetLevel`، حماية الصوت، حظر الإعلانات، وحارس التصفح.
- `src/snapshot.rs`: التقاط `CapturePreview` كـ JPEG على القرص مع استثناء الصفحات الحساسة.
- `src/session.rs`: حفظ ذرّي للجلسة (`session.json`) واسترجاع التبويبات الخاملة بحالة `Sleeping`.
- `src/adblock.rs`: `adblock-rust` (EasyList + EasyPrivacy) مع تسلسل `engine.dat` و`whitelist`.
- `src/storage.rs`: السجل والإشارات المرجعية واقتراحات شريط العنوان المحلية.
- `src/settings.rs` & `src/ipc.rs`: الإعدادات (`settings.json`) وقنوات IPC المعزولة.
- `ui/`: واجهة HTML/CSS/JS محلية خفيفة بدون frameworks.

## البناء والتشغيل والاختبار

```powershell
cargo test
cargo clippy -- -D warnings
cargo build --release
.\target\release\lite-browser.exe
```

## قياس الأداء (20 تبويباً)

```powershell
.\scripts\benchmark_20_tabs.ps1
```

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

## الخصوصية (Privacy)

- **ما يخزّنه المتصفح محلياً:** بيانات الجلسة (`session.json`)، الإعدادات (`settings.json`)، السجل والإشارات المرجعية، ذاكرة `adblock` (`engine.dat`)، حالة التنزيلات المؤقتة (`*.lite-part` بدون كوكيز)، وملفات تعريف WebView2 داخل `%LOCALAPPDATA%\LiteBrowser\UserData`. لا يحفظ المتصفح الكوكيز أو كلمات المرور داخل ملفات السجل أو التنزيل.
- **ما يُرسل إلى DuckDuckGo:** عند البحث من شريط العنوان أو صفحة `lite://newtab` يُرسل نص الاستعلام فقط عبر `https://duckduckgo.com/?q=...` وفق سياسة خصوصية DuckDuckGo.
- **ما يُرسل إلى مايكروسوفت:** يعالج `WebView2 Runtime` التابع لمايكروسوفت عرض الصفحات وتحديثات Runtime وبيانات التشخيص الافتراضية وفق [وثائق خصوصية WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/data-and-privacy).
- **التنزيلات:** تُرسل طلبات `http`/`https` مباشرة إلى الخادم الهدف مع كوكيز النطاق في الذاكرة فقط عند الحاجة، دون خوادم وسيطة.

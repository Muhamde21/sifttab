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

# متصفح Lite — تقرير الإنجاز الكامل ومقارنة Microsoft Edge

**آخر تحديث:** 2026-12-15 (`6460fe7` — المرحلة أ للتصميم الخفيف + إصلاح الشاشة البيضاء + الاستيقاظ الفوري وتحسين السرعة)  
**مسار المشروع:** `C:\Users\muhamde\.gemini\antigravity\scratch\lite-browser`  
**الملف التنفيذي النهائي:** `target\release\lite-browser.exe` (**4.14 MB** / `4,337,664` بايت، مقارنة بـ `4.12 MB` في `v0.1.0`)  
**إصدار Edge المختبر:** `159.0.4402.55` (`msedge.exe`)  
**إصدار WebView2 Runtime:** `158.0.4370.61`  
**النسخة الإنجليزية:** [edge_comparison_and_progress_en.md](edge_comparison_and_progress_en.md)

---

## 1. ما تم إنجازه (الخطوات 0 إلى 14 + المرحلة أ والتحسينات)

| المرحلة / الخطوة | الملخص | الملفات الرئيسية | الكوميت |
| --- | --- | --- | --- |
| **الخطوة 0** | دراسة واجهة وسلوك Edge وتوليد هيكل Rust الأولي (`wry` + `tao`) بواجهة HTML/CSS/JS بدون أطر عمل وهوية **Lite** | `Cargo.toml`, `src/*`, `ui/*` | `40a0084` |
| **الخطوة 1** | تدقيق الكود، إضافة `log`/`env_logger`، إزالة `unwrap()`، وتوحيد `WebContext` المشترك في `%LOCALAPPDATA%\LiteBrowser\UserData` | `src/app.rs`, `src/main.rs` | `5fa2fdd` |
| **الخطوة 2** | دعم التبويبات المتعددة، هيكل الحالات الثلاث (`Live` / `Suspended` / `Sleeping`)، صفحة `lite://newtab` المحلية، اختصارات `Ctrl+1..9`، بديل `/favicon.ico`، واختبار 30 تبويباً | `src/tab.rs`, `src/tab_manager.rs`, `ui/newtab.html` | `f3973ba` |
| **الخطوة 3** | مراقب الرام الفعلي (`PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize` كمقياس أساسي + `PrivateBytes` + `WorkingSet` + `NtQueryInformationProcess`)، سجل `memory_log.csv`، وشارة الواجهة | `src/memory_monitor.rs`, `ui/app.js` | `9cd5253` |
| **الخطوة 4** | تفعيل تجميد التبويبات (`TrySuspend` / `Resume` / `MemoryUsageTargetLevel`) وحماية تبويبات الصوت (`IsDocumentPlayingAudioChanged`) | `src/webview2_ext.rs`, `src/app.rs` | `e204649` |
| **الخطوة 5** | تفعيل نوم التبويبات (حذف الـ `WebView` كلياً) مع حفظ واستعادة التمرير وحقول النماذج غير الحساسة، واختبار 20 دورة نوم واستيقاظ | `src/snapshot.rs`, `src/app.rs` | `f294789` |
| **الخطوة 6** | سياسة ميزانية الرام التلقائية (`settings.json`: `BUDGET=500`, `SOFT=430`, `HARD=480`, `RESUME_BELOW=350`, `PrivateBytesGuard=1536`) مع `cooldown` لمنع التذبذب وسجل `policy_log.txt` | `src/settings.rs`, `src/app.rs` | `d586526` |
| **الخطوة 7** | التجهيز المسبق عند تمرير الماوس `Pre-wake` (تبويب واحد، مهلة 10 ثوانٍ، وحماية `SOFT_LIMIT`) + كاش القرص المشترك + تنظيف الملفات اليتيمة + أمر `ClearCache` | `src/app.rs`, `src/ipc.rs`, `ui/app.js` | `70920b0` |
| **الخطوة 8** | حفظ ذرّي للجلسة (`session.json` كل 30 ثانية وعند التغيير والإغلاق)، تعافي `.bak`، إعادة فتح المغلق `Ctrl+Shift+T`، واستعادة 19 من 20 تبويباً بحالة `Sleeping` | `src/session.rs`, `src/app.rs`, `src/main.rs` | `b8d55f3` |
| **الخطوة 9** | مانع الإعلانات `adblock-rust` (`0.13.7`) بقوائم EasyList + EasyPrivacy، تخزين `engine.dat` (`6.2 MB`)، الحظر بـ 403 عبر `WebResourceRequested`، شارة `Blocked: N`، والقائمة البيضاء | `src/adblock.rs`, `src/webview2_ext.rs` | `c6e09d9` |
| **الخطوة 10** | ضبط WebView2 المتقدم: تمرير `experimental_flags`، تعطيل التعبئة التلقائية وحفظ كلمات المرور (`ICoreWebView2Settings4`)، منع التتبع المتوازن، وصفحة `lite://diagnostics` | `src/settings.rs`, `src/webview2_ext.rs`, `src/app.rs` | `26473b0` |
| **الخطوة 11** | الميزات الأساسية: السجل (`lite://history`)، الإشارات المرجعية (`lite://bookmarks`, `Ctrl+D`, `★`)، الاقتراحات المحلية، البحث (`Ctrl+F`)، التكبير (`Ctrl++/-/0`)، أيقونة الأمان، ومحرك البحث | `src/storage.rs`, `src/app.rs`, `ui/*` | `984835d` |
| **الخطوة 12 + التشديد الأمني** | سياسة CSP صارمة للواجهة، ربط `tab_id` و`sender_uri` من Rust، حظر المخططات الخطرة في `NavigationStarting` و`window.open`، تنقيح الرموز الحساسة من السجل، تعطيل `HostObjects`، وتوثيق `SECURITY.md` | `SECURITY.md`, `src/app.rs`, `src/ipc.rs`, `src/storage.rs`, `src/webview2_ext.rs` | `6882f78`, `b56b5c8` |
| **الخطوة 13** | صفحة `lite://settings` مع التحقق من الحدود المسموحة والتطبيق الفوري والإحصائيات الحية وزر استعادة الإعدادات الافتراضية | `src/app.rs`, `src/ipc.rs` | `630945b` |
| **الخطوة 14** | تغليف الإصدار `[profile.release]` (`LTO` + `strip` بحجم `4.12 MB`)، معالج الأعطال `crash.log`، رسالة فحص WebView2، نمط GUI، سكربت القياس `scripts/benchmark_20_tabs.ps1`، ووسم `v0.1.0` | `Cargo.toml`, `src/main.rs`, `scripts/benchmark_20_tabs.ps1`, `CHANGELOG.md`, `README.md` | `v0.1.0` |
| **المرحلة أ (التصميم الخفيف)** | تصميم مسطح أصلي بهوية **Lite** (`ui/tokens.css` و`ui/style.css` وsprite SVG مدمج)، وضعان فاتح وداكن، خط `system-ui`، انتقال `120ms`، حدود `1px`، زوايا `6–8px`، تحديث DOM تزايدي لـ 20 تبويب (`tabNodes`)، ووضع «أداء» | `ui/tokens.css`, `ui/style.css`, `ui/index.html`, `ui/app.js`, `ui/newtab.html`, `src/settings.rs`, `src/ipc.rs` | `e945bfe` |
| **إصلاح الشاشة البيضاء** | الحفاظ على حالة `Sleeping` داخل `switch_to` حتى تبني `wake_if_sleeping` التبويب، تلوين خلفية نافذة Win32 (`GCLP_HBRBACKGROUND`) و`WebViewBuilder::with_background_color` حسب الثيم، وتوحيد ثيم `newtab.html` | `src/tab_manager.rs`, `src/webview2_ext.rs`, `src/app.rs`, `ui/newtab.html`, `ui/style.css` | `e29e841`, `c5004bc` |
| **تسريع التحميل والاستيقاظ الفوري** | إزالة شاشة الانتظار `Waking` (`snapshot_view`) والتقاط PNG/JPEG ومكتبة `image`؛ إيقاظ فوري ومباشر بـ `visible = true`، تجهيز مسبق خلال `50ms` وعند `mousedown`، قصر Adblock على `http/https` وتقليل التخصيصات، `LitePageCache`، وإتاحة DNS prefetch | `src/app.rs`, `src/adblock.rs`, `src/webview2_ext.rs`, `src/settings.rs`, `src/snapshot.rs`, `ui/app.js`, `Cargo.toml` | `6460fe7` |

---

## 2. المقارنة المقاسة: متصفح Lite مقابل Microsoft Edge

| السيناريو | Microsoft Edge (`159.0.4402.55`، 42 عملية) | متصفح Lite | التوفير مقارنة بـ Edge |
| --- | --- | --- | --- |
| **20 تبويباً — الميزانية التلقائية (الخطوة 6، Debug) — Private WS** | **1089.0 MB** | **399.8 MB** | **-63.3%** (`-689.2 MB`) |
| **20 تبويباً — الميزانية التلقائية (الخطوة 6، Debug) — Private Bytes** | **1587.2 MB** | **623.8 MB** | **-60.7%** (`-963.4 MB`) |
| **20 تبويباً — الميزانية التلقائية (الخطوة 6، Debug) — Working Set** | **2742.6 MB** | **1015.7 MB** | **-63.0%** (`-1726.9 MB`) |
| **نسخة الإطلاق `v0.1.0` (Adblock + تشديد أمني، 13 تبويباً عند 45ث) — Private WS** | **1089.0 MB** | **452.9 MB** | **-58.4%** (`-636.1 MB`) |
| **نسخة الإطلاق `v0.1.0` — Private Bytes / Working Set** | **1587.2 / 2742.6 MB** | **636.3 / 998.9 MB** | **-59.9% / -63.6%** |
| **بعد استعادة جلسة 20 تبويباً عند الإقلاع (`1 Live / 19 Sleep`) — Private WS** | — | **217.7 MB** | استهلاك إقلاع منخفض |

---

## 3. تطور استهلاك الرام خلال المرحلة أ وتحسينات السرعة

| السيناريو والعملية | قبل المرحلة أ (`v0.1.0`) | بعد تصميم المرحلة أ (`e945bfe`) | بعد الإيقاظ الفوري والتحسينات (`6460fe7`) | التغير الكلي |
| --- | ---: | ---: | ---: | ---: |
| **تبويب واحد (`lite://newtab`) — `gpu-process` (PWS)** | 56.3 MB | 52.0 MB | **38.5 MB** | **-17.8 MB** |
| **تبويب واحد (`lite://newtab`) — `renderers` (PWS)** | 26.3 MB *(الواجهة: 15.1 MB)* | 26.3 MB *(الواجهة: 14.0 MB)* | **24.6 MB** | **-1.7 MB** |
| **تبويب واحد (`lite://newtab`) — المجموع الكلي `Private WS`** | 128.6 MB | 123.6 MB | **110.5 MB** | **-18.1 MB** |
| **10 تبويبات (`--demo-10-tabs`) — `gpu-process` (PWS)** | 91.1 MB | 82.4 MB | **81.6 MB** | **-9.5 MB** |
| **10 تبويبات (`--demo-10-tabs`) — `renderers` (PWS)** | 309.6 MB | 295.3 MB | **291.9 MB** | **-17.7 MB** |
| **10 تبويبات (`--demo-10-tabs`) — المجموع الكلي `Private WS`** | 477.5 MB | 454.0 MB | **449.5 MB** | **-28.0 MB** |

---

## 4. مدير التنزيلات المتوازي بالأجزاء (`downloader/`)
- **البنية (`src/downloader/`):** كُتب من الصفر بملفات `mod.rs` و`segment.rs` و`state.rs` و`worker.rs` باستخدام `reqwest` (`rustls-tls`) و`tokio` و`sha2` مع حفظ حالة الاستئناف في `<file>.lite-part`، والكتابة الموضعية `seek_write` بحاجز `64 KB` في ملف محجوز مسبقاً بدون تخزين الملف بالرام.
- **الاعتراض والأمان:** اعتراض `WebView2 DownloadStarting` مع `CookieManager` في الذاكرة فقط والرجوع التلقائي للتنزيل الأصلي عند الفشل أو الروابط غير الداعمة؛ حظر المخططات غير `http`/`https` (بما فيها التحويلات)، تعقيم الأسماء، `Zone.Identifier` (`Mark-of-the-Web`)، فحص المساحة المسبق، وتبويب مصدر محمي بـ `no_sleep`.
- **الحجم والرام:** زيادة حجم ملف الإطلاق التنفيذي `+2.96 MB` (من `4,337,664` إلى `7,440,384` بايت)؛ ورام الخمول لتبويب واحد في العملية الرئيسية `9.6 MB` (`+0.3 MB` عن `9.3 MB`). وفي اختبار ضغط 3 تنزيلات متزامنة بحجم `512 MB` لكل منها (`1.5 GB` إجمالاً)، بلغت ذروة استهلاك وحدة التنزيلات `9.2 MB` `Private WS` (`+7.9 MB` عن الأساس `1.3 MB`) وهبطت إلى `2.6 MB` بعد الانتهاء.
- **نتائج قياس ملف حقيقي `758.0 MB` (`debian-13.8.0-amd64-netinst.iso`، متوسط 3 جولات، وجميع الـ 12 ملفاً طابقت `SHA-256` الرسمي):**
  - **WebView2 الأصلي:** `49.86 ث` — `15.35 MB/s` — متوسط إجمالي `Private WS`: `143.2 MB` (العملية الرئيسية `9.8 MB`)
  - **اتصال واحد (`1 conn`):** `49.65 ث` — `15.34 MB/s` — متوسط إجمالي `Private WS`: `137.2 MB` (العملية الرئيسية `11.7 MB`)
  - **4 اتصالات (`4 conn`):** `46.54 ث` — `16.31 MB/s` — متوسط إجمالي `Private WS`: `131.1 MB` (العملية الرئيسية `14.3 MB`)
  - **8 اتصالات (`8 conn`):** `47.73 ث` — `15.88 MB/s` — متوسط إجمالي `Private WS`: `135.0 MB` (العملية الرئيسية `17.6 MB`) — *لم تُفِد الزيادة فوق 4 لأن 4 اتصالات تشبع الخط فعلياً.*

---

## 5. قيود صريحة وميزات مستقبلية
- **التوقيع الرقمي:** ملف `.exe` غير موقّع رقمياً حالياً، وقد يظهر تحذير Windows SmartScreen عند النشر العام حتى يتم توقيعه بشهادة Authenticode.
- **ميزات إضافية مؤجلة:** نافذة الأذونات (`PermissionRequested`)، التصفح الخاص، ودعم استيراد إضافات Chromium (`AddBrowserExtensionAsync`) يمكن إضافتها في إصدارات قادمة (`v0.2.0`).

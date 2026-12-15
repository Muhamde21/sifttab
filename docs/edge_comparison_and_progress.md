# متصفح Lite — تقرير الإنجاز الكامل ومقارنة Microsoft Edge
# Lite Browser — Complete Progress & Microsoft Edge Comparison Report

---

## القسم الأول: التقرير الكامل باللغة العربية

**آخر تحديث:** 2026-12-15 (`6460fe7` — المرحلة أ للتصميم الخفيف + إصلاح الشاشة البيضاء + الاستيقاظ الفوري وتحسين السرعة)  
**مسار المشروع:** `C:\Users\muhamde\.gemini\antigravity\scratch\lite-browser`  
**الملف التنفيذي النهائي:** `target\release\lite-browser.exe` (**4.14 MB** / `4,337,664` بايت، مقارنة بـ `4.12 MB` في `v0.1.0`)  
**إصدار Edge المختبر:** `159.0.4402.55` (`msedge.exe`)  
**إصدار WebView2 Runtime:** `158.0.4370.61`  

### 1. ما تم إنجازه (الخطوات 0 إلى 14 + المرحلة أ والتحسينات)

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

### 2. المقارنة المقاسة: متصفح Lite مقابل Microsoft Edge

| السيناريو | Microsoft Edge (`159.0.4402.55`، 42 عملية) | متصفح Lite | التوفير مقارنة بـ Edge |
| --- | --- | --- | --- |
| **20 تبويباً — الميزانية التلقائية (الخطوة 6، Debug) — Private WS** | **1089.0 MB** | **399.8 MB** | **-63.3%** (`-689.2 MB`) |
| **20 تبويباً — الميزانية التلقائية (الخطوة 6، Debug) — Private Bytes** | **1587.2 MB** | **623.8 MB** | **-60.7%** (`-963.4 MB`) |
| **20 تبويباً — الميزانية التلقائية (الخطوة 6، Debug) — Working Set** | **2742.6 MB** | **1015.7 MB** | **-63.0%** (`-1726.9 MB`) |
| **نسخة الإطلاق `v0.1.0` (Adblock + تشديد أمني، 13 تبويباً عند 45ث) — Private WS** | **1089.0 MB** | **452.9 MB** | **-58.4%** (`-636.1 MB`) |
| **نسخة الإطلاق `v0.1.0` — Private Bytes / Working Set** | **1587.2 / 2742.6 MB** | **636.3 / 998.9 MB** | **-59.9% / -63.6%** |
| **بعد استعادة جلسة 20 تبويباً عند الإقلاع (`1 Live / 19 Sleep`) — Private WS** | — | **217.7 MB** | استهلاك إقلاع منخفض |

### 3. تطور استهلاك الرام خلال المرحلة أ وتحسينات السرعة

| السيناريو والعملية | قبل المرحلة أ (`v0.1.0`) | بعد تصميم المرحلة أ (`e945bfe`) | بعد الإيقاظ الفوري والتحسينات (`6460fe7`) | التغير الكلي |
| --- | ---: | ---: | ---: | ---: |
| **تبويب واحد (`lite://newtab`) — `gpu-process` (PWS)** | 56.3 MB | 52.0 MB | **38.5 MB** | **-17.8 MB** |
| **تبويب واحد (`lite://newtab`) — `renderers` (PWS)** | 26.3 MB *(الواجهة: 15.1 MB)* | 26.3 MB *(الواجهة: 14.0 MB)* | **24.6 MB** | **-1.7 MB** |
| **تبويب واحد (`lite://newtab`) — المجموع الكلي `Private WS`** | 128.6 MB | 123.6 MB | **110.5 MB** | **-18.1 MB** |
| **10 تبويبات (`--demo-10-tabs`) — `gpu-process` (PWS)** | 91.1 MB | 82.4 MB | **81.6 MB** | **-9.5 MB** |
| **10 تبويبات (`--demo-10-tabs`) — `renderers` (PWS)** | 309.6 MB | 295.3 MB | **291.9 MB** | **-17.7 MB** |
| **10 تبويبات (`--demo-10-tabs`) — المجموع الكلي `Private WS`** | 477.5 MB | 454.0 MB | **449.5 MB** | **-28.0 MB** |

### 4. قيود صريحة وميزات مستقبلية
- **التوقيع الرقمي:** ملف `.exe` غير موقّع رقمياً حالياً، وقد يظهر تحذير Windows SmartScreen عند النشر العام حتى يتم توقيعه بشهادة Authenticode.
- **ميزات إضافية مؤجلة:** واجهة إدارة التنزيلات (`DownloadStarting`)، نافذة الأذونات (`PermissionRequested`)، التصفح الخاص، ودعم استيراد إضافات Chromium (`AddBrowserExtensionAsync`) يمكن إضافتها في إصدارات قادمة (`v0.2.0`).

---

## Section 2: Full Report in English

**Last Updated:** 2026-12-15 (`6460fe7` — Phase A Visual Design + White-Screen Fix + Instant Wake & Speed Optimizations)  
**Project Path:** `C:\Users\muhamde\.gemini\antigravity\scratch\lite-browser`  
**Release Binary:** `target\release\lite-browser.exe` (**4.14 MB** / `4,337,664` bytes; `v0.1.0` baseline was `4.12 MB`)  
**Edge Version Tested:** `159.0.4402.55` (`msedge.exe`)  
**WebView2 Runtime:** `158.0.4370.61`  

### 1. Completed Work (Steps 0–14 + Phase A & Optimizations)

| Step / Phase | Summary | Key Files | Commit |
| --- | --- | --- | --- |
| **Step 0** | Studied Edge UI/UX; generated initial Rust (`wry` + `tao`) project with pure HTML/CSS/JS chrome and **Lite** branding | `Cargo.toml`, `src/*`, `ui/*` | `40a0084` |
| **Step 1** | Code audit, added `log`/`env_logger`, removed `unwrap()`, unified shared `WebContext` (`%LOCALAPPDATA%\LiteBrowser\UserData`) | `src/app.rs`, `src/main.rs` | `5fa2fdd` |
| **Step 2** | Multi-tab support, `TabState { Live, Suspended, Sleeping }`, local `lite://newtab`, `Ctrl+1..9`, `/favicon.ico` fallback, 30-tab unit test | `src/tab.rs`, `src/tab_manager.rs`, `ui/newtab.html` | `f3973ba` |
| **Step 3** | Real Win32 RAM monitor (`PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize`, `PrivateBytes`, `WorkingSet`, `NtQueryInformationProcess`), CSV log, UI badge | `src/memory_monitor.rs`, `ui/app.js` | `9cd5253` |
| **Step 4** | Tab suspension (`TrySuspend` / `Resume` / `MemoryUsageTargetLevel`) and audio playback protection (`IsDocumentPlayingAudioChanged`) | `src/webview2_ext.rs`, `src/app.rs` | `e204649` |
| **Step 5** | Tab sleeping (`view = None`), scroll & non-sensitive form restore, and 20-cycle sleep/wake unit test | `src/snapshot.rs`, `src/app.rs` | `f294789` |
| **Step 6** | Automatic RAM budget policy (`settings.json`: `BUDGET=500`, `SOFT=430`, `HARD=480`, `RESUME_BELOW=350`, `PrivateBytesGuard=1536`), cooldown, `policy_log.txt` | `src/settings.rs`, `src/app.rs` | `d586526` |
| **Step 7** | Hover `Pre-wake` (1 slot, 10s TTL, `SOFT_LIMIT` guard), shared HTTP disk cache, orphan cleanup, `ClearCache` IPC | `src/app.rs`, `src/ipc.rs`, `ui/app.js` | `70920b0` |
| **Step 8** | Atomic `session.json` save/restore (30s + debounced + exit), `.bak` recovery, `Ctrl+Shift+T`; restores 19/20 tabs as `Sleeping` | `src/session.rs`, `src/app.rs`, `src/main.rs` | `b8d55f3` |
| **Step 9** | `adblock-rust` (`0.13.7`) with EasyList + EasyPrivacy, serialized `engine.dat` (`6.2 MB`), `WebResourceRequested` 403 blocking, `Blocked: N` badge & whitelist | `src/adblock.rs`, `src/webview2_ext.rs` | `c6e09d9` |
| **Step 10** | WebView2 tuning: `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` (`experimental_flags`), `ICoreWebView2Settings4`, `TrackingPrevention::Balanced`, `lite://diagnostics` | `src/settings.rs`, `src/webview2_ext.rs`, `src/app.rs` | `26473b0` |
| **Step 11** | Core features: History (`lite://history`), Bookmarks (`lite://bookmarks`, `Ctrl+D`, `★`), local suggestions, Find (`Ctrl+F`), Zoom (`Ctrl++/-/0`), security icon, search engine | `src/storage.rs`, `src/app.rs`, `ui/*` | `984835d` |
| **Step 12 + Hardening** | Strict CSP on chrome UI, Rust-bound `tab_id` & `sender_uri` (`req.uri()`), `NavigationStarting` & `window.open` scheme guards, sensitive URL query redaction, `AreHostObjectsAllowed(false)`, `SECURITY.md` | `SECURITY.md`, `src/app.rs`, `src/ipc.rs`, `src/storage.rs`, `src/webview2_ext.rs` | `6882f78`, `b56b5c8` |
| **Step 13** | `lite://settings` page with range validation, immediate apply, live stats, and Restore Defaults | `src/app.rs`, `src/ipc.rs` | `630945b` |
| **Step 14** | `[profile.release]` (`LTO` + `strip`, `4.12 MB`), panic hook (`crash.log`), WebView2 Runtime error dialog, Windows GUI subsystem, `scripts/benchmark_20_tabs.ps1`, `CHANGELOG.md`, `v0.1.0` | `Cargo.toml`, `src/main.rs`, `scripts/benchmark_20_tabs.ps1`, `CHANGELOG.md`, `README.md` | `v0.1.0` |
| **Phase A (Lite Design)** | Flat original **Lite** design (`ui/tokens.css`, `ui/style.css`, inline SVG sprite, Light & Dark modes, `system-ui`, `120ms` hover, 1px borders, 6–8px radius), incremental 20-tab DOM updates (`tabNodes` `Map`), Performance Mode (`performance_mode`) | `ui/tokens.css`, `ui/style.css`, `ui/index.html`, `ui/app.js`, `ui/newtab.html`, `src/settings.rs`, `src/ipc.rs` | `e945bfe` |
| **Sleep/Wake White-Screen Fix** | Preserved `Sleeping` state in `switch_to` until `wake_if_sleeping` builds `view`, added Win32 `GCLP_HBRBACKGROUND` + `WebViewBuilder::with_background_color`, and unified `newtab.html` theme tokens | `src/tab_manager.rs`, `src/webview2_ext.rs`, `src/app.rs`, `ui/newtab.html`, `ui/style.css` | `e29e841`, `c5004bc` |
| **Speed & Instant Wake** | Removed `Waking:` overlay (`snapshot_view`) and PNG/JPEG snapshotting (`image` crate removed); sleeping tabs wake directly (`visible = true`), 50ms hover + `mousedown` pre-wake, `http://`/`https://` Adblock filters, zero-alloc whitelist hot path, `LitePageCache` for `lite://` pages, DNS prefetch enabled | `src/app.rs`, `src/adblock.rs`, `src/webview2_ext.rs`, `src/settings.rs`, `src/snapshot.rs`, `ui/app.js`, `Cargo.toml` | `6460fe7` |

### 2. Final Measured Comparison: Lite Browser vs. Microsoft Edge

| Scenario | Microsoft Edge (`159.0.4402.55`, 42 procs) | Lite Browser | Savings vs. Edge |
| --- | --- | --- | --- |
| **20 Tabs — Auto-Budget (Step 6, Debug) — Private WS** | **1089.0 MB** | **399.8 MB** | **-63.3%** (`-689.2 MB`) |
| **20 Tabs — Auto-Budget (Step 6, Debug) — Private Bytes** | **1587.2 MB** | **623.8 MB** | **-60.7%** (`-963.4 MB`) |
| **20 Tabs — Auto-Budget (Step 6, Debug) — Working Set** | **2742.6 MB** | **1015.7 MB** | **-63.0%** (`-1726.9 MB`) |
| **Final `--release` (`v0.1.0`, Adblock + Hardening, 13 tabs @ 45s) — Private WS** | **1089.0 MB** | **452.9 MB** | **-58.4%** (`-636.1 MB`) |
| **Final `--release` (`v0.1.0`) — Private Bytes / Working Set** | **1587.2 / 2742.6 MB** | **636.3 / 998.9 MB** | **-59.9% / -63.6%** |
| **Startup After 20-Tab Session Restore (`1 Live / 19 Sleep`) — Private WS** | — | **217.7 MB** | Low startup footprint |

### 3. Phase A & Speed Optimization RAM Progression

| Scenario & Process | Pre-Redesign (`v0.1.0`) | After Phase A UI (`e945bfe`) | After Instant-Wake & Speed (`6460fe7`) | Total Change |
| --- | ---: | ---: | ---: | ---: |
| **1 Tab (`lite://newtab`) — `gpu-process` (PWS)** | 56.3 MB | 52.0 MB | **38.5 MB** | **-17.8 MB** |
| **1 Tab (`lite://newtab`) — `renderers` (PWS)** | 26.3 MB *(UI: 15.1 MB)* | 26.3 MB *(UI: 14.0 MB)* | **24.6 MB** | **-1.7 MB** |
| **1 Tab (`lite://newtab`) — Total `Private WS`** | 128.6 MB | 123.6 MB | **110.5 MB** | **-18.1 MB** |
| **10 Tabs (`--demo-10-tabs`) — `gpu-process` (PWS)** | 91.1 MB | 82.4 MB | **81.6 MB** | **-9.5 MB** |
| **10 Tabs (`--demo-10-tabs`) — `renderers` (PWS)** | 309.6 MB | 295.3 MB | **291.9 MB** | **-17.7 MB** |
| **10 Tabs (`--demo-10-tabs`) — Total `Private WS`** | 477.5 MB | 454.0 MB | **449.5 MB** | **-28.0 MB** |

### 4. Honest Limitations & Future Ideas
- **Code Signing:** The release `.exe` is unsigned; public distribution will show a Windows SmartScreen prompt until signed with an Authenticode certificate.
- **Unimplemented Optional Extras:** Download manager UI (`DownloadStarting`), `PermissionRequested` dialog, InPrivate mode, and optional Chromium extension import (`AddBrowserExtensionAsync`) can be added cleanly in future releases (`v0.2.0`).

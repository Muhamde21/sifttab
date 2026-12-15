# Lite Browser v0.1.0 — Complete Progress & Microsoft Edge Comparison Report / تقرير الإنجاز الكامل ومقارنة Microsoft Edge

**Last Updated / آخر تحديث:** 2026-12-15 (`6460fe7` — Phase A Visual Design + White-Screen Fix + Instant Wake & Speed Optimizations)  
**Project Path / مسار المشروع:** `C:\Users\muhamde\.gemini\antigravity\scratch\lite-browser`  
**Release Binary / الملف التنفيذي النهائي:** `target\release\lite-browser.exe` (**4.14 MB** / `4,337,664` bytes; `v0.1.0` baseline was `4.12 MB`)  
**Edge Version Tested / إصدار Edge المختبر:** `159.0.4402.55` (`msedge.exe`)  
**WebView2 Runtime:** `158.0.4370.61`  

---

## 1. Completed Steps (Steps 0–14) / ما تم إنجازه (الخطوات 0 إلى 14)

| Step / الخطوة | Summary (EN) | الملخص (AR) | Key Files / الملفات | Commit |
| --- | --- | --- | --- | --- |
| **Step 0** | Studied Edge UI/UX; generated initial Rust (`wry` + `tao`) project with pure HTML/CSS/JS chrome and **Lite** branding | دراسة واجهة وسلوك Edge وتوليد هيكل Rust الأولي (`wry` + `tao`) بواجهة HTML/CSS/JS بدون frameworks وهوية **Lite** | `Cargo.toml`, `src/*`, `ui/*` | `40a0084` |
| **Step 1** | Code audit, added `log`/`env_logger`, removed `unwrap()`, unified shared `WebContext` (`%LOCALAPPDATA%\LiteBrowser\UserData`) | تدقيق الكود، إضافة `log`/`env_logger`، إزالة `unwrap()`، وتوحيد `WebContext` المشترك | `src/app.rs`, `src/main.rs` | `5fa2fdd` |
| **Step 2** | Multi-tab support, `TabState { Live, Suspended, Sleeping }`, local `lite://newtab`, `Ctrl+1..9`, `/favicon.ico` fallback, 30-tab unit test | دعم التبويبات المتعددة، هيكل الحالات الثلاث، صفحة `lite://newtab` المحلية، `Ctrl+1..9`، واختبار 30 تبويباً | `src/tab.rs`, `src/tab_manager.rs`, `ui/newtab.html` | `f3973ba` |
| **Step 3** | Real Win32 RAM monitor (`PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize`, `PrivateBytes`, `WorkingSet`, `NtQueryInformationProcess`), CSV log, UI badge | مراقب الرام الفعلي (`Private WS` كمقياس أساسي + `Private Bytes` + `Working Set`)، سجل `memory_log.csv`، وشارة الواجهة | `src/memory_monitor.rs`, `ui/app.js` | `9cd5253` |
| **Step 4** | Tab suspension (`TrySuspend` / `Resume` / `MemoryUsageTargetLevel`) and audio playback protection (`IsDocumentPlayingAudioChanged`) | تفعيل التجميد (`TrySuspend` / `Resume` / `MemoryUsageTargetLevel`) وحماية تبويبات الصوت | `src/webview2_ext.rs`, `src/app.rs` | `e204649` |
| **Step 5** | Tab sleeping (`view = None`), JPEG `CapturePreview` snapshots on disk (`tab-<id>.jpg`), scroll & non-sensitive form restore, 20-cycle test | تفعيل النوم (حذف الـ `WebView` كلياً) + `Snapshot` JPEG على القرص + حفظ/استعادة السكرول والفورم | `src/snapshot.rs`, `src/app.rs` | `f294789` |
| **Step 6** | Automatic RAM budget policy (`settings.json`: `BUDGET=500`, `SOFT=430`, `HARD=480`, `RESUME_BELOW=350`, `PrivateBytesGuard=1536`), cooldown, `policy_log.txt` | سياسة ميزانية الرام التلقائية (`settings.json`) مع `cooldown` لمنع التذبذب، سجل `policy_log.txt`، ونقاط الحالة | `src/settings.rs`, `src/app.rs` | `d586526` |
| **Step 7** | Hover `Pre-wake` (>150ms, 1 slot, 10s TTL, `SOFT_LIMIT` guard), shared HTTP disk cache, orphan snapshot cleanup, `ClearCache` IPC | `Pre-wake` عند وقوف الماوس `> 150ms` (تبويب واحد، مهلة 10ث، وحماية `SOFT_LIMIT`) + كاش القرص + تنظيف اليتامى | `src/app.rs`, `src/ipc.rs`, `ui/app.js` | `70920b0` |
| **Step 8** | Atomic `session.json` save/restore (30s + debounced + exit), `.bak` recovery, `Ctrl+Shift+T`; restores 19/20 tabs as `Sleeping` | حفظ ذرّي للجلسة (`session.json`) واسترجاعها (19 من 20 تبويباً بحالة `Sleeping` عند الإقلاع) مع تعافي `.bak` | `src/session.rs`, `src/app.rs`, `src/main.rs` | `b8d55f3` |
| **Step 9** | `adblock-rust` (`0.13.7`) with EasyList + EasyPrivacy, serialized `engine.dat` (6.2 MB), `WebResourceRequested` 403 blocking, `Blocked: N` badge & whitelist | حظر الإعلانات عبر `adblock-rust` (EasyList + EasyPrivacy) مع `engine.dat`، اعتراض `WebResourceRequested`، وعداد `Blocked: N` | `src/adblock.rs`, `src/webview2_ext.rs` | `c6e09d9` |
| **Step 10** | WebView2 tuning: `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` (`experimental_flags`), `ICoreWebView2Settings4`, `TrackingPrevention::Balanced`, `lite://diagnostics` | ضبط WebView2 المتقدم: تمرير `experimental_flags`، تعطيل التعبئة التلقائية وحفظ كلمات المرور، `TrackingPrevention`، و`lite://diagnostics` | `src/settings.rs`, `src/webview2_ext.rs`, `src/app.rs` | `26473b0` |
| **Step 11** | Core features: History (`lite://history`), Bookmarks (`lite://bookmarks`, `Ctrl+D`, `★`), local suggestions, Find (`Ctrl+F`), Zoom (`Ctrl++/-/0`), security icon, search engine | الميزات الأساسية: السجل، الإشارات المرجعية، اقتراحات محلية، البحث (`Ctrl+F`)، التكبير، مؤشر الأمان، ومحرك البحث | `src/storage.rs`, `src/app.rs`, `ui/*` | `984835d` |
| **Step 12 + Hardening** | Strict CSP on chrome UI, Rust-bound `tab_id` & `sender_uri` (`req.uri()`), `NavigationStarting` & `window.open` scheme guards, sensitive URL query redaction, `AreHostObjectsAllowed(false)`, `SECURITY.md` | مراجعة وتشديد الأمان: CSP صارمة، ربط `tab_id` و`sender_uri` من Rust، حظر المخططات الخطرة، تنقيح tokens من السجل، و`SECURITY.md` | `SECURITY.md`, `src/app.rs`, `src/ipc.rs`, `src/storage.rs`, `src/webview2_ext.rs` | `6882f78`, `b56b5c8` |
| **Step 13** | `lite://settings` page with range validation, immediate apply, live stats, and Restore Defaults | صفحة `lite://settings` بتحقق من القيم وتطبيق فوري وإحصائيات حية وزر استعادة الافتراضي | `src/app.rs`, `src/ipc.rs` | `630945b` |
| **Step 14** | `[profile.release]` (LTO + strip, **4.12 MB**), panic hook (`crash.log`), WebView2 Runtime error dialog, Windows GUI subsystem, `scripts/benchmark_20_tabs.ps1`, `CHANGELOG.md`, `v0.1.0` | التغليف والإصدار: `[profile.release]` (**4.12 MB**)، فحص WebView2، panic hook، سكربت القياس، `CHANGELOG.md`، ووسم `v0.1.0` | `Cargo.toml`, `src/main.rs`, `scripts/benchmark_20_tabs.ps1`, `CHANGELOG.md`, `README.md` | `v0.1.0` |
| **Phase A** | Flat original **Lite** design (`ui/tokens.css`, `ui/style.css`, inline SVG sprite, Light & Dark modes, `system-ui`, `120ms` hover, 1px borders, 6–8px radius), incremental 20-tab DOM updates (`tabNodes` `Map`), Performance Mode (`performance_mode`) | المرحلة أ — التصميم الخفيف الأصلي بهوية **Lite** (`tokens.css` و`style.css` وsprite SVG مدمج، وضعان فاتح وداكن، خط النظام، انتقال `120ms`، بدون شفافية أو blur)، تحديث DOM تزايدي لـ 20 تبويب، ووضع «أداء» | `ui/tokens.css`, `ui/style.css`, `ui/index.html`, `ui/app.js`, `ui/newtab.html`, `src/settings.rs`, `src/ipc.rs` | `e945bfe` |
| **Sleep/Wake Fix** | Fixed sleeping-tab white screen: `TabManager::switch_to` preserves `Sleeping` state until `wake_if_sleeping` creates `view`, Win32 `GCLP_HBRBACKGROUND` + `WebViewBuilder::with_background_color`, unified `newtab.html` theme tokens | إصلاح الشاشة البيضاء عند النوم/الاستيقاظ: الحفاظ على حالة `Sleeping` حتى تستيقظ، تلوين خلفية Win32 و`WebViewBuilder` حسب الثيم، وتوحيد ثيم `newtab.html` | `src/tab_manager.rs`, `src/webview2_ext.rs`, `src/app.rs`, `ui/newtab.html`, `ui/style.css` | `e29e841`, `c5004bc` |
| **Speed & Instant Wake** | Removed `Waking:` overlay (`snapshot_view`) and PNG/JPEG snapshotting (`image` crate removed); sleeping tabs wake directly (`visible = true`), 50ms hover + `mousedown` pre-wake, `http://`/`https://` Adblock filters, zero-alloc whitelist hot path, `LitePageCache` for `lite://` pages, DNS prefetch enabled | إلغاء شاشة الانتظار `Waking` وإلغاء التقاط الصور ومكتبة `image`؛ إيقاظ فوري ومباشر (`visible = true`)، تجهيز مسبق خلال `50ms` وعند `mousedown`، قصر Adblock على `http/https` وتقليل التخصيصات، `LitePageCache`، وإتاحة DNS prefetch | `src/app.rs`, `src/adblock.rs`, `src/webview2_ext.rs`, `src/settings.rs`, `src/snapshot.rs`, `ui/app.js`, `Cargo.toml` | `6460fe7` |

---

## 2. Final Measured Comparison: Lite Browser vs. Microsoft Edge / المقارنة النهائية الفعلية

| Scenario / السيناريو | Microsoft Edge (`159.0.4402.55`, 42 procs) | Lite Browser | Savings vs. Edge / التوفير |
| --- | --- | --- | --- |
| **20 Tabs — Auto-Budget (Step 6, Debug) — Private WS** | **1089.0 MB** | **399.8 MB** | **-63.3%** (`-689.2 MB`) |
| **20 Tabs — Auto-Budget (Step 6, Debug) — Private Bytes** | **1587.2 MB** | **623.8 MB** | **-60.7%** (`-963.4 MB`) |
| **20 Tabs — Auto-Budget (Step 6, Debug) — Working Set** | **2742.6 MB** | **1015.7 MB** | **-63.0%** (`-1726.9 MB`) |
| **Final `--release` (`v0.1.0`, Adblock + Hardening, 13 tabs @ 45s) — Private WS** | **1089.0 MB** | **452.9 MB** | **-58.4%** (`-636.1 MB`) |
| **Final `--release` (`v0.1.0`) — Private Bytes / Working Set** | **1587.2 / 2742.6 MB** | **636.3 / 998.9 MB** | **-59.9% / -63.6%** |
| **Startup After 20-Tab Session Restore (`1 Live / 19 Sleep`) — Private WS** | — | **217.7 MB** | Low startup footprint |

### 2b. Phase A & Speed Optimization RAM Progression / تطور استهلاك الرام خلال المرحلة أ والتحسينات

| Scenario & Process / السيناريو والعملية | Pre-Redesign (`v0.1.0`) | After Phase A UI (`e945bfe`) | After Instant-Wake & Speed (`6460fe7`) | Total Change / التغير الكلي |
| --- | ---: | ---: | ---: | ---: |
| **1 Tab (`lite://newtab`) — `gpu-process` (PWS)** | 56.3 MB | 52.0 MB | **38.5 MB** | **-17.8 MB** |
| **1 Tab (`lite://newtab`) — `renderers` (PWS)** | 26.3 MB *(UI: 15.1 MB)* | 26.3 MB *(UI: 14.0 MB)* | **24.6 MB** | **-1.7 MB** |
| **1 Tab (`lite://newtab`) — Total `Private WS`** | 128.6 MB | 123.6 MB | **110.5 MB** | **-18.1 MB** |
| **10 Tabs (`--demo-10-tabs`) — `gpu-process` (PWS)** | 91.1 MB | 82.4 MB | **81.6 MB** | **-9.5 MB** |
| **10 Tabs (`--demo-10-tabs`) — `renderers` (PWS)** | 309.6 MB | 295.3 MB | **291.9 MB** | **-17.7 MB** |
| **10 Tabs (`--demo-10-tabs`) — Total `Private WS`** | 477.5 MB | 454.0 MB | **449.5 MB** | **-28.0 MB** |

---

## 3. Honest Limitations & Future Ideas / قيود صريحة وأفكار مستقبلية
- **Code Signing / التوقيع الرقمي:** The release `.exe` is unsigned; public distribution will show a Windows SmartScreen prompt until signed with an Authenticode certificate.
- **Unimplemented Optional Extras / ميزات إضافية مؤجلة:** Download manager UI (`DownloadStarting`), `PermissionRequested` dialog, InPrivate mode, and optional Chromium extension import (`AddBrowserExtensionAsync`) can be added cleanly in future releases (`v0.2.0`).

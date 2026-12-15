# Lite Browser — Progress & Microsoft Edge Comparison Report / تقرير التقدم ومقارنة Microsoft Edge

**Last Updated / آخر تحديث:** 2026-12-15 (Step 10)  
**Project Path / مسار المشروع:** `C:\Users\muhamde\.gemini\antigravity\scratch\lite-browser`  
**Edge Version Tested / إصدار Edge المختبر:** `159.0.4402.55` (`msedge.exe`)  
**WebView2 Runtime:** `158.0.4370.61`  

---

## 1. Completed Steps (Steps 0–10) / ما تم إنجازه (الخطوات 0 إلى 10)

| Step / الخطوة | Summary (EN) | الملخص (AR) | Key Files / الملفات | Commit |
| --- | --- | --- | --- | --- |
| **Step 0** | Studied Edge UI/UX; generated initial Rust (`wry` + `tao`) project with pure HTML/CSS/JS chrome and **Lite** branding | دراسة واجهة وسلوك Edge وتوليد هيكل Rust الأولي (`wry` + `tao`) بواجهة HTML/CSS/JS بدون frameworks وهوية **Lite** | `Cargo.toml`, `src/main.rs`, `src/app.rs`, `src/tab.rs`, `src/tab_manager.rs`, `src/ipc.rs`, `ui/*` | `40a0084` |
| **Step 1** | Code audit, added `log`/`env_logger`, removed `unwrap()`, unified shared `WebContext` (`%LOCALAPPDATA%\LiteBrowser\UserData`) | تدقيق الكود، إضافة `log`/`env_logger`، إزالة `unwrap()`، وتوحيد `WebContext` المشترك | `src/app.rs`, `src/main.rs`, `Cargo.toml` | `5fa2fdd` |
| **Step 2** | Multi-tab support, `TabState { Live, Suspended, Sleeping }`, local `lite://newtab`, `Ctrl+1..9`, `/favicon.ico` fallback, 30-tab stress unit test | دعم التبويبات المتعددة، هيكل الحالات الثلاث، صفحة `lite://newtab` المحلية، `Ctrl+1..9`، بديل الأيقونة، واختبار 30 تبويباً | `src/tab.rs`, `src/tab_manager.rs`, `src/app.rs`, `ui/newtab.html` | `f3973ba` |
| **Step 3** | Real Win32 RAM monitor (`PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize`, `PrivateBytes`, `WorkingSet`, `NtQueryInformationProcess`), CSV log, UI RAM badge | مراقب الرام الفعلي (`Private WS` كمقياس أساسي + `Private Bytes` + `Working Set`)، سجل `memory_log.csv`، وشارة الواجهة | `src/memory_monitor.rs`, `ui/app.js`, `ui/style.css` | `9cd5253` |
| **Step 4** | Tab suspension (`TrySuspend` / `Resume` / `MemoryUsageTargetLevel`) and audio playback protection (`IsDocumentPlayingAudioChanged`) | تفعيل التجميد (`TrySuspend` / `Resume` / `MemoryUsageTargetLevel`) وحماية تبويبات الصوت | `src/webview2_ext.rs`, `src/app.rs`, `src/tab_manager.rs` | `e204649` |
| **Step 5** | Tab sleeping (`view = None`), JPEG `CapturePreview` snapshots on disk (`tab-<id>.jpg`), scroll & non-sensitive form restore, 20-cycle unit test | تفعيل النوم (حذف الـ `WebView` كلياً) + `Snapshot` JPEG على القرص + حفظ/استعادة السكرول والفورم + اختبار 20 دورة | `src/snapshot.rs`, `src/app.rs`, `src/tab.rs` | `f294789` |
| **Step 6** | Automatic RAM budget policy (`settings.json`: `BUDGET=500`, `SOFT=430`, `HARD=480`, `RESUME_BELOW=350`, `PrivateBytesGuard=1536`), cooldown, `policy_log.txt`, tab state dots | سياسة ميزانية الرام التلقائية (`settings.json`) مع `cooldown` لمنع التذبذب، سجل `policy_log.txt`، ونقاط حالة التبويبات | `src/settings.rs`, `src/app.rs`, `ui/*` | `d586526` |
| **Step 7** | Hover `Pre-wake` (>150ms, 1 slot, 10s TTL, `SOFT_LIMIT` guard), shared HTTP disk cache, orphan snapshot cleanup, `ClearCache` IPC | `Pre-wake` عند وقوف الماوس `> 150ms` (تبويب واحد، مهلة 10ث، وحماية `SOFT_LIMIT`) + كاش القرص + تنظيف اليتامى | `src/app.rs`, `src/ipc.rs`, `src/tab.rs`, `ui/app.js` | `70920b0` |
| **Step 8** | Atomic `session.json` save/restore (30s + debounced + exit), corrupt/old-version `.bak` recovery, `Ctrl+Shift+T` across restarts; restores 19/20 tabs as `Sleeping` | حفظ ذرّي للجلسة (`session.json`) واسترجاعها (19 من 20 تبويباً بحالة `Sleeping` عند الإقلاع) مع تعافي `.bak` | `src/session.rs`, `src/app.rs`, `src/main.rs`, `src/tab_manager.rs` | `b8d55f3` |
| **Step 9** | `adblock-rust` (`0.13.7`) with EasyList + EasyPrivacy, serialized `engine.dat` (6.2 MB), `WebResourceRequested` 403 blocking, `Blocked: N` badge & per-site whitelist (+7.0 MB main PWS) | حظر الإعلانات عبر `adblock-rust` (EasyList + EasyPrivacy) مع `engine.dat` مسلسَل، اعتراض `WebResourceRequested`، وعداد `Blocked: N` مع whitelist للمواقع (+7.0 MB فقط) | `src/adblock.rs`, `src/webview2_ext.rs`, `src/settings.rs`, `src/app.rs`, `ui/*` | `c6e09d9` |
| **Step 10** | WebView2 tuning: `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` (`experimental_flags`), `ICoreWebView2Settings4` (disable autofill/password/status bar), `TrackingPrevention::Balanced`, and `lite://diagnostics` | ضبط WebView2 المتقدم: تمرير `experimental_flags`، تعطيل التعبئة التلقائية وشريط الحالة، تفعيل `TrackingPrevention`، وصفحة `lite://diagnostics` | `src/settings.rs`, `src/webview2_ext.rs`, `src/app.rs` | `step10` |

---

## 2. Measured Comparison: Lite Browser vs. Microsoft Edge / المقارنة الرقمية الفعلية

Tested with the **exact same 20 URLs** in an isolated profile for each browser / تم اختبار **نفس الـ 20 موقعاً بالضبط** في بيئة معزولة لكل متصفح:

| Scenario (20 Tabs) / السيناريو | Microsoft Edge (42 procs) | Lite Browser | Savings vs. Edge / التوفير عن Edge |
| --- | --- | --- | --- |
| **Active Auto-Budget (`7 Live / 3 Susp / 10 Sleep`) — Private WS** | **1089.0 MB** | **399.8 MB** | **-63.3%** (`-689.2 MB`) |
| **Active Auto-Budget — Private Bytes** | **1587.2 MB** | **623.8 MB** | **-60.7%** (`-963.4 MB`) |
| **Active Auto-Budget — Working Set** | **2742.6 MB** | **1015.7 MB** | **-63.0%** (`-1726.9 MB`) |
| **Startup After Session Restore (`1 Live / 19 Sleep`) — Private WS** | — | **217.7 MB** | ~218 MB for 20 restored tabs |
| **Startup After Session Restore — Private Bytes** | — | **289.9 MB** | — |
| **Startup After Session Restore — Working Set** | — | **518.4 MB** | — |
| **Step 9 Adblock Engine Overhead (`1 Tab`, EasyList + EasyPrivacy)** | — | **+7.0 MB PWS** (`2.9 -> 9.9 MB`) | Total 1-tab PWS: `121.7 MB` |

### Key Technical Notes / ملاحظات تقنية مهمة
1. **Monitor Accuracy / دقة المراقب:** `memory_monitor.rs` `Private Working Set` (`111.2 MB`) matched Windows `Win32_PerfFormattedData_PerfProc_Process.WorkingSetPrivate` (`115.4 MB`) within **3.6%** (well within the ±10% target).
2. **Why `Sleeping` was essential / لماذا كان النوم ضرورياً:** `TrySuspend` alone (Step 4, 10 tabs) cut `Working Set` by **67.1%** (`2067.8 -> 679.5 MB`) but `Private Bytes` by only **14.5%**; `Sleeping` (`view = None`) in Step 5 + Step 6 auto-policy brought 20 tabs down to **399.8 MB Private WS**.
3. **Session Restore Impact / أثر استرجاع الجلسة:** Reopening Lite with 20 saved tabs (`1 Live + 19 Sleeping`) uses only **217.7 MB Private WS** (`289.9 MB` Private Bytes).
4. **Adblock Engine Efficiency / كفاءة محرك الحظر:** Full EasyList (`2.14 MB`) + EasyPrivacy (`1.53 MB`) compiled and serialized to `engine.dat` (`6.21 MB`) adds only **7.0 MB Private WS** to `lite-browser.exe`.

---

## 3. Architecture / المعمارية الحالية

```text
lite-browser/
├─ Cargo.toml
├─ README.md
├─ docs/
│  ├─ measurements.md
│  └─ edge_comparison_and_progress.md   <-- This bilingual report / هذا التقرير
├─ src/
│  ├─ main.rs            (Entry point & event loop / نقطة الدخول وحلقة الأحداث)
│  ├─ app.rs             (App state, budget policy, pre-wake, sleep/wake)
│  ├─ tab.rs             (Tab + TabState { Live, Suspended, Sleeping })
│  ├─ tab_manager.rs     (Tab list, switching, closed history + unit tests)
│  ├─ memory_monitor.rs  (Private WS, Private Bytes, Working Set, CSV)
│  ├─ webview2_ext.rs    (TrySuspend, Resume, MemoryTarget, Audio, Adblock filter)
│  ├─ snapshot.rs        (CapturePreview JPEG on disk + cleanup)
│  ├─ settings.rs        (settings.json thresholds, limits & adblock whitelist)
│  ├─ session.rs         (Atomic session.json save/restore + .bak recovery)
│  ├─ adblock.rs         (adblock-rust EasyList/EasyPrivacy + engine.dat + whitelist)
│  └─ ipc.rs             (JSON IPC messages & URL normalization)
└─ ui/
   ├─ index.html
   ├─ style.css
   ├─ app.js
   └─ newtab.html
```

---

## 4. Remaining Roadmap (Steps 11–14) / الخطوات القادمة
- **Step 11:** Core browser features (Downloads, History, Bookmarks, Ctrl+F, Zoom, Permissions, Error pages).
- **Step 12:** Security & Privacy review (`cargo audit`, CSP, IPC isolation, `SECURITY.md`).
- **Step 13:** Settings UI (`lite://settings`).
- **Step 14:** Release build optimization, installer, benchmark script, `v0.1.0`.

# Lite Browser Measurements

| التاريخ | الخطوة | عدد التبويبات | Live/Susp/Sleep | الرئيسية MB | GPU MB | Renderers MB | المجموع MB | ملاحظات |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-12-15 | Step 1 | 1 (+Chrome UI) | 1/0/0 | 3.8 (WS 20.5) | 111.7 (WS 123.7) | 92.9 (WS 175.2) | 266.3 Private (487.5 WS) | يشمل browser (33.3) وutility/crashpad (24.6) عبر WebContext مشترك (`LiteBrowser\UserData`) على `duckduckgo.com` |
| 2026-12-15 | Step 2 | 1 (`lite://newtab`) | 1/0/0 | 3.9 (WS 20.9) | 72.5 (WS 84.6) | 47.2 (WS 104.2) | 176.3 Private (366.5 WS) | يشمل browser (31.5) وutility/crashpad (21.2)؛ قياس 5 و10 تبويبات مواقع حية متاح عند التشغيل التفاعلي |
| 2026-12-15 | Step 3 | 1 (`lite://newtab`) | 1/0/0 | 4.0 | 72.7 | 46.0 | 175.7 Private (369.8 WS) | قياس `memory_monitor.rs` مقابل PowerShell (`176.0 MB` Private / `370.8 MB` WS) — دقة 99.8% |
| 2026-12-15 | Step 4 (Before) | 10 (مواقع حقيقية) | 10/0/0 | 4.9 | 120.2 | 940.9 | 1178.5 Private (2067.8 WS) | ذروة 10 تبويبات قبل التجميد |
| 2026-12-15 | Step 4 (+10s) | 10 (مواقع حقيقية) | 2/8/0 | 5.0 | 99.6 | 828.5 | 1046.2 Private (1092.0 WS) | بعد تجميد 8 تبويبات بـ 10 ثوانٍ |
| 2026-12-15 | Step 4 (+30s) | 10 (مواقع حقيقية) | 2/8/0 | 4.9 | 99.1 | 810.1 | 1027.5 Private (684.2 WS) | بعد 30 ثانية |
| 2026-12-15 | Step 4 (+60s) | 10 (مواقع حقيقية) | 2/8/0 | 4.8 | 93.7 | 802.7 | 1007.8 Private (679.5 WS) | بعد 60 ثانية: WS انخفض -67%، بينما Private بقي ~1GB لأن العمليات ما زالت محجوزة بالذاكرة |
| 2026-12-15 | Step 5 (Before) | 20 (مواقع حقيقية) | 20/0/0 | 18.2 (PWS) | 377.2 (PWS) | 847.2 (PWS) | 1369.5 Private WS / 1859.8 Private / 2877.1 WS | ذروة 20 تبويب قبل النوم (Compressed/Paged: 490.3 MB) |
| 2026-12-15 | Step 5 (After) | 20 (مواقع حقيقية) | 2/5/13 | 5.0 (PWS) | 202.1 (PWS) | 292.8 (PWS) | 610.0 Private WS / 823.9 Private / 1381.9 WS | توفير -759.5 MB Private WS (-55.5%) و -1035.9 MB Private Bytes (-55.7%)، مع بقاء 2 Live و5 Suspended |
| 2026-12-15 | Step 6 (Auto Policy) | 20 (مواقع حقيقية) | 7/3/10 | 4.3 (PWS) | 83.5 (PWS) | 229.5 (PWS) | **399.8 Private WS** / 623.8 Private / 1015.7 WS | استقرت الميزانية تلقائياً تحت 500MB (من ذروة 723.8 إلى 399.8 MB PWS) عبر 10 sleep + 3 suspend دون أي تذبذب |
| 2026-12-15 | Edge 159 (Baseline) | 20 (نفس المواقع) | - | - | - | - | **1089.0 Private WS** / 1587.2 Private / 2742.6 WS | 42 عملية `msedge.exe` بملف معزول — Lite وفّر **-63.3% Private WS** مقارنة بـ Edge |
| 2026-12-15 | Step 8 (Session Restore) | 20 (مسترجعة) | 1/0/19 | 2.9 (PWS) | 80.4 (PWS) | 92.5 (PWS) | **217.7 Private WS** / 289.9 Private / 518.4 WS | فتح المتصفح بعد 20 تبويب (1 Live + 19 Sleeping): رام منخفض جداً عند الإقلاع |
| 2026-12-15 | Step 9 (Adblock Engine) | 1 (`lite://newtab`) | 1/0/0 | 9.9 (PWS) | 48.4 (PWS) | 25.9 (PWS) | **121.7 Private WS** / 192.7 Private / 397.2 WS | محرك `adblock-rust` الكامل (EasyList 2.1MB + EasyPrivacy 1.5MB، `engine.dat` 6.2MB) أضاف **7.0 MB فقط** للعملية الرئيسية (`2.9 -> 9.9 MB`) |
| 2026-12-15 | Step 14 (`--release` v0.1.0) | 13 (من `--demo-20-tabs` خلال 45ث) | - | 11.8 (PWS) | 154.1 (PWS) | 205.4 (PWS) | **452.9 Private WS** / 636.3 Private / 998.9 WS | نسخة الإصدار (`4.12 MB` مقابل `13.04 MB` debug) مع Adblock + Security Hardening |

## قياس زمن الرجوع

| الموقع | الحالة قبل الرجوع | ظهور الصورة (ms) | اكتمال الصفحة (ms) | ملاحظات |
| --- | --- | --- | --- | --- |
| | | | | |

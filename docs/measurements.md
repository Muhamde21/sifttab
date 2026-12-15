# Lite Browser Measurements

| التاريخ | الخطوة | عدد التبويبات | Live/Susp/Sleep | الرئيسية MB | GPU MB | Renderers MB | المجموع MB | ملاحظات |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-12-15 | Step 1 | 1 (+Chrome UI) | 1/0/0 | 3.8 (WS 20.5) | 111.7 (WS 123.7) | 92.9 (WS 175.2) | 266.3 Private (487.5 WS) | يشمل browser (33.3) وutility/crashpad (24.6) عبر WebContext مشترك (`LiteBrowser\UserData`) على `duckduckgo.com` |
| 2026-12-15 | Step 2 | 1 (`lite://newtab`) | 1/0/0 | 3.9 (WS 20.9) | 72.5 (WS 84.6) | 47.2 (WS 104.2) | 176.3 Private (366.5 WS) | يشمل browser (31.5) وutility/crashpad (21.2)؛ قياس 5 و10 تبويبات مواقع حية متاح عند التشغيل التفاعلي |
| 2026-12-15 | Step 3 | 1 (`lite://newtab`) | 1/0/0 | 4.0 | 72.7 | 46.0 | 175.7 Private (369.8 WS) | قياس `memory_monitor.rs` مقابل PowerShell (`176.0 MB` Private / `370.8 MB` WS) — دقة 99.8% |

## قياس زمن الرجوع

| الموقع | الحالة قبل الرجوع | ظهور الصورة (ms) | اكتمال الصفحة (ms) | ملاحظات |
| --- | --- | --- | --- | --- |
| | | | | |

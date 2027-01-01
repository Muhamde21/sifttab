//! Self-contained HTML renderers for internal `lite://` pages with EN/AR (`ltr`/`rtl`) support.

use std::path::Path;

use crate::settings::Settings;
use crate::storage::{self, Bookmark, HistoryEntry};

fn tr<'a>(ar: bool, en: &'a str, ar_s: &'a str) -> &'a str {
    if ar {
        ar_s
    } else {
        en
    }
}

fn dir_attr(ar: bool) -> &'static str {
    if ar {
        "lang='ar' dir='rtl'"
    } else {
        "lang='en' dir='ltr'"
    }
}

pub fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn allowed_search_engine(engine: &str) -> &'static str {
    match engine {
        "google" => "google",
        "bing" => "bing",
        "brave" => "brave",
        _ => "duckduckgo",
    }
}

pub fn allowed_ui_lang(lang: &str) -> &'static str {
    if lang == "ar" {
        "ar"
    } else {
        "en"
    }
}

pub fn render_error_html(attempted_url: &str, reason: &str, ar: bool) -> String {
    let default_reason = tr(
        ar,
        "This site could not be reached. Check the address or your internet connection.",
        "تعذّر الوصول إلى هذا الموقع. تحقّق من العنوان أو اتصال الإنترنت.",
    );
    let safe_reason = if reason.trim().is_empty() {
        default_reason
    } else {
        reason.trim()
    };
    let esc_url = escape_html(attempted_url);
    let esc_reason = escape_html(safe_reason);
    let title = tr(ar, "Can't reach this page", "لا يمكن الوصول إلى هذه الصفحة");
    let retry_label = tr(ar, "Try again", "إعادة المحاولة");
    let newtab_label = tr(ar, "New Tab", "علامة تبويب جديدة");
    let retry_btn = if crate::ipc::is_allowed_external_new_tab(attempted_url) {
        format!("<a class='btn primary' href='{esc_url}'>{retry_label}</a>")
    } else {
        String::new()
    };
    let lang_dir = dir_attr(ar);
    format!(
        "<!DOCTYPE html><html {lang_dir}><head><meta charset='utf-8'>\
        <title>{title}</title>\
        <style>\
        body{{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;\
        background:#16181d;color:#eef1f5;font-family:system-ui,'Segoe UI',sans-serif;padding:24px;box-sizing:border-box;}}\
        .card{{max-width:520px;width:100%;background:#1e222a;border:1px solid #303642;border-radius:12px;padding:28px 32px;}}\
        h1{{margin:0 0 10px;font-size:22px;font-weight:650;}}\
        .reason{{margin:0 0 14px;color:#b2bac7;line-height:1.5;font-size:14px;}}\
        .url{{display:block;padding:10px 12px;border-radius:8px;background:#12151a;border:1px solid #2b313c;\
        color:#8ecae6;font-family:ui-monospace,Consolas,monospace;font-size:12px;word-break:break-all;margin-bottom:20px;direction:ltr;text-align:left;}}\
        .actions{{display:flex;gap:10px;flex-wrap:wrap;}}\
        .btn{{display:inline-block;padding:9px 18px;border-radius:8px;text-decoration:none;font-weight:600;font-size:13px;\
        background:#2b313c;color:#eef1f5;border:1px solid #3a4250;}}\
        .btn.primary{{background:#12a594;color:#061614;border-color:#12a594;}}\
        </style></head><body>\
        <div class='card'>\
        <h1>{title}</h1>\
        <p class='reason'>{esc_reason}</p>\
        <code class='url'>{esc_url}</code>\
        <div class='actions'>{retry_btn}<a class='btn' href='lite://newtab'>{newtab_label}</a></div>\
        </div></body></html>"
    )
}

pub fn render_diagnostics_html(
    runtime_ver: &str,
    open_tabs: usize,
    last_pws: f64,
    flags_snapshot: &str,
    ar: bool,
) -> String {
    let ver_esc = escape_html(runtime_ver);
    let flags_esc = escape_html(flags_snapshot);
    let lang_dir = dir_attr(ar);
    let title = tr(ar, "SiftTab Diagnostics", "تشخيص SiftTab");
    let rt_lbl = tr(ar, "Web Runtime", "محرك العرض");
    let tabs_lbl = tr(ar, "Open Tabs", "التبويبات المفتوحة");
    let pws_lbl = tr(ar, "Last Private WS", "آخر ذاكرة خاصة");
    let flags_lbl = tr(ar, "Experimental Flags", "خيارات تجريبية");
    let tp_lbl = tr(ar, "Tracking Prevention", "منع التتبع");
    let tp_val = tr(ar, "Balanced", "متوازن");
    format!(
        "<!DOCTYPE html><html {lang_dir}><head><meta charset='utf-8'><title>{title}</title>\
        <style>body{{font-family:system-ui,'Segoe UI',sans-serif;padding:24px;background:#1e2024;color:#f2f4f8;}}\
        code{{background:#2b2d32;padding:2px 6px;border-radius:4px;direction:ltr;display:inline-block;}}</style></head><body>\
        <h2>{title}</h2>\
        <p><b>{rt_lbl}:</b> <code>{ver_esc}</code></p>\
        <p><b>{tabs_lbl}:</b> {open_tabs}</p>\
        <p><b>{pws_lbl}:</b> {last_pws:.1} MB</p>\
        <p><b>{flags_lbl}:</b> <code>{flags_esc}</code></p>\
        <p><b>{tp_lbl}:</b> {tp_val}</p>\
        </body></html>"
    )
}

pub fn render_reading_list_html(path: &Path, ar: bool) -> String {
    let items = storage::load_reading_list(path);
    let mut rows = String::new();
    for item in items.iter().rev() {
        rows.push_str(&format!(
            "<div style='padding:10px 0;border-bottom:1px solid #2a2e36;'>\
            <a href='{}' style='color:#12a594;text-decoration:none;font-weight:600;'>{}</a>\
            <div style='font-size:12px;color:#9aa0ab;direction:ltr;text-align:start;'>{}</div></div>",
            escape_html(&item.url),
            escape_html(&item.title),
            escape_html(&item.url)
        ));
    }
    if rows.is_empty() {
        rows = tr(
            ar,
            "<p style='color:#9aa0ab;'>Reading list is empty. Save pages from the toolbar.</p>",
            "<p style='color:#9aa0ab;'>قائمة القراءة فارغة. احفظ الصفحات من زر شريط الأدوات.</p>",
        )
        .to_string();
    }
    let lang_dir = dir_attr(ar);
    let title = tr(ar, "Reading List", "قائمة القراءة");
    format!(
        "<!DOCTYPE html><html {lang_dir}><head><meta charset='utf-8'><title>{title} — SiftTab</title>\
        <style>body{{font-family:system-ui,'Segoe UI',sans-serif;padding:24px;background:#14161a;color:#f2f4f8;max-width:760px;margin:auto;}}</style></head>\
        <body><h2>{title}</h2>{rows}</body></html>"
    )
}

pub fn render_reader_html(encoded_url: &str, ar: bool) -> String {
    let clean = escape_html(encoded_url);
    let lang_dir = dir_attr(ar);
    let title = tr(ar, "Reader Mode", "وضع القراءة");
    let target = tr(ar, "Target page", "الصفحة المستهدفة");
    let desc = tr(
        ar,
        "Open any article and use lite://reader to read distraction-free with minimal script and memory overhead.",
        "افتح أي مقال واستخدم lite://reader للقراءة بدون تشتيت وبأقل استهلاك للذاكرة.",
    );
    let target_html = if crate::ipc::is_allowed_external_new_tab(encoded_url) {
        format!("<a href='{clean}'>{clean}</a>")
    } else {
        format!("<span>{clean}</span>")
    };
    format!(
        "<!DOCTYPE html><html {lang_dir}><head><meta charset='utf-8'><title>{title} — SiftTab</title>\
        <style>body{{font-family:Georgia,system-ui,serif;padding:36px 24px;background:#181a1f;color:#e6e8ec;max-width:680px;margin:auto;line-height:1.75;}}\
        a{{color:#12a594;}}</style></head>\
        <body><h2>{title}</h2>\
        <p style='color:#9aa0ab;'>{target}: {target_html}</p>\
        <p>{desc}</p></body></html>"
    )
}

pub fn render_extensions_html(enabled: bool, ext_dir: &Path, ar: bool) -> String {
    let _ = std::fs::create_dir_all(ext_dir);
    let remove_lbl = tr(ar, "Remove", "إزالة");
    let mut rows = String::new();
    if let Ok(entries) = std::fs::read_dir(ext_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                let esc = escape_html(&name);
                rows.push_str(&format!(
                    "<div class='row'><span><b>{esc}</b></span>\
                    <button class='sec' data-name=\"{esc}\" onclick=\"cmd('remove', null, this.dataset.name)\">{remove_lbl}</button></div>"
                ));
            }
        }
    }
    if rows.is_empty() {
        rows = tr(
            ar,
            "<p style='color:#9aa0ab;'>No unpacked extensions installed yet.</p>",
            "<p style='color:#9aa0ab;'>لا توجد إضافات غير مضغوطة مثبتة بعد.</p>",
        )
        .to_string();
    }
    let checked = if enabled { "checked" } else { "" };
    let dir_esc = escape_html(&ext_dir.to_string_lossy());
    let lang_dir = dir_attr(ar);
    let title = tr(ar, "Chromium / Edge Extensions", "إضافات Chromium / Edge");
    let enable_lbl = tr(
        ar,
        "Enable unpacked browser extensions (Windows WebView2, applies to new tabs / restart)",
        "تفعيل الإضافات غير المضغوطة (Windows WebView2، يُطبَّق على التبويبات الجديدة / بعد إعادة التشغيل)",
    );
    let folder_lbl = tr(ar, "Folder", "المجلد");
    let open_folder = tr(ar, "Open Folder", "فتح المجلد");
    let import_hdr = tr(
        ar,
        "Import Unpacked Extension (folder containing manifest.json)",
        "استيراد إضافة غير مضغوطة (مجلد يحتوي على manifest.json)",
    );
    let import_btn = tr(ar, "Import", "استيراد");
    let trust_note = tr(
        ar,
        "Only install extensions you trust. Unpacked folders containing manifest.json are copied locally.",
        "ثبّت الإضافات التي تثق بها فقط. تُنسخ المجلدات التي تحتوي على manifest.json محلياً.",
    );
    let installed_hdr = tr(ar, "Installed Extensions", "الإضافات المثبتة");
    format!(
        "<!DOCTYPE html><html {lang_dir}><head><meta charset='utf-8'><title>{title} — SiftTab</title>\
        <style>body{{font-family:system-ui,'Segoe UI',sans-serif;padding:24px;background:#14161a;color:#f2f4f8;max-width:760px;margin:auto;}}\
        .card{{background:#1e2024;border:1px solid #30343c;padding:16px;border-radius:8px;margin-bottom:16px;}}\
        .row{{display:flex;justify-content:space-between;align-items:center;padding:8px 0;border-bottom:1px solid #2a2e36;}}\
        input[type=text]{{width:70%;padding:8px;background:#111317;color:#f2f4f8;border:1px solid #30343c;border-radius:6px;direction:ltr;}}\
        button{{padding:8px 14px;border:none;border-radius:6px;background:#12a594;color:#0b1413;font-weight:600;cursor:pointer;margin-inline-start:6px;}}\
        button.sec{{background:#30343c;color:#f2f4f8;}}</style></head><body>\
        <h2>{title}</h2>\
        <div class='card'><label style='display:flex;gap:10px;align-items:center;'>\
        <input type='checkbox' {checked} onchange=\"cmd(this.checked ? 'enable' : 'disable')\">\
        <span>{enable_lbl}</span></label>\
        <p style='color:#9aa0ab;font-size:12px;margin-top:8px;'>{folder_lbl}: <code>{dir_esc}</code> <button class='sec' onclick=\"cmd('open_folder')\">{open_folder}</button></p></div>\
        <div class='card'><h3>{import_hdr}</h3>\
        <input id='ext-path' type='text' placeholder='C:\\path\\to\\unpacked-extension'>\
        <button onclick=\"cmd('import', document.getElementById('ext-path').value)\">{import_btn}</button>\
        <p style='color:#9aa0ab;font-size:12px;margin-top:8px;'>{trust_note}</p></div>\
        <div class='card'><h3>{installed_hdr}</h3>{rows}</div>\
        <script>function cmd(action, path, name){{window.ipc.postMessage(JSON.stringify({{type:'extension_command',action,path:path||null,name:name||null}}));setTimeout(()=>location.reload(),250);}}</script>\
        </body></html>"
    )
}

pub fn render_settings_html(s: &Settings, last_pws: f64, open_tabs: usize) -> String {
    let ar = s.ui_lang == "ar";
    let lang_dir = dir_attr(ar);
    let wl = escape_html(&s.sleep_whitelist.join(", "));
    let bl = escape_html(&s.sleep_blacklist.join(", "));
    let title = tr(ar, "SiftTab Settings", "إعدادات SiftTab");
    let live_lbl = tr(ar, "Live Stats", "إحصائيات مباشرة");
    let tabs_word = tr(ar, "open tabs", "تبويب مفتوح");
    let mem_hdr = tr(ar, "Memory & Performance", "الذاكرة والأداء");
    let priv_hdr = tr(ar, "Privacy, Updates & Language", "الخصوصية والتحديثات واللغة");
    let save_lbl = tr(ar, "Save", "حفظ");
    let reset_lbl = tr(ar, "Restore Defaults", "استعادة الافتراضي");
    let export_lbl = tr(ar, "Export JSON", "تصدير JSON");
    let import_lbl = tr(ar, "Import JSON", "استيراد JSON");
    let saved_msg = serde_json::to_string(tr(ar, "Saved!", "تم الحفظ!"))
        .unwrap_or_else(|_| "\"Saved!\"".into());
    let exported_msg = serde_json::to_string(tr(
        ar,
        "Exported sifttab-settings.json to Downloads!",
        "تم تصدير sifttab-settings.json إلى مجلد التنزيلات!",
    ))
    .unwrap_or_else(|_| "\"Exported\"".into());
    let import_prompt = serde_json::to_string(tr(
        ar,
        "Enter full path to sifttab-settings.json:",
        "أدخل المسار الكامل لملف sifttab-settings.json:",
    ))
    .unwrap_or_else(|_| "\"Path\"".into());
    format!(
        r#"<!DOCTYPE html><html {lang_dir}><head><meta charset='utf-8'><title>{title}</title>
<style>
body{{font-family:system-ui,'Segoe UI',sans-serif;padding:24px;background:#14161a;color:#f2f4f8;max-width:720px;margin:auto;color-scheme:dark;}}
h2{{margin-bottom:16px;}} .card{{background:#1e2024;border:1px solid #30343c;padding:16px;border-radius:10px;margin-bottom:16px;}}
label{{display:flex;justify-content:space-between;align-items:center;margin:8px 0;font-size:14px;gap:12px;}}
input,select{{background:#14161a;color:#f2f4f8;border:1px solid #3d4048;border-radius:6px;padding:4px 8px;width:180px;color-scheme:dark;}}
select option{{background:#14161a;color:#f2f4f8;}}
button{{padding:8px 16px;border:none;border-radius:6px;background:#12a594;color:#0b1413;font-weight:600;cursor:pointer;margin-inline-end:8px;}}
button.sec{{background:#3d4048;color:#f2f4f8;}}
</style></head><body>
<h2>{title}</h2>
<div class='card'><b>{live_lbl}:</b> {open_tabs} {tabs_word} | Private WS: {last_pws:.1} MB | <a href='lite://workspaces' style='color:#12a594;text-decoration:none;'>{}</a> &middot; <a href='lite://stats' style='color:#12a594;text-decoration:none;'>{}</a> &middot; <a href='lite://reading-list' style='color:#12a594;text-decoration:none;'>{}</a> &middot; <a href='lite://passwords' style='color:#12a594;text-decoration:none;'>{}</a> &middot; <a href='lite://permissions' style='color:#12a594;text-decoration:none;'>{}</a> &middot; <a href='lite://extensions' style='color:#12a594;text-decoration:none;'>{}</a> &middot; <a href='lite://whats-new' style='color:#12a594;text-decoration:none;'>{}</a> &middot; <a href='lite://about' style='color:#12a594;text-decoration:none;'>{}</a></div>
<div class='card'>
  <h3>{mem_hdr}</h3>
  <label>{} <input id='budget' type='number' value='{}'></label>
  <label>{} <input id='soft' type='number' value='{}'></label>
  <label>{} <input id='hard' type='number' value='{}'></label>
  <label>{} <input id='max_live' type='number' value='{}'></label>
  <label>{} <input id='max_susp' type='number' value='{}'></label>
  <label>{} <input id='idle' type='number' value='{}'></label>
  <label>{} <input id='ram_saver' type='checkbox' {} style='width:auto'></label>
  <label>{} <input id='sleep_wl' type='text' value='{wl}' placeholder='web.whatsapp.com, youtube.com'></label>
  <label>{} <input id='sleep_bl' type='text' value='{bl}' placeholder='news.example.com'></label>
  <label>{} <input id='cache_cap' type='number' min='50' max='4096' value='{}'></label>
</div>
<div class='card'>
  <h3>{priv_hdr}</h3>
  <label>{} <input id='perf' type='checkbox' {} style='width:auto'></label>
  <label>{} <input id='adblock' type='checkbox' {} style='width:auto'></label>
  <label>{} <input id='https_only' type='checkbox' {} style='width:auto'></label>
  <label>{} <input id='strip_trk' type='checkbox' {} style='width:auto'></label>
  <label>{} <input id='clear_exit' type='checkbox' {} style='width:auto'></label>
  <label>{} <input id='upd_chk' type='checkbox' {} style='width:auto'></label>
  <label>{} <input id='dl_conns' type='number' min='1' max='8' value='{}'></label>
  <label>{} <input id='dl_conc' type='number' min='1' max='6' value='{}'></label>
  <label>{} <input id='dl_limit' type='number' min='0' value='{}'></label>
  <label>{} <select id='ui_lang'>
    <option value='en'>English (LTR)</option>
    <option value='ar'>العربية (RTL)</option>
  </select></label>
  <label>{} <select id='engine'>
    <option value='duckduckgo'>DuckDuckGo</option>
    <option value='google'>Google</option>
    <option value='bing'>Bing</option>
    <option value='brave'>Brave</option>
  </select></label>
</div>
<button onclick='save()'>{save_lbl}</button>
<button class='sec' onclick='reset()'>{reset_lbl}</button>
<button class='sec' onclick='exportCfg()'>{export_lbl}</button>
<button class='sec' onclick='importCfg()'>{import_lbl}</button>
<span id='msg'></span>
<script>
document.getElementById('engine').value = {};
document.getElementById('ui_lang').value = {};
function exportCfg() {{
  window.ipc.postMessage(JSON.stringify({{ type:'settings_command', action:'export', path:null }}));
  document.getElementById('msg').textContent = {exported_msg};
}}
function importCfg() {{
  var p = prompt({import_prompt});
  if (p) {{
    window.ipc.postMessage(JSON.stringify({{ type:'settings_command', action:'import', path:p }}));
    setTimeout(function(){{ location.reload(); }}, 300);
  }}
}}
function save() {{
  window.ipc.postMessage(JSON.stringify({{
    type:'save_settings',
    budget_mb: +document.getElementById('budget').value,
    soft_limit_mb: +document.getElementById('soft').value,
    hard_limit_mb: +document.getElementById('hard').value,
    max_live: +document.getElementById('max_live').value,
    max_suspended: +document.getElementById('max_susp').value,
    idle_suspend_secs: +document.getElementById('idle').value,
    adblock_enabled: document.getElementById('adblock').checked,
    search_engine: document.getElementById('engine').value,
    performance_mode: document.getElementById('perf').checked,
    download_connections: +document.getElementById('dl_conns').value,
    max_concurrent_downloads: +document.getElementById('dl_conc').value,
    download_speed_limit_kbps: +document.getElementById('dl_limit').value,
    ram_saver_mode: document.getElementById('ram_saver').checked,
    clear_on_exit: document.getElementById('clear_exit').checked,
    strip_tracking_params: document.getElementById('strip_trk').checked,
    https_only: document.getElementById('https_only').checked,
    auto_cache_cap_mb: +document.getElementById('cache_cap').value,
    update_check_enabled: document.getElementById('upd_chk').checked,
    sleep_whitelist: document.getElementById('sleep_wl').value,
    sleep_blacklist: document.getElementById('sleep_bl').value,
    ui_lang: document.getElementById('ui_lang').value
  }}));
  document.getElementById('msg').textContent = {saved_msg};
}}
function reset() {{
  window.ipc.postMessage(JSON.stringify({{ type:'reset_settings' }}));
  location.reload();
}}
</script></body></html>"#,
        tr(ar, "Workspaces", "مساحات العمل"),
        tr(ar, "Stats", "الإحصائيات"),
        tr(ar, "Reading List", "قائمة القراءة"),
        tr(ar, "Passwords", "كلمات المرور"),
        tr(ar, "Permissions", "الأذونات"),
        tr(ar, "Extensions", "الإضافات"),
        tr(ar, "What's New", "ما الجديد"),
        tr(ar, "About & Licenses", "حول والتراخيص"),
        tr(ar, "Budget (MB)", "الميزانية (MB)"),
        s.budget_mb,
        tr(ar, "Soft Limit (MB)", "الحد الناعم (MB)"),
        s.soft_limit_mb,
        tr(ar, "Hard Limit (MB)", "الحد الأقصى (MB)"),
        s.hard_limit_mb,
        tr(ar, "Max Live Tabs", "أقصى عدد تبويبات نشطة"),
        s.max_live,
        tr(ar, "Max Suspended Tabs", "أقصى عدد تبويبات معلّقة"),
        s.max_suspended,
        tr(ar, "Idle Suspend (sec)", "مهلة التعليق (ثانية)"),
        s.idle_suspend_secs,
        tr(
            ar,
            "RAM Saver Mode (block heavy media/images/fonts)",
            "وضع توفير الذاكرة (حظر الوسائط والصور والخطوط الثقيلة)"
        ),
        if s.ram_saver_mode { "checked" } else { "" },
        tr(
            ar,
            "Never Sleep Domains (comma separated)",
            "نطاقات لا تنام أبداً (مفصولة بفاصلة)"
        ),
        tr(
            ar,
            "Immediate Sleep Domains (comma separated)",
            "نطاقات تنام فوراً (مفصولة بفاصلة)"
        ),
        tr(ar, "Auto Cache Cap (MB)", "الحد التلقائي للكاش (MB)"),
        s.auto_cache_cap_mb,
        tr(ar, "Performance Mode (no animations)", "وضع الأداء (بدون حركات)"),
        if s.performance_mode { "checked" } else { "" },
        tr(ar, "Adblock Enabled", "تفعيل حظر الإعلانات"),
        if s.adblock_enabled { "checked" } else { "" },
        tr(ar, "HTTPS-Only Upgrade", "ترقية تلقائية إلى HTTPS"),
        if s.https_only { "checked" } else { "" },
        tr(
            ar,
            "Strip Tracking Params (utm_*, fbclid, gclid)",
            "إزالة معاملات التتبع (utm_*, fbclid, gclid)"
        ),
        if s.strip_tracking_params {
            "checked"
        } else {
            ""
        },
        tr(ar, "Clear History on Exit", "مسح السجل عند الإغلاق"),
        if s.clear_on_exit { "checked" } else { "" },
        tr(ar, "Check GitHub Updates on Startup", "فحص تحديثات GitHub عند التشغيل"),
        if s.update_check_enabled {
            "checked"
        } else {
            ""
        },
        tr(ar, "Download Connections (1–8)", "اتصالات التحميل (1–8)"),
        s.download_connections,
        tr(ar, "Max Concurrent Downloads (1–6)", "أقصى تحميلات متزامنة (1–6)"),
        s.max_concurrent_downloads,
        tr(ar, "Download Speed Limit (KB/s, 0=none)", "حد سرعة التحميل (KB/s، 0=بلا حد)"),
        s.download_speed_limit_kbps,
        tr(ar, "UI Language", "لغة الواجهة"),
        tr(ar, "Search Engine", "محرك البحث"),
        serde_json::to_string(allowed_search_engine(&s.search_engine))
            .unwrap_or_else(|_| String::from("\"duckduckgo\"")),
        serde_json::to_string(allowed_ui_lang(&s.ui_lang))
            .unwrap_or_else(|_| String::from("\"en\""))
    )
}

pub fn render_history_html(entries: &[HistoryEntry], ar: bool) -> String {
    let mut rows = String::new();
    for e in entries.iter().rev().take(200) {
        rows.push_str(&format!(
            "<li><a href='{}'>{}</a> <small style='direction:ltr;display:inline-block;'>{}</small></li>",
            escape_html(&e.url),
            escape_html(&e.title),
            escape_html(&e.url)
        ));
    }
    let lang_dir = dir_attr(ar);
    let title = tr(ar, "History", "السجل");
    format!(
        "<!DOCTYPE html><html {lang_dir}><head><meta charset='utf-8'><title>{title}</title>\
        <style>body{{font-family:system-ui,'Segoe UI',sans-serif;padding:24px;background:#1e2024;color:#f2f4f8;}}\
        a{{color:#4cc2ff;text-decoration:none;}} li{{margin:8px 0;}} small{{color:#9aa0ab;}}</style></head>\
        <body><h2>{title}</h2><ul>{rows}</ul></body></html>"
    )
}

pub fn render_bookmarks_html(bookmarks: &[Bookmark], ar: bool) -> String {
    let mut rows = String::new();
    for b in bookmarks.iter().rev() {
        rows.push_str(&format!(
            "<li style='margin:8px 0;'><a href='{}'>{}</a> <small style='direction:ltr;display:inline-block;'>{}</small></li>",
            escape_html(&b.url),
            escape_html(&b.title),
            escape_html(&b.url)
        ));
    }
    let lang_dir = dir_attr(ar);
    let title = tr(ar, "Bookmarks", "الإشارات المرجعية");
    let export_lbl = tr(ar, "Export bookmarks.html", "تصدير bookmarks.html");
    let import_lbl = tr(ar, "Import", "استيراد");
    let placeholder = tr(
        ar,
        "Path to Chrome/Edge/Firefox bookmarks.html",
        "مسار ملف bookmarks.html من Chrome/Edge/Firefox",
    );
    format!(
        "<!DOCTYPE html><html {lang_dir}><head><meta charset='utf-8'><title>{title} — SiftTab</title>\
        <style>body{{font-family:system-ui,'Segoe UI',sans-serif;padding:24px;background:#14161a;color:#f2f4f8;max-width:780px;margin:auto;}}\
        .card{{background:#1e2024;border:1px solid #30343c;padding:14px;border-radius:8px;margin-bottom:16px;}}\
        input{{width:66%;padding:6px 8px;background:#111317;color:#f2f4f8;border:1px solid #30343c;border-radius:6px;}}\
        button{{padding:6px 12px;border:none;border-radius:6px;background:#12a594;color:#0b1413;font-weight:600;cursor:pointer;margin-inline-start:6px;}}\
        button.sec{{background:#30343c;color:#f2f4f8;}}\
        a{{color:#12a594;text-decoration:none;}} small{{color:#9aa0ab;}}</style></head>\
        <body><h2>{title}</h2>\
        <div class='card'>\
          <button onclick=\"bm('export')\">{export_lbl}</button>\
          <div style='margin-top:10px;'>\
            <input id='bm-path' type='text' placeholder='{placeholder}' />\
            <button class='sec' onclick=\"bm('import', document.getElementById('bm-path').value)\">{import_lbl}</button>\
          </div>\
        </div>\
        <ul>{rows}</ul>\
        <script>function bm(action,path){{window.ipc.postMessage(JSON.stringify({{type:'bookmark_command',action,path:path||null}}));if(action==='import')setTimeout(()=>location.reload(),250);}}</script>\
        </body></html>"
    )
}

pub fn render_workspaces_html(path: &Path, ar: bool) -> String {
    let items = storage::load_workspaces(path);
    let open_lbl = tr(ar, "Open", "فتح");
    let del_lbl = tr(ar, "Delete", "حذف");
    let saved_word = tr(ar, "saved tabs", "تبويب محفوظ");
    let mut rows = String::new();
    for w in &items {
        let name_esc = escape_html(&w.name);
        let name_js = serde_json::to_string(&w.name).unwrap_or_else(|_| "\"\"".into());
        rows.push_str(&format!(
            "<div class='card' style='display:flex;align-items:center;justify-content:space-between;gap:12px;'>\
            <div><b>{name_esc}</b><div style='color:#8b9bb0;font-size:12px;margin-top:4px;'>{} {saved_word}</div></div>\
            <div style='display:flex;gap:8px;'>\
            <button onclick='ws(\"open\",{name_js})'>{open_lbl}</button>\
            <button class='sec' onclick='ws(\"delete\",{name_js})'>{del_lbl}</button>\
            </div></div>",
            w.urls.len()
        ));
    }
    if rows.is_empty() {
        rows.push_str(tr(
            ar,
            "<div class='card' style='color:#8b9bb0;'>No saved workspaces yet. Save your current open tabs above!</div>",
            "<div class='card' style='color:#8b9bb0;'>لا توجد مساحات عمل محفوظة بعد. احفظ تبويباتك المفتوحة من الأعلى!</div>",
        ));
    }
    let lang_dir = dir_attr(ar);
    let title = tr(ar, "SiftTab Workspaces", "مساحات العمل");
    let desc = tr(
        ar,
        "Save groups of open tabs. Restored background tabs open <b>sleeping</b> to keep RAM minimal.",
        "احفظ مجموعات التبويبات المفتوحة. تُفتح التبويبات الخلفية <b>نائمة</b> لتوفير الذاكرة.",
    );
    let placeholder = tr(ar, "Workspace name (e.g. Dev, Study)", "اسم مساحة العمل (مثل: دراسة، عمل)");
    let save_btn = tr(ar, "Save Open Tabs", "حفظ التبويبات المفتوحة");
    format!(
        "<!DOCTYPE html><html {lang_dir}><head><meta charset='utf-8'><title>{title}</title>\
        <style>body{{margin:0;padding:32px;background:#0e1419;color:#e6edf3;font:14px system-ui,Segoe UI,sans-serif;}}\
        .card{{max-width:700px;background:#141b22;border:1px solid #263540;border-radius:10px;padding:16px;margin-bottom:12px;}}\
        input{{background:#0e1419;color:#e6edf3;border:1px solid #263540;border-radius:6px;padding:8px 12px;font-size:14px;width:260px;}}\
        button{{background:#12a594;color:#051314;border:none;border-radius:6px;padding:8px 14px;font-weight:700;cursor:pointer;}}\
        button.sec{{background:#1f2a33;color:#e6edf3;border:1px solid #263540;}}</style></head><body>\
        <h2>{title}</h2>\
        <p style='color:#8b9bb0;margin:6px 0 18px;'>{desc}</p>\
        <div class='card' style='display:flex;gap:10px;align-items:center;'>\
        <input id='ws_name' placeholder='{placeholder}' maxlength='32' />\
        <button onclick='saveWs()'>{save_btn}</button></div>\
        {rows}\
        <script>\
        function ws(action,name){{window.ipc.postMessage(JSON.stringify({{type:'workspace_command',action:action,name:name}}));if(action!=='open')setTimeout(()=>location.reload(),200);}}\
        function saveWs(){{var n=document.getElementById('ws_name').value.trim();if(n)ws('save',n);}}\
        </script></body></html>"
    )
}

pub fn render_stats_html(open_tabs: usize, last_pws: f64, settings: &Settings) -> String {
    let ar = settings.ui_lang == "ar";
    let lang_dir = dir_attr(ar);
    let budget = settings.budget_mb.min(500.0);
    let pct = if budget > 0.0 {
        ((last_pws / budget) * 100.0).min(100.0)
    } else {
        0.0
    };
    let status = if last_pws <= budget {
        tr(ar, "Within 500 MB target", "ضمن هدف 500 MB")
    } else {
        tr(ar, "Above target — trimming active", "فوق الهدف — التوفير نشط")
    };
    let title = tr(ar, "SiftTab Local Stats", "إحصائيات SiftTab المحلية");
    let target_lbl = tr(ar, "Memory Target", "هدف الذاكرة");
    let tabs_lbl = tr(ar, "Open Tabs", "التبويبات المفتوحة");
    let live_lbl = tr(ar, "Max Live", "أقصى نشط");
    let susp_lbl = tr(ar, "Max Suspended", "أقصى معلّق");
    let wl_lbl = tr(ar, "Never-Sleep Sites", "مواقع لا تنام");
    let bangs_lbl = tr(ar, "Address-Bar Bangs", "اختصارات البحث");
    format!(
        "<!DOCTYPE html><html {lang_dir}><head><meta charset='utf-8'><title>{title}</title>\
        <style>body{{margin:0;padding:32px;background:#0e1419;color:#e6edf3;font:14px system-ui,Segoe UI,sans-serif;}}\
        .card{{max-width:700px;background:#141b22;border:1px solid #263540;border-radius:10px;padding:18px;margin-bottom:14px;}}\
        .bar{{height:12px;background:#1f2a33;border-radius:6px;overflow:hidden;margin-top:8px;}}\
        .fill{{height:100%;background:#12a594;width:{pct:.1}%;}}</style></head><body>\
        <h2>{title}</h2>\
        <div class='card'><b>{target_lbl}:</b> {last_pws:.1} MB / {budget:.0} MB ({status})\
        <div class='bar'><div class='fill'></div></div></div>\
        <div class='card'><b>{tabs_lbl}:</b> {open_tabs} &middot; <b>{live_lbl}:</b> {} &middot; <b>{susp_lbl}:</b> {} &middot; <b>{wl_lbl}:</b> {}</div>\
        <div class='card'><b>{bangs_lbl}:</b> <code>!gh</code> GitHub &middot; <code>!yt</code> YouTube &middot; <code>!w</code> Wikipedia &middot; <code>!rs</code> crates.io &middot; <code>!ddg</code> DuckDuckGo</div>\
        </body></html>",
        settings.max_live,
        settings.max_suspended,
        settings.sleep_whitelist.len(),
    )
}

pub fn render_about_html(ar: bool) -> String {
    let lang_dir = dir_attr(ar);
    let icon = include_str!("../assets/lite-icon.svg");
    let licenses = escape_html(include_str!("../THIRD_PARTY_LICENSES.md"));
    let sub = tr(
        ar,
        "Independent project &middot; Uses WebView2 (Windows) / WebKitGTK (Linux)",
        "مشروع مستقل &middot; يعمل فوق WebView2 (Windows) و WebKitGTK (Linux)",
    );
    let p1 = tr(
        ar,
        "This project is independent and is <b>not</b> affiliated with, sponsored by, or endorsed by Microsoft or DuckDuckGo. All product names and trademarks belong to their respective owners.",
        "هذا المشروع مستقل وليس تابعاً أو مدعوماً من Microsoft أو DuckDuckGo. جميع الأسماء والعلامات التجارية مملوكة لأصحابها.",
    );
    let lic_hdr = tr(
        ar,
        "Third-Party Licenses (THIRD_PARTY_LICENSES.md)",
        "تراخيص الطرف الثالث (THIRD_PARTY_LICENSES.md)",
    );
    format!(
        "<!DOCTYPE html><html {lang_dir}><head><meta charset='utf-8'><title>About SiftTab</title>\
        <style>body{{font-family:system-ui,'Segoe UI',sans-serif;padding:24px;background:#14161a;color:#f2f4f8;max-width:860px;margin:auto;line-height:1.5;}}\
        .hdr{{display:flex;align-items:center;gap:12px;margin-bottom:16px;}} .hdr svg{{width:44px;height:44px;}}\
        .card{{background:#1e2024;border:1px solid #30343c;padding:16px;border-radius:8px;margin-bottom:16px;}}\
        a{{color:#12a594;text-decoration:none;}} pre{{white-space:pre-wrap;font-size:12px;color:#c9d1d9;max-height:520px;overflow:auto;background:#111317;padding:12px;border-radius:6px;border:1px solid #262a31;direction:ltr;text-align:left;}}</style></head>\
        <body>\
        <div class='hdr'>{icon}<div><h2 style='margin:0;'>SiftTab</h2><small style='color:#9aa0ab;'>{sub}</small></div></div>\
        <div class='card'>\
        <p>{p1}</p>\
        <p>Search results (default engine) are provided by <a href='https://duckduckgo.com'>DuckDuckGo</a>. Adblock filter lists (EasyList &amp; EasyPrivacy) are authored by <a href='https://easylist.to/'>The EasyList authors</a> (GPL-3.0-or-later OR CC BY-SA 3.0).</p>\
        <p>WebView2 Runtime redistribution docs: <a href='https://learn.microsoft.com/en-us/microsoft-edge/webview2/how-to/distribute'>learn.microsoft.com/.../webview2/how-to/distribute</a>.</p>\
        </div>\
        <div class='card'><h3>{lic_hdr}</h3><pre>{licenses}</pre></div>\
        </body></html>"
    )
}

pub fn render_permissions_html(perms: &[crate::settings::SitePermission], ar: bool) -> String {
    let lang_dir = dir_attr(ar);
    let title = tr(ar, "Site Permissions", "أذونات المواقع");
    let revoke_lbl = tr(ar, "Revoke", "إلغاء");
    let clear_data_lbl = tr(ar, "Clear Site Data", "مسح بيانات الموقع");
    let allow_lbl = tr(ar, "Allowed", "مسموح");
    let deny_lbl = tr(ar, "Blocked", "محظور");
    let clear_lbl = tr(ar, "Clear All", "مسح الكل");
    let mut rows = String::new();
    for p in perms {
        let o_esc = escape_html(&p.origin);
        let k_esc = escape_html(&p.kind);
        let st_lbl = if p.allow { allow_lbl } else { deny_lbl };
        let st_col = if p.allow { "#12a594" } else { "#e5484d" };
        rows.push_str(&format!(
            "<div class='row'><div><b style='direction:ltr;display:inline-block;'>{o_esc}</b> \
            <span style='color:#9aa0ab;font-size:12px;'>({k_esc})</span> — \
            <span style='color:{st_col};font-weight:600;font-size:12px;'>{st_lbl}</span></div>\
            <div style='display:flex;gap:6px;flex-wrap:wrap;'>\
            <button class='sec' data-origin=\"{o_esc}\" onclick=\"clearSiteData(this.dataset.origin)\">{clear_data_lbl}</button>\
            <button class='sec' data-origin=\"{o_esc}\" data-kind=\"{k_esc}\" onclick=\"revoke(this.dataset.origin,this.dataset.kind)\">{revoke_lbl}</button></div></div>"
        ));
    }
    if rows.is_empty() {
        rows = tr(
            ar,
            "<p style='color:#9aa0ab;'>No saved site permissions yet.</p>",
            "<p style='color:#9aa0ab;'>لا توجد أذونات مواقع محفوظة بعد.</p>",
        )
        .to_string();
    }
    format!(
        "<!DOCTYPE html><html {lang_dir}><head><meta charset='utf-8'><title>{title} — SiftTab</title>\
        <style>body{{font-family:system-ui,'Segoe UI',sans-serif;padding:24px;background:#14161a;color:#f2f4f8;max-width:740px;margin:auto;}}\
        .card{{background:#1e2024;border:1px solid #30343c;padding:16px;border-radius:10px;margin-bottom:14px;}}\
        .row{{display:flex;justify-content:space-between;align-items:center;padding:8px 0;border-bottom:1px solid #2a2e36;gap:12px;}}\
        button{{padding:6px 12px;border:none;border-radius:6px;background:#12a594;color:#0b1413;font-weight:600;cursor:pointer;}}\
        button.sec{{background:#30343c;color:#f2f4f8;}} a{{color:#12a594;text-decoration:none;}}</style></head><body>\
        <h2>{title}</h2>\
        <div class='card'>{rows}</div>\
        <button class='sec' onclick=\"clearAll()\">{clear_lbl}</button>\
        <p style='margin-top:16px;'><a href='lite://settings'>&larr; {}</a></p>\
        <script>\
        function revoke(o,k){{window.ipc.postMessage(JSON.stringify({{type:'permission_command',action:'revoke',origin:o,kind:k}}));setTimeout(()=>location.reload(),200);}}\
        function clearSiteData(o){{window.ipc.postMessage(JSON.stringify({{type:'permission_command',action:'clear_site_data',origin:o,kind:null}}));}}\
        function clearAll(){{window.ipc.postMessage(JSON.stringify({{type:'permission_command',action:'clear_all',origin:null,kind:null}}));setTimeout(()=>location.reload(),200);}}\
        </script></body></html>",
        tr(ar, "Back to Settings", "العودة إلى الإعدادات")
    )
}

pub fn render_passwords_html(vault_json: &str, ar: bool) -> String {
    let lang_dir = dir_attr(ar);
    let safe_vault_js = serde_json::to_string(vault_json)
        .unwrap_or_else(|_| "\"\"".into())
        .replace("</", "<\\/");
    let title = tr(ar, "Password Generator & Vault", "مولّد وخزنة كلمات المرور");
    let gen_hdr = tr(ar, "Password Generator (CSPRNG)", "مولّد كلمات المرور الآمن");
    let len_lbl = tr(ar, "Length", "الطول");
    let lc_lbl = tr(ar, "Lowercase (a-z)", "أحرف صغيرة (a-z)");
    let uc_lbl = tr(ar, "Uppercase (A-Z)", "أحرف كبيرة (A-Z)");
    let num_lbl = tr(ar, "Digits (0-9)", "أرقام (0-9)");
    let sym_lbl = tr(ar, "Symbols (!@#$...)", "رموز (!@#$...)");
    let amb_lbl = tr(ar, "Exclude ambiguous (0O1lI)", "استبعاد المتشابهة (0O1lI)");
    let gen_btn = tr(ar, "Generate", "توليد");
    let copy_btn = tr(ar, "Copy", "نسخ");
    let vault_hdr = tr(
        ar,
        "Encrypted Local Vault (AES-256-GCM + PBKDF2-SHA256)",
        "خزنة محلية مشفّرة (AES-256-GCM + PBKDF2-SHA256)",
    );
    let vault_note = tr(
        ar,
        "Encrypted in Web Crypto before saving. Your master passphrase never leaves memory.",
        "تُشفَّر داخل المتصفح قبل الحفظ. كلمة المرور الرئيسية لا تغادر الذاكرة أبداً.",
    );
    let unlock_btn = tr(ar, "Unlock / Create Vault", "فتح / إنشاء الخزنة");
    let lock_btn = tr(ar, "Lock", "قفل");
    let save_btn = tr(ar, "Save Entry", "حفظ الإدخال");
    let export_btn = tr(ar, "Export Encrypted Backup", "تصدير نسخة مشفّرة");
    let import_btn = tr(ar, "Import Backup", "استيراد نسخة");
    let search_ph = tr(ar, "Search entries...", "بحث في الإدخالات...");
    format!(
        r#"<!DOCTYPE html><html {lang_dir}><head><meta charset='utf-8'><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'none'; img-src 'none'; form-action 'none'; base-uri 'none';"><title>{title} — SiftTab</title>
<style>
body{{font-family:system-ui,'Segoe UI',sans-serif;padding:24px;background:#14161a;color:#f2f4f8;max-width:760px;margin:auto;color-scheme:dark;}}
.card{{background:#1e2024;border:1px solid #30343c;padding:16px 18px;border-radius:10px;margin-bottom:14px;}}
.row{{display:flex;gap:8px;align-items:center;flex-wrap:wrap;margin:8px 0;}}
.opts{{display:grid;grid-template-columns:repeat(auto-fit,minmax(190px,1fr));gap:8px;margin:10px 0;font-size:13px;}}
input[type=text],input[type=password]{{background:#111317;color:#f2f4f8;border:1px solid #3d4048;border-radius:6px;padding:8px 10px;font-size:14px;flex:1;min-width:140px;}}
#gen-out{{font-family:ui-monospace,Consolas,monospace;font-size:15px;letter-spacing:0.4px;direction:ltr;}}
button{{padding:8px 14px;border:none;border-radius:6px;background:#12a594;color:#061614;font-weight:600;cursor:pointer;}}
button.sec{{background:#30343c;color:#f2f4f8;}}
.entry{{display:flex;justify-content:space-between;align-items:center;gap:8px;padding:8px 0;border-bottom:1px solid #2a2e36;font-size:13px;}}
a{{color:#12a594;text-decoration:none;}} small{{color:#9aa0ab;}}
</style></head><body>
<h2>{title}</h2>
<div class='card'>
  <h3 style='margin:0 0 10px;'>{gen_hdr}</h3>
  <div class='row'>
    <input id='gen-out' type='text' readonly placeholder='...' />
    <button onclick='genPwd()'>{gen_btn}</button>
    <button class='sec' onclick='copyText(document.getElementById("gen-out").value)'>{copy_btn}</button>
  </div>
  <div class='row'>
    <label for='len'>{len_lbl}: <b id='len-val'>20</b></label>
    <input id='len' type='range' min='8' max='64' value='20' style='flex:1;' oninput='document.getElementById("len-val").textContent=this.value;genPwd();' />
    <small id='entropy'></small>
  </div>
  <div class='opts'>
    <label><input id='o-lc' type='checkbox' checked onchange='genPwd()'> {lc_lbl}</label>
    <label><input id='o-uc' type='checkbox' checked onchange='genPwd()'> {uc_lbl}</label>
    <label><input id='o-num' type='checkbox' checked onchange='genPwd()'> {num_lbl}</label>
    <label><input id='o-sym' type='checkbox' checked onchange='genPwd()'> {sym_lbl}</label>
    <label><input id='o-amb' type='checkbox' onchange='genPwd()'> {amb_lbl}</label>
  </div>
</div>
<div class='card'>
  <h3 style='margin:0 0 6px;'>{vault_hdr}</h3>
  <small>{vault_note}</small>
  <div class='row' style='margin-top:10px;'>
    <input id='master' type='password' placeholder='Master passphrase' />
    <button onclick='unlockVault()'>{unlock_btn}</button>
    <button id='lock-btn' class='sec' hidden onclick='lockVault()'>{lock_btn}</button>
  </div>
  <div id='vault-msg' style='font-size:12px;color:#9aa0ab;margin:4px 0;'></div>
  <div id='vault-body' hidden>
    <div class='row'>
      <input id='e-site' type='text' placeholder='Site (e.g. github.com)' />
      <input id='e-user' type='text' placeholder='Username / email' />
      <input id='e-pass' type='password' placeholder='Password (leave empty to use generated)' />
      <button id='save-btn' onclick='addEntry()'>{save_btn}</button>
    </div>
    <div class='row'>
      <input id='v-search' type='text' placeholder='{search_ph}' oninput='renderEntries()' />
      <button class='sec' onclick='exportBackup()'>{export_btn}</button>
      <button class='sec' onclick='importBackup()'>{import_btn}</button>
    </div>
    <div id='entries'></div>
  </div>
</div>
<p><a href='lite://settings'>&larr; {}</a></p>
<script>
const INITIAL_BLOB = {safe_vault_js};
let vaultKey = null, vaultSalt = null, vaultItems = [], editIdx = -1, lockTimer = 0, clipTimer = 0;
let vaultIters = 200000;
function resetLockTimer() {{
  if (lockTimer) clearTimeout(lockTimer);
  if (vaultKey) lockTimer = setTimeout(lockVault, 5 * 60 * 1000);
}}
['click','keydown','input'].forEach(ev => document.addEventListener(ev, resetLockTimer, {{passive:true}}));

function randIndex(max) {{
  const buf = new Uint32Array(1);
  const limit = Math.floor(0x100000000 / max) * max;
  do {{ crypto.getRandomValues(buf); }} while (buf[0] >= limit);
  return buf[0] % max;
}}
function genPwd() {{
  const len = +document.getElementById('len').value || 20;
  let sets = [];
  if (document.getElementById('o-lc').checked) sets.push('abcdefghijklmnopqrstuvwxyz');
  if (document.getElementById('o-uc').checked) sets.push('ABCDEFGHIJKLMNOPQRSTUVWXYZ');
  if (document.getElementById('o-num').checked) sets.push('0123456789');
  if (document.getElementById('o-sym').checked) sets.push('!@#$%^&*()-_=+[]{{}};:,.?');
  if (!sets.length) sets = ['abcdefghijklmnopqrstuvwxyz'];
  const dropAmb = document.getElementById('o-amb').checked;
  const clean = s => dropAmb ? s.replace(/[0O1lI]/g, '') : s;
  sets = sets.map(clean).filter(s => s.length > 0);
  const pool = sets.join('');
  if (!pool.length) return;
  const chars = [];
  for (const s of sets) if (chars.length < len) chars.push(s[randIndex(s.length)]);
  while (chars.length < len) chars.push(pool[randIndex(pool.length)]);
  for (let i = chars.length - 1; i > 0; i--) {{
    const j = randIndex(i + 1);
    const t = chars[i]; chars[i] = chars[j]; chars[j] = t;
  }}
  document.getElementById('gen-out').value = chars.join('');
  const bits = Math.round(len * Math.log2(pool.length));
  document.getElementById('entropy').textContent = bits + ' bits';
}}
function copyText(txt) {{
  if (!txt || !navigator.clipboard) return;
  navigator.clipboard.writeText(txt).then(() => {{
    if (clipTimer) clearTimeout(clipTimer);
    clipTimer = setTimeout(() => {{
      navigator.clipboard.readText().then(cur => {{
        if (cur === txt) navigator.clipboard.writeText('').catch(()=>{{}});
      }}).catch(()=>{{}});
    }}, 30000);
  }}).catch(()=>{{}});
}}
function b64(bytes) {{
  const arr = new Uint8Array(bytes);
  let bin = '';
  for (let i = 0; i < arr.length; i += 0x4000) {{
    bin += String.fromCharCode.apply(null, arr.subarray(i, i + 0x4000));
  }}
  return btoa(bin);
}}
function unb64(str) {{ return Uint8Array.from(atob(str), c => c.charCodeAt(0)); }}
async function deriveKey(pass, salt, iters) {{
  const kdfIters = (typeof iters === 'number' && iters >= 100000 && iters <= 2000000) ? iters : 200000;
  const base = await crypto.subtle.importKey('raw', new TextEncoder().encode(pass), 'PBKDF2', false, ['deriveKey']);
  return crypto.subtle.deriveKey({{name:'PBKDF2',salt,iterations:kdfIters,hash:'SHA-256'}}, base, {{name:'AES-GCM',length:256}}, false, ['encrypt','decrypt']);
}}
async function unlockVault() {{
  const pass = document.getElementById('master').value;
  const msg = document.getElementById('vault-msg');
  const isNew = !(INITIAL_BLOB && INITIAL_BLOB.trim());
  const minLen = isNew ? 10 : 6;
  if (!pass || pass.length < minLen) {{
    msg.textContent = isNew
      ? 'Use a master passphrase of at least 10 characters for a new vault.'
      : 'Use a master passphrase of at least 6 characters.';
    return;
  }}
  try {{
    if (!isNew) {{
      const blob = JSON.parse(INITIAL_BLOB);
      vaultSalt = unb64(blob.salt);
      vaultIters = (typeof blob.iters === 'number' && blob.iters >= 100000 && blob.iters <= 2000000) ? blob.iters : 200000;
      vaultKey = await deriveKey(pass, vaultSalt, vaultIters);
      const plain = await crypto.subtle.decrypt({{name:'AES-GCM',iv:unb64(blob.iv)}}, vaultKey, unb64(blob.ct));
      vaultItems = JSON.parse(new TextDecoder().decode(plain));
    }} else {{
      vaultSalt = crypto.getRandomValues(new Uint8Array(16));
      vaultIters = 200000;
      vaultKey = await deriveKey(pass, vaultSalt, vaultIters);
      vaultItems = [];
      await persistVault();
    }}
    document.getElementById('vault-body').hidden = false;
    document.getElementById('lock-btn').hidden = false;
    document.getElementById('master').value = '';
    resetLockTimer();
    msg.textContent = 'Unlocked (' + vaultItems.length + ' entries)';
    renderEntries();
  }} catch (e) {{
    msg.textContent = 'Wrong passphrase or unreadable vault.';
  }}
}}
function lockVault() {{
  if (lockTimer) {{ clearTimeout(lockTimer); lockTimer = 0; }}
  vaultKey = null;
  vaultSalt = null;
  vaultItems = [];
  editIdx = -1;
  document.getElementById('vault-body').hidden = true;
  document.getElementById('lock-btn').hidden = true;
  document.getElementById('entries').innerHTML = '';
  document.getElementById('e-site').value = '';
  document.getElementById('e-user').value = '';
  document.getElementById('e-pass').value = '';
  document.getElementById('vault-msg').textContent = 'Locked — key cleared from memory.';
}}
function exportBackup() {{
  window.ipc.postMessage(JSON.stringify({{type:'password_vault_command',action:'export_backup',payload:null}}));
}}
function importBackup() {{
  const p = prompt('Full path to sifttab-vault-backup.enc.json:');
  if (p && p.trim()) {{
    window.ipc.postMessage(JSON.stringify({{type:'password_vault_command',action:'import_backup',payload:p.trim()}}));
  }}
}}
async function persistVault() {{
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const data = new TextEncoder().encode(JSON.stringify(vaultItems));
  const ct = await crypto.subtle.encrypt({{name:'AES-GCM',iv}}, vaultKey, data);
  const blob = JSON.stringify({{v:1,kdf:'PBKDF2-SHA256',iters:vaultIters,enc:'AES-256-GCM',salt:b64(vaultSalt),iv:b64(iv),ct:b64(ct)}});
  window.ipc.postMessage(JSON.stringify({{type:'password_vault_command',action:'save',payload:blob}}));
}}
async function addEntry() {{
  const site = document.getElementById('e-site').value.trim();
  const user = document.getElementById('e-user').value.trim();
  const pass = document.getElementById('e-pass').value || document.getElementById('gen-out').value;
  if (!site || !pass) return;
  if (editIdx >= 0 && editIdx < vaultItems.length) {{
    vaultItems[editIdx] = {{site,user,pass}};
    editIdx = -1;
  }} else {{
    vaultItems.push({{site,user,pass}});
  }}
  await persistVault();
  document.getElementById('e-site').value = '';
  document.getElementById('e-user').value = '';
  document.getElementById('e-pass').value = '';
  renderEntries();
}}
function renderEntries() {{
  const el = document.getElementById('entries');
  const q = (document.getElementById('v-search')?.value || '').trim().toLowerCase();
  el.innerHTML = '';
  vaultItems.forEach((it, idx) => {{
    if (q && !((it.site || '').toLowerCase().includes(q) || (it.user || '').toLowerCase().includes(q))) return;
    const row = document.createElement('div'); row.className = 'entry';
    const info = document.createElement('div');
    const b = document.createElement('b'); b.textContent = it.site;
    const sm = document.createElement('small'); sm.textContent = it.user ? ' · ' + it.user : '';
    const pw = document.createElement('span'); pw.style.cssText = 'margin-inline-start:8px;font-family:ui-monospace,monospace;font-size:12px;color:#9aa0ab;direction:ltr;display:inline-block;'; pw.textContent = '••••••••';
    let shown = false;
    info.appendChild(b); info.appendChild(sm); info.appendChild(pw);
    const acts = document.createElement('div'); acts.style.display = 'flex'; acts.style.gap = '6px';
    const eye = document.createElement('button'); eye.className = 'sec'; eye.textContent = 'Show';
    eye.addEventListener('click', () => {{ shown = !shown; pw.textContent = shown ? it.pass : '••••••••'; eye.textContent = shown ? 'Hide' : 'Show'; }});
    const ed = document.createElement('button'); ed.className = 'sec'; ed.textContent = 'Edit';
    ed.addEventListener('click', () => {{
      editIdx = idx;
      document.getElementById('e-site').value = it.site || '';
      document.getElementById('e-user').value = it.user || '';
      document.getElementById('e-pass').value = it.pass || '';
      document.getElementById('e-site').focus();
    }});
    const cp = document.createElement('button'); cp.className = 'sec'; cp.textContent = 'Copy';
    cp.addEventListener('click', () => copyText(it.pass));
    const del = document.createElement('button'); del.className = 'sec'; del.textContent = 'Delete';
    del.addEventListener('click', async () => {{ vaultItems.splice(idx, 1); editIdx = -1; await persistVault(); renderEntries(); }});
    acts.appendChild(eye); acts.appendChild(ed); acts.appendChild(cp); acts.appendChild(del);
    row.appendChild(info); row.appendChild(acts);
    el.appendChild(row);
  }});
}}
genPwd();
</script></body></html>"#,
        tr(ar, "Back to Settings", "العودة إلى الإعدادات")
    )
}

pub fn render_whats_new_html(ar: bool) -> String {
    let lang_dir = dir_attr(ar);
    let title = tr(ar, "What's New in SiftTab", "ما الجديد في SiftTab");
    let v055 = tr(
        ar,
        "Start page search now routes through Rust IPC (uses your configured search engine, bangs like !gh/!yt, localhost, and HTTPS-Only). Unified Light/Dark theme now persists and syncs across chrome and all lite:// pages. Added CI checks for install.ps1 and Scoop manifest.",
        "بحث صفحة البداية يمر الآن عبر Rust IPC (يستخدم محرك البحث المختار واختصارات !gh/!yt و localhost و HTTPS-Only). توحيد وحفظ الثيم الفاتح/الداكن ومزامنته بين الشريط العلوي وكل صفحات lite://. إضافة فحوصات CI لـ install.ps1 و Scoop.",
    );
    let v054 = tr(
        ar,
        "Floating Downloads popup now includes Pause, Resume, and Cancel controls. Added lite://whats-new and expanded security regression tests.",
        "نافذة التحميلات العائمة تتضمن الآن أزرار إيقاف مؤقت واستئناف وإلغاء. تمت إضافة صفحة lite://whats-new وتوسيع اختبارات الأمان.",
    );
    let v053 = tr(
        ar,
        "Extracted internal lite:// pages into src/pages.rs with Arabic RTL translations, added cross-platform wry navigation guard, fixed Linux Wayland startup (XWayland fallback), and improved focus-visible/contrast accessibility.",
        "فصل صفحات lite:// الداخلية إلى src/pages.rs مع ترجمة عربية RTL، إضافة حارس تنقل متعدد المنصات، إصلاح تشغيل Linux Wayland تلقائياً، وتحسين التباين وإمكانية الوصول.",
    );
    let v051 = tr(
        ar,
        "Redesigned start page with optional CSS-only holiday snow (Dec 20 - Jan 2), full Arabic toolbar translations, visible Reading List button, lite://error page, and Back/Forward URL sync.",
        "إعادة تصميم صفحة البداية مع ثلج CSS موسمي خفيف، ترجمة عربية كاملة للشريط العلوي، زر قائمة القراءة، صفحة lite://error، ومزامنة شريط العنوان مع الرجوع والتقدم.",
    );
    let v050 = tr(
        ar,
        "Added 20 tab management tools in the tab context menu and RAM Saver threshold policy (70% soft reclaim, 85% hard limit).",
        "إضافة 20 أداة لإدارة التبويبات في قائمة التبويب وسياسة RAM Saver (بدء التوفير عند 70% وحد أقصى 85%).",
    );
    format!(
        "<!DOCTYPE html><html {lang_dir}><head><meta charset='utf-8'><title>{title}</title>\
        <style>body{{font-family:system-ui,'Segoe UI',sans-serif;padding:24px;background:#14161a;color:#f2f4f8;max-width:740px;margin:auto;line-height:1.55;}}\
        .card{{background:#1e2024;border:1px solid #30343c;padding:16px 18px;border-radius:10px;margin-bottom:12px;}}\
        h3{{margin:0 0 6px;color:#12a594;font-size:15px;}} p{{margin:0;color:#d6dce6;font-size:14px;}}\
        a{{color:#12a594;text-decoration:none;}}</style></head><body>\
        <h2>{title}</h2>\
        <div class='card'><h3>v0.5.5</h3><p>{v055}</p></div>\
        <div class='card'><h3>v0.5.4</h3><p>{v054}</p></div>\
        <div class='card'><h3>v0.5.3</h3><p>{v053}</p></div>\
        <div class='card'><h3>v0.5.1</h3><p>{v051}</p></div>\
        <div class='card'><h3>v0.5.0</h3><p>{v050}</p></div>\
        <p><a href='lite://settings'>&larr; {}</a></p>\
        </body></html>",
        tr(ar, "Back to Settings", "العودة إلى الإعدادات")
    )
}

#[cfg(test)]
mod security_tests {
    use super::*;

    #[test]
    fn xss_payloads_are_escaped_in_all_internal_pages() {
        let xss = "\"><script>alert(1)</script><img src=x onerror='alert(2)'>";
        let js_break = "duckduckgo';alert(1);//";

        let err_html = render_error_html(xss, xss, false);
        assert!(!err_html.contains("<script>alert(1)</script>"));
        assert!(!err_html.contains("<img src=x"));
        assert!(err_html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));

        let diag_html = render_diagnostics_html(xss, 1, 100.0, xss, true);
        assert!(!diag_html.contains("<script>alert(1)</script>"));
        assert!(diag_html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));

        let reader_html = render_reader_html(xss, false);
        assert!(!reader_html.contains("<script>alert(1)</script>"));

        let mut s = Settings::default();
        s.search_engine = js_break.to_string();
        s.ui_lang = "ar';alert(1);//".to_string();
        s.sleep_whitelist = vec![xss.to_string()];
        s.sleep_blacklist = vec![xss.to_string()];
        let settings_html = render_settings_html(&s, 250.0, 5);
        assert!(!settings_html.contains("';alert(1);//"));
        assert!(!settings_html.contains("<script>alert(1)</script>"));
        assert!(settings_html.contains("\"duckduckgo\""));
        assert!(settings_html.contains("\"en\""));

        let hist = vec![HistoryEntry {
            title: xss.to_string(),
            url: format!("https://example.com/{xss}"),
            visited_at: 1,
        }];
        let hist_html = render_history_html(&hist, true);
        assert!(!hist_html.contains("<script>alert(1)</script>"));

        let bms = vec![Bookmark {
            title: xss.to_string(),
            url: format!("https://example.com/{xss}"),
        }];
        let bm_html = render_bookmarks_html(&bms, false);
        assert!(!bm_html.contains("<script>alert(1)</script>"));

        let perms = vec![crate::settings::SitePermission {
            origin: xss.to_string(),
            kind: "camera".to_string(),
            allow: false,
        }];
        let perm_html_en = render_permissions_html(&perms, false);
        assert!(!perm_html_en.contains("<script>alert(1)</script>"));
        assert!(perm_html_en.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(perm_html_en.contains("Blocked"));
        let perm_html_ar = render_permissions_html(&perms, true);
        assert!(perm_html_ar.contains("dir='rtl'"));
        assert!(perm_html_ar.contains("محظور"));

        let pwd_html_en = render_passwords_html(xss, false);
        assert!(!pwd_html_en.contains("</script><img"));
        assert!(pwd_html_en.contains("<\\/script>"));
        assert!(pwd_html_en.contains("Password Generator"));
        assert!(pwd_html_en.contains("Content-Security-Policy"));
        assert!(pwd_html_en.contains("connect-src 'none'"));
        assert!(pwd_html_en.contains("resetLockTimer"));
        let pwd_html_ar = render_passwords_html("", true);
        assert!(pwd_html_ar.contains("dir='rtl'"));
        assert!(pwd_html_ar.contains("مولّد كلمات المرور"));
    }

    #[test]
    fn error_page_only_links_safe_http_retry() {
        let js_url = "javascript:alert(1)";
        let html = render_error_html(js_url, "blocked", false);
        assert!(!html.contains("href='javascript:"));

        let data_url = "data:text/html,<script>alert(1)</script>";
        let html2 = render_error_html(data_url, "blocked", true);
        assert!(!html2.contains("href='data:"));

        let ok_url = "https://example.com/path?a=1&b=2";
        let html3 = render_error_html(ok_url, "timeout", false);
        assert!(html3.contains("Try again"));
        assert!(html3.contains("https://example.com/path?a=1&amp;b=2"));
    }

    #[test]
    fn reader_page_blocks_dangerous_href_schemes() {
        let js_html = render_reader_html("javascript:alert(1)", false);
        assert!(!js_html.contains("href='javascript:"));
        assert!(js_html.contains("<span>javascript:alert(1)</span>"));

        let ok_html = render_reader_html("https://example.com/article", false);
        assert!(ok_html.contains("<a href='https://example.com/article'>"));
    }
}

(function () {
  const tabsContainer = document.getElementById("tabs-container");
  const newTabBtn = document.getElementById("new-tab-btn");
  const privateTabBtn = document.getElementById("private-tab-btn");
  const dlConfirmBar = document.getElementById("dl-confirm-bar");
  const dlConfirmName = document.getElementById("dl-confirm-name");
  const dlConfirmSite = document.getElementById("dl-confirm-site");
  const dlConfirmAllow = document.getElementById("dl-confirm-allow");
  const dlConfirmDeny = document.getElementById("dl-confirm-deny");
  let activeDlConfirmId = null;
  const permBar = document.getElementById("perm-bar");
  const permText = document.getElementById("perm-text");
  const permAllow = document.getElementById("perm-allow");
  const permDeny = document.getElementById("perm-deny");
  const readingListBtn = document.getElementById("reading-list-btn");
  const trimBtn = document.getElementById("trim-btn");
  const pdfBtn = document.getElementById("pdf-btn");
  const dlToast = document.getElementById("dl-toast");
  const dlToastTitle = document.getElementById("dl-toast-title");
  const dlToastMsg = document.getElementById("dl-toast-msg");
  const quickSwitcher = document.getElementById("quick-switcher");
  const qsInput = document.getElementById("qs-input");
  const updatePill = document.getElementById("update-pill");
  const bookmarksBar = document.getElementById("bookmarks-bar");

  // Derives and applies a full window Liquid Glass palette matching the chosen wallpaper hue.
  function applyFullWallpaperPalette(hex) {
    const root = document.documentElement.style;
    const keys = ["--accent", "--bg", "--surface", "--surface-hover", "--surface-input", "--border", "--glass-tint"];
    if (!hex || !/^#[0-9a-fA-F]{6}$/.test(hex)) {
      keys.forEach((k) => root.removeProperty(k));
      return;
    }
    const r = parseInt(hex.slice(1, 3), 16) / 255;
    const g = parseInt(hex.slice(3, 5), 16) / 255;
    const b = parseInt(hex.slice(5, 7), 16) / 255;
    const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
    let h = 0;
    if (d > 0) {
      if (mx === r) h = ((g - b) / d + (g < b ? 6 : 0)) * 60;
      else if (mx === g) h = ((b - r) / d + 2) * 60;
      else h = ((r - g) / d + 4) * 60;
    }
    const hue = h.toFixed(0);
    const isLight = document.documentElement.dataset.theme === "light";
    root.setProperty("--accent", hex);
    if (isLight) {
      root.setProperty("--bg", `hsl(${hue}, 26%, 94%)`);
      root.setProperty("--surface", `hsl(${hue}, 24%, 98%)`);
      root.setProperty("--surface-hover", `hsl(${hue}, 24%, 88%)`);
      root.setProperty("--surface-input", `hsl(${hue}, 26%, 95%)`);
      root.setProperty("--border", `hsl(${hue}, 20%, 80%)`);
      root.setProperty("--glass-tint", `hsla(${hue}, 70%, 50%, 0.11)`);
    } else {
      root.setProperty("--bg", `hsl(${hue}, 26%, 9%)`);
      root.setProperty("--surface", `hsl(${hue}, 24%, 13%)`);
      root.setProperty("--surface-hover", `hsl(${hue}, 24%, 19%)`);
      root.setProperty("--surface-input", `hsl(${hue}, 26%, 11%)`);
      root.setProperty("--border", `hsl(${hue}, 22%, 24%)`);
      root.setProperty("--glass-tint", `hsla(${hue}, 75%, 60%, 0.16)`);
    }
  }

  const I18N = {
    en: {
      new_tab: "New Tab",
      new_tab_title: "New Tab (Ctrl+T)",
      private_tab_title: "New Private Tab (Ctrl+Shift+N)",
      back_title: "Back (Alt+Left)",
      back_label: "Back",
      fwd_title: "Forward (Alt+Right)",
      fwd_label: "Forward",
      reload_title: "Reload (F5)",
      reload_label: "Reload",
      sec_title: "Connection security",
      addr_placeholder: "Search or enter web address",
      bookmark_title: "Bookmark (Ctrl+D)",
      bookmark_label: "Bookmark",
      find_placeholder: "Find...",
      close: "Close",
      close_esc: "Close (Esc)",
      adblock_title: "Blocked requests (click to toggle whitelist)",
      adblock_off: "Off",
      heavy: "Heavy",
      heavy_title: "Active pages exceed memory budget",
      ram_prefix: "RAM: ",
      ram_measuring: "RAM: --",
      ram_measuring_title: "Measuring memory...",
      downloads: "Downloads",
      downloads_title: "Downloads (Ctrl+J — lite://downloads)",
      dl_toast_title: "Click to open Downloads (Ctrl+J)",
      dl_folder_title: "Open Downloads folder",
      dl_all: "All",
      dl_all_title: "Open full Downloads page (Ctrl+J)",
      dl_empty: "No recent downloads",
      dl_fallback: "Download",
      dl_open_file: "Open file",
      dl_folder: "Folder",
      dl_removed: "Removed",
      reading_list_title: "Add to Reading List",
      trim_title: "Free RAM Now (Sleep background tabs)",
      trim_label: "Free RAM",
      pdf_title: "Save Page as PDF",
      pdf_label: "Save PDF",
      settings_title: "Settings (lite://settings)",
      settings_label: "Settings",
      passwords_title: "Passwords (lite://passwords)",
      passwords_label: "Passwords",
      theme_title: "Toggle Light/Dark theme",
      theme_label: "Toggle Theme",
      allow: "Allow",
      deny: "Deny",
      perm_site: "This site",
      perm_kind: "permission",
      perm_requests: "{origin} requests {kind}",
      qs_placeholder: "Quick jump to tab or URL (Esc to close)...",
      update: "Update",
      updating: "Updating...",
      update_downloading: "Downloading & verifying update (auto-restarts)...",
      update_open_releases: "Open Releases",
      update_available: "New version {ver} available",
      update_skip_title: "Don't remind for this version",
      close_tab_title: "Close Tab (Ctrl+W)",
      close_tab_label: "Close Tab",
      mute_tab: "Mute tab",
      unmute_tab: "Unmute tab",
      state_sleeping: "Sleeping",
      state_suspended: "Suspended",
      state_protected: "Audio/Protected",
      est_ram: "Est. RAM",
      est_ram_low: "Low",
      group_tag_title: "Click to collapse/expand group '{g}' (Right-click to sleep group)",
      group_label: "Group: {g}",
      ctx_pin: "Pin Tab",
      ctx_unpin: "Unpin Tab",
      ctx_mute: "Mute Tab",
      ctx_unmute: "Unmute Tab",
      ctx_duplicate: "Duplicate Tab",
      ctx_move_first: "Move Tab to First",
      ctx_move_last: "Move Tab to Last",
      ctx_close_right: "Close Tabs to the Right",
      ctx_close_others: "Close Other Tabs",
      ctx_close_site: "Close Tabs from This Site",
      ctx_close_duplicates: "Close Duplicate Tabs",
      ctx_never_sleep: "Never Sleep This Site",
      ctx_clear_group: "Clear Group",
      ctx_expand_group: "Expand Group: {g}",
      ctx_collapse_group: "Collapse Group: {g}",
      ctx_sleep_group: "Sleep Group: {g}",
      ctx_close_group: "Close Group: {g}",
      ctx_close_other_groups: "Close Other Groups",
      ctx_reload_group: "Reload Group",
      ctx_mute_group: "Mute Group",
      ctx_unmute_group: "Unmute Group",
      ctx_sleep_others: "Sleep All Other Tabs",
      ctx_close_sleeping: "Close All Sleeping Tabs",
      ctx_close_unpinned: "Close All Unpinned Tabs",
      ctx_pin_all: "Pin All Tabs",
      ctx_unpin_all: "Unpin All Tabs",
      ctx_sort_title: "Sort Tabs by Title",
      ctx_sort_site: "Sort Tabs by Site",
      ctx_reverse: "Reverse Tab Order",
      ctx_group_site: "Group Tabs by Site",
    },
    ar: {
      new_tab: "علامة تبويب جديدة",
      new_tab_title: "علامة تبويب جديدة (Ctrl+T)",
      private_tab_title: "تبويب خاص جديد (Ctrl+Shift+N)",
      back_title: "رجوع (Alt+Left)",
      back_label: "رجوع",
      fwd_title: "تقدم (Alt+Right)",
      fwd_label: "تقدم",
      reload_title: "إعادة تحميل (F5)",
      reload_label: "إعادة تحميل",
      sec_title: "أمان الاتصال",
      addr_placeholder: "ابحث أو أدخل عنوان الموقع",
      bookmark_title: "إشارة مرجعية (Ctrl+D)",
      bookmark_label: "إشارة مرجعية",
      find_placeholder: "بحث في الصفحة...",
      close: "إغلاق",
      close_esc: "إغلاق (Esc)",
      adblock_title: "الطلبات المحجوبة (انقر لتبديل الاستثناء)",
      adblock_off: "متوقف",
      heavy: "مرتفع",
      heavy_title: "الصفحات النشطة تتجاوز حد الذاكرة",
      ram_prefix: "الذاكرة: ",
      ram_measuring: "الذاكرة: --",
      ram_measuring_title: "جاري قياس الذاكرة...",
      downloads: "التنزيلات",
      downloads_title: "التنزيلات (Ctrl+J — lite://downloads)",
      dl_toast_title: "انقر لفتح التنزيلات (Ctrl+J)",
      dl_folder_title: "فتح مجلد التنزيلات",
      dl_all: "الكل",
      dl_all_title: "فتح صفحة التنزيلات الكاملة (Ctrl+J)",
      dl_empty: "لا توجد تنزيلات حديثة",
      dl_fallback: "تنزيل",
      dl_open_file: "فتح الملف",
      dl_folder: "المجلد",
      dl_removed: "تمت الإزالة",
      reading_list_title: "إضافة إلى قائمة القراءة",
      trim_title: "تحرير الذاكرة الآن (إسبات التبويبات الخلفية)",
      trim_label: "تحرير الذاكرة",
      pdf_title: "حفظ الصفحة كـ PDF",
      pdf_label: "حفظ PDF",
      settings_title: "الإعدادات (lite://settings)",
      settings_label: "الإعدادات",
      passwords_title: "كلمات المرور (lite://passwords)",
      passwords_label: "كلمات المرور",
      theme_title: "تبديل المظهر الفاتح/الداكن",
      theme_label: "تبديل المظهر",
      allow: "سماح",
      deny: "رفض",
      perm_site: "هذا الموقع",
      perm_kind: "إذن",
      perm_requests: "{origin} يطلب {kind}",
      qs_placeholder: "انتقال سريع إلى تبويب أو رابط (Esc للإغلاق)...",
      update: "تحديث",
      updating: "جاري التحديث...",
      update_downloading: "جاري تنزيل التحديث والتحقق منه (سيتم إعادة التشغيل تلقائياً)...",
      update_open_releases: "فتح الإصدارات",
      update_available: "إصدار جديد متاح: {ver}",
      update_skip_title: "عدم التذكير بهذا الإصدار",
      close_tab_title: "إغلاق التبويب (Ctrl+W)",
      close_tab_label: "إغلاق التبويب",
      mute_tab: "كتم التبويب",
      unmute_tab: "إلغاء كتم التبويب",
      state_sleeping: "نائم",
      state_suspended: "معلّق",
      state_protected: "صوت/محمي",
      est_ram: "الذاكرة التقريبية",
      est_ram_low: "منخفضة",
      group_tag_title: "انقر لطي/توسيع المجموعة '{g}' (انقر باليمين لإسبات المجموعة)",
      group_label: "مجموعة: {g}",
      ctx_pin: "تثبيت التبويب",
      ctx_unpin: "إلغاء تثبيت التبويب",
      ctx_mute: "كتم التبويب",
      ctx_unmute: "إلغاء كتم التبويب",
      ctx_duplicate: "تكرار التبويب",
      ctx_move_first: "نقل التبويب إلى البداية",
      ctx_move_last: "نقل التبويب إلى النهاية",
      ctx_close_right: "إغلاق التبويبات على اليمين",
      ctx_close_others: "إغلاق التبويبات الأخرى",
      ctx_close_site: "إغلاق تبويبات هذا الموقع",
      ctx_close_duplicates: "إغلاق التبويبات المكررة",
      ctx_never_sleep: "عدم إسبات هذا الموقع",
      ctx_clear_group: "إزالة المجموعة",
      ctx_expand_group: "توسيع المجموعة: {g}",
      ctx_collapse_group: "طي المجموعة: {g}",
      ctx_sleep_group: "إسبات المجموعة: {g}",
      ctx_close_group: "إغلاق المجموعة: {g}",
      ctx_close_other_groups: "إغلاق المجموعات الأخرى",
      ctx_reload_group: "إعادة تحميل المجموعة",
      ctx_mute_group: "كتم المجموعة",
      ctx_unmute_group: "إلغاء كتم المجموعة",
      ctx_sleep_others: "إسبات جميع التبويبات الأخرى",
      ctx_close_sleeping: "إغلاق جميع التبويبات النائمة",
      ctx_close_unpinned: "إغلاق جميع التبويبات غير المثبتة",
      ctx_pin_all: "تثبيت جميع التبويبات",
      ctx_unpin_all: "إلغاء تثبيت جميع التبويبات",
      ctx_sort_title: "ترتيب التبويبات حسب العنوان",
      ctx_sort_site: "ترتيب التبويبات حسب الموقع",
      ctx_reverse: "عكس ترتيب التبويبات",
      ctx_group_site: "تجميع التبويبات حسب الموقع",
    },
  };
  let uiLang = "en";
  let lastAppliedLang = null;

  function t(key, vars) {
    let s = (I18N[uiLang] && I18N[uiLang][key]) || I18N.en[key] || key;
    if (vars) {
      for (const [k, v] of Object.entries(vars)) {
        s = s.replaceAll("{" + k + "}", String(v));
      }
    }
    return s;
  }

  function applyLanguage(lang) {
    uiLang = lang === "ar" ? "ar" : "en";
    if (lastAppliedLang === uiLang) return;
    lastAppliedLang = uiLang;
    document.documentElement.lang = uiLang;
    document.documentElement.dir = uiLang === "ar" ? "rtl" : "ltr";

    const setAttrs = (el, titleKey, labelKey) => {
      if (!el) return;
      if (titleKey) el.title = t(titleKey);
      if (labelKey) el.setAttribute("aria-label", t(labelKey));
    };
    setAttrs(newTabBtn, "new_tab_title", "new_tab");
    setAttrs(privateTabBtn, "private_tab_title", "private_tab_title");
    setAttrs(backBtn, "back_title", "back_label");
    setAttrs(forwardBtn, "fwd_title", "fwd_label");
    setAttrs(reloadBtn, "reload_title", "reload_label");
    setAttrs(secIcon, "sec_title", null);
    if (addressInput) addressInput.placeholder = t("addr_placeholder");
    setAttrs(starBtn, "bookmark_title", "bookmark_label");
    if (findInput) findInput.placeholder = t("find_placeholder");
    setAttrs(findClose, "close", "close");
    setAttrs(adblockBadge, "adblock_title", null);
    if (heavyBadge) {
      heavyBadge.textContent = t("heavy");
      heavyBadge.title = t("heavy_title");
    }
    if (ramBadge && (ramBadge.textContent === "RAM: --" || ramBadge.textContent === "الذاكرة: --")) {
      ramBadge.textContent = t("ram_measuring");
      ramBadge.title = t("ram_measuring_title");
    }
    setAttrs(downloadsBtn, "downloads_title", "downloads");
    setAttrs(readingListBtn, "reading_list_title", "reading_list_title");
    setAttrs(trimBtn, "trim_title", "trim_label");
    setAttrs(pdfBtn, "pdf_title", "pdf_label");
    setAttrs(settingsBtn, "settings_title", "settings_label");
    setAttrs(passwordsBtn, "passwords_title", "passwords_label");
    setAttrs(themeBtn, "theme_title", "theme_label");
    if (permAllow) permAllow.textContent = t("allow");
    if (permDeny) permDeny.textContent = t("deny");
    setAttrs(dlToast, "dl_toast_title", null);
    if (qsInput) qsInput.placeholder = t("qs_placeholder");
    if (updateOpen && !updateOpen.disabled) {
      updateOpen.textContent = latestUpdate && latestUpdate.openOnly ? t("update_open_releases") : t("update");
    }
    setAttrs(updateSkip, "update_skip_title", null);

    for (const rec of tabNodes.values()) {
      setAttrs(rec.closeBtn, "close_tab_title", "close_tab_label");
      if (rec.tabRef) updateTabNode(rec, rec.tabRef);
    }
  }

  function closeDownloadsPopup() {
    send({ type: "close_downloads_popup" });
  }
  const updateText = document.getElementById("update-text");
  const updateOpen = document.getElementById("update-open");
  const updateSkip = document.getElementById("update-skip");
  let latestUpdate = null;
  let dlToastTimer = null;
  let blurTimer = null;
  let activePermId = null;
  const backBtn = document.getElementById("back-btn");
  const forwardBtn = document.getElementById("forward-btn");
  const reloadBtn = document.getElementById("reload-btn");
  const addressForm = document.getElementById("address-form");
  const addressInput = document.getElementById("address-input");
  const secIcon = document.getElementById("sec-icon");
  const secIconUse = document.getElementById("sec-icon-use");
  const starBtn = document.getElementById("star-btn");
  const starIconUse = document.getElementById("star-icon-use");
  const findBar = document.getElementById("find-bar");
  const findInput = document.getElementById("find-input");
  const findClose = document.getElementById("find-close");
  const suggestionsEl = document.getElementById("suggestions");
  const adblockBadge = document.getElementById("adblock-badge");
  const ytLiteBtn = document.getElementById("yt-lite-btn");
  function extractYtId(url) {
    if (!url) return null;
    const m = String(url).match(/(?:youtube\.com\/(?:watch\?.*?v=|shorts\/|live\/)|youtu\.be\/)([A-Za-z0-9_-]{11})/i);
    return m ? m[1] : null;
  }
  if (ytLiteBtn) {
    ytLiteBtn.addEventListener("click", () => {
      const id = extractYtId(addressInput.value);
      if (id) send({ type: "navigate", input: "https://www.youtube-nocookie.com/embed/" + id + "?autoplay=1" });
    });
  }
  const adblockText = document.getElementById("adblock-text");
  const ramBadge = document.getElementById("ram-badge");
  const heavyBadge = document.getElementById("heavy-badge");
  const downloadsBtn = document.getElementById("downloads-btn");
  const dlBadgeText = document.getElementById("dl-badge-text");
  const settingsBtn = document.getElementById("settings-btn");
  const passwordsBtn = document.getElementById("passwords-btn");
  const themeBtn = document.getElementById("theme-btn");

  const prefersDark = window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches;
  document.documentElement.dataset.theme = prefersDark ? "dark" : "light";

  // Subtle seasonal holiday badge shown automatically Dec 20 - Jan 2 (0 extra RAM).
  const holidayBadge = document.getElementById("holiday-badge");
  if (holidayBadge) {
    const _now = new Date();
    const _m = _now.getMonth() + 1;
    const _d = _now.getDate();
    holidayBadge.hidden = !((_m === 12 && _d >= 20) || (_m === 1 && _d <= 2));
  }

  // Incremental DOM map: keyed by tab.id so 20-tab updates never rebuild the full tab bar.
  const tabNodes = new Map();
  const collapsedGroups = new Set();
  const ctxMenu = document.getElementById("tab-ctx-menu");
  let lastLiveRamEstMb = 0;
  let activeTabId = null;
  let tabSyncGen = 0;
  let lastPerfAttr = null;
  let lastWhitelisted = null;
  let lastBlockedText = null;
  let lastBookmarked = null;
  let lastActiveDl = -1;
  let lastIsHttp = null;
  let lastBookmarks = null;
  let lastSuggestionsTop = -1;
  let lastExtraH = -1;
  let lastHeavyWarning = null;
  let lastRamText = null;
  let lastRamTitle = null;

  if (bookmarksBar) {
    bookmarksBar.addEventListener("click", (e) => {
      const btn = e.target.closest(".bm-chip");
      if (!btn || !btn.dataset.url) return;
      send({ type: "navigate", input: btn.dataset.url });
    });
  }

  function hideCtxMenu() {
    if (!ctxMenu || ctxMenu.hidden) return;
    ctxMenu.hidden = true;
    syncChromeHeightOuter();
  }
  document.addEventListener("click", () => {
    hideCtxMenu();
  });
  window.addEventListener("blur", () => {
    hideCtxMenu();
  });
  window.addEventListener("keydown", (e) => { if (e.key === "Escape") { hideCtxMenu(); closeDownloadsPopup(); } });

  function openTabContextMenu(x, y, tab) {
    if (!ctxMenu) return;
    ctxMenu.innerHTML = "";
    const addBtn = (label, fn) => {
      const b = document.createElement("button");
      b.type = "button";
      b.textContent = label;
      b.addEventListener("click", (e) => { e.stopPropagation(); hideCtxMenu(); fn(); });
      ctxMenu.appendChild(b);
    };
    const addSep = () => {
      const s = document.createElement("div");
      s.className = "ctx-sep";
      ctxMenu.appendChild(s);
    };
    addBtn(tab.pinned ? t("ctx_unpin") : t("ctx_pin"), () => send({ type: "toggle_pin_tab", id: tab.id }));
    addBtn(tab.muted ? t("ctx_unmute") : t("ctx_mute"), () => send({ type: "toggle_mute_tab", id: tab.id }));
    addBtn(t("ctx_duplicate"), () => send({ type: "tab_action", id: tab.id, action: "duplicate" }));
    addBtn(t("ctx_move_first"), () => send({ type: "tab_action", id: tab.id, action: "move_first" }));
    addBtn(t("ctx_move_last"), () => send({ type: "tab_action", id: tab.id, action: "move_last" }));
    addBtn(t("ctx_close_right"), () => send({ type: "tab_action", id: tab.id, action: "close_right" }));
    addBtn(t("ctx_close_others"), () => send({ type: "tab_action", id: tab.id, action: "close_others" }));
    addBtn(t("ctx_close_site"), () => send({ type: "tab_action", id: tab.id, action: "close_site" }));
    addBtn(t("ctx_close_duplicates"), () => send({ type: "tab_action", id: tab.id, action: "close_duplicates" }));
    addBtn(t("ctx_never_sleep"), () => send({ type: "toggle_never_sleep_site", id: tab.id }));
    addSep();
    for (const g of ["Work", "Dev", "Read"]) {
      addBtn((tab.group === g ? "✓ " : "") + t("group_label", { g }), () => send({ type: "set_tab_group", id: tab.id, group: g }));
    }
    if (tab.group) {
      addBtn(t("ctx_clear_group"), () => send({ type: "set_tab_group", id: tab.id, group: null }));
      addSep();
      addBtn(collapsedGroups.has(tab.group) ? t("ctx_expand_group", { g: tab.group }) : t("ctx_collapse_group", { g: tab.group }), () => {
        if (collapsedGroups.has(tab.group)) collapsedGroups.delete(tab.group);
        else collapsedGroups.add(tab.group);
        for (const rec of tabNodes.values()) {
          if (rec.tabRef) updateTabNode(rec, rec.tabRef);
        }
      });
      addBtn(t("ctx_sleep_group", { g: tab.group }), () => send({ type: "sleep_group", group: tab.group }));
      addBtn(t("ctx_close_group", { g: tab.group }), () => send({ type: "tab_action", id: tab.id, action: "close_group" }));
      addBtn(t("ctx_close_other_groups"), () => send({ type: "tab_action", id: tab.id, action: "close_other_groups" }));
      addBtn(t("ctx_reload_group"), () => send({ type: "tab_action", id: tab.id, action: "reload_group" }));
      addBtn(t("ctx_mute_group"), () => send({ type: "tab_action", id: tab.id, action: "mute_group" }));
      addBtn(t("ctx_unmute_group"), () => send({ type: "tab_action", id: tab.id, action: "unmute_group" }));
    }
    addSep();
    addBtn(t("ctx_sleep_others"), () => send({ type: "tab_action", id: tab.id, action: "sleep_others" }));
    addBtn(t("ctx_close_sleeping"), () => send({ type: "tab_action", id: tab.id, action: "close_sleeping" }));
    addBtn(t("ctx_close_unpinned"), () => send({ type: "tab_action", id: tab.id, action: "close_unpinned" }));
    addBtn(t("ctx_pin_all"), () => send({ type: "tab_action", id: tab.id, action: "pin_all" }));
    addBtn(t("ctx_unpin_all"), () => send({ type: "tab_action", id: tab.id, action: "unpin_all" }));
    addBtn(t("ctx_sort_title"), () => send({ type: "tab_action", id: tab.id, action: "sort_title" }));
    addBtn(t("ctx_sort_site"), () => send({ type: "tab_action", id: tab.id, action: "sort_site" }));
    addBtn(t("ctx_reverse"), () => send({ type: "tab_action", id: tab.id, action: "reverse" }));
    addBtn(t("ctx_group_site"), () => send({ type: "tab_action", id: tab.id, action: "group_site" }));
    ctxMenu.style.left = Math.min(x, Math.max(4, window.innerWidth - 230)) + "px";
    ctxMenu.style.top = Math.min(y, 120) + "px";
    ctxMenu.hidden = false;
    syncChromeHeightOuter();
  }

  function send(msg) {
    window.ipc.postMessage(JSON.stringify(msg));
  }

  function makeFallbackIcon() {
    const dot = document.createElement("span");
    dot.className = "tab-favicon-fallback";
    return dot;
  }

  function createTabNode(tab) {
    const el = document.createElement("div");
    el.dataset.id = String(tab.id);
    el.setAttribute("role", "tab");

    const stateDot = document.createElement("span");
    el.appendChild(stateDot);

    const iconSlot = makeFallbackIcon();
    el.appendChild(iconSlot);

    const title = document.createElement("span");
    title.className = "tab-title";
    el.appendChild(title);

    const close = document.createElement("button");
    close.type = "button";
    close.className = "tab-close";
    close.title = t("close_tab_title");
    close.setAttribute("aria-label", t("close_tab_label"));
    close.innerHTML = '<svg width="11" height="11"><use href="#i-close"/></svg>';
    close.addEventListener("click", (e) => {
      e.stopPropagation();
      clearHoverTimer();
      send({ type: "close_tab", id: tab.id });
    });
    el.appendChild(close);

    let hoverTimer = null;
    function clearHoverTimer() {
      if (hoverTimer) {
        clearTimeout(hoverTimer);
        hoverTimer = null;
      }
    }

    el.addEventListener("mousedown", (e) => {
      if (e.target.closest(".tab-close")) return;
      clearHoverTimer();
      if (e.button === 0 && el.dataset.state === "sleeping") {
        send({ type: "prewake_hover", id: tab.id });
      }
    });

    el.addEventListener("auxclick", (e) => {
      if (e.button === 1) {
        e.preventDefault();
        clearHoverTimer();
        send({ type: "close_tab", id: tab.id });
      }
    });

    el.addEventListener("click", () => {
      clearHoverTimer();
      send({ type: "switch_tab", id: tab.id });
    });

    el.addEventListener("mouseenter", () => {
      if (el.dataset.state === "sleeping") {
        hoverTimer = setTimeout(() => {
          hoverTimer = null;
          send({ type: "prewake_hover", id: tab.id });
        }, 50);
      }
    });
    el.addEventListener("mouseleave", clearHoverTimer);
    el.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      clearHoverTimer();
      const rec = tabNodes.get(tab.id);
      if (rec && rec.tabRef) openTabContextMenu(e.clientX, e.clientY, rec.tabRef);
    });

    return { el, stateDot, iconSlot, title, closeBtn: close, muteBtn: null, groupTag: null, lastFavicon: null, seenGen: 0, clearHoverTimer, tabRef: tab };
  }

  function buildTabTooltip(tab, state) {
    const ramHint =
      state === "sleeping"
        ? " | " + t("est_ram") + ": ~0 MB (" + t("state_sleeping") + ")"
        : state === "suspended"
          ? " | " + t("est_ram") + ": " + t("est_ram_low") + " (" + t("state_suspended") + ")"
          : lastLiveRamEstMb > 0
            ? " | " + t("est_ram") + ": ~" + lastLiveRamEstMb + " MB"
            : "";
    return (
      (tab.title || tab.url) +
      (tab.group ? " [" + t("group_label", { g: tab.group }) + "]" : "") +
      (state === "suspended" ? " [" + t("state_suspended") + "]" : state === "sleeping" ? " [" + t("state_sleeping") + "]" : "") +
      (tab.no_sleep ? " [" + t("state_protected") + "]" : "") +
      ramHint
    );
  }

  function ensureMuteBtn(rec, tab) {
    const show = !!(tab.muted || tab.no_sleep);
    if (!show) {
      if (rec.muteBtn && !rec.muteBtn.hidden) rec.muteBtn.hidden = true;
      return;
    }
    if (!rec.muteBtn) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "tab-mute";
      btn.style.cssText = "border:none;background:transparent;color:inherit;cursor:pointer;font-size:11px;padding:0 2px;line-height:1;";
      btn.addEventListener("mousedown", (e) => e.stopPropagation());
      btn.addEventListener("click", (e) => {
        e.stopPropagation();
        send({ type: "toggle_mute_tab", id: Number(rec.el.dataset.id) });
      });
      rec.el.insertBefore(btn, rec.closeBtn);
      rec.muteBtn = btn;
    }
    if (rec.muteBtn.hidden) rec.muteBtn.hidden = false;
    const nextText = tab.muted ? "🔇" : "🔊";
    if (rec.muteBtn.textContent !== nextText) rec.muteBtn.textContent = nextText;
    const nextTitle = tab.muted ? t("unmute_tab") : t("mute_tab");
    if (rec.muteBtn.title !== nextTitle) rec.muteBtn.title = nextTitle;
  }

  function updateTabNode(rec, tab) {
    rec.tabRef = tab;
    const state = tab.state || "live";
    if (rec.el.dataset.state !== state) {
      rec.el.dataset.state = state;
    }
    const wasActive = rec.el.classList.contains("active");
    const isCollapsed = !!(tab.group && collapsedGroups.has(tab.group) && !tab.active);

    const nextClass =
      "tab" +
      (tab.active ? " active" : "") +
      (tab.is_private ? " private" : "") +
      (state === "suspended" ? " suspended" : state === "sleeping" ? " sleeping" : "") +
      (isCollapsed ? " group-collapsed" : "");
    if (rec.el.className !== nextClass) {
      rec.el.className = nextClass;
    }
    const nextSel = tab.active ? "true" : "false";
    if (rec.el.getAttribute("aria-selected") !== nextSel) {
      rec.el.setAttribute("aria-selected", nextSel);
    }

    const nextDotClass = "tab-state-dot " + state;
    if (rec.stateDot.className !== nextDotClass) {
      rec.stateDot.className = nextDotClass;
    }

    if (tab.group) {
      if (!rec.groupTag) {
        const gt = document.createElement("span");
        gt.className = "tab-group-tag";
        gt.addEventListener("click", (e) => {
          e.stopPropagation();
          const g = rec.tabRef && rec.tabRef.group;
          if (!g) return;
          if (collapsedGroups.has(g)) collapsedGroups.delete(g);
          else collapsedGroups.add(g);
          for (const r of tabNodes.values()) {
            if (r.tabRef) updateTabNode(r, r.tabRef);
          }
        });
        rec.el.insertBefore(gt, rec.title);
        rec.groupTag = gt;
      }
      if (rec.groupTag.hidden) rec.groupTag.hidden = false;
      const nextGroupText = (tab.pinned ? "📌 " : "") + tab.group;
      if (rec.groupTag.textContent !== nextGroupText) rec.groupTag.textContent = nextGroupText;
      const nextGroupTitle = t("group_tag_title", { g: tab.group });
      if (rec.groupTag.title !== nextGroupTitle) rec.groupTag.title = nextGroupTitle;
    } else if (rec.groupTag && !rec.groupTag.hidden) {
      rec.groupTag.hidden = true;
    }

    const nextTitle = (tab.pinned && !tab.group ? "📌 " : "") + (tab.title || t("new_tab"));
    if (rec.title.textContent !== nextTitle) {
      rec.title.textContent = nextTitle;
    }
    ensureMuteBtn(rec, tab);

    const nextTooltip = buildTabTooltip(tab, state);
    if (rec.el.title !== nextTooltip) {
      rec.el.title = nextTooltip;
    }

    if (rec.lastFavicon !== (tab.favicon || null)) {
      rec.lastFavicon = tab.favicon || null;
      if (tab.favicon) {
        const img = document.createElement("img");
        img.className = "tab-favicon";
        img.src = tab.favicon;
        img.onerror = () => {
          if (rec.iconSlot !== img) return;
          const fb = makeFallbackIcon();
          img.replaceWith(fb);
          rec.iconSlot = fb;
        };
        rec.iconSlot.replaceWith(img);
        rec.iconSlot = img;
      } else if (!rec.iconSlot.classList.contains("tab-favicon-fallback")) {
        const fb = makeFallbackIcon();
        rec.iconSlot.replaceWith(fb);
        rec.iconSlot = fb;
      }
    }

    return Boolean(tab.active && !wasActive);
  }

  const TAB_DRAG_MIME = "application/x-sifttab-id";

  function syncTabsIncremental(tabs) {
    const gen = ++tabSyncGen;
    let nextActiveId = null;
    for (let i = 0; i < tabs.length; i++) {
      const tab = tabs[i];
      if (tab.active) nextActiveId = tab.id;
      let rec = tabNodes.get(tab.id);
      if (!rec) {
        rec = createTabNode(tab);
        rec.el.draggable = true;
        rec.el.addEventListener("dragstart", (e) => {
          rec.clearHoverTimer();
          e.dataTransfer.effectAllowed = "move";
          e.dataTransfer.setData(TAB_DRAG_MIME, String(tab.id));
        });
        rec.el.addEventListener("dragover", (e) => {
          if (!e.dataTransfer.types.includes(TAB_DRAG_MIME)) return;
          e.preventDefault();
          e.dataTransfer.dropEffect = "move";
          rec.el.classList.add("drag-over");
        });
        rec.el.addEventListener("dragleave", () => {
          rec.el.classList.remove("drag-over");
        });
        rec.el.addEventListener("dragend", () => {
          for (const r of tabNodes.values()) r.el.classList.remove("drag-over");
        });
        rec.el.addEventListener("drop", (e) => {
          e.preventDefault();
          rec.el.classList.remove("drag-over");
          const raw = e.dataTransfer.getData(TAB_DRAG_MIME);
          if (raw === "") return;
          const draggedId = Number(raw);
          if (!Number.isInteger(draggedId) || draggedId === tab.id) return;
          const ids = [];
          for (let j = 0; j < tabsContainer.children.length; j++) {
            const n = Number(tabsContainer.children[j].dataset.id);
            if (Number.isInteger(n)) ids.push(n);
          }
          const from = ids.indexOf(draggedId);
          const to = ids.indexOf(tab.id);
          if (from < 0 || to < 0) return;
          ids.splice(from, 1);
          ids.splice(to, 0, draggedId);
          send({ type: "reorder_tabs", ids });
        });
        tabNodes.set(tab.id, rec);
      }
      rec.seenGen = gen;
      const becameActive = updateTabNode(rec, tab);
      const currentAtIndex = tabsContainer.children[i];
      if (currentAtIndex !== rec.el) {
        tabsContainer.insertBefore(rec.el, currentAtIndex || null);
      }
      if (becameActive) {
        rec.el.scrollIntoView({ block: "nearest", inline: "nearest" });
      }
    }
    for (const [id, rec] of tabNodes.entries()) {
      if (rec.seenGen !== gen) {
        rec.clearHoverTimer();
        rec.el.remove();
        tabNodes.delete(id);
      }
    }
    activeTabId = nextActiveId;
  }

  function bookmarksEqual(a, b) {
    if (a === b) return true;
    if (!a || !b || a.length !== b.length) return false;
    for (let i = 0; i < a.length; i++) {
      if (a[i][0] !== b[i][0] || a[i][1] !== b[i][1]) return false;
    }
    return true;
  }

  window.__onRustMessage = function (msg) {
    if (msg.type === "sync_state") {
      const nextPerf = msg.performance_mode ? "on" : "off";
      if (lastPerfAttr !== nextPerf) {
        lastPerfAttr = nextPerf;
        document.documentElement.dataset.perf = nextPerf;
      }
      applyLanguage(msg.ui_lang);
      syncTabsIncremental(msg.tabs || []);
      const u = msg.active_url || "";
      if (document.activeElement !== addressInput && addressInput.value !== u) {
        addressInput.value = u;
      }
      if (ytLiteBtn) ytLiteBtn.hidden = !extractYtId(u);
      const isWhitelisted = !!msg.active_whitelisted;
      const nextBlockedText = isWhitelisted ? t("adblock_off") : String(msg.active_blocked || 0);
      if (lastBlockedText !== nextBlockedText) {
        lastBlockedText = nextBlockedText;
        adblockText.textContent = nextBlockedText;
      }
      if (lastWhitelisted !== isWhitelisted) {
        lastWhitelisted = isWhitelisted;
        adblockBadge.classList.toggle("whitelisted", isWhitelisted);
      }

      const isBookmarked = !!msg.active_bookmarked;
      if (lastBookmarked !== isBookmarked) {
        lastBookmarked = isBookmarked;
        starBtn.classList.toggle("bookmarked", isBookmarked);
        starIconUse.setAttribute("href", isBookmarked ? "#i-star-fill" : "#i-star");
      }

      const actDl = msg.active_downloads || 0;
      if (lastActiveDl !== actDl) {
        lastActiveDl = actDl;
        dlBadgeText.hidden = actDl === 0;
        if (actDl > 0) dlBadgeText.textContent = String(actDl);
        if (downloadsBtn) downloadsBtn.classList.toggle("has-active", actDl > 0);
      }

      const isHttp = u.startsWith("http://");
      if (lastIsHttp !== isHttp) {
        lastIsHttp = isHttp;
        secIcon.classList.toggle("warn", isHttp);
        secIconUse.setAttribute("href", isHttp ? "#i-warn" : "#i-lock");
      }

      if (bookmarksBar && Array.isArray(msg.bookmarks) && !bookmarksEqual(lastBookmarks, msg.bookmarks)) {
        lastBookmarks = msg.bookmarks.map((pair) => [pair[0], pair[1]]);
        const frag = document.createDocumentFragment();
        for (let i = 0; i < lastBookmarks.length; i++) {
          const [bTitle, bUrl] = lastBookmarks[i];
          const btn = document.createElement("button");
          btn.type = "button";
          btn.className = "bm-chip";
          btn.textContent = bTitle || bUrl;
          btn.title = bUrl;
          btn.dataset.url = bUrl;
          frag.appendChild(btn);
        }
        bookmarksBar.replaceChildren(frag);
      }
    } else if (msg.type === "suggestions") {
      const items = msg.items || [];
      if (items.length === 0) {
        if (!suggestionsEl.hidden) {
          suggestionsEl.replaceChildren();
          suggestionsEl.hidden = true;
          syncChromeHeightOuter();
        }
        return;
      }
      const frag = document.createDocumentFragment();
      for (let i = 0; i < items.length; i++) {
        const [title, url] = items[i];
        const div = document.createElement("div");
        div.className = "suggestion-item";
        div.textContent = title + " — " + url;
        div.addEventListener("mousedown", (e) => {
          e.preventDefault();
          suggestionsEl.hidden = true;
          syncChromeHeightOuter();
          send({ type: "navigate", input: url });
        });
        frag.appendChild(div);
      }
      suggestionsEl.replaceChildren(frag);
      suggestionsEl.hidden = false;
      syncChromeHeightOuter();
    } else if (msg.type === "focus_address_bar") {
      addressInput.focus();
      addressInput.select();
    } else if (msg.type === "memory_update" && msg.report) {
      const r = msg.report;
      const nextEstMb = r.renderer_count > 0 ? Math.round(r.renderers_private_ws_mb / r.renderer_count) : 0;
      if (nextEstMb !== lastLiveRamEstMb) {
        lastLiveRamEstMb = nextEstMb;
        for (const rec of tabNodes.values()) {
          if (rec.tabRef && rec.el.dataset.state === "live") {
            const nextTooltip = buildTabTooltip(rec.tabRef, "live");
            if (rec.el.title !== nextTooltip) rec.el.title = nextTooltip;
          }
        }
      }
      const nextHeavy = !msg.heavy_warning;
      if (lastHeavyWarning !== nextHeavy) {
        lastHeavyWarning = nextHeavy;
        heavyBadge.hidden = nextHeavy;
      }
      const nextRamText = t("ram_prefix") + Math.round(r.total_private_ws_mb) + " MB";
      if (lastRamText !== nextRamText) {
        lastRamText = nextRamText;
        ramBadge.textContent = nextRamText;
      }
      const nextRamTitle =
        "Private WS (Task Manager): " + r.total_private_ws_mb + " MB\n" +
        "Private Bytes (Commit): " + r.total_private_mb + " MB | Working Set: " + r.total_ws_mb + " MB\n" +
        "Compressed/Paged Delta: " + r.compressed_or_paged_mb + " MB\n" +
        "Main: " + r.main_private_ws_mb + " MB | Browser: " + r.browser_private_ws_mb + " MB\n" +
        "GPU: " + r.gpu_private_ws_mb + " MB | Renderers (" + r.renderer_count + "): " + r.renderers_private_ws_mb + " MB\n" +
        "Downloader (active " + (r.downloader_active || 0) + "): " + (r.downloader_pws_mb || 0) + " MB\n" +
        "Utility/Crashpad: " + r.utility_private_ws_mb + " MB | Processes: " + r.process_count;
      if (lastRamTitle !== nextRamTitle) {
        lastRamTitle = nextRamTitle;
        ramBadge.title = nextRamTitle;
      }
    } else if (msg.type === "set_accent_color") {
      window.__siftAccentHex = msg.color && /^#[0-9a-fA-F]{6}$/.test(msg.color) ? msg.color : null;
      applyFullWallpaperPalette(window.__siftAccentHex);
    } else if (msg.type === "set_theme" && msg.theme) {
      document.documentElement.dataset.theme = msg.theme;
      if (window.__siftAccentHex) applyFullWallpaperPalette(window.__siftAccentHex);
    } else if (msg.type === "download_confirm_prompt") {
      activeDlConfirmId = msg.id;
      if (dlConfirmName) dlConfirmName.textContent = msg.file_name || "download";
      if (dlConfirmSite) dlConfirmSite.textContent = msg.site || "";
      if (dlConfirmBar) dlConfirmBar.hidden = false;
      syncChromeHeightOuter();
    } else if (msg.type === "permission_prompt") {
      activePermId = msg.id;
      permText.textContent = t("perm_requests", {
        origin: msg.origin || t("perm_site"),
        kind: msg.kind || t("perm_kind"),
      });
      permBar.hidden = false;
      syncChromeHeightOuter();
    } else if (msg.type === "download_toast") {
      dlToastTitle.textContent = msg.file_name || "Download";
      dlToastMsg.textContent = msg.message || "";
      const isAlert = msg.kind === "blocked" || msg.kind === "threat";
      dlToast.classList.toggle("blocked", isAlert);
      dlToast.hidden = false;
      syncChromeHeightOuter();
      clearTimeout(dlToastTimer);
      dlToastTimer = setTimeout(() => { dlToast.hidden = true; syncChromeHeightOuter(); }, isAlert ? 9000 : 5000);
    } else if (msg.type === "toggle_quick_switcher") {
      quickSwitcher.hidden = !quickSwitcher.hidden;
      syncChromeHeightOuter();
      if (!quickSwitcher.hidden) { qsInput.value = ""; qsInput.focus(); }
    } else if (msg.type === "toggle_find_bar") {
      findBar.hidden = !findBar.hidden;
      if (!findBar.hidden) { findInput.focus(); findInput.select(); }
    } else if (msg.type === "toggle_bookmarks_bar") {
      if (bookmarksBar) {
        bookmarksBar.hidden = !bookmarksBar.hidden;
        syncChromeHeightOuter();
      }
    } else if (msg.type === "update_available") {
      latestUpdate = { version: msg.version, url: msg.url, openOnly: false };
      updateText.textContent = t("update_available", { ver: msg.version });
      updateOpen.disabled = false;
      updateOpen.textContent = t("update");
      updatePill.hidden = false;
      syncChromeHeightOuter();
    } else if (msg.type === "update_status") {
      updateText.textContent = msg.message || "";
      updateOpen.disabled = false;
      updateOpen.textContent = msg.failed ? t("update_open_releases") : t("update");
      if (latestUpdate) latestUpdate.openOnly = !!msg.failed;
      updatePill.hidden = false;
      syncChromeHeightOuter();
    }
  };

  function syncChromeHeightOuter() {
    let barsHeight = 0;
    if (permBar && !permBar.hidden) barsHeight += 32;
    if (dlConfirmBar && !dlConfirmBar.hidden) barsHeight += 50;
    if (dlToast && !dlToast.hidden) barsHeight += 42;
    if (quickSwitcher && !quickSwitcher.hidden) barsHeight += 38;
    if (updatePill && !updatePill.hidden) barsHeight += 32;
    if (bookmarksBar && !bookmarksBar.hidden) barsHeight += 28;
    const nextTop = 78 + barsHeight;
    if (suggestionsEl && lastSuggestionsTop !== nextTop) {
      lastSuggestionsTop = nextTop;
      suggestionsEl.style.top = nextTop + "px";
    }
    let overlayH = 0;
    if (suggestionsEl && !suggestionsEl.hidden) {
      overlayH = Math.max(overlayH, suggestionsEl.offsetHeight || 0);
    }
    if (ctxMenu && !ctxMenu.hidden) {
      const ctxTop = parseInt(ctxMenu.style.top, 10) || 0;
      const ctxBottom = ctxTop + (ctxMenu.offsetHeight || 200) + 8;
      overlayH = Math.max(overlayH, Math.max(0, ctxBottom - (82 + barsHeight)));
    }
    const extraH = barsHeight + overlayH;
    if (lastExtraH !== extraH) {
      lastExtraH = extraH;
      send({ type: "set_chrome_extra_height", extra_h: extraH });
    }
  }

  if (updateOpen) updateOpen.addEventListener("click", () => {
    if (latestUpdate && latestUpdate.openOnly && latestUpdate.url) {
      send({ type: "open_update_url", url: latestUpdate.url });
      updatePill.hidden = true;
      syncChromeHeightOuter();
      return;
    }
    updateOpen.disabled = true;
    updateOpen.textContent = t("updating");
    updateText.textContent = t("update_downloading");
    send({ type: "apply_update" });
  });
  if (updateSkip) updateSkip.addEventListener("click", () => {
    if (latestUpdate && latestUpdate.version) send({ type: "dismiss_update", version: latestUpdate.version });
    updatePill.hidden = true;
    syncChromeHeightOuter();
  });

  newTabBtn.addEventListener("click", () => send({ type: "new_tab", url: null }));
  if (privateTabBtn) privateTabBtn.addEventListener("click", () => send({ type: "new_private_tab", url: null }));
  if (readingListBtn) readingListBtn.addEventListener("click", () => send({ type: "toggle_reading_list" }));
  if (trimBtn) trimBtn.addEventListener("click", () => send({ type: "panic_trim" }));
  if (pdfBtn) pdfBtn.addEventListener("click", () => send({ type: "print_to_pdf" }));
  if (dlToast) dlToast.addEventListener("click", () => { dlToast.hidden = true; syncChromeHeightOuter(); send({ type: "open_downloads" }); });
  if (qsInput) qsInput.addEventListener("keydown", (e) => {
    if (e.key === "Escape") { quickSwitcher.hidden = true; syncChromeHeightOuter(); }
    if (e.key === "Enter" && qsInput.value.trim()) {
      send({ type: "navigate", input: qsInput.value.trim() });
      quickSwitcher.hidden = true;
      syncChromeHeightOuter();
    }
  });
  if (dlConfirmAllow) dlConfirmAllow.addEventListener("click", () => {
    if (activeDlConfirmId !== null) send({ type: "download_confirm_decision", id: activeDlConfirmId, allow: true });
    activeDlConfirmId = null;
    if (dlConfirmBar) dlConfirmBar.hidden = true;
    syncChromeHeightOuter();
  });
  if (dlConfirmDeny) dlConfirmDeny.addEventListener("click", () => {
    if (activeDlConfirmId !== null) send({ type: "download_confirm_decision", id: activeDlConfirmId, allow: false });
    activeDlConfirmId = null;
    if (dlConfirmBar) dlConfirmBar.hidden = true;
    syncChromeHeightOuter();
  });
  if (permAllow) permAllow.addEventListener("click", () => {
    if (activePermId !== null) send({ type: "permission_decision", id: activePermId, allow: true });
    activePermId = null;
    permBar.hidden = true;
    syncChromeHeightOuter();
  });
  if (permDeny) permDeny.addEventListener("click", () => {
    if (activePermId !== null) send({ type: "permission_decision", id: activePermId, allow: false });
    activePermId = null;
    permBar.hidden = true;
    syncChromeHeightOuter();
  });
  backBtn.addEventListener("click", () => send({ type: "back" }));
  forwardBtn.addEventListener("click", () => send({ type: "forward" }));
  reloadBtn.addEventListener("click", () => send({ type: "reload" }));
  adblockBadge.addEventListener("click", () => send({ type: "toggle_whitelist" }));
  starBtn.addEventListener("click", () => send({ type: "toggle_bookmark" }));
  downloadsBtn.addEventListener("click", () => {
    send({ type: "request_downloads_popup" });
  });
  settingsBtn.addEventListener("click", () => send({ type: "new_tab", url: "lite://settings" }));
  passwordsBtn.addEventListener("click", () => send({ type: "new_tab", url: "lite://passwords" }));
  addressInput.addEventListener("input", () => send({ type: "address_query", query: addressInput.value }));
  addressInput.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && suggestionsEl && !suggestionsEl.hidden) {
      suggestionsEl.hidden = true;
      syncChromeHeightOuter();
    }
  });
  addressInput.addEventListener("blur", () => {
    clearTimeout(blurTimer);
    blurTimer = setTimeout(() => {
      blurTimer = null;
      if (document.activeElement !== addressInput) {
        suggestionsEl.hidden = true;
        syncChromeHeightOuter();
      }
    }, 120);
  });
  findInput.addEventListener("keydown", (e) => {
    if (e.key === "Enter") send({ type: "find_in_page", query: findInput.value });
    if (e.key === "Escape") findBar.hidden = true;
  });
  findClose.addEventListener("click", () => { findBar.hidden = true; });

  themeBtn.addEventListener("click", () => {
    const cur = document.documentElement.dataset.theme;
    const next = cur === "dark" ? "light" : "dark";
    document.documentElement.dataset.theme = next;
    send({ type: "set_theme", theme: next });
  });

  addressForm.addEventListener("submit", (e) => {
    e.preventDefault();
    send({ type: "navigate", input: addressInput.value });
    addressInput.blur();
  });

  addressInput.addEventListener("focus", () => {
    if (blurTimer) {
      clearTimeout(blurTimer);
      blurTimer = null;
    }
    setTimeout(() => addressInput.select(), 0);
  });

  window.addEventListener("keydown", (e) => {
    if (e.key === "F11") {
      e.preventDefault();
      send({ type: "toggle_fullscreen" });
    } else if (e.key === "F10") {
      e.preventDefault();
      send({ type: "toggle_zen_mode" });
    } else if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "b") {
      e.preventDefault();
      if (bookmarksBar) {
        bookmarksBar.hidden = !bookmarksBar.hidden;
        syncChromeHeightOuter();
      }
    } else if (e.key === "F12") {
      e.preventDefault();
      send({ type: "open_dev_tools" });
    } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key >= "1" && e.key <= "9") {
      e.preventDefault();
      send({ type: "switch_tab_number", num: parseInt(e.key, 10) });
    } else if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "t") {
      e.preventDefault();
      send({ type: "new_tab", url: null });
    } else if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "t") {
      e.preventDefault();
      send({ type: "reopen_closed" });
    } else if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "w") {
      e.preventDefault();
      if (Number.isInteger(activeTabId)) send({ type: "close_tab", id: activeTabId });
    } else if (e.ctrlKey && !e.shiftKey && e.key === "Tab") {
      e.preventDefault();
      send({ type: "next_tab" });
    } else if (e.ctrlKey && e.shiftKey && e.key === "Tab") {
      e.preventDefault();
      send({ type: "prev_tab" });
    } else if (e.ctrlKey && e.shiftKey && !e.altKey && e.key.toLowerCase() === "n") {
      e.preventDefault();
      send({ type: "new_private_tab", url: null });
    } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "l") {
      e.preventDefault();
      addressInput.focus();
      addressInput.select();
    } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "d") {
      e.preventDefault();
      send({ type: "toggle_bookmark" });
    } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "j") {
      e.preventDefault();
      send({ type: "open_downloads" });
    } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "k") {
      e.preventDefault();
      quickSwitcher.hidden = !quickSwitcher.hidden;
      syncChromeHeightOuter();
      if (!quickSwitcher.hidden) { qsInput.value = ""; qsInput.focus(); }
    } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "f") {
      e.preventDefault();
      findBar.hidden = !findBar.hidden;
      if (!findBar.hidden) {
        findInput.focus();
        findInput.select();
      }
    } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "r") {
      e.preventDefault();
      send({ type: "reload" });
    } else if (e.ctrlKey && (e.key === "=" || e.key === "+")) {
      e.preventDefault();
      send({ type: "zoom", delta: 0.1, reset: false });
    } else if (e.ctrlKey && e.key === "-") {
      e.preventDefault();
      send({ type: "zoom", delta: -0.1, reset: false });
    } else if (e.ctrlKey && e.key === "0") {
      e.preventDefault();
      send({ type: "zoom", delta: 0.0, reset: true });
    } else if (e.key === "F5") {
      e.preventDefault();
      send({ type: "reload" });
    } else if (e.altKey && e.key === "ArrowLeft") {
      e.preventDefault();
      send({ type: "back" });
    } else if (e.altKey && e.key === "ArrowRight") {
      e.preventDefault();
      send({ type: "forward" });
    }
  });

  const winMinBtn = document.getElementById("win-min");
  const winMaxBtn = document.getElementById("win-max");
  const winCloseBtn = document.getElementById("win-close");
  if (winMinBtn) winMinBtn.addEventListener("click", () => send({ type: "win_minimize" }));
  if (winMaxBtn) winMaxBtn.addEventListener("click", () => send({ type: "win_maximize" }));
  if (winCloseBtn) winCloseBtn.addEventListener("click", () => send({ type: "win_close" }));
  const tabStripEl = document.getElementById("tab-strip");
  if (tabStripEl) {
    tabStripEl.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return;
      if (e.target.closest("button, input, .tab, .win-controls")) return;
      send({ type: "win_drag" });
    });
    tabStripEl.addEventListener("dblclick", (e) => {
      if (e.target.closest("button, input, .tab, .win-controls")) return;
      send({ type: "win_maximize" });
    });
  }

  send({ type: "ready" });
})();

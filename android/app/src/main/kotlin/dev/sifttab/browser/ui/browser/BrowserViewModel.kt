package dev.sifttab.browser.ui.browser

import android.app.Application
import android.webkit.CookieManager
import android.webkit.WebStorage
import android.webkit.WebView
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.sifttab.browser.core.BrowserSettings
import dev.sifttab.browser.core.BrowserStore
import dev.sifttab.browser.core.SavedLink
import dev.sifttab.browser.core.SitePermission
import dev.sifttab.browser.core.UpdateChecker
import dev.sifttab.browser.core.UpdateInfo
import dev.sifttab.browser.core.UrlNormalizer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import java.io.File

enum class ActiveSheet {
  NONE, TABS, MENU, PASSWORDS, BOOKMARKS, HISTORY, READING_LIST, PERMISSIONS, SETTINGS,
}

data class BrowserTab(
  val id: Int,
  val url: String = "",
  val title: String = "New Tab",
  val isPrivate: Boolean = false,
  val pinned: Boolean = false,
  val muted: Boolean = false,
  val sleeping: Boolean = false,
  val blockedCount: Int = 0,
  val scrollY: Int = 0,
  val progress: Int = 100,
  val canGoBack: Boolean = false,
  val canGoForward: Boolean = false,
)

data class PendingPermission(
  val origin: String,
  val kind: String,
  val onAllow: () -> Unit,
  val onDeny: () -> Unit,
)

data class PendingDownload(
  val fileName: String,
  val site: String,
  val onConfirm: () -> Unit,
  val onCancel: () -> Unit,
)

data class BrowserUiState(
  val tabs: List<BrowserTab> = listOf(BrowserTab(id = 1)),
  val activeTabId: Int = 1,
  val settings: BrowserSettings = BrowserSettings(),
  val bookmarks: List<SavedLink> = emptyList(),
  val history: List<SavedLink> = emptyList(),
  val readingList: List<SavedLink> = emptyList(),
  val permissions: List<SitePermission> = emptyList(),
  val sheet: ActiveSheet = ActiveSheet.NONE,
  val findBarOpen: Boolean = false,
  val findQuery: String = "",
  val toastMessage: String? = null,
  val pendingPermission: PendingPermission? = null,
  val pendingDownload: PendingDownload? = null,
  val availableUpdate: UpdateInfo? = null,
) {
  val activeTab: BrowserTab?
    get() = tabs.firstOrNull { it.id == activeTabId } ?: tabs.firstOrNull()
}

class BrowserViewModel(app: Application) : AndroidViewModel(app) {
  private val store = BrowserStore(app)
  val vaultFile: File = File(app.filesDir, "vault.enc.json")
  private var nextId = 2

  // Live WebView cache keyed by tab id. Sleeping a tab removes & destroys its WebView immediately.
  val webViews = HashMap<Int, WebView>()

  private val _state = MutableStateFlow(
    BrowserUiState(
      settings = store.loadSettings(),
      bookmarks = store.loadLinks("bookmarks"),
      history = store.loadLinks("history"),
      readingList = store.loadLinks("reading_list"),
      permissions = store.loadPermissions(),
    ),
  )
  val state: StateFlow<BrowserUiState> = _state.asStateFlow()

  init {
    if (_state.value.settings.checkUpdates) {
      checkForUpdates()
    }
  }

  fun checkForUpdates() {
    viewModelScope.launch(Dispatchers.IO) {
      val info = UpdateChecker.checkLatest() ?: return@launch
      if (info.version == _state.value.settings.skippedUpdateVersion) return@launch
      _state.update { it.copy(availableUpdate = info) }
    }
  }

  fun dismissUpdate(skipVersion: Boolean) {
    val ver = _state.value.availableUpdate?.version ?: return
    if (skipVersion) {
      updateSettings(_state.value.settings.copy(skippedUpdateVersion = ver))
    }
    _state.update { it.copy(availableUpdate = null) }
  }

  fun tr(en: String, ar: String): String = if (_state.value.settings.arabicUi) ar else en

  fun showToast(msg: String) {
    _state.update { it.copy(toastMessage = msg) }
  }

  fun clearToast() {
    _state.update { it.copy(toastMessage = null) }
  }

  fun openSheet(sheet: ActiveSheet) {
    _state.update { it.copy(sheet = sheet) }
  }

  fun closeSheet() {
    _state.update { it.copy(sheet = ActiveSheet.NONE) }
  }

  fun toggleFindBar(open: Boolean) {
    _state.update { it.copy(findBarOpen = open, findQuery = if (open) it.findQuery else "") }
    if (!open) {
      webViews[_state.value.activeTabId]?.clearMatches()
    }
  }

  fun updateFindQuery(q: String) {
    _state.update { it.copy(findQuery = q) }
    val wv = webViews[_state.value.activeTabId] ?: return
    if (q.isEmpty()) wv.clearMatches() else wv.findAllAsync(q)
  }

  fun findNext(forward: Boolean) {
    webViews[_state.value.activeTabId]?.findNext(forward)
  }

  fun newTab(url: String = "", isPrivate: Boolean = false, activate: Boolean = true) {
    val id = nextId++
    val cleanUrl = if (url.isNotBlank() && _state.value.settings.stripTracking) {
      UrlNormalizer.stripTrackingParams(url)
    } else {
      url
    }
    val tab = BrowserTab(
      id = id,
      url = cleanUrl,
      title = if (isPrivate) tr("Private Tab", "تبويب خاص") else tr("New Tab", "تبويب جديد"),
      isPrivate = isPrivate,
    )
    _state.update { st ->
      st.copy(
        tabs = st.tabs + tab,
        activeTabId = if (activate) id else st.activeTabId,
        sheet = ActiveSheet.NONE,
      )
    }
  }

  fun switchTab(id: Int) {
    val prevId = _state.value.activeTabId
    if (prevId != id) {
      webViews[prevId]?.let { wv ->
        val sy = wv.scrollY
        _state.update { st ->
          st.copy(tabs = st.tabs.map { if (it.id == prevId) it.copy(scrollY = sy) else it })
        }
        if (_state.value.settings.ramSaver) {
          wv.onPause()
          wv.evaluateJavascript("window.__siftBg=true;", null)
        }
      }
    }
    _state.update { st ->
      st.copy(
        activeTabId = id,
        tabs = st.tabs.map { if (it.id == id) it.copy(sleeping = false) else it },
        sheet = ActiveSheet.NONE,
      )
    }
    webViews[id]?.let { wv ->
      wv.onResume()
      wv.evaluateJavascript("window.__siftBg=false;", null)
    }
  }

  fun sleepTab(id: Int) {
    val st = _state.value
    val tab = st.tabs.firstOrNull { it.id == id } ?: return
    if (id == st.activeTabId || tab.pinned || tab.url.isBlank()) return
    val sy = webViews[id]?.scrollY ?: tab.scrollY
    destroyWebView(id)
    _state.update { s ->
      s.copy(tabs = s.tabs.map { if (it.id == id) it.copy(sleeping = true, scrollY = sy) else it })
    }
  }

  fun sleepBackgroundTabs(): Int {
    val st = _state.value
    var count = 0
    for (tab in st.tabs) {
      if (tab.id != st.activeTabId && !tab.pinned && !tab.sleeping && tab.url.isNotBlank()) {
        sleepTab(tab.id)
        count++
      }
    }
    showToast(tr("Slept $count background tab(s)", "تم تنويم $count تبويب(ات) في الخلفية"))
    return count
  }

  fun togglePin(id: Int) {
    _state.update { st ->
      st.copy(tabs = st.tabs.map { if (it.id == id) it.copy(pinned = !it.pinned) else it })
    }
  }

  fun toggleMute(id: Int) {
    val nowMuted = !(_state.value.tabs.firstOrNull { it.id == id }?.muted ?: false)
    _state.update { st ->
      st.copy(tabs = st.tabs.map { if (it.id == id) it.copy(muted = nowMuted) else it })
    }
    webViews[id]?.evaluateJavascript(
      "(function(){var m=$nowMuted;window.__siftMuted=m;document.querySelectorAll('video,audio').forEach(function(e){e.muted=m;});})();",
      null,
    )
  }

  fun closeTab(id: Int) {
    destroyWebView(id)
    _state.update { st ->
      val remaining = st.tabs.filterNot { it.id == id }
      if (remaining.isEmpty()) {
        val fresh = BrowserTab(id = nextId++)
        st.copy(tabs = listOf(fresh), activeTabId = fresh.id)
      } else {
        val nextActive = if (st.activeTabId == id) remaining.last().id else st.activeTabId
        st.copy(tabs = remaining, activeTabId = nextActive)
      }
    }
  }

  fun closeOtherTabs(keepId: Int) {
    val toClose = _state.value.tabs.filter { it.id != keepId && !it.pinned }.map { it.id }
    toClose.forEach { destroyWebView(it) }
    _state.update { st ->
      val kept = st.tabs.filter { it.id == keepId || it.pinned }
      st.copy(tabs = kept, activeTabId = keepId)
    }
  }

  fun closeDuplicateTabs() {
    val seen = HashSet<String>()
    val kept = mutableListOf<BrowserTab>()
    var removed = 0
    for (t in _state.value.tabs) {
      if (t.url.isNotBlank() && !t.pinned && !seen.add(t.url)) {
        destroyWebView(t.id)
        removed++
      } else {
        kept.add(t)
      }
    }
    _state.update { st ->
      val active = if (kept.any { it.id == st.activeTabId }) st.activeTabId else kept.first().id
      st.copy(tabs = kept, activeTabId = active)
    }
    showToast(tr("Closed $removed duplicate tab(s)", "تم إغلاق $removed تبويب(ات) مكررة"))
  }

  fun navigate(rawInput: String) {
    val st = _state.value
    val tab = st.activeTab ?: return
    val normalized = UrlNormalizer.normalize(rawInput, st.settings.searchEngine, st.settings.httpsOnly)
    if (normalized == null) {
      if (UrlNormalizer.isBlockedScheme(rawInput)) {
        showToast(tr("Blocked unsafe URL scheme", "تم حظر رابط غير آمن"))
      }
      return
    }
    val finalUrl = if (st.settings.stripTracking) UrlNormalizer.stripTrackingParams(normalized) else normalized
    _state.update { s ->
      s.copy(
        tabs = s.tabs.map { if (it.id == tab.id) it.copy(url = finalUrl, sleeping = false, blockedCount = 0) else it },
      )
    }
    webViews[tab.id]?.loadUrl(finalUrl)
  }

  fun goBack() {
    webViews[_state.value.activeTabId]?.goBack()
  }

  fun goForward() {
    webViews[_state.value.activeTabId]?.goForward()
  }

  fun reload() {
    webViews[_state.value.activeTabId]?.reload()
  }

  fun onPageMeta(tabId: Int, url: String, title: String, canBack: Boolean, canFwd: Boolean, progress: Int) {
    _state.update { st ->
      st.copy(
        tabs = st.tabs.map {
          if (it.id == tabId) {
            it.copy(
              url = url.ifBlank { it.url },
              title = title.ifBlank { UrlNormalizer.extractHost(url).ifBlank { it.title } },
              canGoBack = canBack,
              canGoForward = canFwd,
              progress = progress,
            )
          } else {
            it
          }
        },
      )
    }
  }

  fun recordHistory(tabId: Int, url: String, title: String) {
    val tab = _state.value.tabs.firstOrNull { it.id == tabId } ?: return
    if (tab.isPrivate || url.isBlank() || !url.startsWith("http")) return
    val existing = _state.value.history
    if (existing.firstOrNull()?.url == url) return
    val updated = (listOf(SavedLink(title.ifBlank { url }, url)) + existing.filterNot { it.url == url }).take(500)
    store.saveLinks("history", updated)
    _state.update { it.copy(history = updated) }
  }

  fun clearHistory() {
    store.saveLinks("history", emptyList())
    _state.update { it.copy(history = emptyList()) }
    showToast(tr("History cleared", "تم مسح السجل"))
  }

  fun toggleBookmarkCurrent() {
    val tab = _state.value.activeTab ?: return
    if (tab.url.isBlank()) return
    val exists = _state.value.bookmarks.any { it.url == tab.url }
    val updated = if (exists) {
      _state.value.bookmarks.filterNot { it.url == tab.url }
    } else {
      listOf(SavedLink(tab.title.ifBlank { tab.url }, tab.url)) + _state.value.bookmarks
    }
    store.saveLinks("bookmarks", updated)
    _state.update { it.copy(bookmarks = updated) }
    showToast(
      if (exists) tr("Removed bookmark", "تمت إزالة الإشارة المرجعية")
      else tr("Bookmarked!", "تمت الإضافة للمفضلة"),
    )
  }

  fun removeBookmark(url: String) {
    val updated = _state.value.bookmarks.filterNot { it.url == url }
    store.saveLinks("bookmarks", updated)
    _state.update { it.copy(bookmarks = updated) }
  }

  fun addReadingListCurrent() {
    val tab = _state.value.activeTab ?: return
    if (tab.url.isBlank()) return
    if (_state.value.readingList.any { it.url == tab.url }) {
      showToast(tr("Already in Reading List", "موجود في قائمة القراءة"))
      return
    }
    val updated = listOf(SavedLink(tab.title.ifBlank { tab.url }, tab.url)) + _state.value.readingList
    store.saveLinks("reading_list", updated)
    _state.update { it.copy(readingList = updated) }
    showToast(tr("Added to Reading List", "تمت الإضافة لقائمة القراءة"))
  }

  fun removeReadingList(url: String) {
    val updated = _state.value.readingList.filterNot { it.url == url }
    store.saveLinks("reading_list", updated)
    _state.update { it.copy(readingList = updated) }
  }

  fun incrementBlocked(tabId: Int) {
    _state.update { st ->
      st.copy(tabs = st.tabs.map { if (it.id == tabId) it.copy(blockedCount = it.blockedCount + 1) else it })
    }
  }

  fun toggleAdblockForCurrentSite() {
    val host = UrlNormalizer.extractHost(_state.value.activeTab?.url)
    if (host.isEmpty()) return
    val wl = _state.value.settings.adblockWhitelist.toMutableSet()
    val whitelisted = if (wl.contains(host)) {
      wl.remove(host); false
    } else {
      wl.add(host); true
    }
    updateSettings(_state.value.settings.copy(adblockWhitelist = wl))
    reload()
    showToast(
      if (whitelisted) tr("Adblock paused on $host", "تم إيقاف الحظر على $host")
      else tr("Adblock enabled on $host", "تم تفعيل الحظر على $host"),
    )
  }

  fun updateSettings(newSettings: BrowserSettings) {
    store.saveSettings(newSettings)
    _state.update { it.copy(settings = newSettings) }
  }

  fun handlePermissionRequest(origin: String, kind: String, onAllow: () -> Unit, onDeny: () -> Unit) {
    val saved = _state.value.permissions.firstOrNull {
      it.origin.equals(origin, ignoreCase = true) && it.kind == kind
    }
    if (saved != null) {
      if (saved.allow) onAllow() else onDeny()
      return
    }
    _state.update { it.copy(pendingPermission = PendingPermission(origin, kind, onAllow, onDeny)) }
  }

  fun resolvePendingPermission(allow: Boolean) {
    val p = _state.value.pendingPermission ?: return
    if (allow) p.onAllow() else p.onDeny()
    val updated = (_state.value.permissions.filterNot {
      it.origin.equals(p.origin, ignoreCase = true) && it.kind == p.kind
    } + SitePermission(p.origin, p.kind, allow)).takeLast(300)
    store.savePermissions(updated)
    _state.update { it.copy(permissions = updated, pendingPermission = null) }
  }

  fun requestDownloadConfirm(
    fileName: String,
    site: String,
    onConfirm: () -> Unit,
    onCancel: () -> Unit = {},
  ) {
    _state.update { it.copy(pendingDownload = PendingDownload(fileName, site, onConfirm, onCancel)) }
  }

  fun resolvePendingDownload(allow: Boolean) {
    val d = _state.value.pendingDownload ?: return
    _state.update { it.copy(pendingDownload = null) }
    if (allow) d.onConfirm() else d.onCancel()
  }

  fun revokePermission(origin: String, kind: String) {
    val updated = _state.value.permissions.filterNot { it.origin == origin && it.kind == kind }
    store.savePermissions(updated)
    _state.update { it.copy(permissions = updated) }
  }

  fun clearAllPermissions() {
    store.savePermissions(emptyList())
    _state.update { it.copy(permissions = emptyList()) }
  }

  fun clearSiteData(origin: String) {
    try {
      WebStorage.getInstance().deleteOrigin(origin)
      CookieManager.getInstance().flush()
      webViews.values.forEach { wv ->
        val curOrigin = UrlNormalizer.extractOrigin(wv.url)
        if (curOrigin.equals(origin, ignoreCase = true)) {
          wv.evaluateJavascript(
            "(function(){try{localStorage.clear();sessionStorage.clear();if(window.caches){caches.keys().then(ks=>ks.forEach(k=>caches.delete(k)));}document.cookie.split(';').forEach(c=>{var n=c.split('=')[0].trim();if(n)document.cookie=n+'=;expires=Thu, 01 Jan 1970 00:00:00 GMT;path=/';});}catch(_){}})();",
            null,
          )
        }
      }
      showToast(tr("Cleared site data for $origin", "تم مسح بيانات $origin"))
    } catch (_: Exception) {
      showToast(tr("Failed to clear site data", "تعذر مسح بيانات الموقع"))
    }
  }

  fun destroyWebView(id: Int) {
    webViews.remove(id)?.let { wv ->
      try {
        wv.stopLoading()
        wv.loadUrl("about:blank")
        wv.clearHistory()
        wv.removeAllViews()
        wv.destroy()
      } catch (_: Exception) {
      }
    }
  }

  override fun onCleared() {
    super.onCleared()
    webViews.keys.toList().forEach { destroyWebView(it) }
  }
}

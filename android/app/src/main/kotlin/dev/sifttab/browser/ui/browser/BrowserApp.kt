package dev.sifttab.browser.ui.browser

import android.annotation.SuppressLint
import android.app.DownloadManager
import android.content.Context
import android.graphics.Bitmap
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.view.View
import android.webkit.CookieManager
import android.webkit.GeolocationPermissions
import android.webkit.PermissionRequest
import android.webkit.URLUtil
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusable
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import dev.sifttab.browser.core.WallpaperHelper
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import dev.sifttab.browser.core.AdBlocker
import dev.sifttab.browser.core.UrlNormalizer
import java.io.ByteArrayInputStream

private const val PAGE_INIT_JS = """
(function(){
  if(!window.__siftRafWrapped && typeof window.requestAnimationFrame==='function'){
    window.__siftRafWrapped=true;
    var orig=window.requestAnimationFrame.bind(window);
    window.requestAnimationFrame=function(cb){
      if(window.__siftBg===true){return setTimeout(function(){cb(performance.now());},250);}
      return orig(cb);
    };
  }
  var host=(location.hostname||'').toLowerCase();
  if((host==='youtube.com'||host.endsWith('.youtube.com'))&&!document.getElementById('sift-yt-ram')){
    var st=document.createElement('style');
    st.id='sift-yt-ram';
    st.textContent='ytd-masthead,tp-yt-app-drawer,ytd-miniplayer,.ytp-popup{backdrop-filter:none!important;-webkit-backdrop-filter:none!important;}';
    (document.head||document.documentElement).appendChild(st);
  }
})();
"""

@Composable
fun BrowserApp(vm: BrowserViewModel) {
  val state by vm.state.collectAsState()
  val context = LocalContext.current
  val focus = LocalFocusManager.current
  val activeTab = state.activeTab
  val ar = state.settings.arabicUi
  val dir = if (ar) LayoutDirection.Rtl else LayoutDirection.Ltr

  var addressText by remember(activeTab?.id) { mutableStateOf(activeTab?.url ?: "") }
  var fullscreenView by remember { mutableStateOf<View?>(null) }
  var fullscreenCallback by remember { mutableStateOf<WebChromeClient.CustomViewCallback?>(null) }
  LaunchedEffect(activeTab?.url) {
    addressText = activeTab?.url ?: ""
  }

  LaunchedEffect(state.toastMessage) {
    val msg = state.toastMessage ?: return@LaunchedEffect
    Toast.makeText(context, msg, Toast.LENGTH_SHORT).show()
    vm.clearToast()
  }

  BackHandler(enabled = fullscreenView != null || state.sheet != ActiveSheet.NONE || state.findBarOpen || (activeTab?.canGoBack == true)) {
    when {
      fullscreenView != null -> {
        fullscreenCallback?.onCustomViewHidden()
        fullscreenView = null
        fullscreenCallback = null
      }
      state.sheet != ActiveSheet.NONE -> vm.closeSheet()
      state.findBarOpen -> vm.toggleFindBar(false)
      activeTab?.canGoBack == true -> vm.goBack()
    }
  }

  CompositionLocalProvider(LocalLayoutDirection provides dir) {
    Column(
      modifier = Modifier
        .fillMaxSize()
        .background(MaterialTheme.colorScheme.background)
        .statusBarsPadding()
        .navigationBarsPadding(),
    ) {
      // Top Address Bar
      Surface(color = MaterialTheme.colorScheme.surface, tonalElevation = 2.dp) {
        Row(
          modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 8.dp, vertical = 6.dp),
          verticalAlignment = Alignment.CenterVertically,
          horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
          val isHttps = activeTab?.url?.startsWith("https://", ignoreCase = true) == true
          val secTint = when {
            activeTab?.isPrivate == true -> MaterialTheme.colorScheme.primary
            isHttps -> MaterialTheme.colorScheme.primary
            activeTab?.url.isNullOrBlank() -> MaterialTheme.colorScheme.onSurfaceVariant
            else -> MaterialTheme.colorScheme.error
          }
          Box(modifier = Modifier.padding(start = 4.dp)) {
            SiftLockIcon(tint = secTint, size = 15.dp)
          }

          Box(
            modifier = Modifier
              .weight(1f)
              .clip(RoundedCornerShape(10.dp))
              .background(MaterialTheme.colorScheme.surfaceVariant)
              .padding(horizontal = 10.dp, vertical = 8.dp),
          ) {
            if (addressText.isEmpty()) {
              Text(
                text = if (ar) "ابحث أو أدخل رابط الموقع" else "Search or enter URL",
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                fontSize = 13.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
              )
            }
            BasicTextField(
              value = addressText,
              onValueChange = { addressText = it },
              singleLine = true,
              textStyle = TextStyle(color = MaterialTheme.colorScheme.onSurface, fontSize = 13.sp),
              cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
              keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go),
              keyboardActions = KeyboardActions(onGo = {
                focus.clearFocus()
                vm.navigate(addressText)
              }),
              modifier = Modifier.fillMaxWidth(),
            )
          }

          // YouTube Lite Player Chip (massive RAM drop on Watch/Shorts URLs)
          val ytVideoId = remember(activeTab?.url) { UrlNormalizer.extractYouTubeVideoId(activeTab?.url) }
          if (ytVideoId != null) {
            Surface(
              color = MaterialTheme.colorScheme.primary.copy(alpha = 0.16f),
              shape = RoundedCornerShape(8.dp),
              modifier = Modifier
                .tvFocusRing(RoundedCornerShape(8.dp), MaterialTheme.colorScheme.primary)
                .clickable { vm.navigate("https://www.youtube-nocookie.com/embed/$ytVideoId?autoplay=1") },
            ) {
              Text(
                text = "Lite",
                fontSize = 11.sp,
                fontWeight = FontWeight.Bold,
                color = MaterialTheme.colorScheme.primary,
                modifier = Modifier.padding(horizontal = 7.dp, vertical = 6.dp),
              )
            }
          }

          // Live Adblock Shield Pill
          Surface(
            color = MaterialTheme.colorScheme.surfaceVariant,
            shape = RoundedCornerShape(8.dp),
            modifier = Modifier.clickable { vm.toggleAdblockForCurrentSite() },
          ) {
            val shieldTint = if (state.settings.adblockEnabled) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant
            Row(
              modifier = Modifier.padding(horizontal = 7.dp, vertical = 6.dp),
              verticalAlignment = Alignment.CenterVertically,
              horizontalArrangement = Arrangement.spacedBy(3.dp),
            ) {
              SiftShieldIcon(tint = shieldTint, size = 13.dp)
              Text(
                text = if (state.settings.adblockEnabled) "${activeTab?.blockedCount ?: 0}" else "Off",
                fontSize = 11.sp,
                fontWeight = FontWeight.SemiBold,
                color = shieldTint,
              )
            }
          }

          // Overflow Menu
          Box(
            modifier = Modifier
              .clip(RoundedCornerShape(8.dp))
              .clickable { vm.openSheet(ActiveSheet.MENU) }
              .padding(horizontal = 6.dp, vertical = 6.dp),
          ) {
            SiftMenuIcon(tint = MaterialTheme.colorScheme.onSurface, size = 20.dp)
          }
        }
      }

      if (activeTab != null && activeTab.progress in 1..99) {
        LinearProgressIndicator(
          progress = { activeTab.progress / 100f },
          modifier = Modifier.fillMaxWidth().height(2.dp),
          color = MaterialTheme.colorScheme.primary,
        )
      }

      // Inline Find Bar
      if (state.findBarOpen) {
        Surface(color = MaterialTheme.colorScheme.surface) {
          Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
          ) {
            Box(
              modifier = Modifier
                .weight(1f)
                .clip(RoundedCornerShape(8.dp))
                .background(MaterialTheme.colorScheme.surfaceVariant)
                .padding(horizontal = 10.dp, vertical = 6.dp),
            ) {
              BasicTextField(
                value = state.findQuery,
                onValueChange = { vm.updateFindQuery(it) },
                singleLine = true,
                textStyle = TextStyle(color = MaterialTheme.colorScheme.onSurface, fontSize = 13.sp),
                cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                modifier = Modifier.fillMaxWidth(),
              )
            }
            TextButton(onClick = { vm.findNext(false) }) { Text("↑") }
            TextButton(onClick = { vm.findNext(true) }) { Text("↓") }
            TextButton(onClick = { vm.toggleFindBar(false) }) { Text("✕") }
          }
        }
      }

      // In-App Update Banner (GitHub Releases)
      state.availableUpdate?.let { upd ->
        Surface(color = MaterialTheme.colorScheme.surfaceVariant) {
          Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
          ) {
            Text(
              text = if (ar) {
                "يتوفر تحديث v${upd.version}" + (if (upd.sha256 != null) " (SHA-256 ✓)" else "")
              } else {
                "Update v${upd.version} available" + (if (upd.sha256 != null) " (SHA-256 ✓)" else "")
              },
              fontSize = 12.sp,
              fontWeight = FontWeight.SemiBold,
              color = MaterialTheme.colorScheme.primary,
              modifier = Modifier.weight(1f),
            )
            TextButton(onClick = { vm.dismissUpdate(skipVersion = true) }) {
              Text(if (ar) "تخطي" else "Skip", fontSize = 11.sp)
            }
            Button(
              onClick = {
                vm.navigate(upd.downloadUrl)
                vm.dismissUpdate(skipVersion = false)
              },
              colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.primary),
            ) {
              Text(if (ar) "تحميل" else "Download", fontSize = 11.sp)
            }
          }
        }
      }

      // Download Confirmation Dialog (File Name + Source Site)
      state.pendingDownload?.let { dl ->
        AlertDialog(
          onDismissRequest = { vm.resolvePendingDownload(false) },
          title = {
            Text(if (ar) "تأكيد التنزيل" else "Download file?", fontWeight = FontWeight.Bold)
          },
          text = {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
              Text(
                dl.fileName,
                fontWeight = FontWeight.SemiBold,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
              )
              Text(
                dl.site,
                fontSize = 12.sp,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
              )
            }
          },
          confirmButton = {
            Button(
              onClick = { vm.resolvePendingDownload(true) },
              colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.primary),
            ) {
              Text(if (ar) "تنزيل" else "Download")
            }
          },
          dismissButton = {
            OutlinedButton(onClick = { vm.resolvePendingDownload(false) }) {
              Text(if (ar) "إلغاء" else "Cancel")
            }
          },
        )
      }

      // Site Permission Prompt Bar
      state.pendingPermission?.let { perm ->
        Surface(color = MaterialTheme.colorScheme.surfaceVariant) {
          Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
          ) {
            Text(
              text = if (ar) "${perm.origin} يطلب إذن ${perm.kind}" else "${perm.origin} requests ${perm.kind}",
              fontSize = 12.sp,
              modifier = Modifier.weight(1f),
              maxLines = 2,
              overflow = TextOverflow.Ellipsis,
            )
            OutlinedButton(onClick = { vm.resolvePendingPermission(false) }) {
              Text(if (ar) "رفض" else "Deny", fontSize = 12.sp)
            }
            Button(
              onClick = { vm.resolvePendingPermission(true) },
              colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.primary),
            ) {
              Text(if (ar) "سماح" else "Allow", fontSize = 12.sp)
            }
          }
        }
      }

      // Main Content Area
      Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
        if (activeTab == null || activeTab.url.isBlank()) {
          StartPage(
            isPrivate = activeTab?.isPrivate == true,
            ar = ar,
            hasCustomBg = state.settings.hasCustomBg,
            onOpenUrl = { vm.navigate(it) },
            onOpenPasswords = { vm.openSheet(ActiveSheet.PASSWORDS) },
            onOpenBookmarks = { vm.openSheet(ActiveSheet.BOOKMARKS) },
          )
        } else {
          TabWebViewHost(
            tab = activeTab,
            vm = vm,
            context = context,
            onEnterFullscreen = { view, cb ->
              fullscreenView = view
              fullscreenCallback = cb
            },
            onExitFullscreen = {
              fullscreenView = null
              fullscreenCallback = null
            },
            modifier = Modifier.fillMaxSize(),
          )
        }
      }

      // Bottom Mobile Toolbar
      Surface(color = MaterialTheme.colorScheme.surface, tonalElevation = 4.dp) {
        val isBookmarked = activeTab?.url?.isNotBlank() == true && state.bookmarks.any { it.url == activeTab.url }
        val activeTint = MaterialTheme.colorScheme.onSurface
        val disabledTint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.35f)
        Row(
          modifier = Modifier.fillMaxWidth().padding(horizontal = 6.dp, vertical = 6.dp),
          horizontalArrangement = Arrangement.SpaceAround,
          verticalAlignment = Alignment.CenterVertically,
        ) {
          ToolbarIconBox(enabled = activeTab?.canGoBack == true, onClick = { vm.goBack() }) {
            SiftBackIcon(tint = if (activeTab?.canGoBack == true) activeTint else disabledTint)
          }
          ToolbarIconBox(enabled = activeTab?.canGoForward == true, onClick = { vm.goForward() }) {
            SiftForwardIcon(tint = if (activeTab?.canGoForward == true) activeTint else disabledTint)
          }
          ToolbarIconBox(enabled = !activeTab?.url.isNullOrBlank(), onClick = { vm.reload() }) {
            SiftReloadIcon(tint = if (!activeTab?.url.isNullOrBlank()) activeTint else disabledTint)
          }
          ToolbarIconBox(enabled = !activeTab?.url.isNullOrBlank(), onClick = { vm.toggleBookmarkCurrent() }) {
            SiftStarIcon(
              tint = if (isBookmarked) MaterialTheme.colorScheme.primary else if (!activeTab?.url.isNullOrBlank()) activeTint else disabledTint,
              filled = isBookmarked,
            )
          }
          ToolbarIconBox(enabled = true, onClick = { vm.openSheet(ActiveSheet.PASSWORDS) }) {
            SiftKeyIcon(tint = activeTint)
          }
          Surface(
            shape = RoundedCornerShape(7.dp),
            color = MaterialTheme.colorScheme.surfaceVariant,
            modifier = Modifier.clickable { vm.openSheet(ActiveSheet.TABS) },
          ) {
            Text(
              text = state.tabs.size.toString(),
              fontSize = 12.sp,
              fontWeight = FontWeight.Bold,
              color = MaterialTheme.colorScheme.onSurface,
              modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
            )
          }
        }
      }
    }

    // Fullscreen Video Overlay
    fullscreenView?.let { customView ->
      Box(modifier = Modifier.fillMaxSize().background(androidx.compose.ui.graphics.Color.Black)) {
        AndroidView(factory = { customView }, modifier = Modifier.fillMaxSize())
      }
    }

    // Modal Sheets
    BrowserSheets(vm = vm, state = state)
  }
}

@Composable
private fun Modifier.tvFocusRing(shape: RoundedCornerShape, color: Color): Modifier {
  var focused by remember { mutableStateOf(false) }
  return this
    .onFocusChanged { focused = it.isFocused }
    .focusable()
    .then(if (focused) Modifier.border(2.dp, color, shape) else Modifier)
}

@Composable
private fun ToolbarIconBox(enabled: Boolean, onClick: () -> Unit, content: @Composable () -> Unit) {
  Box(
    modifier = Modifier
      .clip(RoundedCornerShape(8.dp))
      .tvFocusRing(RoundedCornerShape(8.dp), MaterialTheme.colorScheme.primary)
      .clickable(enabled = enabled, onClick = onClick)
      .padding(horizontal = 12.dp, vertical = 8.dp),
    contentAlignment = Alignment.Center,
  ) {
    content()
  }
}

@Composable
private fun StartPage(
  isPrivate: Boolean,
  ar: Boolean,
  hasCustomBg: Boolean,
  onOpenUrl: (String) -> Unit,
  onOpenPasswords: () -> Unit,
  onOpenBookmarks: () -> Unit,
) {
  val context = LocalContext.current
  val bgBitmap = remember(hasCustomBg) {
    if (hasCustomBg) WallpaperHelper.loadWallpaper(context)?.asImageBitmap() else null
  }
  Box(modifier = Modifier.fillMaxSize()) {
    if (bgBitmap != null) {
      Image(
        bitmap = bgBitmap,
        contentDescription = null,
        contentScale = ContentScale.Crop,
        modifier = Modifier.fillMaxSize(),
      )
      Box(modifier = Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.42f)))
    }
    Column(
      modifier = Modifier.fillMaxSize().padding(24.dp),
      horizontalAlignment = Alignment.CenterHorizontally,
      verticalArrangement = Arrangement.Center,
    ) {
      Text(
        text = if (isPrivate) "SiftTab Private" else "SiftTab",
        fontSize = 30.sp,
        fontWeight = FontWeight.Bold,
        color = MaterialTheme.colorScheme.primary,
      )
      Spacer(Modifier.height(6.dp))
      Text(
        text = if (isPrivate) {
          if (ar) "لا يُحفظ السجل في هذا التبويب" else "History is not saved in this tab"
        } else {
          if (ar) "متصفح خفيف وسريع مع تنويم تلقائي للتبويبات" else "Lightweight browser with tab sleeping & adblock"
        },
        fontSize = 13.sp,
        color = if (bgBitmap != null) Color.White.copy(alpha = 0.88f) else MaterialTheme.colorScheme.onSurfaceVariant,
      )
      Spacer(Modifier.height(22.dp))
      Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        QuickChip("DuckDuckGo") { onOpenUrl("https://duckduckgo.com") }
        QuickChip("YouTube") { onOpenUrl("https://www.youtube.com") }
        QuickChip("GitHub") { onOpenUrl("https://github.com") }
      }
      Spacer(Modifier.height(10.dp))
      Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        QuickChip(if (ar) "كلمات المرور" else "Passwords", onOpenPasswords)
        QuickChip(if (ar) "المفضلة" else "Bookmarks", onOpenBookmarks)
      }
    }
  }
}

@Composable
private fun QuickChip(label: String, onClick: () -> Unit) {
  Surface(
    color = MaterialTheme.colorScheme.surface,
    shape = RoundedCornerShape(10.dp),
    tonalElevation = 2.dp,
    modifier = Modifier.clickable(onClick = onClick),
  ) {
    Text(
      text = label,
      fontSize = 13.sp,
      fontWeight = FontWeight.Medium,
      color = MaterialTheme.colorScheme.onSurface,
      modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
    )
  }
}

@SuppressLint("SetJavaScriptEnabled")
@Composable
private fun TabWebViewHost(
  tab: BrowserTab,
  vm: BrowserViewModel,
  context: Context,
  onEnterFullscreen: (View, WebChromeClient.CustomViewCallback?) -> Unit,
  onExitFullscreen: () -> Unit,
  modifier: Modifier = Modifier,
) {
  val state by vm.state.collectAsState()
  AndroidView(
    modifier = modifier,
    factory = { ctx ->
      vm.webViews[tab.id] ?: WebView(ctx).apply {
        settings.apply {
          javaScriptEnabled = true
          domStorageEnabled = !tab.isPrivate
          loadWithOverviewMode = true
          useWideViewPort = true
          builtInZoomControls = true
          displayZoomControls = false
          setSupportZoom(true)
          cacheMode = if (tab.isPrivate) WebSettings.LOAD_NO_CACHE else WebSettings.LOAD_DEFAULT
          mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
          if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            safeBrowsingEnabled = true
          }
          if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            isAlgorithmicDarkeningAllowed = state.settings.darkWebsites
          }
        }
        CookieManager.getInstance().setAcceptThirdPartyCookies(this, false)

        webViewClient = object : WebViewClient() {
          override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
            val reqUrl = request?.url?.toString() ?: return false
            if (UrlNormalizer.isBlockedScheme(reqUrl)) {
              vm.showToast(vm.tr("Blocked unsafe URL scheme", "تم حظر رابط غير آمن"))
              return true
            }
            if (!(reqUrl.startsWith("http://", true) || reqUrl.startsWith("https://", true))) {
              return true
            }
            // Block forced cross-site ad/popunder redirects (e.g. free movie streaming sites).
            val curState = vm.state.value
            val pageHost = UrlNormalizer.extractHost(curState.activeTab?.url)
            if (AdBlocker.shouldBlock(reqUrl, pageHost, curState.settings.adblockEnabled, curState.settings.adblockWhitelist)) {
              vm.incrementBlocked(tab.id)
              vm.showToast(vm.tr("Blocked ad redirect", "تم حظر تحويل إعلاني"))
              return true
            }
            return false
          }

          override fun shouldInterceptRequest(view: WebView?, request: WebResourceRequest?): WebResourceResponse? {
            val reqUrl = request?.url?.toString() ?: return null
            val curState = vm.state.value
            val pageHost = UrlNormalizer.extractHost(curState.activeTab?.url)
            if (AdBlocker.shouldBlock(reqUrl, pageHost, curState.settings.adblockEnabled, curState.settings.adblockWhitelist)) {
              vm.incrementBlocked(tab.id)
              return WebResourceResponse("text/plain", "utf-8", ByteArrayInputStream(ByteArray(0)))
            }
            return super.shouldInterceptRequest(view, request)
          }

          override fun onPageStarted(view: WebView?, url: String?, favicon: Bitmap?) {
            val u = url ?: return
            vm.onPageMeta(tab.id, u, view?.title ?: "", view?.canGoBack() == true, view?.canGoForward() == true, 15)
          }

          override fun onPageFinished(view: WebView?, url: String?) {
            val u = url ?: return
            val title = view?.title ?: u
            vm.onPageMeta(tab.id, u, title, view?.canGoBack() == true, view?.canGoForward() == true, 100)
            vm.recordHistory(tab.id, u, title)
            view?.evaluateJavascript(PAGE_INIT_JS, null)
            if (tab.scrollY > 0) {
              view?.postDelayed({ view.scrollTo(0, tab.scrollY) }, 180)
            }
          }
        }

        webChromeClient = object : WebChromeClient() {
          override fun onProgressChanged(view: WebView?, newProgress: Int) {
            vm.onPageMeta(tab.id, view?.url ?: tab.url, view?.title ?: tab.title, view?.canGoBack() == true, view?.canGoForward() == true, newProgress)
          }

          override fun onShowCustomView(view: View?, callback: CustomViewCallback?) {
            if (view != null) onEnterFullscreen(view, callback)
          }

          override fun onHideCustomView() {
            onExitFullscreen()
          }

          override fun onGeolocationPermissionsShowPrompt(origin: String?, callback: GeolocationPermissions.Callback?) {
            val o = origin ?: return
            vm.handlePermissionRequest(
              origin = o,
              kind = "location",
              onAllow = { callback?.invoke(o, true, false) },
              onDeny = { callback?.invoke(o, false, false) },
            )
          }

          override fun onPermissionRequest(request: PermissionRequest?) {
            val req = request ?: return
            val o = UrlNormalizer.extractOrigin(req.origin?.toString())
            val kind = req.resources.joinToString(",")
            vm.handlePermissionRequest(
              origin = o.ifBlank { req.origin?.toString() ?: "site" },
              kind = kind,
              onAllow = { req.grant(req.resources) },
              onDeny = { req.deny() },
            )
          }
        }

        setDownloadListener { dlUrl, userAgent, contentDisposition, mimeType, _ ->
          if (!dlUrl.startsWith("http://", true) && !dlUrl.startsWith("https://", true)) {
            vm.showToast(vm.tr("Blocked unsafe download URL", "تم حظر رابط تنزيل غير آمن"))
            return@setDownloadListener
          }
          val fileName = URLUtil.guessFileName(dlUrl, contentDisposition, mimeType)
          val siteHost = try {
            Uri.parse(dlUrl).host ?: dlUrl
          } catch (_: Exception) {
            dlUrl
          }
          val dangerous = Regex("\\.(exe|bat|cmd|scr|apk|js|vbs|ps1)$", RegexOption.IGNORE_CASE).containsMatchIn(fileName)
          val displayName = if (dangerous) "⚠ $fileName" else fileName
          vm.requestDownloadConfirm(
            fileName = displayName,
            site = siteHost,
            onConfirm = {
              try {
                val req = DownloadManager.Request(Uri.parse(dlUrl))
                  .setTitle(fileName)
                  .setMimeType(mimeType)
                  .addRequestHeader("User-Agent", userAgent)
                  .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
                  .setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, fileName)
                val dm = context.getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager
                dm.enqueue(req)
                vm.showToast(vm.tr("Downloading $fileName", "جاري تنزيل $fileName"))
              } catch (_: Exception) {
                vm.showToast(vm.tr("Download failed", "فشل التنزيل"))
              }
            },
            onCancel = {
              vm.showToast(vm.tr("Download cancelled", "تم إلغاء التنزيل"))
            },
          )
        }

        vm.webViews[tab.id] = this
        if (tab.url.isNotBlank()) loadUrl(tab.url)
      }
    },
    update = { wv ->
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        wv.settings.isAlgorithmicDarkeningAllowed = state.settings.darkWebsites
      }
      if (state.settings.ramSaver) {
        wv.evaluateJavascript("window.__siftBg=false;", null)
      }
    },
  )
}

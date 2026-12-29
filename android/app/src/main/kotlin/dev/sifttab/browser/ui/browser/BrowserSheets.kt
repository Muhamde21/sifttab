package dev.sifttab.browser.ui.browser

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import dev.sifttab.browser.core.WallpaperHelper
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.sifttab.browser.core.PasswordCrypto
import dev.sifttab.browser.core.SavedLink
import dev.sifttab.browser.core.UrlNormalizer
import dev.sifttab.browser.core.VaultEntry
import javax.crypto.SecretKey
import kotlin.math.roundToInt

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BrowserSheets(vm: BrowserViewModel, state: BrowserUiState) {
  if (state.sheet == ActiveSheet.NONE) return
  val ar = state.settings.arabicUi
  ModalBottomSheet(
    onDismissRequest = { vm.closeSheet() },
    containerColor = MaterialTheme.colorScheme.surface,
  ) {
    when (state.sheet) {
      ActiveSheet.TABS -> TabsSheet(vm, state, ar)
      ActiveSheet.MENU -> MenuSheet(vm, state, ar)
      ActiveSheet.PASSWORDS -> PasswordsSheet(vm, ar)
      ActiveSheet.BOOKMARKS -> LinksSheet(
        title = if (ar) "المفضلة" else "Bookmarks",
        items = state.bookmarks,
        emptyText = if (ar) "لا توجد إشارات مرجعية" else "No bookmarks yet",
        ar = ar,
        onOpen = { vm.navigate(it); vm.closeSheet() },
        onDelete = { vm.removeBookmark(it) },
      )
      ActiveSheet.HISTORY -> LinksSheet(
        title = if (ar) "السجل" else "History",
        items = state.history,
        emptyText = if (ar) "السجل فارغ" else "No history yet",
        ar = ar,
        onOpen = { vm.navigate(it); vm.closeSheet() },
        onClearAll = { vm.clearHistory() },
      )
      ActiveSheet.READING_LIST -> LinksSheet(
        title = if (ar) "قائمة القراءة" else "Reading List",
        items = state.readingList,
        emptyText = if (ar) "قائمة القراءة فارغة" else "Reading list is empty",
        ar = ar,
        onOpen = { vm.navigate(it); vm.closeSheet() },
        onDelete = { vm.removeReadingList(it) },
      )
      ActiveSheet.PERMISSIONS -> PermissionsSheet(vm, state, ar)
      ActiveSheet.SETTINGS -> SettingsSheet(vm, state, ar)
      ActiveSheet.NONE -> {}
    }
    Spacer(Modifier.height(20.dp))
  }
}

@Composable
private fun TabsSheet(vm: BrowserViewModel, state: BrowserUiState, ar: Boolean) {
  Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
    Text(
      text = if (ar) "التبويبات (${state.tabs.size})" else "Tabs (${state.tabs.size})",
      fontSize = 18.sp,
      fontWeight = FontWeight.Bold,
    )
    Spacer(Modifier.height(10.dp))
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
      Button(
        onClick = { vm.newTab() },
        colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.primary),
      ) { Text(if (ar) "+ تبويب" else "+ Tab", fontSize = 12.sp) }
      OutlinedButton(onClick = { vm.newTab(isPrivate = true) }) {
        Text(if (ar) "خاص" else "Private", fontSize = 12.sp)
      }
      OutlinedButton(onClick = { vm.sleepBackgroundTabs() }) {
        Text(if (ar) "تنويم الخلفية" else "Sleep Bg", fontSize = 12.sp)
      }
    }
    Spacer(Modifier.height(8.dp))
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
      TextButton(onClick = { vm.closeDuplicateTabs() }) {
        Text(if (ar) "إغلاق المكرر" else "Close Duplicates", fontSize = 12.sp)
      }
      TextButton(onClick = { state.activeTab?.id?.let { vm.closeOtherTabs(it) } }) {
        Text(if (ar) "إغلاق الأخرى" else "Close Others", fontSize = 12.sp)
      }
    }
    LazyColumn(modifier = Modifier.heightIn(max = 360.dp)) {
      items(state.tabs, key = { it.id }) { tab ->
        val isActive = tab.id == state.activeTabId
        Surface(
          color = if (isActive) MaterialTheme.colorScheme.surfaceVariant else MaterialTheme.colorScheme.surface,
          shape = RoundedCornerShape(10.dp),
          modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 3.dp)
            .clickable { vm.switchTab(tab.id) },
        ) {
          Row(
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
          ) {
            Column(modifier = Modifier.weight(1f)) {
              Text(
                text = (if (tab.isPrivate) "🕵 " else "") + (if (tab.pinned) "📌 " else "") + tab.title,
                fontSize = 13.sp,
                fontWeight = if (isActive) FontWeight.Bold else FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
              )
              Text(
                text = (if (tab.sleeping) (if (ar) "نائم · " else "Sleeping · ") else "") + tab.url.ifBlank { "New Tab" },
                fontSize = 11.sp,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
              )
            }
            TextButton(onClick = { vm.toggleMute(tab.id) }) { Text(if (tab.muted) "🔇" else "🔊", fontSize = 13.sp) }
            TextButton(onClick = { vm.togglePin(tab.id) }) { Text(if (tab.pinned) "📍" else "📌", fontSize = 13.sp) }
            TextButton(onClick = { vm.closeTab(tab.id) }) { Text("✕", fontSize = 14.sp) }
          }
        }
      }
    }
  }
}

@Composable
private fun MenuSheet(vm: BrowserViewModel, state: BrowserUiState, ar: Boolean) {
  Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
    Text("SiftTab", fontSize = 18.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary)
    Spacer(Modifier.height(8.dp))
    MenuRow(if (ar) "🔑 مولّد وخزنة كلمات المرور" else "🔑 Passwords & Generator") { vm.openSheet(ActiveSheet.PASSWORDS) }
    MenuRow(if (ar) "★ المفضلة (${state.bookmarks.size})" else "★ Bookmarks (${state.bookmarks.size})") { vm.openSheet(ActiveSheet.BOOKMARKS) }
    MenuRow(if (ar) "🕘 السجل" else "🕘 History") { vm.openSheet(ActiveSheet.HISTORY) }
    MenuRow(if (ar) "📖 قائمة القراءة" else "📖 Reading List") { vm.openSheet(ActiveSheet.READING_LIST) }
    MenuRow(if (ar) "➕ إضافة لقائمة القراءة" else "➕ Save to Reading List") { vm.addReadingListCurrent(); vm.closeSheet() }
    MenuRow(if (ar) "🔍 بحث في الصفحة" else "🔍 Find in Page") { vm.closeSheet(); vm.toggleFindBar(true) }
    MenuRow(if (ar) "🛡 الأذونات ومسح بيانات المواقع" else "🛡 Site Permissions & Clear Data") { vm.openSheet(ActiveSheet.PERMISSIONS) }
    MenuRow(if (ar) "💤 تحرير الرام (تنويم الخلفية)" else "💤 Free RAM (Sleep Background Tabs)") { vm.sleepBackgroundTabs(); vm.closeSheet() }
    MenuRow(if (ar) "⚙ الإعدادات" else "⚙ Settings") { vm.openSheet(ActiveSheet.SETTINGS) }
    HorizontalDivider(modifier = Modifier.padding(vertical = 6.dp))
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
      OutlinedButton(onClick = { vm.updateSettings(state.settings.copy(darkMode = !state.settings.darkMode)) }) {
        Text(if (state.settings.darkMode) (if (ar) "فاتح" else "Light") else (if (ar) "داكن" else "Dark"), fontSize = 12.sp)
      }
      OutlinedButton(onClick = { vm.updateSettings(state.settings.copy(arabicUi = !state.settings.arabicUi)) }) {
        Text(if (ar) "English" else "العربية", fontSize = 12.sp)
      }
    }
  }
}

@Composable
private fun MenuRow(title: String, onClick: () -> Unit) {
  Text(
    text = title,
    fontSize = 14.sp,
    modifier = Modifier
      .fillMaxWidth()
      .clickable(onClick = onClick)
      .padding(vertical = 11.dp, horizontal = 4.dp),
  )
}

@Composable
private fun PasswordsSheet(vm: BrowserViewModel, ar: Boolean) {
  val context = LocalContext.current
  var len by remember { mutableFloatStateOf(20f) }
  var useLower by remember { mutableStateOf(true) }
  var useUpper by remember { mutableStateOf(true) }
  var useDigits by remember { mutableStateOf(true) }
  var useSymbols by remember { mutableStateOf(true) }
  var dropAmb by remember { mutableStateOf(false) }
  var generated by remember {
    mutableStateOf(PasswordCrypto.generate(20, true, true, true, true, false))
  }

  fun regen() {
    generated = PasswordCrypto.generate(len.roundToInt(), useLower, useUpper, useDigits, useSymbols, dropAmb)
  }

  fun copy(txt: String) {
    val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
    cm.setPrimaryClip(ClipData.newPlainText("SiftTab", txt))
    vm.showToast(if (ar) "تم النسخ" else "Copied")
  }

  var master by remember { mutableStateOf("") }
  var vaultKey by remember { mutableStateOf<SecretKey?>(null) }
  var vaultSalt by remember { mutableStateOf<ByteArray?>(null) }
  var entries by remember { mutableStateOf<List<VaultEntry>>(emptyList()) }
  var vaultMsg by remember { mutableStateOf("") }
  var search by remember { mutableStateOf("") }
  var eSite by remember { mutableStateOf("") }
  var eUser by remember { mutableStateOf("") }
  var ePass by remember { mutableStateOf("") }
  var editIdx by remember { mutableIntStateOf(-1) }
  var revealedSite by remember { mutableStateOf<Int?>(null) }

  LazyColumn(
    modifier = Modifier.fillMaxWidth().heightIn(max = 560.dp).padding(horizontal = 16.dp),
    verticalArrangement = Arrangement.spacedBy(8.dp),
  ) {
    item {
      Text(if (ar) "مولّد وخزنة كلمات المرور" else "Password Generator & Vault", fontSize = 18.sp, fontWeight = FontWeight.Bold)
      Surface(color = MaterialTheme.colorScheme.surfaceVariant, shape = RoundedCornerShape(10.dp), modifier = Modifier.fillMaxWidth().padding(top = 8.dp)) {
        Column(modifier = Modifier.padding(12.dp)) {
          Text(generated.value, fontFamily = FontFamily.Monospace, fontSize = 14.sp, maxLines = 2)
          Spacer(Modifier.height(4.dp))
          Text("${generated.entropyBits} bits · CSPRNG", fontSize = 11.sp, color = MaterialTheme.colorScheme.primary)
          Spacer(Modifier.height(6.dp))
          Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = { regen() }, colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.primary)) {
              Text(if (ar) "توليد" else "Generate", fontSize = 12.sp)
            }
            OutlinedButton(onClick = { copy(generated.value) }) { Text(if (ar) "نسخ" else "Copy", fontSize = 12.sp) }
          }
          Text("${if (ar) "الطول" else "Length"}: ${len.roundToInt()}", fontSize = 12.sp, modifier = Modifier.padding(top = 6.dp))
          Slider(value = len, onValueChange = { len = it; regen() }, valueRange = 8f..64f)
          Row(verticalAlignment = Alignment.CenterVertically) {
            Checkbox(checked = useLower, onCheckedChange = { useLower = it; regen() }); Text("a-z", fontSize = 12.sp)
            Checkbox(checked = useUpper, onCheckedChange = { useUpper = it; regen() }); Text("A-Z", fontSize = 12.sp)
            Checkbox(checked = useDigits, onCheckedChange = { useDigits = it; regen() }); Text("0-9", fontSize = 12.sp)
            Checkbox(checked = useSymbols, onCheckedChange = { useSymbols = it; regen() }); Text("!@#", fontSize = 12.sp)
          }
          Row(verticalAlignment = Alignment.CenterVertically) {
            Checkbox(checked = dropAmb, onCheckedChange = { dropAmb = it; regen() })
            Text(if (ar) "استبعاد المتشابهة (0O1lI)" else "Exclude ambiguous (0O1lI)", fontSize = 12.sp)
          }
        }
      }
    }

    item {
      Spacer(Modifier.height(6.dp))
      Text(if (ar) "خزنة محلية مشفّرة (AES-256-GCM + PBKDF2-SHA256)" else "Encrypted Vault (AES-256-GCM + PBKDF2-SHA256)", fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
      if (vaultKey == null) {
        OutlinedTextField(
          value = master,
          onValueChange = { master = it },
          label = { Text(if (ar) "كلمة المرور الرئيسية" else "Master passphrase") },
          visualTransformation = PasswordVisualTransformation(),
          singleLine = true,
          modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
        )
        Spacer(Modifier.height(6.dp))
        Button(
          onClick = {
            if (master.length < 6) {
              vaultMsg = if (ar) "استخدم 6 أحرف على الأقل" else "Use at least 6 characters"
              return@Button
            }
            try {
              if (PasswordCrypto.hasVaultFile(vm.vaultFile)) {
                val (k, pair) = PasswordCrypto.unlockVault(vm.vaultFile, master)
                vaultKey = k; vaultSalt = pair.first; entries = pair.second
              } else {
                val salt = PasswordCrypto.newSalt()
                val k = PasswordCrypto.deriveKey(master, salt)
                PasswordCrypto.saveVault(vm.vaultFile, k, salt, emptyList())
                vaultKey = k; vaultSalt = salt; entries = emptyList()
              }
              master = ""
              vaultMsg = if (ar) "تم الفتح (${entries.size})" else "Unlocked (${entries.size})"
            } catch (_: Exception) {
              vaultMsg = if (ar) "كلمة المرور الرئيسية خاطئة" else "Wrong passphrase"
            }
          },
          colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.primary),
        ) { Text(if (ar) "فتح / إنشاء الخزنة" else "Unlock / Create") }
      } else {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
          OutlinedButton(onClick = {
            vaultKey = null; vaultSalt = null; entries = emptyList(); editIdx = -1; revealedSite = null
            vaultMsg = if (ar) "تم القفل ومسح المفتاح" else "Locked — key cleared"
          }) { Text(if (ar) "قفل" else "Lock", fontSize = 12.sp) }
        }
        OutlinedTextField(value = eSite, onValueChange = { eSite = it }, label = { Text(if (ar) "الموقع" else "Site") }, singleLine = true, modifier = Modifier.fillMaxWidth())
        OutlinedTextField(value = eUser, onValueChange = { eUser = it }, label = { Text(if (ar) "المستخدم" else "Username") }, singleLine = true, modifier = Modifier.fillMaxWidth())
        OutlinedTextField(
          value = ePass,
          onValueChange = { ePass = it },
          label = { Text(if (ar) "كلمة المرور (فارغ = المولّدة)" else "Password (blank = generated)") },
          visualTransformation = PasswordVisualTransformation(),
          singleLine = true,
          modifier = Modifier.fillMaxWidth(),
        )
        Button(
          onClick = {
            val s = eSite.trim()
            val p = ePass.ifBlank { generated.value }
            if (s.isEmpty() || p.isEmpty()) return@Button
            val k = vaultKey ?: return@Button
            val salt = vaultSalt ?: return@Button
            val updated = entries.toMutableList()
            if (editIdx in updated.indices) {
              updated[editIdx] = VaultEntry(s, eUser.trim(), p)
              editIdx = -1
            } else {
              updated.add(VaultEntry(s, eUser.trim(), p))
            }
            PasswordCrypto.saveVault(vm.vaultFile, k, salt, updated)
            entries = updated; eSite = ""; eUser = ""; ePass = ""
          },
          colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.primary),
        ) { Text(if (ar) "حفظ الإدخال" else "Save Entry", fontSize = 12.sp) }
        OutlinedTextField(value = search, onValueChange = { search = it }, label = { Text(if (ar) "بحث..." else "Search...") }, singleLine = true, modifier = Modifier.fillMaxWidth())
      }
      if (vaultMsg.isNotEmpty()) Text(vaultMsg, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }

    if (vaultKey != null) {
      val q = search.trim().lowercase()
      val filtered = entries.mapIndexed { idx, e -> idx to e }.filter { (_, e) ->
        q.isEmpty() || e.site.lowercase().contains(q) || e.username.lowercase().contains(q)
      }
      itemsIndexed(filtered) { _, (origIdx, e) ->
        Row(
          modifier = Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(8.dp)).padding(8.dp),
          verticalAlignment = Alignment.CenterVertically,
        ) {
          Column(modifier = Modifier.weight(1f)) {
            Text(e.site, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
            Text(e.username, fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(if (revealedSite == origIdx) e.password else "••••••••", fontSize = 11.sp, fontFamily = FontFamily.Monospace)
          }
          TextButton(onClick = { revealedSite = if (revealedSite == origIdx) null else origIdx }) { Text(if (revealedSite == origIdx) "🙈" else "👁") }
          TextButton(onClick = {
            editIdx = origIdx; eSite = e.site; eUser = e.username; ePass = e.password
          }) { Text("✏") }
          TextButton(onClick = { copy(e.password) }) { Text("📋") }
          TextButton(onClick = {
            val k = vaultKey ?: return@TextButton
            val salt = vaultSalt ?: return@TextButton
            val updated = entries.toMutableList().apply { removeAt(origIdx) }
            PasswordCrypto.saveVault(vm.vaultFile, k, salt, updated)
            entries = updated; editIdx = -1
          }) { Text("🗑") }
        }
      }
    }
  }
}

@Composable
private fun LinksSheet(
  title: String,
  items: List<SavedLink>,
  emptyText: String,
  ar: Boolean,
  onOpen: (String) -> Unit,
  onDelete: ((String) -> Unit)? = null,
  onClearAll: (() -> Unit)? = null,
) {
  Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
      Text(title, fontSize = 18.sp, fontWeight = FontWeight.Bold)
      if (onClearAll != null && items.isNotEmpty()) {
        TextButton(onClick = onClearAll) { Text(if (ar) "مسح الكل" else "Clear All", fontSize = 12.sp) }
      }
    }
    if (items.isEmpty()) {
      Text(emptyText, fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(vertical = 18.dp))
    } else {
      LazyColumn(modifier = Modifier.heightIn(max = 380.dp)) {
        items(items) { item ->
          Row(
            modifier = Modifier.fillMaxWidth().clickable { onOpen(item.url) }.padding(vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
          ) {
            Column(modifier = Modifier.weight(1f)) {
              Text(item.title.ifBlank { item.url }, fontSize = 13.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
              Text(item.url, fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            if (onDelete != null) {
              TextButton(onClick = { onDelete(item.url) }) { Text("✕") }
            }
          }
        }
      }
    }
  }
}

@Composable
private fun PermissionsSheet(vm: BrowserViewModel, state: BrowserUiState, ar: Boolean) {
  val activeOrigin = UrlNormalizer.extractOrigin(state.activeTab?.url)
  Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
    Text(if (ar) "أذونات المواقع وبياناتها" else "Site Permissions & Data", fontSize = 18.sp, fontWeight = FontWeight.Bold)
    Spacer(Modifier.height(8.dp))
    if (activeOrigin.isNotEmpty()) {
      OutlinedButton(onClick = { vm.clearSiteData(activeOrigin) }, modifier = Modifier.fillMaxWidth()) {
        Text(if (ar) "مسح بيانات $activeOrigin" else "Clear Data for $activeOrigin", fontSize = 12.sp)
      }
      Spacer(Modifier.height(8.dp))
    }
    if (state.permissions.isEmpty()) {
      Text(if (ar) "لا توجد أذونات محفوظة بعد" else "No saved site permissions yet.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
    } else {
      LazyColumn(modifier = Modifier.heightIn(max = 300.dp)) {
        items(state.permissions) { p ->
          Row(modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(modifier = Modifier.weight(1f)) {
              Text(p.origin, fontSize = 13.sp, fontWeight = FontWeight.Medium, maxLines = 1)
              Text("${p.kind} · ${if (p.allow) (if (ar) "مسموح" else "Allowed") else (if (ar) "محظور" else "Blocked")}", fontSize = 11.sp, color = if (p.allow) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.error)
            }
            TextButton(onClick = { vm.clearSiteData(p.origin) }) { Text(if (ar) "مسح" else "Clear", fontSize = 11.sp) }
            TextButton(onClick = { vm.revokePermission(p.origin, p.kind) }) { Text(if (ar) "إلغاء" else "Revoke", fontSize = 11.sp) }
          }
        }
      }
      TextButton(onClick = { vm.clearAllPermissions() }) { Text(if (ar) "مسح كل الأذونات" else "Clear All Permissions") }
    }
  }
}

@Composable
private fun SettingsSheet(vm: BrowserViewModel, state: BrowserUiState, ar: Boolean) {
  val context = LocalContext.current
  val s = state.settings
  val pickBg = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
    if (uri != null) {
      val accent = WallpaperHelper.saveAndExtractAccent(context, uri)
      if (accent != null) {
        vm.updateSettings(s.copy(hasCustomBg = true, accentColorHex = accent))
        vm.showToast(if (ar) "تم تطبيق الخلفية واللون تلقائياً" else "Wallpaper & accent color applied")
      }
    }
  }
  Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
    Text(if (ar) "الإعدادات" else "Settings", fontSize = 18.sp, fontWeight = FontWeight.Bold)
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
      Button(
        onClick = { pickBg.launch("image/*") },
        colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.primary),
      ) { Text(if (ar) "خلفية مخصصة" else "Pick Wallpaper", fontSize = 12.sp) }
      if (s.hasCustomBg) {
        OutlinedButton(onClick = {
          WallpaperHelper.clear(context)
          vm.updateSettings(s.copy(hasCustomBg = false, accentColorHex = ""))
          vm.showToast(if (ar) "تمت إعادة الألوان الافتراضية" else "Reset wallpaper & accent")
        }) { Text(if (ar) "إعادة" else "Reset", fontSize = 12.sp) }
      }
    }
    ToggleRow(if (ar) "مانع الإعلانات والتتبع" else "Ad & Tracker Blocker", s.adblockEnabled) { vm.updateSettings(s.copy(adblockEnabled = it)) }
    ToggleRow(if (ar) "فرض HTTPS الآمن" else "HTTPS-Only Mode", s.httpsOnly) { vm.updateSettings(s.copy(httpsOnly = it)) }
    ToggleRow(if (ar) "إزالة معاملات التتبع (utm/fbclid)" else "Strip Tracking Params", s.stripTracking) { vm.updateSettings(s.copy(stripTracking = it)) }
    ToggleRow(if (ar) "وضع توفير الرام (RAM Saver)" else "RAM Saver Mode", s.ramSaver) { vm.updateSettings(s.copy(ramSaver = it)) }
    ToggleRow(if (ar) "الوضع الداكن" else "Dark Theme", s.darkMode) { vm.updateSettings(s.copy(darkMode = it)) }
    ToggleRow(if (ar) "الوضع الليلي للمواقع" else "Dark Mode for Websites", s.darkWebsites) { vm.updateSettings(s.copy(darkWebsites = it)) }
    ToggleRow(if (ar) "فحص التحديثات تلقائياً" else "Auto-check Updates", s.checkUpdates) { vm.updateSettings(s.copy(checkUpdates = it)) }
    ToggleRow(if (ar) "الواجهة العربية (RTL)" else "Arabic UI (RTL)", s.arabicUi) { vm.updateSettings(s.copy(arabicUi = it)) }
    Text("SiftTab Android v0.7.1 · Phones, Tablets & Android TV", fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
    Text(if (ar) "محرك البحث" else "Search Engine", fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
      UrlNormalizer.engines.forEach { eng ->
        val selected = s.searchEngine == eng.id
        if (selected) {
          Button(onClick = {}, colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.primary)) {
            Text(eng.label.take(6), fontSize = 11.sp)
          }
        } else {
          OutlinedButton(onClick = { vm.updateSettings(s.copy(searchEngine = eng.id)) }) {
            Text(eng.label.take(6), fontSize = 11.sp)
          }
        }
      }
    }
  }
}

@Composable
private fun ToggleRow(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
  Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
    Text(label, fontSize = 13.sp)
    Switch(checked = checked, onCheckedChange = onChange)
  }
}

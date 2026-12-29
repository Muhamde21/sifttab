package dev.sifttab.browser.core

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject

data class SavedLink(val title: String, val url: String, val ts: Long = System.currentTimeMillis())
data class SitePermission(val origin: String, val kind: String, val allow: Boolean)

data class BrowserSettings(
  val darkMode: Boolean = true,
  val arabicUi: Boolean = false,
  val searchEngine: String = "duckduckgo",
  val httpsOnly: Boolean = true,
  val adblockEnabled: Boolean = true,
  val stripTracking: Boolean = true,
  val ramSaver: Boolean = true,
  val darkWebsites: Boolean = false,
  val checkUpdates: Boolean = true,
  val skippedUpdateVersion: String = "",
  val accentColorHex: String = "",
  val hasCustomBg: Boolean = false,
  val adblockWhitelist: Set<String> = emptySet(),
)

class BrowserStore(context: Context) {
  private val prefs = context.getSharedPreferences("sifttab_store", Context.MODE_PRIVATE)

  fun loadSettings(): BrowserSettings {
    val wl = prefs.getStringSet("adblock_wl", emptySet()) ?: emptySet()
    return BrowserSettings(
      darkMode = prefs.getBoolean("dark_mode", true),
      arabicUi = prefs.getBoolean("arabic_ui", false),
      searchEngine = prefs.getString("search_engine", "duckduckgo") ?: "duckduckgo",
      httpsOnly = prefs.getBoolean("https_only", true),
      adblockEnabled = prefs.getBoolean("adblock_enabled", true),
      stripTracking = prefs.getBoolean("strip_tracking", true),
      ramSaver = prefs.getBoolean("ram_saver", true),
      darkWebsites = prefs.getBoolean("dark_websites", false),
      checkUpdates = prefs.getBoolean("check_updates", true),
      skippedUpdateVersion = prefs.getString("skipped_update_ver", "") ?: "",
      accentColorHex = prefs.getString("accent_color_hex", "") ?: "",
      hasCustomBg = prefs.getBoolean("has_custom_bg", false),
      adblockWhitelist = wl.toSet(),
    )
  }

  fun saveSettings(s: BrowserSettings) {
    prefs.edit()
      .putBoolean("dark_mode", s.darkMode)
      .putBoolean("arabic_ui", s.arabicUi)
      .putString("search_engine", s.searchEngine)
      .putBoolean("https_only", s.httpsOnly)
      .putBoolean("adblock_enabled", s.adblockEnabled)
      .putBoolean("strip_tracking", s.stripTracking)
      .putBoolean("ram_saver", s.ramSaver)
      .putBoolean("dark_websites", s.darkWebsites)
      .putBoolean("check_updates", s.checkUpdates)
      .putString("skipped_update_ver", s.skippedUpdateVersion)
      .putString("accent_color_hex", s.accentColorHex)
      .putBoolean("has_custom_bg", s.hasCustomBg)
      .putStringSet("adblock_wl", s.adblockWhitelist)
      .apply()
  }

  fun loadLinks(key: String): List<SavedLink> {
    val raw = prefs.getString(key, "[]") ?: "[]"
    return try {
      val arr = JSONArray(raw)
      buildList {
        for (i in 0 until arr.length()) {
          val o = arr.getJSONObject(i)
          add(SavedLink(o.optString("title"), o.optString("url"), o.optLong("ts")))
        }
      }
    } catch (_: Exception) {
      emptyList()
    }
  }

  fun saveLinks(key: String, list: List<SavedLink>, maxItems: Int = 500) {
    val arr = JSONArray()
    list.take(maxItems).forEach {
      arr.put(JSONObject().apply {
        put("title", it.title)
        put("url", it.url)
        put("ts", it.ts)
      })
    }
    prefs.edit().putString(key, arr.toString()).apply()
  }

  fun loadPermissions(): List<SitePermission> {
    val raw = prefs.getString("site_permissions", "[]") ?: "[]"
    return try {
      val arr = JSONArray(raw)
      buildList {
        for (i in 0 until arr.length()) {
          val o = arr.getJSONObject(i)
          add(SitePermission(o.optString("origin"), o.optString("kind"), o.optBoolean("allow")))
        }
      }
    } catch (_: Exception) {
      emptyList()
    }
  }

  fun savePermissions(list: List<SitePermission>) {
    val arr = JSONArray()
    list.take(300).forEach {
      arr.put(JSONObject().apply {
        put("origin", it.origin)
        put("kind", it.kind)
        put("allow", it.allow)
      })
    }
    prefs.edit().putString("site_permissions", arr.toString()).apply()
  }
}

package dev.sifttab.browser.core

import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

data class UpdateInfo(val version: String, val downloadUrl: String, val sha256: String? = null)

/**
 * Lightweight zero-dependency GitHub Releases update checker matching PC `src/updater.rs`.
 */
object UpdateChecker {
  const val CURRENT_VERSION = "0.8.0"
  private const val API_URL = "https://api.github.com/repos/Muhamde21/sifttab/releases/latest"

  fun checkLatest(): UpdateInfo? {
    var conn: HttpURLConnection? = null
    return try {
      conn = (URL(API_URL).openConnection() as HttpURLConnection).apply {
        requestMethod = "GET"
        connectTimeout = 5000
        readTimeout = 5000
        setRequestProperty("Accept", "application/vnd.github+json")
        setRequestProperty("User-Agent", "SiftTab-Android/$CURRENT_VERSION")
      }
      if (conn.responseCode != 200) return null
      val body = conn.inputStream.bufferedReader().use { it.readText() }
      val json = JSONObject(body)
      val tag = json.optString("tag_name").removePrefix("v").trim()
      if (tag.isEmpty() || !isNewer(tag, CURRENT_VERSION)) return null

      var dlUrl = json.optString("html_url")
      var sha256: String? = null
      val assets = json.optJSONArray("assets")
      if (assets != null) {
        for (i in 0 until assets.length()) {
          val a = assets.getJSONObject(i)
          val name = a.optString("name")
          if (name.endsWith(".apk", ignoreCase = true)) {
            dlUrl = a.optString("browser_download_url", dlUrl)
            val digest = a.optString("digest")
            if (digest.startsWith("sha256:", ignoreCase = true)) {
              sha256 = digest.substringAfter(':').trim()
            }
            break
          }
        }
      }
      if (dlUrl.startsWith("https://")) UpdateInfo(tag, dlUrl, sha256) else null
    } catch (_: Exception) {
      null
    } finally {
      conn?.disconnect()
    }
  }

  fun isNewer(remote: String, current: String): Boolean {
    val r = remote.split('.').map { it.takeWhile(Char::isDigit).toIntOrNull() ?: 0 }
    val c = current.split('.').map { it.takeWhile(Char::isDigit).toIntOrNull() ?: 0 }
    for (i in 0 until maxOf(r.size, c.size)) {
      val rv = r.getOrElse(i) { 0 }
      val cv = c.getOrElse(i) { 0 }
      if (rv != cv) return rv > cv
    }
    return false
  }
}

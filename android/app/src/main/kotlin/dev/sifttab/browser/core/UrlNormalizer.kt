package dev.sifttab.browser.core

import java.net.URLEncoder
import java.nio.charset.StandardCharsets

data class SearchEngine(val id: String, val label: String, val template: String)

object UrlNormalizer {
  val engines = listOf(
    SearchEngine("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q=%s"),
    SearchEngine("google", "Google", "https://www.google.com/search?q=%s"),
    SearchEngine("brave", "Brave Search", "https://search.brave.com/search?q=%s"),
    SearchEngine("bing", "Bing", "https://www.bing.com/search?q=%s"),
  )

  private val bangs = mapOf(
    "!gh" to "https://github.com/search?q=%s",
    "!yt" to "https://www.youtube.com/results?search_query=%s",
    "!wiki" to "https://en.wikipedia.org/wiki/Special:Search?search=%s",
    "!r" to "https://www.reddit.com/search/?q=%s",
    "!so" to "https://stackoverflow.com/search?q=%s",
  )

  private val trackingParams = setOf(
    "utm_source", "utm_medium", "utm_campaign", "utm_term", "utm_content",
    "fbclid", "gclid", "mc_cid", "mc_eid", "ref_src", "si",
  )

  fun isBlockedScheme(raw: String): Boolean {
    val s = raw.trim().lowercase()
    return s.startsWith("javascript:") ||
      s.startsWith("vbscript:") ||
      s.startsWith("data:text/html") ||
      s.startsWith("file:") ||
      s.startsWith("content:")
  }

  fun normalize(input: String, engineId: String = "duckduckgo", httpsOnly: Boolean = true): String? {
    val trimmed = input.trim()
    if (trimmed.isEmpty()) return null
    if (isBlockedScheme(trimmed)) return null

    // Handle bang shortcuts (e.g. "!gh rust")
    val spaceIdx = trimmed.indexOf(' ')
    if (trimmed.startsWith("!") && spaceIdx > 1) {
      val key = trimmed.substring(0, spaceIdx).lowercase()
      val query = trimmed.substring(spaceIdx + 1).trim()
      val tpl = bangs[key]
      if (tpl != null && query.isNotEmpty()) {
        return tpl.replace("%s", encode(query))
      }
    }

    val lower = trimmed.lowercase()
    if (lower.startsWith("https://")) return trimmed
    if (lower.startsWith("http://")) {
      val isLocal = lower.startsWith("http://localhost") ||
        lower.startsWith("http://127.0.0.1") ||
        lower.startsWith("http://10.") ||
        lower.startsWith("http://192.168.")
      return if (httpsOnly && !isLocal) "https://" + trimmed.substring(7) else trimmed
    }

    val looksLikeHost = !trimmed.contains(' ') && (
      lower == "localhost" ||
        lower.startsWith("localhost:") ||
        lower.startsWith("127.0.0.1") ||
        Regex("^[a-z0-9-]+(\\.[a-z0-9-]+)+([:/?#].*)?$", RegexOption.IGNORE_CASE).matches(trimmed)
      )
    if (looksLikeHost) {
      val isLocal = lower.startsWith("localhost") || lower.startsWith("127.0.0.1")
      val scheme = if (isLocal) "http://" else if (httpsOnly) "https://" else "http://"
      return scheme + trimmed
    }

    val engine = engines.firstOrNull { it.id == engineId } ?: engines.first()
    return engine.template.replace("%s", encode(trimmed))
  }

  fun stripTrackingParams(url: String): String {
    val qIdx = url.indexOf('?')
    if (qIdx < 0) return url
    val hashIdx = url.indexOf('#', qIdx)
    val base = url.substring(0, qIdx)
    val query = if (hashIdx >= 0) url.substring(qIdx + 1, hashIdx) else url.substring(qIdx + 1)
    val frag = if (hashIdx >= 0) url.substring(hashIdx) else ""
    val kept = query.split('&').filter { part ->
      val key = part.substringBefore('=').lowercase()
      key.isNotEmpty() && key !in trackingParams
    }
    return if (kept.isEmpty()) base + frag else "$base?${kept.joinToString("&")}$frag"
  }

  fun extractHost(url: String?): String {
    if (url.isNullOrBlank()) return ""
    val noScheme = url.substringAfter("://", url)
    return noScheme.substringBefore('/').substringBefore('?').substringBefore('#').substringBefore(':').lowercase()
  }

  fun extractOrigin(url: String?): String {
    if (url.isNullOrBlank()) return ""
    val schemeIdx = url.indexOf("://")
    if (schemeIdx < 0) return ""
    val scheme = url.substring(0, schemeIdx).lowercase()
    val rest = url.substring(schemeIdx + 3)
    val hostPort = rest.substringBefore('/').substringBefore('?').substringBefore('#').lowercase()
    return if (hostPort.isNotEmpty() && (scheme == "http" || scheme == "https")) "$scheme://$hostPort" else ""
  }

  fun extractYouTubeVideoId(url: String?): String? {
    if (url.isNullOrBlank()) return null
    val m = Regex("(?:youtube\\.com/(?:watch\\?.*?v=|shorts/|live/)|youtu\\.be/)([A-Za-z0-9_-]{11})", RegexOption.IGNORE_CASE).find(url)
    return m?.groupValues?.getOrNull(1)
  }

  private fun encode(q: String): String = URLEncoder.encode(q, StandardCharsets.UTF_8.name())
}

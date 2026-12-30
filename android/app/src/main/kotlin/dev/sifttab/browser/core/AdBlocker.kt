package dev.sifttab.browser.core

/**
 * Lightweight zero-bloat host/domain blocker modeled on SiftTab desktop adblock.rs.
 * Matches exact domains and subdomains using a single HashSet lookup walk.
 */
object AdBlocker {
  private val blockedDomains = hashSetOf(
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "google-analytics.com",
    "googletagmanager.com",
    "googletagservices.com",
    "adservice.google.com",
    "pagead2.googlesyndication.com",
    "adnxs.com",
    "adsrvr.org",
    "advertising.com",
    "amazon-adsystem.com",
    "taboola.com",
    "outbrain.com",
    "criteo.com",
    "criteo.net",
    "pubmatic.com",
    "rubiconproject.com",
    "openx.net",
    "casalemedia.com",
    "scorecardresearch.com",
    "quantserve.com",
    "moatads.com",
    "hotjar.com",
    "mixpanel.com",
    "segment.io",
    "segment.com",
    "amplitude.com",
    "connect.facebook.net",
    "analytics.tiktok.com",
    "ads-twitter.com",
    "bat.bing.com",
    "clarity.ms",
    "popads.net",
    "popcash.net",
    "propellerads.com",
    "exoclick.com",
    "juicyads.com",
    "mgid.com",
    "revcontent.com",
    "adroll.com",
    "braze.com",
    "branch.io",
    "adjust.com",
    "appsflyer.com",
    "bugsnag.com",
    "sentry.io",
    "newrelic.com",
    "nr-data.net",
    "omtrdc.net",
    "demdex.net",
    "krxd.net",
    "bluekai.com",
    "exelator.com",
    "tapad.com",
    "turn.com",
    "rlcdn.com",
    "bidswitch.net",
    "sharethrough.com",
    "smartadserver.com",
    "yieldmo.com",
    "indexww.com",
    "media.net",
    "unityads.unity3d.com",
    "applovin.com",
    "vungle.com",
    "ironsrc.com",
    "chartboost.com",
    "inmobi.com",
    "mopub.com",
    "adsterra.com",
    "highperformanceformat.com",
    "effectivegatecpm.com",
    "highcpmgate.com",
    "profitablegatecpm.com",
    "topcreativeformat.com",
    "monetag.com",
    "alwingulla.com",
    "onclickads.net",
    "propellerclick.com",
    "adcash.com",
    "acscdn.com",
    "hilltopads.net",
    "evadav.com",
    "trafficstars.com",
    "clickadu.com",
    "galaksion.com",
    "plugrush.com",
    "exosrv.com",
    "magsrv.com",
    "tsyndicate.com",
    "realsrv.com",
    "popmyads.com",
    "admaven.com",
    "ad-maven.com",
    "bidvertiser.com",
    "zeroredirect1.com",
    "zeroredirect2.com",
    "yllix.com",
    "a-ads.com",
    "coinhive.com",
    "shorte.st",
    "adf.ly",
    "ouo.io",
    "bc.vc",
  )

  fun shouldBlock(requestUrl: String, pageHost: String, enabled: Boolean, whitelist: Set<String>): Boolean {
    if (!enabled) return false
    if (pageHost.isNotEmpty() && isHostInSet(pageHost, whitelist)) return false
    val reqHost = UrlNormalizer.extractHost(requestUrl)
    if (reqHost.isEmpty()) return false
    return isHostInSet(reqHost, blockedDomains)
  }

  private fun isHostInSet(host: String, set: Set<String>): Boolean {
    var cur = host.lowercase()
    while (cur.isNotEmpty()) {
      if (cur in set) return true
      val dot = cur.indexOf('.')
      if (dot < 0 || dot + 1 >= cur.length) break
      cur = cur.substring(dot + 1)
    }
    return false
  }
}

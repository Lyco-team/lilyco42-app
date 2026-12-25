package top.lilyco42.portal

import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URI
import java.net.URL
import java.util.Locale
import java.util.TimeZone

/**
 * Background update checker: prefers domestic-fast `lilyco42.top/downloads/manifest.json`
 * (Quark Pan mirror for mainland China, edge direct CDN for overseas) and falls back
 * to GitHub Releases `latest.json` when unreachable.
 */
object UpdateChecker {
  const val PRIMARY_MANIFEST_URL =
    "https://lilyco42.top/downloads/manifest.json"
  const val FALLBACK_MANIFEST_URL =
    "https://github.com/Lyco-team/lilyco42-app/releases/latest/download/latest.json"
  const val DOWNLOAD_CENTER_URL = "https://lilyco42.top/downloads/"

  private val TRUSTED_HOSTS = setOf(
    "lilyco42.top",
    "pan.quark.cn",
    "drive.google.com",
    "github.com",
    "objects.githubusercontent.com",
  )

  data class UpdateInfo(
    val version: String,
    val downloadUrl: String,
    val notesUrl: String,
    val fallbackUrl: String? = null,
    val isCnMirror: Boolean = false,
  )

  fun isTrustedUrl(raw: String): Boolean {
    if (!raw.startsWith("https://")) return false
    val uri = runCatching { URI(raw) }.getOrNull() ?: return false
    val host = uri.host?.lowercase(Locale.ROOT) ?: return false
    if (host !in TRUSTED_HOSTS) return false
    if (host == "github.com") {
      return (uri.path ?: "").startsWith("/Lyco-team/lilyco42-app/releases/")
    }
    return true
  }

  fun detectMainlandEnvironment(
    locale: Locale = Locale.getDefault(),
    timeZoneId: String = TimeZone.getDefault().id,
  ): Boolean {
    if (timeZoneId in setOf("Asia/Shanghai", "Asia/Chongqing", "Asia/Harbin", "Asia/Urumqi")) {
      return true
    }
    val country = locale.country.uppercase(Locale.ROOT)
    val script = locale.script.lowercase(Locale.ROOT)
    val lang = locale.language.lowercase(Locale.ROOT)
    return country == "CN" || (lang == "zh" && script == "hans")
  }

  fun isNewerVersion(remote: String, current: String): Boolean {
    val r = parseSemver(remote) ?: return false
    val c = parseSemver(current) ?: return false
    for (i in 0..2) {
      if (r[i] != c[i]) return r[i] > c[i]
    }
    return false
  }

  private fun parseSemver(raw: String): IntArray? {
    val clean = raw.trim().removePrefix("v").substringBefore('-')
    val parts = clean.split('.')
    if (parts.size < 2) return null
    val major = parts[0].toIntOrNull() ?: return null
    val minor = parts[1].toIntOrNull() ?: return null
    val patch = parts.getOrNull(2)?.toIntOrNull() ?: 0
    return intArrayOf(major, minor, patch)
  }

  /** Parses `https://lilyco42.top/downloads/manifest.json` (`items` schema). */
  fun parseCatalogManifest(
    rawJson: String,
    currentVersion: String,
    preferCnMirror: Boolean = detectMainlandEnvironment(),
  ): UpdateInfo? {
    val root = runCatching { JSONObject(rawJson) }.getOrNull() ?: return null
    val items = root.optJSONArray("items") ?: return null
    val folders = root.optJSONObject("folders")
    val notesUrl = folders?.optString("github_app", "")?.takeIf { isTrustedUrl(it) }
      ?: DOWNLOAD_CENTER_URL

    for (i in 0 until items.length()) {
      val item = items.optJSONObject(i) ?: continue
      val id = item.optString("id", "")
      val isAndroidApp = id == "app-android-universal" ||
        (item.optString("group") == "app" && item.optString("platform") == "android")
      if (!isAndroidApp) continue

      val remoteVersion = item.optString("version", "").trim().removePrefix("v")
      if (!isNewerVersion(remoteVersion, currentVersion)) return null

      val quark = item.optString("quark_url", "").trim().takeIf { isTrustedUrl(it) }
      val route = item.optString("route", "").trim()
      val direct = if (route.startsWith("/downloads/")) {
        "https://lilyco42.top$route"
      } else {
        null
      }
      val github = item.optString("github_url", "").trim().takeIf { isTrustedUrl(it) }

      return if (preferCnMirror && quark != null) {
        UpdateInfo(
          version = remoteVersion,
          downloadUrl = quark,
          notesUrl = notesUrl,
          fallbackUrl = direct ?: github,
          isCnMirror = true,
        )
      } else {
        val primary = direct ?: github ?: quark ?: return null
        val secondary = listOfNotNull(quark, github, direct).firstOrNull { it != primary }
        UpdateInfo(
          version = remoteVersion,
          downloadUrl = primary,
          notesUrl = notesUrl,
          fallbackUrl = secondary,
          isCnMirror = primary == quark,
        )
      }
    }
    return null
  }

  /** Parses GitHub Releases `latest.json` (`assets` schema) or catalog manifest. */
  fun parseManifest(
    rawJson: String,
    currentVersion: String,
    preferCnMirror: Boolean = detectMainlandEnvironment(),
  ): UpdateInfo? {
    parseCatalogManifest(rawJson, currentVersion, preferCnMirror)?.let { return it }

    val root = runCatching { JSONObject(rawJson) }.getOrNull() ?: return null
    val remoteVersion = root.optString("version", "").trim().removePrefix("v")
    if (!isNewerVersion(remoteVersion, currentVersion)) return null
    val notesUrl = root.optString("notes_url", "https://github.com/Lyco-team/lilyco42-app/releases")
      .takeIf { isTrustedUrl(it) } ?: DOWNLOAD_CENTER_URL
    val assets = root.optJSONArray("assets") ?: return null
    for (i in 0 until assets.length()) {
      val item = assets.optJSONObject(i) ?: continue
      if (item.optString("platform") == "android-universal") {
        val url = item.optString("url", "").trim()
        if (isTrustedUrl(url)) {
          return UpdateInfo(remoteVersion, url, notesUrl, fallbackUrl = DOWNLOAD_CENTER_URL)
        }
      }
    }
    return null
  }

  private fun fetchText(url: String): String? {
    val conn = (URL(url).openConnection() as HttpURLConnection).apply {
      connectTimeout = 6000
      readTimeout = 8000
      instanceFollowRedirects = true
      setRequestProperty("Accept", "application/json")
      setRequestProperty("User-Agent", "lilyco42-app-android")
    }
    return try {
      if (conn.responseCode in 200..299) {
        conn.inputStream.bufferedReader().use { it.readText() }
      } else {
        null
      }
    } finally {
      conn.disconnect()
    }
  }

  fun checkAsync(currentVersion: String, onAvailable: (UpdateInfo) -> Unit) {
    Thread {
      for (endpoint in listOf(PRIMARY_MANIFEST_URL, FALLBACK_MANIFEST_URL)) {
        val body = runCatching { fetchText(endpoint) }.getOrNull() ?: continue
        val info = parseManifest(body, currentVersion)
        if (info != null) {
          onAvailable(info)
          return@Thread
        }
        // Endpoint succeeded and confirmed up-to-date; no need to hit GitHub fallback.
        return@Thread
      }
    }.start()
  }
}

package top.lilyco42.portal

import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * Lightweight background update checker reading `latest.json` published by GitHub Releases.
 */
object UpdateChecker {
  const val MANIFEST_URL =
    "https://github.com/Lyco-team/lilyco42-app/releases/latest/download/latest.json"

  data class UpdateInfo(
    val version: String,
    val downloadUrl: String,
    val notesUrl: String,
  )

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

  fun parseManifest(rawJson: String, currentVersion: String): UpdateInfo? {
    val root = runCatching { JSONObject(rawJson) }.getOrNull() ?: return null
    val remoteVersion = root.optString("version", "").trim()
    if (!isNewerVersion(remoteVersion, currentVersion)) return null
    val notesUrl = root.optString("notes_url", "https://github.com/Lyco-team/lilyco42-app/releases")
    val assets = root.optJSONArray("assets") ?: return null
    for (i in 0 until assets.length()) {
      val item = assets.optJSONObject(i) ?: continue
      if (item.optString("platform") == "android-universal") {
        val url = item.optString("url", "").trim()
        if (url.startsWith("https://github.com/Lyco-team/lilyco42-app/releases/")) {
          return UpdateInfo(remoteVersion, url, notesUrl)
        }
      }
    }
    return null
  }

  fun checkAsync(currentVersion: String, onAvailable: (UpdateInfo) -> Unit) {
    Thread {
      runCatching {
        val conn = (URL(MANIFEST_URL).openConnection() as HttpURLConnection).apply {
          connectTimeout = 3500
          readTimeout = 5000
          instanceFollowRedirects = true
          setRequestProperty("Accept", "application/json")
        }
        try {
          if (conn.responseCode in 200..299) {
            val body = conn.inputStream.bufferedReader().use { it.readText() }
            parseManifest(body, currentVersion)?.let(onAvailable)
          }
        } finally {
          conn.disconnect()
        }
      }
    }.start()
  }
}

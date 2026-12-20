package top.lilyco42.portal

import java.net.URI

/**
 * Mirrors desktop `app.toml` origin sandbox: only HTTPS first-party origins
 * without embedded credentials are permitted inside the WebView.
 */
object OriginPolicy {
  const val ENTRY_URL = "https://lilyco42.top/"

  private val ALLOWED_HOSTS = setOf(
    "lilyco42.top",
    "moji.lilyco42.top",
    "music.lilyco42.top",
    "cutout.lilyco42.top",
    "2fa.lilyco42.top",
  )

  fun allows(rawUrl: String?): Boolean {
    if (rawUrl.isNullOrBlank()) return false
    val uri = runCatching { URI(rawUrl) }.getOrNull() ?: return false
    if (!uri.scheme.equals("https", ignoreCase = true)) return false
    if (!uri.userInfo.isNullOrEmpty()) return false
    val host = uri.host?.lowercase() ?: return false
    return host in ALLOWED_HOSTS
  }
}

package top.lilyco42.portal

import java.net.URI

/**
 * Mirrors desktop `app.toml` origin sandbox: only HTTPS first-party origins
 * without embedded credentials are permitted inside the WebView.
 * Trusted external payment gateways are handed off to the OS browser / payment app.
 */
object OriginPolicy {
  const val ENTRY_URL = "https://lilyco42.top/"

  private val ALLOWED_HOSTS = setOf(
    "lilyco42.top",
    "moji.lilyco42.top",
    "music.lilyco42.top",
    "cutout.lilyco42.top",
    "2fa.lilyco42.top",
    "ag.lilyco42.top",
  )

  private val EXTERNAL_CHECKOUT_HOSTS = setOf(
    "openapi.alipay.com",
    "excashier.alipay.com",
    "mclient.alipay.com",
    "afdian.com",
    "www.afdian.com",
    "afdian.net",
    "www.afdian.net",
    "checkout.stripe.com",
  )

  fun allows(rawUrl: String?): Boolean =
    matchesHostSet(rawUrl, ALLOWED_HOSTS) || allowsLocalMagpie(rawUrl)

  fun allowsLocalMagpie(rawUrl: String?): Boolean {
    if (rawUrl.isNullOrBlank()) return false
    val uri = runCatching { URI(rawUrl) }.getOrNull() ?: return false
    if (!uri.scheme.equals("http", ignoreCase = true)) return false
    if (!uri.userInfo.isNullOrEmpty()) return false
    val host = uri.host?.lowercase() ?: return false
    return (host == "127.0.0.1" || host == "localhost") && uri.port == 3425
  }

  fun allowsExternalCheckout(rawUrl: String?): Boolean =
    matchesHostSet(rawUrl, EXTERNAL_CHECKOUT_HOSTS)

  private fun matchesHostSet(rawUrl: String?, hosts: Set<String>): Boolean {
    if (rawUrl.isNullOrBlank()) return false
    val uri = runCatching { URI(rawUrl) }.getOrNull() ?: return false
    if (!uri.scheme.equals("https", ignoreCase = true)) return false
    if (!uri.userInfo.isNullOrEmpty()) return false
    val host = uri.host?.lowercase() ?: return false
    return host in hosts
  }
}

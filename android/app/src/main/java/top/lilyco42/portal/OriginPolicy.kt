package top.lilyco42.portal

import java.net.URI

/**
 * Mirrors desktop `app.toml` origin sandbox: only HTTPS first-party origins
 * without embedded credentials are permitted inside the WebView.
 * Trusted external payment gateways and native Alipay/WeChat Pay schemes are
 * handed off to the OS browser / payment app.
 */
object OriginPolicy {
  const val ENTRY_URL = "https://lilyco42.top/"

  val TAB_URLS = listOf(
    "https://lilyco42.top/",
    "https://moji.lilyco42.top/",
    "https://music.lilyco42.top/app/",
    "https://draw.lilyco42.top/",
    "https://lilyco42.top/#/account",
  )

  private val ALLOWED_HOSTS = setOf(
    "lilyco42.top",
    "moji.lilyco42.top",
    "music.lilyco42.top",
    "draw.lilyco42.top",
    "cutout.lilyco42.top",
    "2fa.lilyco42.top",
    "ag.lilyco42.top",
  )

  private val EXTERNAL_CHECKOUT_HOSTS = setOf(
    "openapi.alipay.com",
    "excashier.alipay.com",
    "mclient.alipay.com",
    "wx.tenpay.com",
    "payapp.weixin.qq.com",
    "afdian.com",
    "www.afdian.com",
    "afdian.net",
    "www.afdian.net",
    "checkout.stripe.com",
  )

  private val EXTERNAL_PAYMENT_SCHEMES = setOf(
    "alipays",
    "alipay",
    "weixin",
    "wechat",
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
    matchesHostSet(rawUrl, EXTERNAL_CHECKOUT_HOSTS) || allowsExternalPaymentScheme(rawUrl)

  fun allowsExternalPaymentScheme(rawUrl: String?): Boolean {
    if (rawUrl.isNullOrBlank()) return false
    val uri = runCatching { URI(rawUrl) }.getOrNull() ?: return false
    val scheme = uri.scheme?.lowercase() ?: return false
    return scheme in EXTERNAL_PAYMENT_SCHEMES
  }

  fun resolveTabIndex(rawUrl: String?): Int {
    if (rawUrl.isNullOrBlank()) return 0
    val uri = runCatching { URI(rawUrl) }.getOrNull() ?: return 0
    val host = uri.host?.lowercase() ?: return 0
    val fragment = uri.fragment?.lowercase().orEmpty()
    return when (host) {
      "moji.lilyco42.top" -> 1
      "music.lilyco42.top" -> 2
      "draw.lilyco42.top", "cutout.lilyco42.top" -> 3
      "lilyco42.top" -> {
        if (
          fragment.startsWith("/account") ||
          fragment.startsWith("/wallet") ||
          fragment.startsWith("/memberships") ||
          fragment.startsWith("/subscriptions") ||
          fragment.startsWith("/resources")
        ) {
          4
        } else {
          0
        }
      }
      "2fa.lilyco42.top", "ag.lilyco42.top", "127.0.0.1", "localhost" -> 4
      else -> 0
    }
  }

  private fun matchesHostSet(rawUrl: String?, hosts: Set<String>): Boolean {
    if (rawUrl.isNullOrBlank()) return false
    val uri = runCatching { URI(rawUrl) }.getOrNull() ?: return false
    if (!uri.scheme.equals("https", ignoreCase = true)) return false
    if (!uri.userInfo.isNullOrEmpty()) return false
    val host = uri.host?.lowercase() ?: return false
    return host in hosts
  }
}

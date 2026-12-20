package top.lilyco42.portal

import android.text.Html

/**
 * Chinese offline/error fallback HTML rendered when the main frame fails to load.
 */
object ErrorFallback {
  fun render(targetUrl: String, detail: String): String {
    val safeUrl = Html.escapeHtml(targetUrl)
    val safeDetail = Html.escapeHtml(detail.ifBlank { "无法连接到服务器" })
    return """
      <!doctype html>
      <html lang="zh-CN">
      <head>
        <meta charset="utf-8" />
        <meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=1,user-scalable=no" />
        <style>
          body{margin:0;min-height:100vh;display:grid;place-items:center;background:#212121;color:#ececec;font:15px/1.6 system-ui,-apple-system,sans-serif;padding:24px;box-sizing:border-box}
          main{max-width:360px;text-align:center}
          h1{font-size:20px;margin:0 0 8px;font-weight:600}
          p{color:#b4b4b4;margin:0 0 20px;word-break:break-word}
          a{display:inline-flex;align-items:center;justify-content:center;min-height:44px;padding:0 22px;border-radius:10px;background:#ececec;color:#191919;text-decoration:none;font-weight:600}
        </style>
      </head>
      <body>
        <main>
          <h1>页面加载失败</h1>
          <p>$safeDetail</p>
          <a href="$safeUrl">重新加载</a>
        </main>
      </body>
      </html>
    """.trimIndent()
  }
}

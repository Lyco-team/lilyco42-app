package top.lilyco42.portal

import android.annotation.SuppressLint
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.Message
import android.webkit.CookieManager
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : ComponentActivity() {
  private lateinit var webView: WebView
  private var pendingUpload: ValueCallback<Array<Uri>>? = null

  private val filePicker = registerForActivityResult(
    ActivityResultContracts.StartActivityForResult()
  ) { result ->
    val callback = pendingUpload ?: return@registerForActivityResult
    pendingUpload = null
    val uris = WebChromeClient.FileChooserParams.parseResult(result.resultCode, result.data)
    callback.onReceiveValue(uris)
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    webView = WebView(this)
    applyInsets(webView)
    configureWebView(webView)
    setContentView(webView)
    registerBackHandler()
    webView.loadUrl(OriginPolicy.ENTRY_URL)
  }

  private fun applyInsets(view: WebView) {
    ViewCompat.setOnApplyWindowInsetsListener(view) { target, insets ->
      val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars())
      target.setPadding(bars.left, bars.top, bars.right, bars.bottom)
      insets
    }
  }

  @SuppressLint("SetJavaScriptEnabled")
  private fun configureWebView(view: WebView) {
    CookieManager.getInstance().apply {
      setAcceptCookie(true)
      setAcceptThirdPartyCookies(view, false)
    }
    view.settings.apply {
      javaScriptEnabled = true
      domStorageEnabled = true
      databaseEnabled = true
      setSupportZoom(false)
      builtInZoomControls = false
      displayZoomControls = false
      setSupportMultipleWindows(true)
      mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
    }
    view.webViewClient = createWebViewClient()
    view.webChromeClient = createChromeClient()
  }

  private fun openExternalCheckout(url: String) {
    runCatching {
      startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
    }
  }

  private fun createWebViewClient(): WebViewClient = object : WebViewClient() {
    override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
      val target = request.url?.toString() ?: return true
      if (OriginPolicy.allows(target)) return false
      if (OriginPolicy.allowsExternalCheckout(target)) {
        openExternalCheckout(target)
      }
      return true
    }

    override fun onReceivedError(
      view: WebView,
      request: WebResourceRequest,
      error: WebResourceError,
    ) {
      if (!request.isForMainFrame) return
      val target = request.url?.toString().takeIf { OriginPolicy.allows(it) } ?: OriginPolicy.ENTRY_URL
      val detail = error.description?.toString().orEmpty()
      view.loadDataWithBaseURL(OriginPolicy.ENTRY_URL, ErrorFallback.render(target, detail), "text/html", "utf-8", null)
    }
  }

  private fun createChromeClient(): WebChromeClient = object : WebChromeClient() {
    override fun onCreateWindow(
      view: WebView,
      isDialog: Boolean,
      isUserGesture: Boolean,
      resultMsg: Message?,
    ): Boolean {
      val href = view.hitTestResult.extra
      if (OriginPolicy.allows(href)) {
        view.loadUrl(href!!)
      } else if (OriginPolicy.allowsExternalCheckout(href)) {
        openExternalCheckout(href!!)
      }
      return false
    }

    override fun onShowFileChooser(
      webView: WebView,
      filePathCallback: ValueCallback<Array<Uri>>,
      fileChooserParams: FileChooserParams,
    ): Boolean {
      pendingUpload?.onReceiveValue(null)
      pendingUpload = filePathCallback
      val intent = runCatching { fileChooserParams.createIntent() }
        .getOrElse { Intent(Intent.ACTION_GET_CONTENT).setType("*/*") }
      return runCatching {
        filePicker.launch(intent)
        true
      }.getOrElse {
        pendingUpload = null
        false
      }
    }
  }

  private fun registerBackHandler() {
    onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
      override fun handleOnBackPressed() {
        if (webView.canGoBack()) webView.goBack() else finish()
      }
    })
  }

  override fun onDestroy() {
    pendingUpload?.onReceiveValue(null)
    pendingUpload = null
    webView.destroy()
    super.onDestroy()
  }
}

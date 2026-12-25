package top.lilyco42.portal

import android.annotation.SuppressLint
import android.app.AlertDialog
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.os.Message
import android.webkit.CookieManager
import android.webkit.JavascriptInterface
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.contract.ActivityResultContracts

class MainActivity : ComponentActivity() {
  private lateinit var webView: WebView
  private lateinit var shell: MobileShell
  private lateinit var magpieEngine: MagpieEngine
  private var lastMediaJson: String? = null
  private var pendingUpload: ValueCallback<Array<Uri>>? = null
  private var lastBackPressedMs: Long = 0L

  private val filePicker = registerForActivityResult(
    ActivityResultContracts.StartActivityForResult(),
  ) { result ->
    val callback = pendingUpload ?: return@registerForActivityResult
    pendingUpload = null
    val data = result.data
    val uris = if (result.resultCode == RESULT_OK && data?.clipData != null) {
      val clip = data.clipData!!
      Array(clip.itemCount) { i -> clip.getItemAt(i).uri }
    } else {
      WebChromeClient.FileChooserParams.parseResult(result.resultCode, data)
    }
    callback.onReceiveValue(uris)
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    magpieEngine = MagpieEngine(applicationContext)
    Thread { magpieEngine.ensureRunning() }.start()

    webView = WebView(this)
    configureWebView(webView)
    shell = MobileShell(this, webView) { idx, targetUrl ->
      if (idx == shell.currentTabIndex() && webView.url?.startsWith(targetUrl) == true) {
        webView.evaluateJavascript("window.scrollTo({top:0,behavior:'smooth'})", null)
      } else {
        webView.loadUrl(targetUrl)
      }
    }
    setContentView(shell.root)
    registerBackHandler()

    val startUrl = intent?.dataString?.takeIf { OriginPolicy.allows(it) } ?: OriginPolicy.ENTRY_URL
    shell.setActiveTab(OriginPolicy.resolveTabIndex(startUrl))
    webView.loadUrl(startUrl)

    UpdateChecker.checkAsync(APP_VERSION) { info ->
      runOnUiThread { showUpdateDialog(info) }
    }

    MediaPlaybackService.onControlListener = { action ->
      MediaState.formatControlJs(action)?.let { js ->
        runOnUiThread {
          if (!isFinishing && !isDestroyed) {
            webView.evaluateJavascript(js, null)
          }
        }
      }
    }
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    val url = intent.dataString
    if (OriginPolicy.allows(url)) {
      shell.setActiveTab(OriginPolicy.resolveTabIndex(url))
      webView.loadUrl(url!!)
    }
  }

  override fun onPause() {
    super.onPause()
    CookieManager.getInstance().flush()
  }

  @SuppressLint("SetJavaScriptEnabled")
  private fun configureWebView(view: WebView) {
    CookieManager.getInstance().apply {
      setAcceptCookie(true)
      setAcceptThirdPartyCookies(view, true)
    }
    view.settings.apply {
      javaScriptEnabled = true
      domStorageEnabled = true
      databaseEnabled = true
      mediaPlaybackRequiresUserGesture = false
      setSupportZoom(false)
      builtInZoomControls = false
      displayZoomControls = false
      setSupportMultipleWindows(true)
      mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
    }
    view.setDownloadListener { url, userAgent, contentDisposition, mimeType, _ ->
      DownloadHelper.enqueueHttpDownload(this, url, userAgent, contentDisposition, mimeType)
    }
    view.webViewClient = createWebViewClient()
    view.webChromeClient = createChromeClient()
    view.addJavascriptInterface(AndroidNativeBridge(), "LilycoAndroidBridge")
  }

  private fun showUpdateDialog(info: UpdateChecker.UpdateInfo) {
    if (isFinishing || isDestroyed) return
    val primaryLabel = if (info.isCnMirror) "夸克极速下载" else "立即下载"
    val message = if (info.isCnMirror) {
      "Lilyco 客户端已有新版本 v${info.version}，大陆网络推荐通过夸克网盘满速下载。"
    } else {
      "Lilyco 客户端已有新版本 v${info.version}，点击即可下载最新 Android APK 安装包。"
    }
    val builder = AlertDialog.Builder(this)
      .setTitle("发现新版本 v${info.version}")
      .setMessage(message)
      .setPositiveButton(primaryLabel) { _, _ ->
        openExternalUrl(info.downloadUrl)
      }
      .setNegativeButton("稍后", null)
    if (!info.fallbackUrl.isNullOrBlank()) {
      builder.setNeutralButton("官方直链 / 备用") { _, _ ->
        openExternalUrl(info.fallbackUrl)
      }
    }
    builder.show()
  }

  private inner class AndroidNativeBridge {
    @JavascriptInterface
    fun getMagpieStatusJson(): String = magpieEngine.statusJson()

    @JavascriptInterface
    fun syncMagpieJson(payloadJson: String): String = magpieEngine.syncProviderJson(payloadJson)

    @JavascriptInterface
    fun openMagpie(): Boolean {
      val ok = magpieEngine.ensureRunning()
      if (ok) {
        runOnUiThread {
          shell.setActiveTab(4)
          webView.loadUrl(MagpieEngine.WEB_URL)
        }
      }
      return ok
    }

    @JavascriptInterface
    fun saveDataUrl(dataUrl: String, fileName: String?): Boolean {
      var saved = false
      runOnUiThread {
        saved = DownloadHelper.saveDataUrlImage(this@MainActivity, dataUrl, fileName)
      }
      return saved
    }

    @JavascriptInterface
    fun navigateTab(index: Int) {
      val url = OriginPolicy.TAB_URLS.getOrNull(index) ?: return
      runOnUiThread {
        shell.setActiveTab(index)
        webView.loadUrl(url)
      }
    }

    @JavascriptInterface
    fun onMediaState(payloadJson: String) {
      val state = MediaState.parse(payloadJson) ?: return
      lastMediaJson = payloadJson
      if (state.title.isNotBlank()) {
        MediaPlaybackService.pushUpdate(this@MainActivity, payloadJson, state.playing)
      }
      if (FloatingLyricsService.isShowing) {
        FloatingLyricsService.update(this@MainActivity, payloadJson)
      }
    }

    @JavascriptInterface
    fun toggleFloatingLyrics(): Boolean {
      if (FloatingLyricsService.isShowing) {
        FloatingLyricsService.hide(this@MainActivity)
        return false
      }
      if (!FloatingLyricsService.canDraw(this@MainActivity)) {
        runOnUiThread { requestOverlayPermission() }
        return false
      }
      FloatingLyricsService.show(this@MainActivity, lastMediaJson)
      return true
    }

    @JavascriptInterface
    fun isFloatingLyricsVisible(): Boolean = FloatingLyricsService.isShowing

    @JavascriptInterface
    fun version(): String = APP_VERSION
  }

  private fun requestOverlayPermission() {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M && !Settings.canDrawOverlays(this)) {
      Toast.makeText(this, "请授予悬浮窗权限以开启系统桌面歌词", Toast.LENGTH_LONG).show()
      val intent = Intent(
        Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
        Uri.parse("package:$packageName"),
      )
      runCatching { startActivity(intent) }
    }
  }

  private fun injectLilycoNativeShim(view: WebView, url: String?) {
    if (url.isNullOrBlank() || !OriginPolicy.allows(url) || OriginPolicy.allowsLocalMagpie(url)) return
    val js = """
      (function(){
        if (window.LilycoNative || !window.LilycoAndroidBridge) return;
        window.LilycoNative = Object.freeze({
          version: window.LilycoAndroidBridge.version(),
          platform: "android",
          getMagpieStatus: function() {
            return Promise.resolve(JSON.parse(window.LilycoAndroidBridge.getMagpieStatusJson()));
          },
          syncMagpie: function(cfg) {
            var res = JSON.parse(window.LilycoAndroidBridge.syncMagpieJson(JSON.stringify(cfg || {})));
            if (!res.ok) return Promise.reject(new Error(res.error || "sync failed"));
            return Promise.resolve(res);
          },
          openMagpie: function() {
            var ok = window.LilycoAndroidBridge.openMagpie();
            return ok
              ? Promise.resolve({ ok: true, web_url: "${MagpieEngine.WEB_URL}", external: false })
              : Promise.reject(new Error("embedded magpie binary not available"));
          },
          saveImage: function(dataUrl, fileName) {
            window.LilycoAndroidBridge.saveDataUrl(String(dataUrl || ""), String(fileName || ""));
            return Promise.resolve({ ok: true });
          },
          navigateTab: function(idx) {
            window.LilycoAndroidBridge.navigateTab(Number(idx || 0));
          },
          toggleFloatingLyrics: function() {
            return Promise.resolve(Boolean(window.LilycoAndroidBridge.toggleFloatingLyrics()));
          },
          isFloatingLyricsVisible: function() {
            return Promise.resolve(Boolean(window.LilycoAndroidBridge.isFloatingLyricsVisible()));
          },
          listAgents: function() { return Promise.resolve([]); },
          switchAgent: function() { return Promise.reject(new Error("agent switching is desktop-only")); }
        });
        if (window.location.origin === "https://music.lilyco42.top" && !window.lxmnNative) {
          window.lxmnNative = {
            lyric: {
              open: function() { return Promise.resolve(Boolean(window.LilycoAndroidBridge.toggleFloatingLyrics())); },
              close: function() {
                if (window.LilycoAndroidBridge.isFloatingLyricsVisible()) {
                  window.LilycoAndroidBridge.toggleFloatingLyrics();
                }
                return Promise.resolve(true);
              },
              isOpen: function() { return Promise.resolve(Boolean(window.LilycoAndroidBridge.isFloatingLyricsVisible())); },
              isLocked: function() { return Promise.resolve(false); },
              setLock: function() { return Promise.resolve(false); },
              update: function(p) {
                try { window.LilycoAndroidBridge.onMediaState(JSON.stringify(p || {})); } catch (e) {}
                return Promise.resolve();
              }
            }
          };
        }
      })();
    """.trimIndent()
    view.evaluateJavascript(js, null)
  }

  private fun openExternalUrl(url: String) {
    runCatching {
      startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
    }.onFailure {
      Toast.makeText(this, "未找到可打开该链接的应用", Toast.LENGTH_SHORT).show()
    }
  }

  private fun createWebViewClient(): WebViewClient = object : WebViewClient() {
    override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
      val target = request.url?.toString() ?: return true
      if (OriginPolicy.allows(target)) return false
      if (OriginPolicy.allowsExternalCheckout(target)) {
        openExternalUrl(target)
      }
      return true
    }

    override fun doUpdateVisitedHistory(view: WebView, url: String?, isReload: Boolean) {
      super.doUpdateVisitedHistory(view, url, isReload)
      if (!url.isNullOrBlank() && OriginPolicy.allows(url)) {
        shell.setActiveTab(OriginPolicy.resolveTabIndex(url))
      }
    }

    override fun onPageFinished(view: WebView, url: String?) {
      super.onPageFinished(view, url)
      shell.setProgress(100)
      if (!url.isNullOrBlank() && OriginPolicy.allows(url)) {
        shell.setActiveTab(OriginPolicy.resolveTabIndex(url))
      }
      injectLilycoNativeShim(view, url)
      CookieManager.getInstance().flush()
    }

    override fun onReceivedError(
      view: WebView,
      request: WebResourceRequest,
      error: WebResourceError,
    ) {
      if (!request.isForMainFrame) return
      shell.setProgress(100)
      val target = request.url?.toString().takeIf { OriginPolicy.allows(it) } ?: OriginPolicy.ENTRY_URL
      val detail = error.description?.toString().orEmpty()
      view.loadDataWithBaseURL(OriginPolicy.ENTRY_URL, ErrorFallback.render(target, detail), "text/html", "utf-8", null)
    }
  }

  private fun createChromeClient(): WebChromeClient = object : WebChromeClient() {
    override fun onProgressChanged(view: WebView, newProgress: Int) {
      shell.setProgress(newProgress)
    }

    override fun onCreateWindow(
      view: WebView,
      isDialog: Boolean,
      isUserGesture: Boolean,
      resultMsg: Message?,
    ): Boolean {
      val href = view.hitTestResult.extra
      if (OriginPolicy.allows(href)) {
        shell.setActiveTab(OriginPolicy.resolveTabIndex(href))
        view.loadUrl(href!!)
      } else if (OriginPolicy.allowsExternalCheckout(href)) {
        openExternalUrl(href!!)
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
      val acceptTypes = fileChooserParams.acceptTypes.filter { it.isNotBlank() }
      val wantsImage = acceptTypes.any { it.startsWith("image/") }
      val intent = if (wantsImage) {
        Intent(Intent.ACTION_GET_CONTENT).apply {
          addCategory(Intent.CATEGORY_OPENABLE)
          type = "image/*"
          if (fileChooserParams.mode == FileChooserParams.MODE_OPEN_MULTIPLE) {
            putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
          }
        }
      } else {
        runCatching { fileChooserParams.createIntent() }
          .getOrElse { Intent(Intent.ACTION_GET_CONTENT).setType("*/*") }
      }
      return runCatching {
        filePicker.launch(Intent.createChooser(intent, "选择图片或文件"))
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
        if (webView.canGoBack()) {
          webView.goBack()
          return
        }
        val now = System.currentTimeMillis()
        if (now - lastBackPressedMs < 1800L) {
          finish()
        } else {
          lastBackPressedMs = now
          Toast.makeText(this@MainActivity, "再按一次返回退出 Lilyco", Toast.LENGTH_SHORT).show()
        }
      }
    })
  }

  override fun onDestroy() {
    MediaPlaybackService.onControlListener = null
    magpieEngine.stop()
    pendingUpload?.onReceiveValue(null)
    pendingUpload = null
    webView.destroy()
    super.onDestroy()
  }

  companion object {
    const val APP_VERSION = "0.5.1"
  }
}

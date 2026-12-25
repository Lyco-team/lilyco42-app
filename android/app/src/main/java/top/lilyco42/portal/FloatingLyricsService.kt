package top.lilyco42.portal

import android.app.Service
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.graphics.PixelFormat
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.IBinder
import android.provider.Settings
import android.text.TextUtils
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import android.widget.LinearLayout
import android.widget.TextView

/**
 * System-wide click-through floating lyrics overlay (`TYPE_APPLICATION_OVERLAY` +
 * `FLAG_NOT_FOCUSABLE | FLAG_NOT_TOUCHABLE`), matching `lilyco-overlay::AndroidOverlayParams`.
 */
class FloatingLyricsService : Service() {
  private var windowManager: WindowManager? = null
  private var container: LinearLayout? = null
  private var primaryView: TextView? = null
  private var secondaryView: TextView? = null

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    when (intent?.action) {
      ACTION_SHOW -> {
        if (canDraw(this)) {
          ensureOverlayView()
          intent.getStringExtra(EXTRA_PAYLOAD)?.let { MediaState.parse(it)?.let(::render) }
          isShowing = true
        }
      }
      ACTION_UPDATE -> {
        if (isShowing && container != null) {
          intent.getStringExtra(EXTRA_PAYLOAD)?.let { MediaState.parse(it)?.let(::render) }
        }
      }
      ACTION_HIDE -> {
        removeOverlayView()
        isShowing = false
        stopSelf()
      }
    }
    return START_NOT_STICKY
  }

  override fun onDestroy() {
    removeOverlayView()
    isShowing = false
    super.onDestroy()
  }

  override fun onBind(intent: Intent?): IBinder? = null

  private fun ensureOverlayView() {
    if (container != null) return
    val wm = getSystemService(WINDOW_SERVICE) as? WindowManager ?: return
    windowManager = wm

    val pillBg = GradientDrawable().apply {
      setColor(Color.argb(178, 15, 23, 42))
      cornerRadius = dp(16f).toFloat()
      setStroke(dp(1f), Color.argb(46, 255, 255, 255))
    }

    val layout = LinearLayout(this).apply {
      orientation = LinearLayout.VERTICAL
      gravity = Gravity.CENTER_HORIZONTAL
      background = pillBg
      setPadding(dp(16f), dp(8f), dp(16f), dp(8f))
    }

    val lineTv = TextView(this).apply {
      setTextColor(Color.parseColor("#F8FAFC"))
      setTextSize(TypedValue.COMPLEX_UNIT_SP, 15f)
      typeface = Typeface.DEFAULT_BOLD
      maxLines = 1
      ellipsize = TextUtils.TruncateAt.END
      gravity = Gravity.CENTER
      setShadowLayer(4f, 0f, 1.5f, Color.argb(220, 0, 0, 0))
      text = "Lilyco 悬浮歌词 · 等待播放"
    }

    val subTv = TextView(this).apply {
      setTextColor(Color.parseColor("#CBD5E1"))
      setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
      maxLines = 1
      ellipsize = TextUtils.TruncateAt.END
      gravity = Gravity.CENTER
      setPadding(0, dp(2f), 0, 0)
      visibility = View.GONE
    }

    layout.addView(lineTv)
    layout.addView(subTv)

    val overlayType = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY
    } else {
      @Suppress("DEPRECATION")
      WindowManager.LayoutParams.TYPE_PHONE
    }

    val params = WindowManager.LayoutParams(
      WindowManager.LayoutParams.WRAP_CONTENT,
      WindowManager.LayoutParams.WRAP_CONTENT,
      overlayType,
      WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
        WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE or
        WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
      PixelFormat.TRANSLUCENT,
    ).apply {
      gravity = Gravity.TOP or Gravity.CENTER_HORIZONTAL
      y = dp(48f)
    }

    runCatching {
      wm.addView(layout, params)
      container = layout
      primaryView = lineTv
      secondaryView = subTv
    }
  }

  private fun render(state: MediaState) {
    primaryView?.text = state.primaryLyricText()
    val sub = state.secondaryLyricText()
    secondaryView?.let { tv ->
      if (sub.isBlank()) {
        tv.visibility = View.GONE
      } else {
        tv.text = sub
        tv.visibility = View.VISIBLE
      }
    }
  }

  private fun removeOverlayView() {
    val view = container ?: return
    runCatching { windowManager?.removeView(view) }
    container = null
    primaryView = null
    secondaryView = null
  }

  private fun dp(value: Float): Int =
    TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, value, resources.displayMetrics).toInt()

  companion object {
    private const val ACTION_SHOW = "top.lilyco42.portal.LYRICS_SHOW"
    private const val ACTION_UPDATE = "top.lilyco42.portal.LYRICS_UPDATE"
    private const val ACTION_HIDE = "top.lilyco42.portal.LYRICS_HIDE"
    private const val EXTRA_PAYLOAD = "payload"

    @Volatile
    var isShowing: Boolean = false
      private set

    fun canDraw(context: Context): Boolean =
      Build.VERSION.SDK_INT < Build.VERSION_CODES.M || Settings.canDrawOverlays(context)

    fun show(context: Context, payloadJson: String? = null) {
      val i = Intent(context, FloatingLyricsService::class.java).apply {
        action = ACTION_SHOW
        if (payloadJson != null) putExtra(EXTRA_PAYLOAD, payloadJson)
      }
      runCatching { context.startService(i) }
    }

    fun update(context: Context, payloadJson: String) {
      if (!isShowing) return
      val i = Intent(context, FloatingLyricsService::class.java).apply {
        action = ACTION_UPDATE
        putExtra(EXTRA_PAYLOAD, payloadJson)
      }
      runCatching { context.startService(i) }
    }

    fun hide(context: Context) {
      val i = Intent(context, FloatingLyricsService::class.java).apply {
        action = ACTION_HIDE
      }
      runCatching { context.startService(i) }
    }
  }
}

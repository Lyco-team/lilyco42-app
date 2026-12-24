package top.lilyco42.portal

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.Typeface
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

/**
 * Lightweight native mobile shell: slim top loading bar + full-height WebView +
 * 5-tab ecosystem bottom navigation bar (首页 / 漫画 / 音乐 / AI 绘图 / 我的).
 */
class MobileShell(
  private val context: Context,
  val webView: WebView,
  private val onTabSelected: (index: Int, url: String) -> Unit,
) {
  data class TabSpec(val icon: String, val label: String, val url: String)

  private val tabs = listOf(
    TabSpec("⌂", "首页", OriginPolicy.TAB_URLS[0]),
    TabSpec("◫", "漫画", OriginPolicy.TAB_URLS[1]),
    TabSpec("♫", "音乐", OriginPolicy.TAB_URLS[2]),
    TabSpec("✦", "AI 绘图", OriginPolicy.TAB_URLS[3]),
    TabSpec("◉", "我的", OriginPolicy.TAB_URLS[4]),
  )

  private val tabViews = mutableListOf<Pair<TextView, TextView>>()
  private val progressBar: ProgressBar
  private val bottomBar: LinearLayout
  val root: LinearLayout
  private var activeIndex = 0

  init {
    root = LinearLayout(context).apply {
      orientation = LinearLayout.VERTICAL
      setBackgroundColor(Color.parseColor("#171717"))
      layoutParams = ViewGroup.LayoutParams(
        ViewGroup.LayoutParams.MATCH_PARENT,
        ViewGroup.LayoutParams.MATCH_PARENT,
      )
    }

    progressBar = ProgressBar(context, null, android.R.attr.progressBarStyleHorizontal).apply {
      max = 100
      progress = 0
      visibility = View.GONE
      progressTintList = ColorStateList.valueOf(Color.parseColor("#10B981"))
      progressBackgroundTintList = ColorStateList.valueOf(Color.parseColor("#262626"))
      layoutParams = LinearLayout.LayoutParams(
        ViewGroup.LayoutParams.MATCH_PARENT,
        dp(2.5f),
      )
    }
    root.addView(progressBar)

    webView.layoutParams = LinearLayout.LayoutParams(
      ViewGroup.LayoutParams.MATCH_PARENT,
      0,
      1f,
    )
    root.addView(webView)

    val divider = View(context).apply {
      setBackgroundColor(Color.parseColor("#2A2A2A"))
      layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(1f))
    }
    root.addView(divider)

    bottomBar = LinearLayout(context).apply {
      orientation = LinearLayout.HORIZONTAL
      setBackgroundColor(Color.parseColor("#171717"))
      gravity = Gravity.CENTER_VERTICAL
      layoutParams = LinearLayout.LayoutParams(
        ViewGroup.LayoutParams.MATCH_PARENT,
        ViewGroup.LayoutParams.WRAP_CONTENT,
      )
    }

    tabs.forEachIndexed { idx, spec ->
      val item = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER
        minimumHeight = dp(54f)
        setPadding(dp(4f), dp(6f), dp(4f), dp(6f))
        isClickable = true
        isFocusable = true
        layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        setOnClickListener {
          setActiveTab(idx)
          onTabSelected(idx, spec.url)
        }
      }
      val iconView = TextView(context).apply {
        text = spec.icon
        setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
        gravity = Gravity.CENTER
      }
      val labelView = TextView(context).apply {
        text = spec.label
        setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f)
        gravity = Gravity.CENTER
        setPadding(0, dp(2f), 0, 0)
      }
      item.addView(iconView)
      item.addView(labelView)
      bottomBar.addView(item)
      tabViews.add(iconView to labelView)
    }

    root.addView(bottomBar)
    setActiveTab(0)

    ViewCompat.setOnApplyWindowInsetsListener(root) { _, insets ->
      val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars())
      root.setPadding(bars.left, bars.top, bars.right, 0)
      bottomBar.setPadding(0, 0, 0, bars.bottom)
      insets
    }
  }

  fun setActiveTab(index: Int) {
    activeIndex = index.coerceIn(0, tabs.lastIndex)
    val activeColor = Color.parseColor("#34D399")
    val inactiveColor = Color.parseColor("#9CA3AF")
    tabViews.forEachIndexed { idx, (icon, label) ->
      val selected = idx == activeIndex
      val color = if (selected) activeColor else inactiveColor
      icon.setTextColor(color)
      label.setTextColor(color)
      label.setTypeface(null, if (selected) Typeface.BOLD else Typeface.NORMAL)
    }
  }

  fun currentTabIndex(): Int = activeIndex

  fun setProgress(newProgress: Int) {
    if (newProgress in 1..99) {
      progressBar.visibility = View.VISIBLE
      progressBar.progress = newProgress
    } else {
      progressBar.visibility = View.GONE
    }
  }

  private fun dp(value: Float): Int =
    TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, value, context.resources.displayMetrics).toInt()
}

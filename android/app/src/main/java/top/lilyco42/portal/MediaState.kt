package top.lilyco42.portal

import org.json.JSONObject

/**
 * Unified playback & synced lyrics state received from `music.lilyco42.top`
 * (`media-bridge.ts`) and shared by `MediaPlaybackService` and `FloatingLyricsService`.
 */
data class MediaState(
  val title: String = "",
  val artist: String = "",
  val album: String = "",
  val playing: Boolean = false,
  val positionMs: Long = 0L,
  val durationMs: Long = 0L,
  val line: String = "",
  val nextLine: String = "",
  val translation: String = "",
) {
  fun primaryLyricText(): String = when {
    line.isNotBlank() -> line
    title.isNotBlank() -> title
    else -> "Lilyco 悬浮歌词 · 等待播放"
  }

  fun secondaryLyricText(): String = when {
    translation.isNotBlank() -> translation
    nextLine.isNotBlank() -> nextLine
    artist.isNotBlank() -> artist
    else -> ""
  }

  companion object {
    private val ALLOWED_CONTROLS = setOf("play", "pause", "toggle", "next", "prev")

    private fun clamp(raw: String?, maxLen: Int): String {
      val s = raw?.trim().orEmpty()
      return if (s.length > maxLen) s.substring(0, maxLen) else s
    }

    fun parse(rawJson: String): MediaState? {
      val obj = runCatching { JSONObject(rawJson) }.getOrNull() ?: return null
      return MediaState(
        title = clamp(obj.optString("title", ""), 180),
        artist = clamp(obj.optString("artist", ""), 160),
        album = clamp(obj.optString("album", ""), 160),
        playing = obj.optBoolean("playing", false),
        positionMs = obj.optLong("position_ms", 0L).coerceAtLeast(0L),
        durationMs = obj.optLong("duration_ms", 0L).coerceAtLeast(0L),
        line = clamp(obj.optString("line", ""), 240),
        nextLine = clamp(obj.optString("next_line", ""), 240),
        translation = clamp(obj.optString("translation", ""), 240),
      )
    }

    fun formatControlJs(action: String): String? {
      if (action !in ALLOWED_CONTROLS) return null
      return "window.__LYCO_MEDIA_CONTROL__ && window.__LYCO_MEDIA_CONTROL__.$action && window.__LYCO_MEDIA_CONTROL__.$action();"
    }
  }
}

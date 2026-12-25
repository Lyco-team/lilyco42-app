package top.lilyco42.portal

import org.json.JSONObject
import kotlin.math.abs
import kotlin.math.roundToLong

/**
 * Unified playback & synced lyrics state received from `music.lilyco42.top`
 * (supports both new `media-bridge.ts` fields and live `lxmnNative.lyric` LRC payloads).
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
    private val LRC_TAG = Regex("""\[(\d{1,3}):(\d{1,2})(?:[.:](\d{1,3}))?]""")

    private data class LrcEntry(val timeMs: Long, val text: String)

    private fun clamp(raw: String?, maxLen: Int): String {
      val s = raw?.trim().orEmpty()
      return if (s.length > maxLen) s.substring(0, maxLen) else s
    }

    private fun parseLrc(raw: String): List<LrcEntry> {
      if (raw.isBlank()) return emptyList()
      val entries = mutableListOf<LrcEntry>()
      for (rawLine in raw.lineSequence()) {
        val trimmed = rawLine.trim()
        val matches = LRC_TAG.findAll(trimmed).toList()
        if (matches.isEmpty()) continue
        val text = trimmed.substring(matches.last().range.last + 1).trim()
        if (text.isEmpty()) continue
        for (m in matches) {
          val min = m.groupValues[1].toLongOrNull() ?: continue
          val sec = m.groupValues[2].toLongOrNull() ?: continue
          val frac = m.groupValues[3]
          val ms = when (frac.length) {
            0 -> 0L
            1 -> (frac.toLongOrNull() ?: 0L) * 100L
            2 -> (frac.toLongOrNull() ?: 0L) * 10L
            else -> frac.substring(0, 3).toLongOrNull() ?: 0L
          }
          entries.add(LrcEntry(min * 60_000L + sec * 1_000L + ms, text))
        }
      }
      entries.sortBy { it.timeMs }
      return entries
    }

    fun parse(rawJson: String): MediaState? {
      val obj = runCatching { JSONObject(rawJson) }.getOrNull() ?: return null
      val title = clamp(obj.optString("title", "").ifBlank { obj.optString("name", "") }, 180)
      val artist = clamp(obj.optString("artist", "").ifBlank { obj.optString("singer", "") }, 160)
      val album = clamp(obj.optString("album", ""), 160)
      val playing = obj.optBoolean("playing", false)

      var posMs = obj.optLong("position_ms", 0L).coerceAtLeast(0L)
      if (posMs == 0L && obj.has("currentTime")) {
        val sec = obj.optDouble("currentTime", 0.0)
        if (!sec.isNaN() && !sec.isInfinite() && sec > 0.0) posMs = (sec * 1000.0).roundToLong()
      }
      var durMs = obj.optLong("duration_ms", 0L).coerceAtLeast(0L)
      if (durMs == 0L && obj.has("duration")) {
        val sec = obj.optDouble("duration", 0.0)
        if (!sec.isNaN() && !sec.isInfinite() && sec > 0.0) durMs = (sec * 1000.0).roundToLong()
      }

      var line = clamp(obj.optString("line", ""), 240)
      var nextLine = clamp(obj.optString("next_line", ""), 240)
      var translation = clamp(obj.optString("translation", ""), 240)

      if (line.isBlank()) {
        val rawLrc = obj.optString("lyric", "")
        if (rawLrc.isNotBlank()) {
          val parsed = parseLrc(rawLrc)
          val idx = parsed.indexOfLast { it.timeMs <= posMs }
          if (idx >= 0) {
            line = clamp(parsed[idx].text, 240)
            if (nextLine.isBlank() && idx + 1 < parsed.size) {
              nextLine = clamp(parsed[idx + 1].text, 240)
            }
            if (translation.isBlank()) {
              val tRaw = obj.optString("tlyric", "")
              if (tRaw.isNotBlank()) {
                val targetMs = parsed[idx].timeMs
                val best = parseLrc(tRaw).minByOrNull { abs(it.timeMs - targetMs) }
                if (best != null && abs(best.timeMs - targetMs) <= 600L) {
                  translation = clamp(best.text, 240)
                }
              }
            }
          } else if (nextLine.isBlank() && parsed.isNotEmpty()) {
            nextLine = clamp(parsed[0].text, 240)
          }
        }
      }

      return MediaState(
        title = title,
        artist = artist,
        album = album,
        playing = playing,
        positionMs = posMs,
        durationMs = durMs,
        line = line,
        nextLine = nextLine,
        translation = translation,
      )
    }

    fun formatControlJs(action: String): String? {
      if (action !in ALLOWED_CONTROLS) return null
      return "window.__LYCO_MEDIA_CONTROL__ && window.__LYCO_MEDIA_CONTROL__.$action && window.__LYCO_MEDIA_CONTROL__.$action();"
    }
  }
}

package top.lilyco42.portal

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MediaStateTest {
  @Test
  fun parsesValidPayloadAndFormatsDisplayLines() {
    val json = """
      {
        "title": "Night Drive",
        "artist": "Lilyco",
        "album": "OST",
        "playing": true,
        "position_ms": 12500,
        "duration_ms": 180000,
        "line": "First lyric line",
        "next_line": "Second lyric line",
        "translation": "第一句翻译"
      }
    """.trimIndent()
    val state = MediaState.parse(json)
    assertNotNull(state)
    assertEquals("Night Drive", state?.title)
    assertEquals("First lyric line", state?.primaryLyricText())
    assertEquals("第一句翻译", state?.secondaryLyricText())
    assertTrue(state?.playing == true)
    assertEquals(12500L, state?.positionMs)
  }

  @Test
  fun clampsOversizedFieldsAndRejectsBadJson() {
    val longLine = "X".repeat(400)
    val state = MediaState.parse("""{"title":"T","line":"$longLine","position_ms":-50}""")
    assertNotNull(state)
    assertEquals(240, state?.line?.length)
    assertEquals(0L, state?.positionMs)
    assertFalse(state?.playing == true)
    assertNull(MediaState.parse("not-json"))
  }

  @Test
  fun controlJsWhitelistRejectsInjection() {
    assertTrue(MediaState.formatControlJs("toggle")?.contains("__LYCO_MEDIA_CONTROL__.toggle") == true)
    assertNotNull(MediaState.formatControlJs("next"))
    assertNotNull(MediaState.formatControlJs("prev"))
    assertNull(MediaState.formatControlJs("toggle();alert(1)"))
    assertNull(MediaState.formatControlJs(""))
  }
}

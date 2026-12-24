package top.lilyco42.portal

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class UpdateCheckerTest {
  @Test
  fun comparesSemverCorrectly() {
    assertTrue(UpdateChecker.isNewerVersion("0.5.1", "0.5.0"))
    assertTrue(UpdateChecker.isNewerVersion("v0.6.0", "0.5.0"))
    assertTrue(UpdateChecker.isNewerVersion("1.0.0", "0.9.9"))
    assertFalse(UpdateChecker.isNewerVersion("0.5.0", "0.5.0"))
    assertFalse(UpdateChecker.isNewerVersion("0.4.9", "0.5.0"))
    assertFalse(UpdateChecker.isNewerVersion("invalid", "0.5.0"))
  }

  @Test
  fun parsesManifestOnlyForNewerTrustedGithubRelease() {
    val json = """
      {
        "version": "0.6.0",
        "notes_url": "https://github.com/Lyco-team/lilyco42-app/releases/tag/v0.6.0",
        "assets": [
          {
            "platform": "android-universal",
            "url": "https://github.com/Lyco-team/lilyco42-app/releases/download/v0.6.0/lilyco42-app-0.6.0-android-universal.apk"
          }
        ]
      }
    """.trimIndent()
    val info = UpdateChecker.parseManifest(json, "0.5.0")
    assertNotNull(info)
    assertEquals("0.6.0", info?.version)
    assertNull(UpdateChecker.parseManifest(json, "0.6.0"))

    val untrusted = json.replace("https://github.com/Lyco-team/lilyco42-app/releases/", "https://evil.example/")
    assertNull(UpdateChecker.parseManifest(untrusted, "0.5.0"))
  }
}

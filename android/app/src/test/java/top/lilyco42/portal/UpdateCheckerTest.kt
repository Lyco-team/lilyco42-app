package top.lilyco42.portal

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Locale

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
  fun parsesCatalogManifestWithCnQuarkAndOverseasDirect() {
    val catalogJson = """
      {
        "updated_at": "2026-12-25T10:09:58Z",
        "folders": {
          "github_app": "https://github.com/Lyco-team/lilyco42-app/releases/tag/v0.6.0"
        },
        "items": [
          {
            "id": "app-android-universal",
            "group": "app",
            "platform": "android",
            "version": "v0.6.0",
            "route": "/downloads/lilyco42-app-android.apk",
            "quark_url": "https://pan.quark.cn/s/abed67d7c946",
            "github_url": "https://github.com/Lyco-team/lilyco42-app/releases/download/v0.6.0/lilyco42-app-0.6.0-android-universal.apk"
          }
        ]
      }
    """.trimIndent()

    val cnInfo = UpdateChecker.parseCatalogManifest(catalogJson, "0.5.0", preferCnMirror = true)
    assertNotNull(cnInfo)
    assertEquals("0.6.0", cnInfo?.version)
    assertEquals("https://pan.quark.cn/s/abed67d7c946", cnInfo?.downloadUrl)
    assertEquals("https://lilyco42.top/downloads/lilyco42-app-android.apk", cnInfo?.fallbackUrl)
    assertTrue(cnInfo?.isCnMirror == true)

    val intlInfo = UpdateChecker.parseCatalogManifest(catalogJson, "0.5.0", preferCnMirror = false)
    assertNotNull(intlInfo)
    assertEquals("https://lilyco42.top/downloads/lilyco42-app-android.apk", intlInfo?.downloadUrl)
    assertEquals("https://pan.quark.cn/s/abed67d7c946", intlInfo?.fallbackUrl)
    assertFalse(intlInfo?.isCnMirror == true)

    assertNull(UpdateChecker.parseCatalogManifest(catalogJson, "0.6.0", preferCnMirror = true))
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

  @Test
  fun detectsMainlandEnvironment() {
    assertTrue(UpdateChecker.detectMainlandEnvironment(Locale.CHINA, "Asia/Shanghai"))
    assertTrue(UpdateChecker.detectMainlandEnvironment(Locale.US, "Asia/Shanghai"))
    assertFalse(UpdateChecker.detectMainlandEnvironment(Locale.US, "America/New_York"))
  }
}

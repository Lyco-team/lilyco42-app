package top.lilyco42.portal

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class OriginPolicyTest {
  @Test
  fun allowsOfficialHttpsOriginsOnly() {
    assertTrue(OriginPolicy.allows("https://lilyco42.top/"))
    assertTrue(OriginPolicy.allows("https://moji.lilyco42.top/read/1"))
    assertTrue(OriginPolicy.allows("https://music.lilyco42.top/"))
    assertTrue(OriginPolicy.allows("https://cutout.lilyco42.top/"))
    assertTrue(OriginPolicy.allows("https://2fa.lilyco42.top/authorize"))

    assertFalse(OriginPolicy.allows("http://lilyco42.top/"))
    assertFalse(OriginPolicy.allows("https://evil.example.com/"))
    assertFalse(OriginPolicy.allows("https://lilyco42.top.evil.com/"))
    assertFalse(OriginPolicy.allows("https://user@lilyco42.top/"))
    assertFalse(OriginPolicy.allows("file:///etc/passwd"))
    assertFalse(OriginPolicy.allows(""))
    assertFalse(OriginPolicy.allows(null))
  }
}

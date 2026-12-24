package top.lilyco42.portal

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class OriginPolicyTest {
  @Test
  fun allowsOfficialHttpsOriginsOnly() {
    assertTrue(OriginPolicy.allows("https://lilyco42.top/"))
    assertTrue(OriginPolicy.allows("https://moji.lilyco42.top/read/1"))
    assertTrue(OriginPolicy.allows("https://music.lilyco42.top/app/"))
    assertTrue(OriginPolicy.allows("https://draw.lilyco42.top/"))
    assertTrue(OriginPolicy.allows("https://cutout.lilyco42.top/"))
    assertTrue(OriginPolicy.allows("https://2fa.lilyco42.top/authorize"))
    assertTrue(OriginPolicy.allows("https://ag.lilyco42.top/v1/models"))
    assertTrue(OriginPolicy.allows("http://127.0.0.1:3425/"))
    assertTrue(OriginPolicy.allows("http://localhost:3425/providers"))

    assertFalse(OriginPolicy.allows("http://lilyco42.top/"))
    assertFalse(OriginPolicy.allows("http://draw.lilyco42.top/"))
    assertFalse(OriginPolicy.allows("http://127.0.0.1:8080/"))
    assertFalse(OriginPolicy.allows("http://192.168.1.1:3425/"))
    assertFalse(OriginPolicy.allows("http://user@127.0.0.1:3425/"))
    assertFalse(OriginPolicy.allows("https://evil.example.com/"))
    assertFalse(OriginPolicy.allows("https://lilyco42.top.evil.com/"))
    assertFalse(OriginPolicy.allows("https://user@lilyco42.top/"))
    assertFalse(OriginPolicy.allows("file:///etc/passwd"))
    assertFalse(OriginPolicy.allows(""))
    assertFalse(OriginPolicy.allows(null))
  }

  @Test
  fun allowsOnlyTrustedExternalCheckoutGatewaysAndSchemes() {
    assertTrue(OriginPolicy.allowsExternalCheckout("https://openapi.alipay.com/gateway.do?charset=utf-8"))
    assertTrue(OriginPolicy.allowsExternalCheckout("https://wx.tenpay.com/cgi-bin/mmpayweb-bin/checkmweb"))
    assertTrue(OriginPolicy.allowsExternalCheckout("https://afdian.com/order/create"))
    assertTrue(OriginPolicy.allowsExternalCheckout("https://checkout.stripe.com/c/pay/cs_123"))
    assertTrue(OriginPolicy.allowsExternalCheckout("alipays://platformapi/startapp?appId=20000067"))
    assertTrue(OriginPolicy.allowsExternalCheckout("weixin://wap/pay?prepayid=123"))

    assertFalse(OriginPolicy.allowsExternalCheckout("http://openapi.alipay.com/"))
    assertFalse(OriginPolicy.allowsExternalCheckout("https://openapi.alipay.com.evil.com/"))
    assertFalse(OriginPolicy.allowsExternalCheckout("https://user@openapi.alipay.com/"))
    assertFalse(OriginPolicy.allowsExternalCheckout("javascript:alert(1)"))
  }

  @Test
  fun resolvesBottomTabIndexFromSubdomainAndHash() {
    assertEquals(0, OriginPolicy.resolveTabIndex("https://lilyco42.top/"))
    assertEquals(1, OriginPolicy.resolveTabIndex("https://moji.lilyco42.top/read/42"))
    assertEquals(2, OriginPolicy.resolveTabIndex("https://music.lilyco42.top/app/"))
    assertEquals(3, OriginPolicy.resolveTabIndex("https://draw.lilyco42.top/"))
    assertEquals(4, OriginPolicy.resolveTabIndex("https://lilyco42.top/#/account"))
    assertEquals(4, OriginPolicy.resolveTabIndex("https://lilyco42.top/#/wallet"))
    assertEquals(4, OriginPolicy.resolveTabIndex("http://127.0.0.1:3425/"))
  }
}

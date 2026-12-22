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
    assertTrue(OriginPolicy.allows("https://ag.lilyco42.top/v1/models"))
    assertTrue(OriginPolicy.allows("http://127.0.0.1:3425/"))
    assertTrue(OriginPolicy.allows("http://localhost:3425/providers"))

    assertFalse(OriginPolicy.allows("http://lilyco42.top/"))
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
  fun allowsOnlyTrustedExternalCheckoutGateways() {
    assertTrue(OriginPolicy.allowsExternalCheckout("https://openapi.alipay.com/gateway.do?charset=utf-8"))
    assertTrue(OriginPolicy.allowsExternalCheckout("https://afdian.com/order/create"))
    assertTrue(OriginPolicy.allowsExternalCheckout("https://checkout.stripe.com/c/pay/cs_123"))

    assertFalse(OriginPolicy.allowsExternalCheckout("http://openapi.alipay.com/"))
    assertFalse(OriginPolicy.allowsExternalCheckout("https://openapi.alipay.com.evil.com/"))
    assertFalse(OriginPolicy.allowsExternalCheckout("https://user@openapi.alipay.com/"))
    assertFalse(OriginPolicy.allowsExternalCheckout("javascript:alert(1)"))
  }
}

package top.lilyco42.portal

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.InetSocketAddress
import java.net.Socket
import java.net.URI

/**
 * Manages the embedded forked Magpie Go binary (`libmagpie.so` in nativeLibraryDir)
 * on Android devices, running it in loopback gateway + Web UI mode (`127.0.0.1:3425`).
 */
class MagpieEngine(private val context: Context) {
  companion object {
    const val PROVIDER_ID = "lilyco42"
    const val PROVIDER_NAME = "Lilyco AI (ag.lilyco42.top)"
    const val DEFAULT_BASE_URL = "https://ag.lilyco42.top"
    const val WEB_HOST = "127.0.0.1"
    const val WEB_PORT = 3425
    const val WEB_URL = "http://127.0.0.1:3425"

    private val DEFAULT_MODELS = listOf(
      "gemini-4-neon",
      "gemini-4-neon-low",
      "gemini-4-neon-medium",
      "gemini-4-neon-high",
      "gemini-4-neon-xhigh",
      "gemini-4-carbon",
      "gemini-4-carbon-medium",
      "gemini-4-carbon-high",
      "gemini-4-hydrogen",
      "gemini-4-hydrogen-medium",
      "gemini-4-hydrogen-high",
      "gemini-3.8-flash",
      "gemini-3.5-flash-lite",
      "claude-sonnet-5-5",
      "claude-sonnet-5-5-medium",
      "claude-sonnet-5-5-high",
      "claude-opus-5-5",
      "claude-opus-5-5-medium",
      "claude-opus-5-5-high",
      "gemini-nano-banana-3",
      "gemini-3-pro-image",
      "gemini-3.1-flash-image",
    )

    fun isTrustedProviderUrl(raw: String): Boolean {
      val uri = runCatching { URI(raw) }.getOrNull() ?: return false
      if (!uri.scheme.equals("https", ignoreCase = true)) return false
      if (!uri.userInfo.isNullOrEmpty()) return false
      val host = uri.host?.lowercase() ?: return false
      return host == "lilyco42.top" || host.endsWith(".lilyco42.top")
    }
  }

  @Volatile
  private var process: Process? = null

  private val binaryFile: File
    get() = File(context.applicationInfo.nativeLibraryDir, "libmagpie.so")

  private val homeDir: File
    get() = File(context.filesDir, "magpie-home").apply { mkdirs() }

  private val configDir: File
    get() = File(homeDir, ".config/magpie").apply { mkdirs() }

  private val providersFile: File
    get() = File(configDir, "providers.json")

  fun isInstalled(): Boolean = binaryFile.isFile

  fun isRunning(): Boolean {
    return runCatching {
      Socket().use { socket ->
        socket.connect(InetSocketAddress(WEB_HOST, WEB_PORT), 200)
        true
      }
    }.getOrDefault(false)
  }

  fun hasProvider(): Boolean {
    if (!providersFile.isFile) return false
    return runCatching {
      val root = JSONObject(providersFile.readText())
      val arr = root.optJSONArray("providers") ?: return false
      for (i in 0 until arr.length()) {
        if (arr.optJSONObject(i)?.optString("id") == PROVIDER_ID) return true
      }
      false
    }.getOrDefault(false)
  }

  fun statusJson(): String {
    val installed = isInstalled()
    val obj = JSONObject()
      .put("platform", "android")
      .put("magpie_supported", installed)
      .put("installed", installed)
      .put("running", isRunning())
      .put("web_url", WEB_URL)
      .put("provider_synced", hasProvider())
      .put("binary_path", if (installed) binaryFile.absolutePath else JSONObject.NULL)
      .put("config_path", providersFile.absolutePath)
    return obj.toString()
  }

  @Synchronized
  fun ensureRunning(): Boolean {
    if (isRunning()) return true
    val bin = binaryFile
    if (!bin.isFile) return false
    if (process?.isAlive == true) {
      return waitUntilReady(2500)
    }
    return runCatching {
      val pb = ProcessBuilder(
        bin.absolutePath,
        "web",
        "--gateway",
        "--addr",
        "$WEB_HOST:$WEB_PORT",
        "--no-open",
      )
      pb.directory(homeDir)
      pb.environment()["HOME"] = homeDir.absolutePath
      pb.environment()["XDG_CONFIG_HOME"] = File(homeDir, ".config").absolutePath
      pb.environment()["XDG_DATA_HOME"] = File(homeDir, ".local/share").absolutePath
      pb.environment()["XDG_CACHE_HOME"] = File(homeDir, ".cache").absolutePath
      pb.redirectErrorStream(true)
      process = pb.start()
      waitUntilReady(3500)
    }.getOrDefault(false)
  }

  fun syncProviderJson(rawPayload: String): String {
    return runCatching {
      val req = JSONObject(rawPayload)
      val apiKey = req.optString("api_key", "").trim()
      require(apiKey.length in 8..256 && apiKey.none { it.isWhitespace() }) {
        "invalid api_key format"
      }
      val baseUrl = req.optString("base_url", DEFAULT_BASE_URL).trim().trimEnd('/').ifEmpty {
        DEFAULT_BASE_URL
      }
      require(isTrustedProviderUrl(baseUrl)) {
        "base_url must be a trusted https://*.lilyco42.top origin"
      }
      val models = parseModels(req.optJSONArray("models"))
      upsertProvider(baseUrl, apiKey, models)
      val running = ensureRunning()
      JSONObject()
        .put("ok", true)
        .put("provider_id", PROVIDER_ID)
        .put("models_count", models.size)
        .put("running", running)
        .put("web_url", WEB_URL)
        .toString()
    }.getOrElse { err ->
      JSONObject()
        .put("ok", false)
        .put("error", err.message ?: "sync failed")
        .toString()
    }
  }

  private fun parseModels(arr: JSONArray?): List<String> {
    if (arr == null) return DEFAULT_MODELS
    val out = mutableListOf<String>()
    for (i in 0 until arr.length()) {
      val m = arr.optString(i, "").trim()
      if (m.isNotEmpty() && m.length <= 128 && m.none { it.isWhitespace() }) {
        out.add(m)
      }
    }
    return if (out.isEmpty()) DEFAULT_MODELS else out
  }

  @Synchronized
  private fun upsertProvider(baseUrl: String, apiKey: String, models: List<String>) {
    val root = if (providersFile.isFile) {
      runCatching { JSONObject(providersFile.readText()) }.getOrElse { JSONObject() }
    } else {
      JSONObject()
    }
    val existing = root.optJSONArray("providers") ?: JSONArray()
    val updated = JSONArray()
    val entry = JSONObject()
      .put("id", PROVIDER_ID)
      .put("preset", PROVIDER_ID)
      .put("name", PROVIDER_NAME)
      .put("key", apiKey)
      .put("chat", "$baseUrl/v1")
      .put("responses", "$baseUrl/v1")
      .put("anthropic", baseUrl)
      .put("models", JSONArray(models))
      .put("website", baseUrl)

    var replaced = false
    for (i in 0 until existing.length()) {
      val item = existing.optJSONObject(i) ?: continue
      if (item.optString("id") == PROVIDER_ID) {
        updated.put(entry)
        replaced = true
      } else {
        updated.put(item)
      }
    }
    if (!replaced) updated.put(entry)
    root.put("providers", updated)

    val tmp = File(configDir, "providers.json.tmp")
    tmp.writeText(root.toString(2) + "\n")
    tmp.renameTo(providersFile)
  }

  private fun waitUntilReady(timeoutMs: Long): Boolean {
    val deadline = System.currentTimeMillis() + timeoutMs
    while (System.currentTimeMillis() < deadline) {
      if (isRunning()) return true
      Thread.sleep(100)
    }
    return isRunning()
  }

  @Synchronized
  fun stop() {
    runCatching { process?.destroy() }
    process = null
  }
}

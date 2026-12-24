package top.lilyco42.portal

import android.app.DownloadManager
import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.util.Base64
import android.webkit.CookieManager
import android.webkit.URLUtil
import android.widget.Toast
import java.io.File
import java.io.FileOutputStream

/**
 * Handles saving generated Nano Banana 3 images (both R2 HTTPS URLs and base64 image data URLs)
 * and files directly into Android Gallery / Downloads.
 */
object DownloadHelper {
  fun enqueueHttpDownload(
    context: Context,
    url: String,
    userAgent: String?,
    contentDisposition: String?,
    mimeType: String?,
  ) {
    if (url.startsWith("data:image/")) {
      saveDataUrlImage(context, url, null)
      return
    }
    if (!OriginPolicy.allows(url)) {
      Toast.makeText(context, "已拦截非官方来源下载", Toast.LENGTH_SHORT).show()
      return
    }
    runCatching {
      val fileName = URLUtil.guessFileName(url, contentDisposition, mimeType)
        .ifBlank { "lilyco-${System.currentTimeMillis()}.png" }
      val request = DownloadManager.Request(Uri.parse(url)).apply {
        setTitle(fileName)
        setDescription("Lilyco 文件下载")
        setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
        setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, fileName)
        if (!mimeType.isNullOrBlank()) setMimeType(mimeType)
        val cookie = CookieManager.getInstance().getCookie(url)
        if (!cookie.isNullOrBlank()) addRequestHeader("Cookie", cookie)
        if (!userAgent.isNullOrBlank()) addRequestHeader("User-Agent", userAgent)
      }
      val dm = context.getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager
      dm.enqueue(request)
      Toast.makeText(context, "开始下载：$fileName", Toast.LENGTH_SHORT).show()
    }.onFailure {
      Toast.makeText(context, "下载失败：${it.message ?: "请重试"}", Toast.LENGTH_SHORT).show()
    }
  }

  fun saveDataUrlImage(context: Context, dataUrl: String, suggestedName: String?): Boolean {
    return runCatching {
      val commaIdx = dataUrl.indexOf(',')
      require(dataUrl.startsWith("data:image/") && commaIdx > 0) { "无效的图片数据" }
      val header = dataUrl.substring(5, commaIdx)
      val mime = header.substringBefore(';').lowercase()
      val ext = when (mime) {
        "image/jpeg", "image/jpg" -> "jpg"
        "image/webp" -> "webp"
        else -> "png"
      }
      val bytes = Base64.decode(dataUrl.substring(commaIdx + 1), Base64.DEFAULT)
      val safeName = (suggestedName?.replace(Regex("[^A-Za-z0-9._-]"), "_")?.takeIf { it.isNotBlank() }
        ?: "lilyco_${System.currentTimeMillis()}.$ext")

      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        val values = ContentValues().apply {
          put(MediaStore.Images.Media.DISPLAY_NAME, safeName)
          put(MediaStore.Images.Media.MIME_TYPE, mime)
          put(MediaStore.Images.Media.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/Lilyco")
        }
        val resolver = context.contentResolver
        val uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
          ?: error("无法创建相册文件")
        resolver.openOutputStream(uri)?.use { it.write(bytes) } ?: error("无法写入图片")
      } else {
        val dir = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)
        dir.mkdirs()
        FileOutputStream(File(dir, safeName)).use { it.write(bytes) }
      }
      Toast.makeText(context, "已保存到相册 Pictures/Lilyco/$safeName", Toast.LENGTH_SHORT).show()
      true
    }.getOrElse { err ->
      Toast.makeText(context, "保存图片失败：${err.message ?: "未知错误"}", Toast.LENGTH_SHORT).show()
      false
    }
  }
}

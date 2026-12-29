package dev.sifttab.browser.core

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.net.Uri
import java.io.File
import java.io.FileOutputStream
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * Resizes user-chosen start-page background to keep RAM low and extracts
 * a vibrant dominant accent color directly in Kotlin (zero external libraries).
 */
object WallpaperHelper {
  fun wallpaperFile(context: Context): File = File(context.filesDir, "newtab_bg.jpg")

  fun saveAndExtractAccent(context: Context, uri: Uri): String? {
    val target = wallpaperFile(context)
    return try {
      val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
      context.contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, bounds) }
      var sample = 1
      val maxDim = max(bounds.outWidth, bounds.outHeight)
      while (maxDim / sample > 1600) sample *= 2

      val opts = BitmapFactory.Options().apply { inSampleSize = sample }
      val bmp = context.contentResolver.openInputStream(uri)?.use {
        BitmapFactory.decodeStream(it, null, opts)
      } ?: return null

      // Compute dominant vibrant color from a tiny 32x32 bitmap
      val tiny = Bitmap.createScaledBitmap(bmp, 32, 32, true)
      val accent = extractAccentHex(tiny)
      tiny.recycle()

      // Persist compressed JPEG for low RAM/disk footprint
      val tmp = File(target.parentFile, "${target.name}.tmp")
      FileOutputStream(tmp).use { out -> bmp.compress(Bitmap.CompressFormat.JPEG, 82, out) }
      bmp.recycle()
      if (!tmp.renameTo(target)) {
        tmp.copyTo(target, overwrite = true)
        tmp.delete()
      }
      accent
    } catch (_: Exception) {
      null
    }
  }

  fun clear(context: Context) {
    wallpaperFile(context).delete()
  }

  fun loadWallpaper(context: Context): Bitmap? {
    val f = wallpaperFile(context)
    if (!f.exists()) return null
    return try {
      BitmapFactory.decodeFile(f.absolutePath)
    } catch (_: Exception) {
      null
    }
  }

  private fun extractAccentHex(bmp: Bitmap): String {
    var rSum = 0.0
    var gSum = 0.0
    var bSum = 0.0
    var wSum = 0.0
    val hsv = FloatArray(3)
    for (y in 0 until bmp.height) {
      for (x in 0 until bmp.width) {
        val c = bmp.getPixel(x, y)
        val r = Color.red(c)
        val g = Color.green(c)
        val b = Color.blue(c)
        Color.RGBToHSV(r, g, b, hsv)
        val sat = hsv[1]
        val v = hsv[2]
        if (v < 0.14f || v > 0.92f || sat < 0.16f) continue
        val w = sat * 2.0 + 0.2
        rSum += r * w
        gSum += g * w
        bSum += b * w
        wSum += w
      }
    }
    if (wSum == 0.0) return "#12A594"
    val rr = min(255, max(0, (rSum / wSum).roundToInt()))
    val gg = min(255, max(0, (gSum / wSum).roundToInt()))
    val bb = min(255, max(0, (bSum / wSum).roundToInt()))
    return String.format("#%02X%02X%02X", rr, gg, bb)
  }
}

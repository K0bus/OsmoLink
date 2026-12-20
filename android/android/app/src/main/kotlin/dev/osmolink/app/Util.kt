package dev.osmolink.app

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.drawable.BitmapDrawable
import android.graphics.drawable.Drawable
import android.util.Base64
import java.io.ByteArrayOutputStream

object Util {
    /** PNG encodé en base64 (format des champs binaires du protocole en JSON). */
    fun pngBase64(bitmap: Bitmap?, max: Int): String? {
        if (bitmap == null) return null
        val scaled = scale(bitmap, max)
        val out = ByteArrayOutputStream()
        scaled.compress(Bitmap.CompressFormat.PNG, 100, out)
        return Base64.encodeToString(out.toByteArray(), Base64.NO_WRAP)
    }

    fun jpegBase64(bitmap: Bitmap?, max: Int): String? {
        if (bitmap == null) return null
        val scaled = scale(bitmap, max)
        val out = ByteArrayOutputStream()
        scaled.compress(Bitmap.CompressFormat.JPEG, 85, out)
        return Base64.encodeToString(out.toByteArray(), Base64.NO_WRAP)
    }

    fun scale(b: Bitmap, max: Int): Bitmap {
        val w = b.width
        val h = b.height
        if (w <= max && h <= max) return b
        val r = max.toFloat() / maxOf(w, h)
        return Bitmap.createScaledBitmap(b, maxOf(1, (w * r).toInt()), maxOf(1, (h * r).toInt()), true)
    }

    fun drawableToBitmap(d: Drawable?, size: Int): Bitmap? {
        if (d == null) return null
        if (d is BitmapDrawable && d.bitmap != null) return scale(d.bitmap, size)
        val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        d.setBounds(0, 0, size, size)
        d.draw(c)
        return bmp
    }
}

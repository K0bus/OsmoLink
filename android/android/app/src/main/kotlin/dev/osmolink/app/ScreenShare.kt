package dev.osmolink.app

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.DisplayMetrics
import android.view.WindowManager

/**
 * Miroir d'écran : capture (MediaProjection) encodée en H.264 Annex-B et
 * envoyée image par image au PC.
 */
class ScreenShare(
    private val service: OsmoLinkService,
    private val projection: MediaProjection,
    private val maxSize: Int,
    private val fps: Int,
    private val bitrate: Int,
) {
    companion object {
        var pending: Triple<Int, Int, Int>? = null

        /** Demande l'accord de l'utilisateur (écran système obligatoire). */
        fun request(service: OsmoLinkService, maxSize: Int, fps: Int, bitrate: Int) {
            pending = Triple(maxSize, fps, bitrate)
            val intent = Intent(service, ScreenShareActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            try {
                service.startActivity(intent)
            } catch (e: Exception) {
                service.notifyEvent(service.getString(R.string.screen_request_title), service.getString(R.string.screen_request_text), intent)
            }
            // Android 10+ peut bloquer l'ouverture depuis l'arrière-plan : la notification prend le relais.
            if (!MainActivity.visible) {
                service.notifyEvent(service.getString(R.string.screen_request_title), service.getString(R.string.screen_request_text), intent)
            }
        }
    }

    private val main = Handler(Looper.getMainLooper())
    private var codec: MediaCodec? = null
    private var display: VirtualDisplay? = null
    @Volatile private var running = false
    private var csd: ByteArray? = null

    fun start() {
        val wm = service.getSystemService(WindowManager::class.java)
        val metrics = DisplayMetrics()
        @Suppress("DEPRECATION") wm.defaultDisplay.getRealMetrics(metrics)
        val scale = minOf(1f, maxSize.toFloat() / maxOf(metrics.widthPixels, metrics.heightPixels))
        val w = ((metrics.widthPixels * scale).toInt() / 16) * 16
        val h = ((metrics.heightPixels * scale).toInt() / 16) * 16

        val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, w, h).apply {
            setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface)
            setInteger(MediaFormat.KEY_BIT_RATE, bitrate)
            setInteger(MediaFormat.KEY_FRAME_RATE, fps)
            setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 2)
            setLong(MediaFormat.KEY_REPEAT_PREVIOUS_FRAME_AFTER, 100_000)
            setInteger(MediaFormat.KEY_PROFILE, MediaCodecInfo.CodecProfileLevel.AVCProfileBaseline)
            setInteger(MediaFormat.KEY_LEVEL, MediaCodecInfo.CodecProfileLevel.AVCLevel31)
        }
        val enc = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
        enc.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
        val surface = enc.createInputSurface()
        enc.start()
        codec = enc

        projection.registerCallback(object : MediaProjection.Callback() {
            override fun onStop() {
                main.post { stop(true) }
            }
        }, main)
        display = projection.createVirtualDisplay("osmolink", w, h, metrics.densityDpi,
            DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, surface, null, null)

        service.send(Msg.of("screen_config", Msg.obj("width" to w, "height" to h)))
        running = true
        Thread({ drain(enc) }, "screen-encoder").start()
    }

    private fun drain(enc: MediaCodec) {
        val info = MediaCodec.BufferInfo()
        while (running) {
            val index = try { enc.dequeueOutputBuffer(info, 100_000) } catch (e: Exception) { break }
            if (index < 0) continue
            val buf = enc.getOutputBuffer(index)
            if (buf != null && info.size > 0) {
                val data = ByteArray(info.size)
                buf.position(info.offset)
                buf.get(data)
                if (info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0) {
                    csd = data
                } else {
                    val key = info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME != 0
                    // Les paramètres SPS/PPS accompagnent chaque image-clé.
                    val payload = if (key && csd != null) csd!! + data else data
                    val fp = service.pc
                    if (fp != null) Native.sendScreenFrame(fp, info.presentationTimeUs, key, payload)
                }
            }
            try { enc.releaseOutputBuffer(index, false) } catch (e: Exception) { break }
        }
    }

    fun stop(notifyPc: Boolean) {
        if (!running && codec == null) return
        running = false
        display?.release()
        display = null
        runCatching { codec?.stop() }
        runCatching { codec?.release() }
        codec = null
        runCatching { projection.stop() }
        if (service.screen === this) service.screen = null
        service.startInForeground(service.pc != null, projection = false)
        if (notifyPc) service.send(Msg.of("screen_stop"))
    }
}

/** Activité transparente qui affiche la demande d'autorisation de capture. */
class ScreenShareActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val mpm = getSystemService(MediaProjectionManager::class.java)
        @Suppress("DEPRECATION")
        startActivityForResult(mpm.createScreenCaptureIntent(), 1)
    }

    @Deprecated("API Activity simple, sans androidx")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        val service = OsmoLinkService.instance
        val params = ScreenShare.pending
        if (service == null || params == null || resultCode != RESULT_OK || data == null) {
            service?.send(Msg.of("screen_stop"))
            finish()
            return
        }
        // Android 14 : le service doit passer en type « mediaProjection » avant la capture.
        service.startInForeground(service.pc != null, projection = true)
        val mpm = getSystemService(MediaProjectionManager::class.java)
        val projection = mpm.getMediaProjection(resultCode, data)
        if (projection == null) {
            service.send(Msg.of("screen_stop"))
            finish()
            return
        }
        service.screen?.stop(false)
        val share = ScreenShare(service, projection, params.first, params.second, params.third)
        service.screen = share
        try {
            share.start()
        } catch (e: Exception) {
            share.stop(true)
        }
        finish()
    }
}

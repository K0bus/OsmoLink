package dev.osmolink.app

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CaptureRequest
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.util.Range
import android.util.Size
import android.view.Surface

/**
 * Caméra du téléphone utilisée comme webcam du PC : Camera2 → encodeur
 * H.264 → images envoyées au PC, qui les présente comme une caméra.
 */
class CameraStream(
    private val service: OsmoLinkService,
    private val back: Boolean,
    private val maxSize: Int,
    private val fps: Int,
    private val bitrate: Int,
) {
    companion object {
        /** Paramètres en attente de l'activité (permission, premier plan). */
        var pending: CameraStream? = null

        /** Démarre depuis une activité : Android exige le premier plan pour la caméra. */
        fun request(service: OsmoLinkService, back: Boolean, maxSize: Int, fps: Int, bitrate: Int) {
            service.camera?.stop(null)
            pending = CameraStream(service, back, maxSize, fps, bitrate)
            val intent = Intent(service, CameraActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            try {
                service.startActivity(intent)
            } catch (_: Exception) {}
            if (!MainActivity.visible) {
                service.notifyEvent(service.getString(R.string.camera_request_title), service.getString(R.string.camera_request_text), intent)
            }
        }
    }

    private val thread = HandlerThread("camera").apply { start() }
    private val handler = Handler(thread.looper)
    private var device: CameraDevice? = null
    private var session: CameraCaptureSession? = null
    private var codec: MediaCodec? = null
    private var surface: Surface? = null
    @Volatile private var running = false
    private var csd: ByteArray? = null

    private fun pickCamera(cm: CameraManager): String? {
        val want = if (back) CameraCharacteristics.LENS_FACING_BACK else CameraCharacteristics.LENS_FACING_FRONT
        return cm.cameraIdList.firstOrNull { cm.getCameraCharacteristics(it).get(CameraCharacteristics.LENS_FACING) == want }
            ?: cm.cameraIdList.firstOrNull()
    }

    /** Plus grande taille 16:9 (sinon quelconque) tenant dans `maxSize`. */
    private fun pickSize(sizes: Array<Size>): Size {
        val fit = sizes.filter { maxOf(it.width, it.height) <= maxSize && it.width % 16 == 0 && it.height % 16 == 0 }
        val wide = fit.filter { it.width * 9 == it.height * 16 }
        return (wide.ifEmpty { fit }).maxByOrNull { it.width * it.height } ?: sizes.minBy { it.width * it.height }
    }

    @SuppressLint("MissingPermission")
    fun start() {
        if (!Permissions.has(service, Manifest.permission.CAMERA)) throw SecurityException("camera")
        val cm = service.getSystemService(CameraManager::class.java)
        val id = pickCamera(cm) ?: throw IllegalStateException("no camera")
        val chars = cm.getCameraCharacteristics(id)
        val map = chars.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP) ?: throw IllegalStateException("no config")
        val size = pickSize(map.getOutputSizes(MediaCodec::class.java))
        val rotation = chars.get(CameraCharacteristics.SENSOR_ORIENTATION) ?: 0
        val facing = if (chars.get(CameraCharacteristics.LENS_FACING) == CameraCharacteristics.LENS_FACING_BACK) "back" else "front"
        val fpsRange = chars.get(CameraCharacteristics.CONTROL_AE_AVAILABLE_TARGET_FPS_RANGES)
            ?.filter { it.upper <= fps }?.maxWithOrNull(compareBy({ it.upper }, { it.lower }))

        val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, size.width, size.height).apply {
            setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface)
            setInteger(MediaFormat.KEY_BIT_RATE, bitrate)
            setInteger(MediaFormat.KEY_FRAME_RATE, fps)
            setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 2)
            setInteger(MediaFormat.KEY_PROFILE, MediaCodecInfo.CodecProfileLevel.AVCProfileBaseline)
            setInteger(MediaFormat.KEY_LEVEL, MediaCodecInfo.CodecProfileLevel.AVCLevel31)
        }
        val enc = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
        enc.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
        val input = enc.createInputSurface()
        enc.start()
        codec = enc
        surface = input
        running = true
        Thread({ drain(enc) }, "camera-encoder").start()

        cm.openCamera(id, object : CameraDevice.StateCallback() {
            override fun onOpened(camera: CameraDevice) {
                device = camera
                try {
                    @Suppress("DEPRECATION")
                    camera.createCaptureSession(listOf(input), object : CameraCaptureSession.StateCallback() {
                        override fun onConfigured(s: CameraCaptureSession) {
                            session = s
                            val req = camera.createCaptureRequest(CameraDevice.TEMPLATE_RECORD).apply {
                                addTarget(input)
                                if (fpsRange != null) set(CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE, Range(fpsRange.lower, fpsRange.upper))
                            }
                            try { s.setRepeatingRequest(req.build(), null, handler) } catch (e: Exception) { stop(e.message ?: "capture") }
                        }

                        override fun onConfigureFailed(s: CameraCaptureSession) = stop("configuration")
                    }, handler)
                } catch (e: Exception) {
                    stop(e.message ?: "session")
                }
            }

            override fun onDisconnected(camera: CameraDevice) = stop("camera_in_use")
            override fun onError(camera: CameraDevice, error: Int) = stop("camera_error_$error")
        }, handler)

        service.send(Msg.of("camera_config", Msg.obj("width" to size.width, "height" to size.height, "rotation" to rotation, "facing" to facing)))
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
                    val payload = if (key && csd != null) csd!! + data else data
                    val fp = service.pc
                    if (fp != null) Native.sendCameraFrame(fp, info.presentationTimeUs, key, payload)
                }
            }
            try { enc.releaseOutputBuffer(index, false) } catch (e: Exception) { break }
        }
    }

    /** `reason` non nul : arrêt subi, signalé au PC. */
    fun stop(reason: String?) {
        if (!running && codec == null) return
        running = false
        runCatching { session?.close() }
        runCatching { device?.close() }
        session = null
        device = null
        runCatching { codec?.stop() }
        runCatching { codec?.release() }
        runCatching { surface?.release() }
        codec = null
        thread.quitSafely()
        if (service.camera === this) service.camera = null
        service.startInForeground(service.pc != null, camera = false)
        if (reason != null) service.send(Msg.of("camera_stopped", Msg.obj("reason" to reason)))
    }
}

/** Activité transparente : demande la permission caméra et passe au premier plan. */
class CameraActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (Permissions.has(this, Manifest.permission.CAMERA)) launch() else requestPermissions(arrayOf(Manifest.permission.CAMERA), 1)
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (Permissions.has(this, Manifest.permission.CAMERA)) launch() else fail("permission")
    }

    private fun fail(reason: String) {
        CameraStream.pending = null
        OsmoLinkService.instance?.send(Msg.of("camera_stopped", Msg.obj("reason" to reason)))
        finish()
    }

    private fun launch() {
        val service = OsmoLinkService.instance
        val stream = CameraStream.pending
        CameraStream.pending = null
        if (service == null || stream == null) return finish()
        // Le service doit passer en type « camera » tant que l'app est au premier plan.
        try {
            service.startInForeground(service.pc != null, camera = true)
            service.camera = stream
            stream.start()
        } catch (e: Exception) {
            stream.stop(e.message ?: "camera")
        }
        finish()
    }
}


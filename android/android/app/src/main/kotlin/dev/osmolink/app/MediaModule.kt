package dev.osmolink.app

import android.content.ComponentName
import android.graphics.Bitmap
import android.media.MediaMetadata
import android.media.session.MediaController
import android.media.session.MediaSessionManager
import android.media.session.PlaybackState
import android.os.Handler
import android.os.Looper
import org.json.JSONObject

/** Lecture en cours sur le téléphone (MediaSession), pilotable depuis le PC. */
class MediaModule(private val service: OsmoLinkService) {
    private val main = Handler(Looper.getMainLooper())
    private var manager: MediaSessionManager? = null
    private var controller: MediaController? = null
    private var lastArt: Bitmap? = null
    private var lastArtB64: String? = null
    private var listening = false

    private val sessionsListener = MediaSessionManager.OnActiveSessionsChangedListener { list -> pick(list) }

    private val callback = object : MediaController.Callback() {
        override fun onPlaybackStateChanged(state: PlaybackState?) = publish()
        override fun onMetadataChanged(metadata: MediaMetadata?) = publish()
        override fun onSessionDestroyed() {
            controller?.let { service.send(Msg.of("media_stopped", Msg.obj("player" to it.packageName))) }
            controller = null
            refresh()
        }
    }

    /** (Re)lit les sessions ; nécessite l'accès aux notifications. */
    fun refresh() = main.post {
        val m = manager ?: service.getSystemService(MediaSessionManager::class.java).also { manager = it }
        val component = ComponentName(service, NotificationListener::class.java)
        try {
            if (!listening) {
                m.addOnActiveSessionsChangedListener(sessionsListener, component, main)
                listening = true
            }
            pick(m.getActiveSessions(component))
        } catch (e: SecurityException) {
            // Accès aux notifications pas encore accordé.
        }
    }

    fun stop() = main.post {
        if (listening) runCatching { manager?.removeOnActiveSessionsChangedListener(sessionsListener) }
        controller?.unregisterCallback(callback)
        controller = null
    }

    private fun pick(list: List<MediaController>?) {
        val best = list?.firstOrNull { it.playbackState?.state == PlaybackState.STATE_PLAYING } ?: list?.firstOrNull()
        if (best?.sessionToken == controller?.sessionToken) {
            publish()
            return
        }
        controller?.unregisterCallback(callback)
        controller = best
        best?.registerCallback(callback, main)
        publish()
    }

    private fun publish() {
        val c = controller ?: return
        val meta = c.metadata ?: return
        val state = c.playbackState
        val title = meta.getString(MediaMetadata.METADATA_KEY_TITLE) ?: return
        val art = meta.getBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART) ?: meta.getBitmap(MediaMetadata.METADATA_KEY_ART)
        if (art !== lastArt) {
            lastArt = art
            lastArtB64 = Util.jpegBase64(art, 384)
        }
        var position = state?.position ?: 0L
        if (state != null && state.state == PlaybackState.STATE_PLAYING && state.lastPositionUpdateTime > 0) {
            position += ((android.os.SystemClock.elapsedRealtime() - state.lastPositionUpdateTime) * state.playbackSpeed).toLong()
        }
        val info = c.playbackInfo
        val volume = if (info != null && info.volumeControl != 0 && info.maxVolume > 0) info.currentVolume * 100 / info.maxVolume else null
        val appName = try {
            service.packageManager.getApplicationLabel(service.packageManager.getApplicationInfo(c.packageName, 0)).toString()
        } catch (e: Exception) { c.packageName }
        service.send(Msg.of("media_state", Msg.obj(
            "player" to c.packageName,
            "player_name" to appName,
            "title" to title,
            "artist" to (meta.getString(MediaMetadata.METADATA_KEY_ARTIST) ?: meta.getString(MediaMetadata.METADATA_KEY_ALBUM_ARTIST) ?: ""),
            "album" to (meta.getString(MediaMetadata.METADATA_KEY_ALBUM) ?: ""),
            "duration_ms" to meta.getLong(MediaMetadata.METADATA_KEY_DURATION),
            "position_ms" to position,
            "playing" to (state?.state == PlaybackState.STATE_PLAYING),
            "volume" to volume,
            "art_png" to lastArtB64,
        )))
    }

    fun command(player: String?, action: JSONObject) = main.post {
        val c = controller ?: return@post
        if (player != null && player != c.packageName) return@post
        val t = c.transportControls
        when (action.getString("a")) {
            "play" -> t.play()
            "pause" -> t.pause()
            "play_pause" -> if (c.playbackState?.state == PlaybackState.STATE_PLAYING) t.pause() else t.play()
            "next" -> t.skipToNext()
            "previous" -> t.skipToPrevious()
            "seek" -> t.seekTo(action.getLong("position_ms"))
            "volume" -> c.playbackInfo?.let { c.setVolumeTo(action.getInt("percent") * it.maxVolume / 100, 0) }
        }
    }
}

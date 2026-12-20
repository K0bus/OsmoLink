package dev.osmolink.app

import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Intent
import android.media.AudioAttributes
import android.media.AudioManager
import android.media.Ringtone
import android.media.RingtoneManager
import android.os.Handler
import android.os.Looper

/** « Retrouver mon téléphone » : sonne fort, même en silencieux. */
class Ringer(private val service: OsmoLinkService) {
    private val main = Handler(Looper.getMainLooper())
    private var ringtone: Ringtone? = null
    private var savedVolume = -1

    fun start() = main.post {
        if (ringtone?.isPlaying == true) return@post
        val audio = service.getSystemService(AudioManager::class.java)
        savedVolume = audio.getStreamVolume(AudioManager.STREAM_ALARM)
        audio.setStreamVolume(AudioManager.STREAM_ALARM, audio.getStreamMaxVolume(AudioManager.STREAM_ALARM), 0)
        val uri = RingtoneManager.getActualDefaultRingtoneUri(service, RingtoneManager.TYPE_RINGTONE)
            ?: RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM)
        ringtone = RingtoneManager.getRingtone(service, uri)?.apply {
            audioAttributes = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM)
                .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build()
            if (android.os.Build.VERSION.SDK_INT >= 28) isLooping = true
            play()
        }
        val stop = PendingIntent.getService(service, 7, Intent(service, OsmoLinkService::class.java).setAction("stop_ring"), PendingIntent.FLAG_IMMUTABLE)
        val n = Notification.Builder(service, OsmoLinkService.CHANNEL_EVENTS)
            .setSmallIcon(R.drawable.ic_stat_osmolink)
            .setContentTitle(service.getString(R.string.ringing_title))
            .setContentText(service.getString(R.string.ringing_text))
            .setContentIntent(stop)
            .setDeleteIntent(stop)
            .addAction(Notification.Action.Builder(null, service.getString(R.string.stop), stop).build())
            .build()
        service.getSystemService(NotificationManager::class.java).notify(42, n)
        main.postDelayed({ stop() }, 60_000)
    }

    fun stop() = main.post {
        ringtone?.stop()
        ringtone = null
        if (savedVolume >= 0) {
            service.getSystemService(AudioManager::class.java).setStreamVolume(AudioManager.STREAM_ALARM, savedVolume, 0)
            savedVolume = -1
        }
        service.getSystemService(NotificationManager::class.java).cancel(42)
    }
}

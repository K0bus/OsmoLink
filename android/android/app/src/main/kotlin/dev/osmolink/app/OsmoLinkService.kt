package dev.osmolink.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.BatteryManager
import android.os.Build
import android.os.Environment
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.StatFs
import android.provider.Settings
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.Executors

/**
 * Service au premier plan : fait tourner le moteur Rust, relaie l'état du
 * téléphone vers le PC et exécute les commandes reçues.
 */
class OsmoLinkService : Service() {
    companion object {
        const val TAG = "osmolink"
        private const val CHANNEL_SERVICE = "service"
        const val CHANNEL_EVENTS = "events"
        private const val NOTIF_ID = 1

        @Volatile var instance: OsmoLinkService? = null
            private set

        /** Événements bruts du moteur, relayés à l'interface Flutter. */
        val listeners = CopyOnWriteArrayList<(String) -> Unit>()

        @Volatile var fingerprint: String = ""
            private set

        fun start(ctx: Context) {
            val i = Intent(ctx, OsmoLinkService::class.java)
            if (Build.VERSION.SDK_INT >= 26) ctx.startForegroundService(i) else ctx.startService(i)
        }

        fun emit(json: String) {
            for (l in listeners) l(json)
        }
    }

    private val main = Handler(Looper.getMainLooper())
    private val worker = Executors.newSingleThreadExecutor()
    @Volatile private var running = false

    /** PC actuellement connecté (empreinte hex) et son nom. */
    @Volatile var pc: String? = null
        private set
    @Volatile var pcName: String = ""
        private set

    private var multicast: WifiManager.MulticastLock? = null
    private var lastBattery = -1 to false
    private var servingFiles = false

    lateinit var sms: SmsModule
    lateinit var calls: CallModule
    lateinit var media: MediaModule
    lateinit var ringer: Ringer
    var screen: ScreenShare? = null
    var camera: CameraStream? = null
    private var fgsProjection = false
    private var fgsCamera = false
    private var bluetooth: BluetoothLink? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        instance = this
        createChannels()
        startInForeground(false)
        sms = SmsModule(this)
        calls = CallModule(this)
        media = MediaModule(this)
        ringer = Ringer(this)
        startEngine()
        val wifi = applicationContext.getSystemService(WifiManager::class.java)
        multicast = wifi?.createMulticastLock("osmolink")?.apply {
            setReferenceCounted(false)
            acquire()
        }
        registerReceiver(batteryReceiver, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        calls.register()
        sms.register()
        bluetooth = BluetoothLink(this).also { it.start() }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            "stop_ring" -> ringer.stop()
            "reconnect" -> runCatching { Native.call("reconnect") }
        }
        return START_STICKY
    }

    override fun onDestroy() {
        running = false
        instance = null
        runCatching { unregisterReceiver(batteryReceiver) }
        calls.unregister()
        sms.unregister()
        media.stop()
        bluetooth?.stop()
        multicast?.release()
        super.onDestroy()
    }

    // ------------------------------------------------------------------
    // Moteur

    private fun deviceName(): String =
        Settings.Global.getString(contentResolver, "device_name")
            ?: Settings.Secure.getString(contentResolver, "bluetooth_name")
            ?: Build.MODEL

    fun downloadsDir(): File {
        val shared = File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "OsmoLink")
        return if (Permissions.hasAllFiles(this)) shared else (getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS) ?: filesDir)
    }

    private fun startEngine() {
        val caps = JSONArray(listOf("battery", "notifications", "sms", "calls", "contacts", "media",
            "clipboard", "share", "file_system", "remote_input", "find_device", "screen_mirror", "camera", "rcs"))
        val hello = Msg.obj(
            "name" to deviceName(),
            "kind" to if (resources.configuration.smallestScreenWidthDp >= 600) "tablet" else "phone",
            "protocol_major" to 1,
            "protocol_minor" to 1,
            "app_version" to BuildConfig.VERSION_NAME,
            "capabilities" to caps,
        )
        val cfg = Msg.obj(
            "data_dir" to File(filesDir, "engine").absolutePath,
            "downloads_dir" to downloadsDir().absolutePath,
            "hello" to hello,
        )
        val res = JSONObject(Native.start(cfg.toString()))
        if (res.has("error")) {
            Log.e(TAG, "moteur : ${res.getString("error")}")
            return
        }
        fingerprint = res.getString("ok")
        running = true
        Thread({
            while (running) {
                val ev = try { Native.nextEvent(1000) } catch (e: Throwable) { "" }
                if (ev.isNotEmpty()) {
                    try { handleEvent(JSONObject(ev)) } catch (e: Exception) { Log.w(TAG, "événement : $e") }
                    main.post { emit(ev) }
                }
            }
        }, "osmolink-events").start()
    }

    /** Envoie un message au PC connecté (sans bloquer l'appelant). */
    fun send(message: JSONObject) {
        val fp = pc ?: return
        worker.execute {
            try {
                Native.call("send", Msg.obj("fingerprint" to fp, "message" to message))
            } catch (e: Exception) {
                Log.d(TAG, "envoi impossible : ${e.message}")
            }
        }
    }

    fun sendFile(path: String): Long? {
        val fp = pc ?: return null
        return (Native.call("send_file", Msg.obj("fingerprint" to fp, "path" to path)) as? Number)?.toLong()
    }

    private fun handleEvent(ev: JSONObject) {
        when (ev.getString("event")) {
            "peer_connected" -> {
                val kind = ev.optString("kind")
                if (kind == "desktop" || kind == "laptop") {
                    pc = ev.getString("fingerprint")
                    pcName = ev.optString("name")
                    startInForeground(true)
                    onPcConnected()
                }
            }
            "peer_disconnected" -> {
                if (ev.getString("fingerprint") == pc) {
                    pc = null
                    screen?.stop(false)
                    camera?.stop(null)
                    startInForeground(false)
                }
            }
            "message" -> if (ev.getString("fingerprint") == pc) onMessage(ev.getJSONObject("message"))
            "transfer_finished" -> if (ev.optBoolean("incoming") && ev.isNull("error")) {
                notifyEvent(getString(R.string.file_received), ev.optString("name"), null)
            }
        }
    }

    private fun onPcConnected() {
        lastBattery = -1 to false
        registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))?.let { sendBattery(it) }
        sendStatus()
        NotificationListener.instance?.sendAll()
        sms.rcs.scanActive()
        media.refresh()
        if (Permissions.hasAllFiles(this)) {
            if (!servingFiles) {
                runCatching { Native.call("serve_files", Msg.obj("root" to Environment.getExternalStorageDirectory().absolutePath)) }
                servingFiles = true
                runCatching { Native.call("set_downloads", Msg.obj("path" to downloadsDir().absolutePath)) }
            }
            val st = StatFs(Environment.getExternalStorageDirectory().path)
            send(Msg.of("file_system_available", Msg.obj("name" to deviceName(), "total" to st.totalBytes, "free" to st.availableBytes)))
        }
    }

    fun sendStatus() {
        val st = StatFs(Environment.getExternalStorageDirectory().path)
        val tm = getSystemService(android.telephony.TelephonyManager::class.java)
        send(Msg.of("status", Msg.obj(
            "network" to tm?.networkOperatorName?.takeIf { it.isNotBlank() },
            "signal" to null,
            "storage_free" to st.availableBytes,
            "storage_total" to st.totalBytes,
            "bluetooth_name" to BluetoothLink.adapterName(this),
        )))
    }

    private fun onMessage(m: JSONObject) {
        val c = m.optJSONObject("c") ?: JSONObject()
        when (m.getString("t")) {
            "notification_dismiss" -> NotificationListener.instance?.dismiss(c.getString("key"))
            "notification_action" -> NotificationListener.instance?.action(c.getString("key"), c.getString("action_id"), c.optString("reply").takeIf { !c.isNull("reply") })
            "sms_threads_request" -> worker.execute { sms.sendThreads() }
            "sms_messages_request" -> worker.execute {
                sms.sendMessages(c.getLong("thread_id"), if (c.isNull("before_ms")) null else c.getLong("before_ms"), c.optInt("limit", 60))
            }
            "sms_send" -> worker.execute {
                sms.send(
                    c.getLong("client_id"), c.getJSONArray("addresses"), c.getString("body"),
                    c.optString("via", "auto"), if (c.isNull("thread_id") || !c.has("thread_id")) null else c.getLong("thread_id"),
                )
            }
            "sms_mark_read" -> worker.execute { sms.markRead(c.getLong("thread_id")) }
            "contacts_request" -> worker.execute { sms.sendContacts(c.optString("query")) }
            "call_answer" -> calls.answer()
            "call_reject", "call_hang_up" -> calls.end()
            "call_dial" -> calls.dial(c.getString("number"))
            "call_log_request" -> worker.execute { calls.sendLog(c.optInt("limit", 100)) }
            "media_command" -> media.command(c.optString("player").takeIf { !c.isNull("player") }, c.getJSONObject("action"))
            "clipboard" -> main.post {
                getSystemService(ClipboardManager::class.java)?.setPrimaryClip(ClipData.newPlainText("OsmoLink", c.getString("text")))
            }
            "open_url" -> {
                val url = c.getString("url")
                if (url.startsWith("http://") || url.startsWith("https://")) {
                    notifyEvent(getString(R.string.link_from_pc), url, Intent(Intent.ACTION_VIEW, Uri.parse(url)))
                }
            }
            "ring" -> ringer.start()
            "ring_stop" -> ringer.stop()
            "screen_start" -> main.post { ScreenShare.request(this, c.optInt("max_size", 1280), c.optInt("fps", 30), c.optInt("bitrate", 6_000_000)) }
            "screen_stop" -> main.post { screen?.stop(false) }
            "camera_start" -> main.post {
                CameraStream.request(this, c.optString("facing") == "back", c.optInt("max_size", 1280), c.optInt("fps", 30), c.optInt("bitrate", 4_000_000))
            }
            "camera_stop" -> main.post { camera?.stop(null) }
            "bluetooth_bond" -> bluetooth?.bond(c.getString("address"))
            "screen_touch" -> RemoteAccessibility.instance?.touch(c.getString("action"), c.getDouble("x").toFloat(), c.getDouble("y").toFloat())
            "screen_scroll" -> RemoteAccessibility.instance?.scroll(c.getDouble("x").toFloat(), c.getDouble("y").toFloat(), c.getDouble("dy").toFloat())
            "screen_nav" -> RemoteAccessibility.instance?.nav(c.getString("key"))
        }
    }

    // ------------------------------------------------------------------
    // Batterie

    private val batteryReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = sendBattery(intent)
    }

    private fun sendBattery(intent: Intent) {
        val level = intent.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
        val scale = intent.getIntExtra(BatteryManager.EXTRA_SCALE, 100)
        val status = intent.getIntExtra(BatteryManager.EXTRA_STATUS, -1)
        if (level < 0) return
        val pct = level * 100 / maxOf(1, scale)
        val charging = status == BatteryManager.BATTERY_STATUS_CHARGING || status == BatteryManager.BATTERY_STATUS_FULL
        if ((pct to charging) == lastBattery) return
        lastBattery = pct to charging
        send(Msg.of("battery", Msg.obj("level" to pct, "charging" to charging)))
    }

    // ------------------------------------------------------------------
    // Notifications du service

    private fun createChannels() {
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(CHANNEL_SERVICE, getString(R.string.channel_service), NotificationManager.IMPORTANCE_MIN).apply {
            setShowBadge(false)
        })
        nm.createNotificationChannel(NotificationChannel(CHANNEL_EVENTS, getString(R.string.channel_events), NotificationManager.IMPORTANCE_HIGH))
    }

    private fun openAppIntent(): PendingIntent =
        PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE)

    /** `projection` / `camera` : null garde l'état courant. */
    fun startInForeground(connected: Boolean, projection: Boolean? = null, camera: Boolean? = null) {
        projection?.let { fgsProjection = it }
        camera?.let { fgsCamera = it }
        val text = if (connected) getString(R.string.connected_to, pcName) else getString(R.string.searching_pc)
        val n = Notification.Builder(this, CHANNEL_SERVICE)
            .setSmallIcon(R.drawable.ic_stat_osmolink)
            .setContentTitle("OsmoLink")
            .setContentText(text)
            .setOngoing(true)
            .setContentIntent(openAppIntent())
            .build()
        if (Build.VERSION.SDK_INT >= 29) {
            var type = ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE
            if (fgsProjection) type = type or ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION
            if (fgsCamera && Build.VERSION.SDK_INT >= 30) type = type or ServiceInfo.FOREGROUND_SERVICE_TYPE_CAMERA
            startForeground(NOTIF_ID, n, type)
        } else {
            startForeground(NOTIF_ID, n)
        }
    }

    private var eventId = 100

    fun notifyEvent(title: String, text: String, intent: Intent?) {
        val b = Notification.Builder(this, CHANNEL_EVENTS)
            .setSmallIcon(R.drawable.ic_stat_osmolink)
            .setContentTitle(title)
            .setContentText(text)
            .setAutoCancel(true)
        if (intent != null) {
            b.setContentIntent(PendingIntent.getActivity(this, eventId, intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE))
        }
        getSystemService(NotificationManager::class.java).notify(eventId++, b.build())
    }
}

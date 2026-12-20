package dev.osmolink.app

import android.content.ClipboardManager
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.OpenableColumns
import android.provider.Settings
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.EventChannel
import io.flutter.plugin.common.MethodChannel
import org.json.JSONObject
import java.io.File
import java.util.concurrent.Executors

/**
 * Interface Flutter. Elle ne garde aucun état réseau : tout passe par le
 * service, via le canal `osmolink/native` et le flux `osmolink/events`.
 */
class MainActivity : FlutterActivity() {
    companion object {
        @Volatile var visible = false
            private set
        private const val PICK_FILES = 10
        private const val PERMS = 11
    }

    private val io = Executors.newCachedThreadPool()
    private val main = Handler(Looper.getMainLooper())
    private var events: EventChannel.EventSink? = null
    private val forward: (String) -> Unit = { ev -> events?.success(ev) }
    private var pendingShare: Intent? = null
    /** Lien `osmolink://pair?…` ouvert depuis un QR code scanné par une autre appli. */
    private var pendingLink: String? = null

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        val messenger = flutterEngine.dartExecutor.binaryMessenger

        EventChannel(messenger, "osmolink/events").setStreamHandler(object : EventChannel.StreamHandler {
            override fun onListen(arguments: Any?, sink: EventChannel.EventSink) {
                events = sink
                OsmoLinkService.listeners.add(forward)
            }

            override fun onCancel(arguments: Any?) {
                OsmoLinkService.listeners.remove(forward)
                events = null
            }
        })

        MethodChannel(messenger, "osmolink/native").setMethodCallHandler { call, result ->
            when (call.method) {
                "start" -> {
                    OsmoLinkService.start(this)
                    io.execute {
                        // Le service démarre le moteur dans son onCreate.
                        repeat(50) { if (OsmoLinkService.fingerprint.isEmpty()) Thread.sleep(50) }
                        main.post {
                            result.success(OsmoLinkService.fingerprint)
                            pendingShare?.let { handleShare(it) }
                            pendingShare = null
                        }
                    }
                }
                "command" -> io.execute {
                    val out = try { Native.command(call.arguments as String) } catch (e: Throwable) { JSONObject().put("error", e.message).toString() }
                    main.post { result.success(out) }
                }
                "send" -> {
                    OsmoLinkService.instance?.send(JSONObject(call.arguments as String))
                    result.success(OsmoLinkService.instance?.pc != null)
                }
                "state" -> {
                    val s = OsmoLinkService.instance
                    result.success(JSONObject()
                        .put("fingerprint", OsmoLinkService.fingerprint)
                        .put("pc", s?.pc ?: JSONObject.NULL)
                        .put("pc_name", s?.pcName ?: "")
                        .toString())
                }
                "permissions" -> result.success(Permissions.status(this))
                "request" -> {
                    request(call.arguments as String)
                    result.success(null)
                }
                "sendClipboard" -> {
                    val text = getSystemService(ClipboardManager::class.java)?.primaryClip?.getItemAt(0)?.coerceToText(this)?.toString()
                    if (text.isNullOrEmpty()) {
                        result.success(false)
                    } else {
                        OsmoLinkService.instance?.send(Msg.of("clipboard", Msg.obj("text" to text)))
                        result.success(true)
                    }
                }
                "pickFiles" -> {
                    val i = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
                        .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
                    @Suppress("DEPRECATION") startActivityForResult(i, PICK_FILES)
                    result.success(null)
                }
                "takePairLink" -> {
                    result.success(pendingLink)
                    pendingLink = null
                }
                "stopService" -> {
                    stopService(Intent(this, OsmoLinkService::class.java))
                    result.success(null)
                }
                else -> result.notImplemented()
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        pendingShare = intent?.takeIf { it.action == Intent.ACTION_SEND || it.action == Intent.ACTION_SEND_MULTIPLE }
        pendingLink = intent?.takeIf { it.action == Intent.ACTION_VIEW }?.dataString
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (intent.action == Intent.ACTION_SEND || intent.action == Intent.ACTION_SEND_MULTIPLE) handleShare(intent)
        if (intent.action == Intent.ACTION_VIEW && intent.dataString != null) {
            if (events != null) {
                events?.success(JSONObject().put("event", "pair_link").put("uri", intent.dataString).toString())
            } else {
                pendingLink = intent.dataString
            }
        }
    }

    override fun onResume() {
        super.onResume()
        visible = true
        events?.success(JSONObject().put("event", "resumed").toString())
    }

    override fun onPause() {
        visible = false
        super.onPause()
    }

    private fun request(group: String) {
        val perms = Permissions.groups[group]
        if (perms != null) {
            requestPermissions(perms.toTypedArray(), PERMS)
            return
        }
        val intent = when (group) {
            "notifications" -> Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS)
            "files" -> if (Build.VERSION.SDK_INT >= 30) {
                Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:$packageName"))
            } else {
                requestPermissions(arrayOf(android.Manifest.permission.WRITE_EXTERNAL_STORAGE, android.Manifest.permission.READ_EXTERNAL_STORAGE), PERMS)
                return
            }
            "accessibility" -> Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)
            "battery" -> @Suppress("BatteryLife") Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:$packageName"))
            else -> return
        }
        runCatching { startActivity(intent) }
    }

    @Deprecated("API Activity simple, sans androidx")
    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        events?.success(JSONObject().put("event", "permissions").toString())
        // Les modules SMS / appels s'abonnent au démarrage du service : on le relance.
        OsmoLinkService.instance?.let {
            it.sms.unregister(); it.sms.register()
            it.calls.unregister(); it.calls.register()
        }
    }

    @Deprecated("API Activity simple, sans androidx")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != PICK_FILES || resultCode != RESULT_OK || data == null) return
        val uris = ArrayList<Uri>()
        data.clipData?.let { c -> for (i in 0 until c.itemCount) uris.add(c.getItemAt(i).uri) }
        data.data?.let { if (uris.isEmpty()) uris.add(it) }
        sendUris(uris)
    }

    private fun handleShare(intent: Intent) {
        val service = OsmoLinkService.instance ?: return
        val text = intent.getStringExtra(Intent.EXTRA_TEXT)
        val uris = ArrayList<Uri>()
        @Suppress("DEPRECATION")
        if (intent.action == Intent.ACTION_SEND_MULTIPLE) {
            intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM)?.let { uris.addAll(it) }
        } else {
            intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)?.let { uris.add(it) }
        }
        if (uris.isNotEmpty()) {
            sendUris(uris)
        } else if (!text.isNullOrBlank()) {
            val url = Regex("https?://\\S+").find(text)?.value
            if (url != null && url.length >= text.trim().length - 1) {
                service.send(Msg.of("open_url", Msg.obj("url" to url)))
            } else {
                service.send(Msg.of("clipboard", Msg.obj("text" to text)))
            }
            events?.success(JSONObject().put("event", "shared").put("kind", if (url != null) "url" else "text").toString())
        }
        setIntent(Intent())
    }

    /** Copie les documents choisis dans le cache puis les envoie au PC. */
    private fun sendUris(uris: List<Uri>) {
        val service = OsmoLinkService.instance ?: return
        io.execute {
            for (uri in uris) {
                try {
                    var name = "fichier"
                    contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
                        if (it.moveToFirst()) name = it.getString(0) ?: name
                    }
                    val dir = File(cacheDir, "outgoing/${System.nanoTime()}").apply { mkdirs() }
                    val file = File(dir, name.replace('/', '_'))
                    contentResolver.openInputStream(uri)?.use { input -> file.outputStream().use { input.copyTo(it) } }
                    service.sendFile(file.absolutePath)
                    main.post { events?.success(JSONObject().put("event", "shared").put("kind", "file").put("name", name).toString()) }
                } catch (e: Exception) {
                    main.post { events?.success(JSONObject().put("event", "share_failed").put("reason", e.message).toString()) }
                }
            }
        }
    }
}

package dev.osmolink.app

import android.Manifest
import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.Environment
import android.os.PowerManager
import android.provider.Settings

object Permissions {
    fun has(ctx: Context, p: String) = ctx.checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED

    fun hasAllFiles(ctx: Context) =
        if (Build.VERSION.SDK_INT >= 30) Environment.isExternalStorageManager() else has(ctx, Manifest.permission.WRITE_EXTERNAL_STORAGE)

    fun hasBluetooth(ctx: Context) =
        if (Build.VERSION.SDK_INT >= 31) has(ctx, Manifest.permission.BLUETOOTH_CONNECT) else true

    fun hasNotificationAccess(ctx: Context): Boolean {
        val flat = Settings.Secure.getString(ctx.contentResolver, "enabled_notification_listeners") ?: return false
        val me = ComponentName(ctx, NotificationListener::class.java).flattenToString()
        return flat.split(':').any { it == me }
    }

    fun hasAccessibility(ctx: Context): Boolean {
        val flat = Settings.Secure.getString(ctx.contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES) ?: return false
        val me = ComponentName(ctx, RemoteAccessibility::class.java).flattenToString()
        return flat.split(':').any { it.equals(me, ignoreCase = true) }
    }

    fun ignoresBattery(ctx: Context) = ctx.getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(ctx.packageName)

    /** Groupes de permissions présentés dans l'écran d'accueil de l'app. */
    val groups: Map<String, List<String>> = buildMap {
        put("sms", listOf(Manifest.permission.READ_SMS, Manifest.permission.SEND_SMS, Manifest.permission.RECEIVE_SMS))
        put("calls", listOf(Manifest.permission.READ_PHONE_STATE, Manifest.permission.READ_CALL_LOG, Manifest.permission.ANSWER_PHONE_CALLS, Manifest.permission.CALL_PHONE))
        put("contacts", listOf(Manifest.permission.READ_CONTACTS))
        if (Build.VERSION.SDK_INT >= 33) put("post_notifications", listOf(Manifest.permission.POST_NOTIFICATIONS))
        if (Build.VERSION.SDK_INT >= 31) put("bluetooth", listOf(Manifest.permission.BLUETOOTH_CONNECT))
    }

    fun status(ctx: Context): Map<String, Boolean> {
        val m = HashMap<String, Boolean>()
        for ((k, perms) in groups) m[k] = perms.all { has(ctx, it) }
        m["notifications"] = hasNotificationAccess(ctx)
        m["files"] = hasAllFiles(ctx)
        m["accessibility"] = hasAccessibility(ctx)
        m["battery"] = ignoresBattery(ctx)
        return m
    }
}

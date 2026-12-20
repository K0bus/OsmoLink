package dev.osmolink.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/** Relance le service au démarrage, si l'utilisateur a déjà appairé un PC. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED && intent.action != Intent.ACTION_MY_PACKAGE_REPLACED) return
        val prefs = context.getSharedPreferences("FlutterSharedPreferences", Context.MODE_PRIVATE)
        if (prefs.getBoolean("flutter.onboarded", false)) OsmoLinkService.start(context)
    }
}

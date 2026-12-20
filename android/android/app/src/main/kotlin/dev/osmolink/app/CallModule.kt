package dev.osmolink.app

import android.content.BroadcastReceiver
import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.Uri
import android.os.Bundle
import android.provider.CallLog
import android.telecom.TelecomManager
import android.telephony.TelephonyManager
import org.json.JSONArray

/** Appels : état (sonnerie, en cours, fin), décrocher / raccrocher / composer, journal. */
class CallModule(private val service: OsmoLinkService) {
    private var previous = TelephonyManager.EXTRA_STATE_IDLE
    private var number = ""

    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            val state = intent.getStringExtra(TelephonyManager.EXTRA_STATE) ?: return
            @Suppress("DEPRECATION")
            intent.getStringExtra(TelephonyManager.EXTRA_INCOMING_NUMBER)?.let { if (it.isNotBlank()) number = it }
            // Le système envoie l'intent deux fois (avec et sans numéro) : on ignore les doublons.
            if (state == previous && state != TelephonyManager.EXTRA_STATE_RINGING) return
            val out = when (state) {
                TelephonyManager.EXTRA_STATE_RINGING -> "ringing"
                TelephonyManager.EXTRA_STATE_OFFHOOK -> if (previous == TelephonyManager.EXTRA_STATE_RINGING) "active" else "active"
                else -> if (previous == TelephonyManager.EXTRA_STATE_RINGING) "missed" else "ended"
            }
            previous = state
            val name = service.sms.contactName(number)
            service.send(Msg.of("call", Msg.obj(
                "state" to out,
                "number" to number,
                "name" to name.ifBlank { null },
                "photo_png" to if (out == "ringing") service.sms.contactPhoto(number) else null,
            )))
            if (state == TelephonyManager.EXTRA_STATE_IDLE) number = ""
        }
    }

    fun register() {
        service.registerReceiver(receiver, IntentFilter(TelephonyManager.ACTION_PHONE_STATE_CHANGED))
    }

    fun unregister() {
        runCatching { service.unregisterReceiver(receiver) }
    }

    private fun telecom() = service.getSystemService(TelecomManager::class.java)

    @Suppress("DEPRECATION", "MissingPermission")
    fun answer() {
        runCatching { telecom().acceptRingingCall() }
    }

    @Suppress("DEPRECATION", "MissingPermission")
    fun end() {
        if (android.os.Build.VERSION.SDK_INT >= 28) runCatching { telecom().endCall() }
    }

    @Suppress("MissingPermission")
    fun dial(n: String) {
        number = n
        runCatching { telecom().placeCall(Uri.fromParts("tel", n, null), Bundle()) }
    }

    fun sendLog(limit: Int) {
        val entries = JSONArray()
        if (Permissions.has(service, android.Manifest.permission.READ_CALL_LOG)) {
            val max = limit.coerceIn(1, 500)
            try {
                // Pas de « LIMIT » dans le tri : le fournisseur du journal d'appels
                // le refuse (grammaire stricte) ; la limite passe par les arguments.
                val args = Bundle().apply {
                    putStringArray(ContentResolver.QUERY_ARG_SORT_COLUMNS, arrayOf(CallLog.Calls.DATE))
                    putInt(ContentResolver.QUERY_ARG_SORT_DIRECTION, ContentResolver.QUERY_SORT_DIRECTION_DESCENDING)
                    putInt(ContentResolver.QUERY_ARG_LIMIT, max)
                }
                service.contentResolver.query(
                    CallLog.Calls.CONTENT_URI,
                    arrayOf(CallLog.Calls.NUMBER, CallLog.Calls.CACHED_NAME, CallLog.Calls.TYPE, CallLog.Calls.DATE, CallLog.Calls.DURATION),
                    args, null,
                )?.use { c ->
                    while (c.moveToNext() && entries.length() < max) {
                        val kind = when (c.getInt(2)) {
                            CallLog.Calls.OUTGOING_TYPE -> "outgoing"
                            CallLog.Calls.MISSED_TYPE -> "missed"
                            CallLog.Calls.REJECTED_TYPE, CallLog.Calls.BLOCKED_TYPE -> "rejected"
                            else -> "incoming"
                        }
                        val number = c.getString(0) ?: ""
                        val name = c.getString(1)?.takeIf { it.isNotBlank() } ?: service.sms.contactName(number).takeIf { it.isNotBlank() }
                        entries.put(Msg.obj(
                            "number" to number,
                            "name" to name,
                            "kind" to kind,
                            "date_ms" to c.getLong(3),
                            "duration_s" to c.getInt(4),
                        ))
                    }
                }
            } catch (e: Exception) {
                android.util.Log.w(OsmoLinkService.TAG, "journal d'appels : $e")
            }
        }
        service.send(Msg.of("call_log", Msg.obj("entries" to entries)))
    }
}

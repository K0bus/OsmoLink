package dev.osmolink.app

import android.app.Notification
import android.app.RemoteInput
import android.content.Intent
import android.os.Bundle
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import org.json.JSONArray

/** Relaie les notifications du téléphone et exécute ignorer / réponse rapide. */
class NotificationListener : NotificationListenerService() {
    companion object {
        @Volatile var instance: NotificationListener? = null
            private set
    }

    private val iconCache = HashMap<String, String?>()

    override fun onListenerConnected() {
        instance = this
        OsmoLinkService.instance?.media?.refresh()
    }

    override fun onListenerDisconnected() {
        instance = null
    }

    private fun relevant(sbn: StatusBarNotification): Boolean {
        val n = sbn.notification
        if (sbn.packageName == packageName) return false
        if (n.flags and Notification.FLAG_ONGOING_EVENT != 0) return false
        if (n.flags and Notification.FLAG_GROUP_SUMMARY != 0) return false
        if (n.category == Notification.CATEGORY_TRANSPORT || n.category == Notification.CATEGORY_CALL) return false
        val e = n.extras
        return !e.getCharSequence(Notification.EXTRA_TITLE).isNullOrBlank() || !e.getCharSequence(Notification.EXTRA_TEXT).isNullOrBlank()
    }

    private fun appName(pkg: String): String = try {
        packageManager.getApplicationLabel(packageManager.getApplicationInfo(pkg, 0)).toString()
    } catch (e: Exception) {
        pkg
    }

    private fun icon(pkg: String): String? = iconCache.getOrPut(pkg) {
        try {
            Util.pngBase64(Util.drawableToBitmap(packageManager.getApplicationIcon(pkg), 64), 64)
        } catch (e: Exception) {
            null
        }
    }

    private fun toJson(sbn: StatusBarNotification) = run {
        val n = sbn.notification
        val e = n.extras
        val text = e.getCharSequence(Notification.EXTRA_BIG_TEXT) ?: e.getCharSequence(Notification.EXTRA_TEXT) ?: ""
        val actions = JSONArray()
        n.actions?.forEachIndexed { i, a ->
            val reply = a.remoteInputs?.any { it.allowFreeFormInput } == true
            actions.put(Msg.obj("id" to i.toString(), "label" to a.title?.toString().orEmpty(), "reply" to reply))
        }
        Msg.obj(
            "key" to sbn.key,
            "app_package" to sbn.packageName,
            "app_name" to appName(sbn.packageName),
            "title" to (e.getCharSequence(Notification.EXTRA_TITLE)?.toString() ?: ""),
            "text" to text.toString(),
            "time_ms" to sbn.postTime,
            "dismissable" to sbn.isClearable,
            "actions" to actions,
            "icon_png" to icon(sbn.packageName),
        )
    }

    private fun rcs(): RcsModule? = try { OsmoLinkService.instance?.sms?.rcs } catch (e: Exception) { null }

    override fun onNotificationPosted(sbn: StatusBarNotification) {
        rcs()?.onPosted(sbn)
        if (relevant(sbn)) OsmoLinkService.instance?.send(Msg.of("notification", toJson(sbn)))
    }

    override fun onNotificationRemoved(sbn: StatusBarNotification) {
        rcs()?.onRemoved(sbn)
        if (relevant(sbn)) OsmoLinkService.instance?.send(Msg.of("notification_removed", Msg.obj("key" to sbn.key)))
    }

    fun active(): List<StatusBarNotification> = try { activeNotifications?.toList() ?: emptyList() } catch (e: Exception) { emptyList() }

    fun isActive(key: String): Boolean = try {
        getActiveNotifications(arrayOf(key))?.isNotEmpty() == true
    } catch (e: Exception) { false }

    /** Répond par la réponse rapide de la notification ; false si impossible. */
    fun reply(key: String, text: String): Boolean {
        val sbn = try { getActiveNotifications(arrayOf(key))?.firstOrNull() } catch (e: Exception) { null } ?: return false
        val action = sbn.notification.actions?.firstOrNull { a -> a.remoteInputs?.any { it.allowFreeFormInput } == true } ?: return false
        return try {
            val intent = Intent()
            val results = Bundle()
            for (ri in action.remoteInputs) results.putCharSequence(ri.resultKey, text)
            RemoteInput.addResultsToIntent(action.remoteInputs, intent, results)
            action.actionIntent.send(this, 0, intent)
            true
        } catch (e: Exception) { false }
    }

    /** Envoie toutes les notifications actives (à la connexion). */
    fun sendAll() {
        val list = try { activeNotifications } catch (e: Exception) { null } ?: return
        for (sbn in list.sortedBy { it.postTime }) {
            if (relevant(sbn)) OsmoLinkService.instance?.send(Msg.of("notification", toJson(sbn)))
        }
    }

    fun dismiss(key: String) {
        try { cancelNotification(key) } catch (_: Exception) {}
    }

    fun action(key: String, id: String, reply: String?) {
        val sbn = try { getActiveNotifications(arrayOf(key))?.firstOrNull() } catch (e: Exception) { null } ?: return
        val action = sbn.notification.actions?.getOrNull(id.toIntOrNull() ?: return) ?: return
        try {
            val inputs = action.remoteInputs
            if (reply != null && inputs != null && inputs.isNotEmpty()) {
                val intent = Intent()
                val results = Bundle()
                for (ri in inputs) results.putCharSequence(ri.resultKey, reply)
                RemoteInput.addResultsToIntent(inputs, intent, results)
                action.actionIntent.send(this, 0, intent)
            } else {
                action.actionIntent.send()
            }
        } catch (_: Exception) {}
    }
}

package dev.osmolink.app

import android.app.Notification
import android.app.Person
import android.app.RemoteInput
import android.content.Intent
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.service.notification.StatusBarNotification
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * Messages RCS (« chat » par Internet) et lien avec les notifications de
 * l'appli Messages.
 *
 * Depuis 2026, Google Messages ne range plus les RCS chiffrés de bout en bout
 * dans la base SMS d'Android : seule l'appli SMS par défaut y a accès. La
 * seule source restante, pour une appli comme OsmoLink, ce sont les
 * notifications (style « conversation ») de l'appli Messages. On en tire :
 * - les messages RCS (ceux qui n'existent pas en SMS/MMS), gardés en local ;
 * - l'action « Répondre » (réponse RCS depuis le PC) ;
 * - l'action « Marquer comme lu » (lu sur le PC = lu sur le téléphone).
 * Les actions sont gardées après la disparition de la notification : l'appli
 * Messages accepte en général encore leur déclenchement.
 */
class RcsModule(private val service: OsmoLinkService, private val sms: SmsModule) {
    companion object {
        /** Applis de messagerie qui portent les SMS et le RCS. */
        val PACKAGES = setOf(
            "com.google.android.apps.messaging",
            "com.samsung.android.messaging",
        )
        private const val MAX_STORED = 3000
        private val READ_LABEL = Regex("(?i)(read|lu|gelesen|leído|letto|lido)")
    }

    private val file = File(service.filesDir, "rcs.json")
    private val messages = ArrayList<JSONObject>()
    /** Titre et avatar des conversations sans fil SMS (groupes, numéros inconnus). */
    private val titles = HashMap<Long, String>()
    private val avatars = HashMap<Long, String>()
    private var nextId = -1L

    /** Conversation → clé de la notification en cours et actions utiles. */
    private class Link(var key: String?, var reply: Notification.Action?, var markRead: Notification.Action?)
    private val links = HashMap<Long, Link>()
    /** Clé de notification → conversation. */
    private val byKey = HashMap<String, Long>()
    /** Conversations lues sur le PC avant que leur notification ne soit traitée. */
    private val pendingRead = HashMap<Long, Long>()

    init {
        load()
    }

    @Synchronized private fun load() {
        try {
            if (!file.exists()) return
            val o = JSONObject(file.readText())
            val arr = o.getJSONArray("messages")
            for (i in 0 until arr.length()) messages.add(arr.getJSONObject(i))
            val t = o.optJSONObject("titles") ?: JSONObject()
            for (k in t.keys()) titles[k.toLong()] = t.getString(k)
            val a = o.optJSONObject("avatars") ?: JSONObject()
            for (k in a.keys()) avatars[k.toLong()] = a.getString(k)
            nextId = o.optLong("next_id", -1L)
        } catch (_: Exception) {}
    }

    @Synchronized private fun save() {
        try {
            while (messages.size > MAX_STORED) messages.removeAt(0)
            val t = JSONObject()
            for ((k, v) in titles) t.put(k.toString(), v)
            val a = JSONObject()
            for ((k, v) in avatars) a.put(k.toString(), v)
            val o = JSONObject().put("messages", JSONArray(messages)).put("titles", t).put("avatars", a).put("next_id", nextId)
            val tmp = File(file.path + ".tmp")
            tmp.writeText(o.toString())
            tmp.renameTo(file)
        } catch (_: Exception) {}
    }

    // ------------------------------------------------------------------
    // Capture

    fun onPosted(sbn: StatusBarNotification) {
        if (sbn.packageName !in PACKAGES) return
        val parsed = parse(sbn) ?: return
        // Le SMS correspondant arrive parfois dans le fournisseur juste après
        // la notification : on attend un peu avant de décider.
        sms.post({ ingest(parsed) }, 2500)
    }

    /** Notification retirée : lue ou effacée sur le téléphone. */
    fun onRemoved(sbn: StatusBarNotification) {
        if (sbn.packageName !in PACKAGES) return
        val thread = synchronized(this) {
            val t = byKey.remove(sbn.key) ?: return
            links[t]?.let { if (it.key == sbn.key) it.key = null }
            t
        }
        // Les messages RCS de cette conversation sont considérés comme lus ;
        // le PC rafraîchit ses compteurs.
        if (setRead(thread)) save()
        scheduleThreadsRefresh()
    }

    /** Relit les notifications déjà affichées (à la connexion du PC). */
    fun scanActive() {
        val list = NotificationListener.instance?.active() ?: return
        for (sbn in list) if (sbn.packageName in PACKAGES) parse(sbn)?.let { p -> sms.post({ ingest(p) }, 0) }
    }

    private class Incoming(
        val key: String,
        val convKey: String,
        val title: String,
        val group: Boolean,
        val reply: Notification.Action?,
        val markRead: Notification.Action?,
        val avatar: String?,
        val items: List<Item>,
    )

    private class Item(val text: String, val time: Long, val sender: String?, val person: String?, val image: String?)

    private fun parse(sbn: StatusBarNotification): Incoming? {
        val n = sbn.notification
        val e = n.extras
        @Suppress("DEPRECATION")
        val arr = e.getParcelableArray(Notification.EXTRA_MESSAGES) ?: return null
        val title = (e.getCharSequence(Notification.EXTRA_CONVERSATION_TITLE) ?: e.getCharSequence(Notification.EXTRA_TITLE))?.toString() ?: return null
        val group = e.getBoolean(Notification.EXTRA_IS_GROUP_CONVERSATION, false)
        var avatar: String? = null
        val items = arr.mapNotNull { p ->
            val b = p as? Bundle ?: return@mapNotNull null
            val person: Person? = if (Build.VERSION.SDK_INT >= 28) {
                @Suppress("DEPRECATION") b.getParcelable("sender_person")
            } else null
            val icon = person?.icon
            if (avatar == null && !group && icon != null) {
                avatar = runCatching { Util.pngBase64(Util.drawableToBitmap(icon.loadDrawable(service), 128), 128) }.getOrNull()
            }
            val image = imageOf(b)
            val text = b.getCharSequence("text")?.toString()?.takeIf { it.isNotBlank() }
                ?: if (image != null) "📷" else return@mapNotNull null
            val sender = person?.name?.toString() ?: b.getCharSequence("sender")?.toString()
            Item(text, b.getLong("time"), sender, person?.uri, image)
        }
        if (items.isEmpty()) return null
        val actions = n.actions.orEmpty()
        val reply = actions.firstOrNull { a -> a.remoteInputs?.any { it.allowFreeFormInput } == true }
        val markRead = actions.firstOrNull { Build.VERSION.SDK_INT >= 28 && it.semanticAction == Notification.Action.SEMANTIC_ACTION_MARK_AS_READ }
            ?: actions.firstOrNull { it.remoteInputs.isNullOrEmpty() && READ_LABEL.containsMatchIn(it.title ?: "") }
        val convKey = n.shortcutId ?: "${sbn.packageName}|$title"
        return Incoming(sbn.key, convKey, title, group, reply, markRead, avatar, items)
    }

    /** Image jointe au message, si l'appli Messages nous laisse la lire. */
    private fun imageOf(b: Bundle): String? {
        val type = b.getString("type") ?: return null
        if (!type.startsWith("image/")) return null
        @Suppress("DEPRECATION")
        val uri = b.getParcelable<Uri>("uri") ?: return null
        return try {
            service.contentResolver.openInputStream(uri)?.use { Util.jpegBase64(BitmapFactory.decodeStream(it), 1024) }
        } catch (e: Exception) { null }
    }

    /** Numéro du correspondant : URI « tel: », fiche contact, ou nom exact. */
    private fun numberOf(item: Item?, title: String): String? {
        val uri = item?.person
        if (uri != null) {
            if (uri.startsWith("tel:")) return Uri.decode(uri.removePrefix("tel:"))
            if (uri.startsWith("content:")) sms.numbersForContactUri(uri).firstOrNull()?.let { return it }
        }
        return sms.numbersForName(item?.sender ?: title).firstOrNull()
    }

    private fun ingest(inc: Incoming) {
        val threadId: Long
        val address: String
        val first = inc.items.lastOrNull { it.sender != null }
        if (inc.group) {
            threadId = synthetic(inc.convKey)
            address = inc.title
            synchronized(this) { titles[threadId] = inc.title }
        } else {
            val number = numberOf(first, inc.title)
            val existing = number?.let { sms.threadForNumber(it) }
            if (existing != null) {
                threadId = existing
                address = number
            } else {
                threadId = synthetic(inc.convKey)
                address = number ?: inc.title
                synchronized(this) {
                    titles[threadId] = inc.title
                    inc.avatar?.let { avatars[threadId] = it }
                }
            }
        }
        val readOnPc = synchronized(this) {
            val link = links.getOrPut(threadId) { Link(null, null, null) }
            link.key = inc.key
            inc.reply?.let { link.reply = it }
            inc.markRead?.let { link.markRead = it }
            byKey[inc.key] = threadId
            // Lue sur le PC juste avant l'arrivée de la notification.
            val at = pendingRead.remove(threadId)
            at != null && System.currentTimeMillis() - at < 15_000
        }

        var changed = false
        for (it in inc.items) {
            val outgoing = it.sender == null
            // Un SMS / MMS déjà présent dans le fournisseur n'est pas un RCS.
            if (sms.smsExists(it.text, it.time) || sms.mms.textExists(it.text, it.time)) continue
            val m = record(threadId, address, it.text, it.time, outgoing, if (inc.group && !outgoing) it.sender else null, it.image) ?: continue
            changed = true
            service.send(Msg.of("sms_received", m))
        }
        if (changed) save()
        if (readOnPc) markRead(threadId)
    }

    /** Ajoute un message s'il n'est pas déjà connu ; le renvoie, sinon null. */
    @Synchronized
    private fun record(threadId: Long, address: String, body: String, time: Long, outgoing: Boolean, sender: String?, image: String?): JSONObject? {
        val dup = messages.any {
            it.getLong("thread_id") == threadId && it.getBoolean("outgoing") == outgoing &&
                it.getString("body") == body && kotlin.math.abs(it.getLong("date_ms") - time) < 120_000
        }
        if (dup) return null
        // Les images ne sont pas gardées sur le disque (taille) : seulement envoyées à la réception.
        val stored = Msg.obj(
            "id" to nextId--,
            "thread_id" to threadId,
            "address" to address,
            "body" to body,
            "date_ms" to time,
            "outgoing" to outgoing,
            "read" to outgoing,
            "attachments" to JSONArray(),
            "kind" to "rcs",
            "sender_name" to sender,
        )
        messages.add(stored)
        val sent = JSONObject(stored.toString())
        if (image != null) sent.put("attachments", JSONArray().put(Msg.obj("mime" to "image/jpeg", "data" to image)))
        return sent
    }

    /** Identifiant négatif stable pour une conversation sans fil SMS. */
    private fun synthetic(convKey: String): Long = -(1_000L + (convKey.hashCode().toLong() and 0x7fffffffL))

    // ------------------------------------------------------------------
    // Lecture

    @Synchronized
    fun latestPerThread(): List<JSONObject> =
        messages.groupBy { it.getLong("thread_id") }.values.map { l -> l.maxBy { it.getLong("date_ms") } }

    @Synchronized
    fun messages(threadId: Long, beforeMs: Long?): List<JSONObject> =
        messages.filter { it.getLong("thread_id") == threadId && (beforeMs == null || it.getLong("date_ms") < beforeMs) }

    @Synchronized
    fun unread(threadId: Long): Int = messages.count { it.getLong("thread_id") == threadId && !it.getBoolean("read") }

    @Synchronized
    fun threadTitle(threadId: Long): String? = if (threadId < 0) titles[threadId] else null

    @Synchronized
    fun threadAvatar(threadId: Long): String? = if (threadId < 0) avatars[threadId] else null

    /**
     * Une réponse RCS est-elle possible ? Il faut l'action « Répondre » de
     * l'appli Messages, et une conversation qui est bien en RCS (sinon on
     * envoie nous-mêmes le SMS, pour garder l'accusé d'envoi).
     */
    @Synchronized
    fun canReply(threadId: Long): Boolean =
        links[threadId]?.reply != null && (threadId < 0 || messages.any { it.getLong("thread_id") == threadId })

    @Synchronized
    private fun setRead(threadId: Long): Boolean {
        var changed = false
        for (m in messages) if (m.getLong("thread_id") == threadId && !m.getBoolean("read")) { m.put("read", true); changed = true }
        return changed
    }

    // ------------------------------------------------------------------
    // Actions

    /** Lu sur le PC : « Marquer comme lu » dans l'appli Messages. */
    fun markRead(threadId: Long) {
        val action = synchronized(this) {
            val a = links[threadId]?.markRead
            if (a == null) pendingRead[threadId] = System.currentTimeMillis()
            a
        }
        if (setRead(threadId)) save()
        if (action == null) return
        try {
            action.actionIntent.send()
        } catch (e: Exception) {
            // L'appli Messages a retiré l'action : on attendra la prochaine notification.
            synchronized(this) { links[threadId]?.markRead = null }
        }
    }

    /** Réponse depuis le PC ; false si aucune réponse RCS n'est possible. */
    fun reply(threadId: Long, body: String): Boolean {
        val action = synchronized(this) { links[threadId]?.reply } ?: return false
        val inputs = action.remoteInputs ?: return false
        try {
            val intent = Intent()
            val results = Bundle()
            for (ri in inputs) results.putCharSequence(ri.resultKey, body)
            RemoteInput.addResultsToIntent(inputs, intent, results)
            action.actionIntent.send(service, 0, intent)
        } catch (e: Exception) {
            synchronized(this) { links[threadId]?.reply = null }
            return false
        }
        val address = synchronized(this) {
            messages.lastOrNull { it.getLong("thread_id") == threadId }?.getString("address")
        } ?: ""
        record(threadId, address, body, System.currentTimeMillis(), true, null, null)?.let {
            service.send(Msg.of("sms_received", it))
            save()
        }
        return true
    }

    private val refreshThreads = Runnable { if (service.pc != null) sms.sendThreads() }

    private fun scheduleThreadsRefresh() {
        sms.cancel(refreshThreads)
        sms.post(refreshThreads, 1500)
    }
}

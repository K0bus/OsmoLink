package dev.osmolink.app

import android.app.Activity
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.database.ContentObserver
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Handler
import android.os.HandlerThread
import android.provider.ContactsContract
import android.provider.ContactsContract.CommonDataKinds.Phone
import android.provider.Telephony
import android.telephony.PhoneNumberUtils
import android.telephony.SmsManager
import org.json.JSONArray
import org.json.JSONObject

/**
 * SMS (fournisseur système, envoi via SmsManager), messages RCS captés par
 * [RcsModule] et carnet de contacts.
 */
class SmsModule(private val service: OsmoLinkService) {
    private val thread = HandlerThread("sms").apply { start() }
    private val handler = Handler(thread.looper)
    private var lastId = -1L

    /** Numéro → (nom, photo). Vidé quand le carnet change. */
    private val names = HashMap<String, Pair<String, String?>>()

    val rcs = RcsModule(service, this)
    val mms = MmsReader(service, this)

    private val observer = object : ContentObserver(handler) {
        override fun onChange(selfChange: Boolean) = pushNew()
    }

    private val contactsObserver = object : ContentObserver(handler) {
        override fun onChange(selfChange: Boolean) {
            synchronized(names) { names.clear() }
        }
    }

    private val sentReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            val id = intent.getLongExtra("client_id", 0)
            val ok = resultCode == Activity.RESULT_OK
            service.send(Msg.of("sms_send_result", Msg.obj("client_id" to id, "ok" to ok, "error" to if (ok) null else "code $resultCode", "kind" to "sms")))
        }
    }

    fun register() {
        if (Permissions.has(service, android.Manifest.permission.READ_CONTACTS)) {
            runCatching { service.contentResolver.registerContentObserver(ContactsContract.Contacts.CONTENT_URI, true, contactsObserver) }
        }
        if (!Permissions.has(service, android.Manifest.permission.READ_SMS)) return
        handler.post { lastId = maxId(); mms.primeFresh() }
        service.contentResolver.registerContentObserver(Telephony.Sms.CONTENT_URI, true, observer)
        service.contentResolver.registerContentObserver(Telephony.Mms.CONTENT_URI, true, observer)
        if (android.os.Build.VERSION.SDK_INT >= 33) {
            service.registerReceiver(sentReceiver, IntentFilter("dev.osmolink.SMS_SENT"), Context.RECEIVER_NOT_EXPORTED)
        } else {
            service.registerReceiver(sentReceiver, IntentFilter("dev.osmolink.SMS_SENT"))
        }
    }

    fun unregister() {
        runCatching { service.contentResolver.unregisterContentObserver(observer) }
        runCatching { service.contentResolver.unregisterContentObserver(contactsObserver) }
        runCatching { service.unregisterReceiver(sentReceiver) }
    }

    private fun maxId(): Long = try {
        service.contentResolver.query(Telephony.Sms.CONTENT_URI, arrayOf("_id"), null, null, "_id DESC LIMIT 1")?.use {
            if (it.moveToFirst()) it.getLong(0) else 0L
        } ?: 0L
    } catch (e: Exception) { 0L }

    /** Messages apparus depuis la dernière fois (reçus ou envoyés). */
    private fun pushNew() {
        if (lastId < 0) lastId = maxId()
        val rows = query("_id > ?", arrayOf(lastId.toString()), "_id ASC LIMIT 50")
        for (m in rows) {
            lastId = maxOf(lastId, m.getLong("id"))
            service.send(Msg.of("sms_received", m))
        }
        for (m in mms.fresh()) service.send(Msg.of("sms_received", m))
    }

    fun query(selection: String?, args: Array<String>?, order: String): List<JSONObject> {
        val out = ArrayList<JSONObject>()
        try {
            service.contentResolver.query(
                Telephony.Sms.CONTENT_URI,
                arrayOf("_id", "thread_id", "address", "body", "date", "type", "read"),
                selection, args, order,
            )?.use { c ->
                while (c.moveToNext()) {
                    val type = c.getInt(5)
                    if (type == Telephony.Sms.MESSAGE_TYPE_DRAFT) continue
                    out.add(Msg.obj(
                        "id" to c.getLong(0),
                        "thread_id" to c.getLong(1),
                        "address" to (c.getString(2) ?: ""),
                        "body" to (c.getString(3) ?: ""),
                        "date_ms" to c.getLong(4),
                        "outgoing" to (type != Telephony.Sms.MESSAGE_TYPE_INBOX),
                        "read" to (c.getInt(6) != 0),
                        "attachments" to JSONArray(),
                        "kind" to "sms",
                    ))
                }
            }
        } catch (_: Exception) {}
        return out
    }

    // ------------------------------------------------------------------
    // Contacts

    private fun contact(number: String): Pair<String, String?> {
        if (number.isBlank() || !Permissions.has(service, android.Manifest.permission.READ_CONTACTS)) return "" to null
        synchronized(names) { names[number]?.let { return it } }
        val found = try {
            val uri = Uri.withAppendedPath(ContactsContract.PhoneLookup.CONTENT_FILTER_URI, Uri.encode(number))
            service.contentResolver.query(uri, arrayOf(ContactsContract.PhoneLookup.DISPLAY_NAME, ContactsContract.PhoneLookup.PHOTO_THUMBNAIL_URI), null, null, null)?.use {
                if (it.moveToFirst()) (it.getString(0) ?: "") to it.getString(1)?.let { p -> photo(Uri.parse(p), 128) } else null
            }
        } catch (e: Exception) { null } ?: ("" to null)
        // Les numéros inconnus sont aussi mémorisés ; le cache est vidé dès que le carnet change.
        synchronized(names) { names[number] = found }
        return found
    }

    private fun photo(uri: Uri, size: Int): String? = try {
        service.contentResolver.openInputStream(uri)?.use { Util.jpegBase64(BitmapFactory.decodeStream(it), size) }
    } catch (e: Exception) { null }

    fun contactName(number: String): String = contact(number).first

    fun contactPhoto(number: String): String? = contact(number).second

    /** Numéros d'un contact désigné par une URI de contact (« content://com.android.contacts/... »). */
    fun numbersForContactUri(uri: String): List<String> {
        if (!Permissions.has(service, android.Manifest.permission.READ_CONTACTS)) return emptyList()
        return try {
            val contact = ContactsContract.Contacts.lookupContact(service.contentResolver, Uri.parse(uri)) ?: return emptyList()
            val id = contact.lastPathSegment ?: return emptyList()
            val out = ArrayList<String>()
            service.contentResolver.query(
                Phone.CONTENT_URI, arrayOf(Phone.NUMBER), "${Phone.CONTACT_ID} = ?", arrayOf(id), "${Phone.IS_SUPER_PRIMARY} DESC",
            )?.use { c -> while (c.moveToNext()) c.getString(0)?.let { out.add(it) } }
            out
        } catch (e: Exception) { emptyList() }
    }

    /** Numéros d'un contact retrouvé par son nom exact (pour rattacher un message RCS). */
    fun numbersForName(name: String): List<String> {
        if (name.isBlank() || !Permissions.has(service, android.Manifest.permission.READ_CONTACTS)) return emptyList()
        val out = ArrayList<String>()
        try {
            service.contentResolver.query(
                ContactsContract.CommonDataKinds.Phone.CONTENT_URI,
                arrayOf(ContactsContract.CommonDataKinds.Phone.NUMBER),
                "${ContactsContract.CommonDataKinds.Phone.DISPLAY_NAME} = ?", arrayOf(name), null,
            )?.use { c -> while (c.moveToNext()) c.getString(0)?.let { out.add(it) } }
        } catch (_: Exception) {}
        return out
    }

    /**
     * Recherche (query non vide) ou carnet complet (query vide), envoyé par
     * pages pour rester sous la taille maximale d'une trame.
     */
    fun sendContacts(query: String) {
        val full = query.isBlank()
        if (!Permissions.has(service, android.Manifest.permission.READ_CONTACTS)) {
            service.send(Msg.of("contacts", Msg.obj("contacts" to JSONArray(), "full" to full, "last" to true)))
            return
        }
        val uri = if (full) Phone.CONTENT_URI else Uri.withAppendedPath(Phone.CONTENT_FILTER_URI, Uri.encode(query))
        // id du contact → (nom, numéros, photo)
        val byId = LinkedHashMap<Long, Triple<String, MutableList<String>, String?>>()
        try {
            service.contentResolver.query(
                uri,
                arrayOf(Phone.CONTACT_ID, Phone.DISPLAY_NAME, Phone.NUMBER, Phone.PHOTO_THUMBNAIL_URI),
                null, null, "${Phone.DISPLAY_NAME} COLLATE LOCALIZED ASC",
            )?.use { c ->
                while (c.moveToNext()) {
                    if (!full && byId.size >= 8 && !byId.containsKey(c.getLong(0))) break
                    val name = c.getString(1)?.takeIf { it.isNotBlank() } ?: continue
                    val number = c.getString(2)?.takeIf { it.isNotBlank() } ?: continue
                    val entry = byId.getOrPut(c.getLong(0)) { Triple(name, ArrayList(), c.getString(3)) }
                    // Un même numéro peut être enregistré deux fois (formats différents).
                    if (entry.second.none { PhoneNumberUtils.compare(it, number) }) entry.second.add(number)
                }
            }
        } catch (_: Exception) {}

        var page = JSONArray()
        var size = 0
        val entries = byId.values.toList()
        for ((i, e) in entries.withIndex()) {
            val photo = e.third?.let { photo(Uri.parse(it), if (full) 64 else 96) }
            page.put(Msg.obj("name" to e.first, "numbers" to JSONArray(e.second), "photo_png" to photo))
            size += 200 + (photo?.length ?: 0)
            val last = i == entries.size - 1
            if (size > 600_000 || last) {
                service.send(Msg.of("contacts", Msg.obj("contacts" to page, "full" to full, "last" to last)))
                page = JSONArray()
                size = 0
            }
        }
        if (entries.isEmpty()) {
            service.send(Msg.of("contacts", Msg.obj("contacts" to JSONArray(), "full" to full, "last" to true)))
        }
    }

    // ------------------------------------------------------------------
    // Conversations

    fun sendThreads() {
        val latest = LinkedHashMap<Long, JSONObject>()
        val unread = HashMap<Long, Int>()
        val replied = HashSet<Long>()
        for (m in query(null, null, "date DESC LIMIT 4000")) {
            val t = m.getLong("thread_id")
            if (!latest.containsKey(t) && latest.size < 250) latest[t] = m
            if (m.getBoolean("outgoing")) replied.add(t)
            if (!m.getBoolean("outgoing") && !m.getBoolean("read")) unread[t] = (unread[t] ?: 0) + 1
        }
        for (m in mms.query(null, null, "date DESC LIMIT 1000", withImages = false)) {
            val t = m.getLong("thread_id")
            val cur = latest[t]
            if (cur == null || m.getLong("date_ms") > cur.getLong("date_ms")) latest[t] = m
            if (m.getBoolean("outgoing")) replied.add(t)
            if (!m.getBoolean("outgoing") && !m.getBoolean("read")) unread[t] = (unread[t] ?: 0) + 1
        }
        // Les messages RCS (captés depuis les notifications) complètent ou créent des conversations.
        for (r in rcs.latestPerThread()) {
            val t = r.getLong("thread_id")
            val cur = latest[t]
            if (cur == null || r.getLong("date_ms") > cur.getLong("date_ms")) latest[t] = r
            if (r.getBoolean("outgoing")) replied.add(t)
            unread[t] = (unread[t] ?: 0) + rcs.unread(t)
        }
        val threads = JSONArray()
        for ((t, m) in latest.entries.sortedByDescending { it.value.getLong("date_ms") }) {
            val address = m.getString("address")
            val title = rcs.threadTitle(t)
            val (name, avatar) = if (title != null) title to rcs.threadAvatar(t) else contact(address)
            threads.put(Msg.obj(
                "thread_id" to t,
                "addresses" to JSONArray(listOf(address)),
                "names" to JSONArray(listOf(name)),
                "snippet" to m.getString("body"),
                "date_ms" to m.getLong("date_ms"),
                "unread" to (unread[t] ?: 0),
                "avatar_png" to avatar,
                "kind" to m.optString("kind", "sms"),
                // Connu : dans les contacts, ou déjà répondu (sert au filtrage des indésirables).
                "known" to (name.isNotBlank() || replied.contains(t)),
                "rcs_reply" to rcs.canReply(t),
            ))
        }
        service.send(Msg.of("sms_threads", Msg.obj("threads" to threads)))
    }

    fun sendMessages(threadId: Long, beforeMs: Long?, limit: Int) {
        val sel = if (beforeMs != null) "thread_id = ? AND date < ?" else "thread_id = ?"
        val args = if (beforeMs != null) arrayOf(threadId.toString(), beforeMs.toString()) else arrayOf(threadId.toString())
        val n = limit.coerceIn(1, 500)
        val mmsSel = if (beforeMs != null) "thread_id = ? AND date < ?" else "thread_id = ?"
        val mmsArgs = if (beforeMs != null) arrayOf(threadId.toString(), (beforeMs / 1000).toString()) else arrayOf(threadId.toString())
        val mmsRows = if (threadId > 0) mms.query(mmsSel, mmsArgs, "date DESC LIMIT $n", withImages = true) else emptyList()
        val provider = query(sel, args, "date DESC LIMIT $n") + mmsRows
        // Une réponse partie par l'appli Messages peut avoir fini en SMS : pas de doublon.
        val rcsRows = rcs.messages(threadId, beforeMs).filter { r ->
            provider.none { p ->
                p.getBoolean("outgoing") == r.getBoolean("outgoing") && p.getString("body") == r.getString("body") &&
                    kotlin.math.abs(p.getLong("date_ms") - r.getLong("date_ms")) < 120_000
            }
        }
        val rows = (provider + rcsRows)
            .sortedByDescending { it.getLong("date_ms") }
            .take(n)
            .reversed()
        service.send(Msg.of("sms_messages", Msg.obj("thread_id" to threadId, "messages" to JSONArray(rows))))
    }

    /**
     * Marque la conversation comme lue sur le téléphone : par l'action « Marquer
     * comme lu » de la notification de l'appli Messages (seule voie possible sans
     * être l'appli SMS par défaut), puis dans le fournisseur si on en a le droit.
     */
    fun markRead(threadId: Long) {
        rcs.markRead(threadId)
        try {
            val v = ContentValues().apply { put("read", 1) }
            service.contentResolver.update(Telephony.Sms.CONTENT_URI, v, "thread_id = ? AND read = 0", arrayOf(threadId.toString()))
        } catch (_: Exception) {}
    }

    // ------------------------------------------------------------------
    // Envoi

    /** `via` : "auto" (RCS si une réponse RCS est possible), "sms" ou "rcs". */
    fun send(clientId: Long, addresses: JSONArray, body: String, via: String, threadId: Long?) {
        if (via != "sms" && threadId != null && rcs.canReply(threadId)) {
            if (rcs.reply(threadId, body)) {
                service.send(Msg.of("sms_send_result", Msg.obj("client_id" to clientId, "ok" to true, "error" to null, "kind" to "rcs")))
                return
            }
            if (via == "rcs") {
                service.send(Msg.of("sms_send_result", Msg.obj("client_id" to clientId, "ok" to false, "error" to "rcs", "kind" to "rcs")))
                return
            }
        }
        // Conversation RCS sans numéro connu (groupe, contact introuvable) : impossible en SMS.
        val numbers = (0 until addresses.length()).map { addresses.getString(it).trim() }.filter { a ->
            a.count { it.isDigit() } >= 3 && a.all { it.isDigit() || it in " +-.()" }
        }
        if (numbers.isEmpty()) {
            service.send(Msg.of("sms_send_result", Msg.obj("client_id" to clientId, "ok" to false, "error" to "no_number", "kind" to "sms")))
            return
        }
        try {
            val sms = if (android.os.Build.VERSION.SDK_INT >= 31) service.getSystemService(SmsManager::class.java) else @Suppress("DEPRECATION") SmsManager.getDefault()
            for ((i, raw) in numbers.withIndex()) {
                // « 06 12-34.56 » → « 0612 3456 » sans séparateurs : certains opérateurs refusent le reste.
                val to = PhoneNumberUtils.stripSeparators(raw)
                val parts = sms.divideMessage(body)
                val sent = PendingIntent.getBroadcast(
                    service, (clientId * 31 + i).toInt(),
                    Intent("dev.osmolink.SMS_SENT").setPackage(service.packageName).putExtra("client_id", clientId),
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                )
                val intents = ArrayList<PendingIntent?>(parts.size).apply { repeat(parts.size) { add(if (it == parts.size - 1) sent else null) } }
                sms.sendMultipartTextMessage(to, null, parts, intents, null)
            }
        } catch (e: Exception) {
            service.send(Msg.of("sms_send_result", Msg.obj("client_id" to clientId, "ok" to false, "error" to e.message, "kind" to "sms")))
        }
    }

    /**
     * Fil SMS existant pour ce numéro, sans en créer (contrairement à
     * `Telephony.Threads.getOrCreateThreadId`).
     */
    fun threadForNumber(number: String): Long? {
        if (!Permissions.has(service, android.Manifest.permission.READ_SMS)) return null
        val digits = number.filter { it.isDigit() }.takeLast(9)
        if (digits.length < 6) return null
        try {
            service.contentResolver.query(
                Telephony.Sms.CONTENT_URI, arrayOf("thread_id", "address"),
                "address LIKE ?", arrayOf("%${digits.takeLast(4)}%"), "date DESC LIMIT 200",
            )?.use { c ->
                while (c.moveToNext()) {
                    val a = c.getString(1) ?: continue
                    if (a.filter { it.isDigit() }.takeLast(9) == digits) return c.getLong(0)
                }
            }
        } catch (_: Exception) {}
        return null
    }

    /** Un SMS de même texte existe-t-il à ce moment ? (évite de doubler un SMS en « RCS ») */
    fun smsExists(body: String, timeMs: Long): Boolean {
        if (!Permissions.has(service, android.Manifest.permission.READ_SMS)) return false
        return try {
            service.contentResolver.query(
                Telephony.Sms.CONTENT_URI, arrayOf("_id"),
                "body = ? AND date BETWEEN ? AND ?",
                arrayOf(body, (timeMs - 120_000).toString(), (timeMs + 120_000).toString()), null,
            )?.use { it.count > 0 } ?: false
        } catch (e: Exception) { false }
    }


    fun post(r: Runnable, delayMs: Long) = handler.postDelayed(r, delayMs)

    fun cancel(r: Runnable) = handler.removeCallbacks(r)
}

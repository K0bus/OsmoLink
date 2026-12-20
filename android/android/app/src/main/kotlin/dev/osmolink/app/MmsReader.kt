package dev.osmolink.app

import android.graphics.BitmapFactory
import android.net.Uri
import android.provider.Telephony
import org.json.JSONArray
import org.json.JSONObject

/**
 * MMS du fournisseur système : photos, messages de groupe et longs textes
 * envoyés en MMS. (Les dates MMS sont en secondes.)
 */
class MmsReader(private val service: OsmoLinkService, private val sms: SmsModule) {
    private companion object {
        const val PDU_FROM = 137
        const val PDU_TO = 151
        const val M_SEND_REQ = 128
        const val M_RETRIEVE_CONF = 132
    }

    /** MMS déjà signalés au PC (évite les doublons quand une pièce arrive après la ligne). */
    private val pushed = HashSet<Long>()

    /** Lignes MMS (sans pièces) ; `selection` porte sur la table `mms`. */
    fun query(selection: String?, args: Array<String>?, order: String, withImages: Boolean): List<JSONObject> {
        if (!Permissions.has(service, android.Manifest.permission.READ_SMS)) return emptyList()
        val out = ArrayList<JSONObject>()
        try {
            service.contentResolver.query(
                Telephony.Mms.CONTENT_URI,
                arrayOf("_id", "thread_id", "date", "msg_box", "read", "m_type"),
                selection, args, order,
            )?.use { c ->
                while (c.moveToNext()) {
                    val type = c.getInt(5)
                    if (type != M_SEND_REQ && type != M_RETRIEVE_CONF) continue
                    val id = c.getLong(0)
                    val outgoing = c.getInt(3) != Telephony.Mms.MESSAGE_BOX_INBOX
                    val (body, images) = parts(id, withImages)
                    val (from, to) = addresses(id)
                    val address = if (outgoing) to.firstOrNull() ?: "" else from ?: ""
                    val attachments = JSONArray()
                    for (img in images) attachments.put(Msg.obj("mime" to "image/jpeg", "data" to img))
                    out.add(Msg.obj(
                        // Identifiants MMS décalés : ils ne doivent pas croiser ceux des SMS.
                        "id" to id + 1_000_000_000L,
                        "thread_id" to c.getLong(1),
                        "address" to address,
                        "body" to body.ifBlank { if (images.isNotEmpty() || !withImages) "📷" else "" },
                        "date_ms" to c.getLong(2) * 1000,
                        "outgoing" to outgoing,
                        "read" to (c.getInt(4) != 0),
                        "attachments" to attachments,
                        "kind" to "mms",
                        // Groupe : nom de l'auteur de chaque message reçu.
                        "sender_name" to if (!outgoing && to.size > 1 && from != null) sms.contactName(from).ifBlank { from } else null,
                    ))
                }
            }
        } catch (_: Exception) {}
        return out
    }

    /** Texte et images (JPEG base64 réduits) d'un MMS. */
    private fun parts(id: Long, withImages: Boolean): Pair<String, List<String>> {
        val text = StringBuilder()
        val images = ArrayList<String>()
        try {
            service.contentResolver.query(
                Uri.parse("content://mms/part"), arrayOf("_id", "ct", "text"), "mid = ?", arrayOf(id.toString()), null,
            )?.use { c ->
                while (c.moveToNext()) {
                    val ct = c.getString(1) ?: continue
                    when {
                        ct == "text/plain" -> c.getString(2)?.let { if (text.isNotEmpty()) text.append('\n'); text.append(it) }
                        ct.startsWith("image/") && withImages && images.size < 4 -> {
                            val uri = Uri.parse("content://mms/part/${c.getLong(0)}")
                            service.contentResolver.openInputStream(uri)?.use { s ->
                                Util.jpegBase64(BitmapFactory.decodeStream(s), 1024)?.let { images.add(it) }
                            }
                        }
                    }
                }
            }
        } catch (_: Exception) {}
        return text.toString() to images
    }

    /** Expéditeur et destinataires (hors « insert-address-token »). */
    private fun addresses(id: Long): Pair<String?, List<String>> {
        var from: String? = null
        val to = ArrayList<String>()
        try {
            service.contentResolver.query(
                Uri.parse("content://mms/$id/addr"), arrayOf("address", "type"), null, null, null,
            )?.use { c ->
                while (c.moveToNext()) {
                    val a = c.getString(0)?.takeIf { it.isNotBlank() && it != "insert-address-token" } ?: continue
                    when (c.getInt(1)) {
                        PDU_FROM -> from = a
                        PDU_TO -> to.add(a)
                    }
                }
            }
        } catch (_: Exception) {}
        return from to to
    }

    /** MMS des dix dernières minutes pas encore signalés. */
    fun fresh(): List<JSONObject> {
        val since = System.currentTimeMillis() / 1000 - 600
        val rows = query("date > ?", arrayOf(since.toString()), "date ASC", withImages = true)
        return synchronized(pushed) { rows.filter { pushed.add(it.getLong("id")) } }
    }

    /** Marque comme déjà connus les MMS présents au démarrage. */
    fun primeFresh() {
        val since = System.currentTimeMillis() / 1000 - 600
        val rows = query("date > ?", arrayOf(since.toString()), "date ASC", withImages = false)
        synchronized(pushed) { rows.forEach { pushed.add(it.getLong("id")) } }
    }

    /** Un MMS de même texte existe-t-il à ce moment ? */
    fun textExists(body: String, timeMs: Long): Boolean {
        val s = timeMs / 1000
        return query("date BETWEEN ? AND ?", arrayOf((s - 120).toString(), (s + 120).toString()), "date DESC", withImages = false)
            .any { it.getString("body").trim() == body.trim() }
    }
}

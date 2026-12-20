package dev.osmolink.app

import org.json.JSONObject

/** Moteur Rust (libosmolink_bridge.so), voir android/rust/src/jni_api.rs. */
object Native {
    init {
        System.loadLibrary("osmolink_bridge")
    }

    @JvmStatic external fun start(config: String): String
    @JvmStatic external fun command(json: String): String
    @JvmStatic external fun nextEvent(timeoutMs: Int): String
    @JvmStatic external fun sendScreenFrame(fingerprint: String, ptsUs: Long, keyframe: Boolean, data: ByteArray)
    @JvmStatic external fun sendCameraFrame(fingerprint: String, ptsUs: Long, keyframe: Boolean, data: ByteArray)

    /** Exécute une commande ; renvoie la valeur `ok` ou lève une exception. */
    fun call(cmd: String, args: JSONObject = JSONObject()): Any? {
        args.put("cmd", cmd)
        val res = JSONObject(command(args.toString()))
        if (res.has("error")) throw IllegalStateException(res.getString("error"))
        return res.opt("ok")
    }
}

/** Construction des messages du protocole (`{"t": type, "c": contenu}`). */
object Msg {
    fun of(type: String, content: Any? = null): JSONObject {
        val m = JSONObject().put("t", type)
        if (content != null) m.put("c", content)
        return m
    }

    fun obj(vararg pairs: Pair<String, Any?>): JSONObject {
        val o = JSONObject()
        for ((k, v) in pairs) o.put(k, v ?: JSONObject.NULL)
        return o
    }
}

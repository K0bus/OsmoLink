package dev.osmolink.app

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.graphics.Path
import android.os.SystemClock
import android.util.DisplayMetrics
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent

/**
 * Service d'accessibilité utilisé uniquement pour rejouer, pendant le miroir
 * d'écran, les gestes faits à la souris sur le PC. Il ne lit aucun contenu.
 */
class RemoteAccessibility : AccessibilityService() {
    companion object {
        @Volatile var instance: RemoteAccessibility? = null
            private set
    }

    private val points = ArrayList<Pair<Float, Float>>()
    private var downAt = 0L

    override fun onServiceConnected() {
        instance = this
    }

    override fun onDestroy() {
        instance = null
        super.onDestroy()
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {}
    override fun onInterrupt() {}

    private fun size(): Pair<Float, Float> {
        val m = DisplayMetrics()
        @Suppress("DEPRECATION") getSystemService(WindowManager::class.java).defaultDisplay.getRealMetrics(m)
        return m.widthPixels.toFloat() to m.heightPixels.toFloat()
    }

    /** Coordonnées normalisées 0..1. Le geste est rejoué au relâchement. */
    fun touch(action: String, x: Float, y: Float) {
        val (w, h) = size()
        val p = x.coerceIn(0f, 1f) * w to y.coerceIn(0f, 1f) * h
        when (action) {
            "down" -> {
                points.clear()
                points.add(p)
                downAt = SystemClock.uptimeMillis()
            }
            "move" -> if (points.isNotEmpty()) points.add(p)
            "up" -> {
                if (points.isEmpty()) return
                points.add(p)
                val path = Path().apply {
                    moveTo(points[0].first, points[0].second)
                    for (i in 1 until points.size) lineTo(points[i].first, points[i].second)
                }
                val duration = (SystemClock.uptimeMillis() - downAt).coerceIn(1, 3000)
                dispatch(path, duration)
                points.clear()
            }
        }
    }

    fun scroll(x: Float, y: Float, dy: Float) {
        val (w, h) = size()
        val sx = x.coerceIn(0f, 1f) * w
        val sy = y.coerceIn(0.1f, 0.9f) * h
        val ey = (sy + dy * h * 3).coerceIn(1f, h - 1)
        dispatch(Path().apply { moveTo(sx, sy); lineTo(sx, ey) }, 200)
    }

    private fun dispatch(path: Path, duration: Long) {
        val stroke = GestureDescription.StrokeDescription(path, 0, duration)
        dispatchGesture(GestureDescription.Builder().addStroke(stroke).build(), null, null)
    }

    fun nav(key: String) {
        performGlobalAction(
            when (key) {
                "back" -> GLOBAL_ACTION_BACK
                "home" -> GLOBAL_ACTION_HOME
                else -> GLOBAL_ACTION_RECENTS
            },
        )
    }
}

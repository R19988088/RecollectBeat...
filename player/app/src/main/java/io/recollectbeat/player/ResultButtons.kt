package io.recollectbeat.player

import android.graphics.Matrix
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import kotlin.math.abs

private fun panelMatrix(track: ScorePanelTrack?, frame: ScorePanelFrame?): Matrix? {
    val slot = frame?.slots?.get("music")
    if (slot != null) return slot.matrix.takeIf { slot.alpha > 0f }
    if ("music" in track?.names.orEmpty()) return null
    return Matrix().apply { setTranslate(384f, 247f) }
}

/** Canvas perspective is invisible to Compose hit testing. Invert the panel matrix
 * and hit-test the fixed result buttons in panel-local coordinates. */
@Composable
internal fun rememberResultButtons(
    root: ScorePanelTrack?, rootFrame: ScorePanelFrame?,
    back: () -> Unit, retry: () -> Unit,
): Modifier {
    val projected = rootFrame?.slots?.get("music")?.projective == true
    if (!projected) return Modifier
    val inverse by rememberUpdatedState(remember(root, rootFrame) {
        panelMatrix(root, rootFrame)?.let { panel -> Matrix().takeIf { panel.invert(it) } }
    })
    val onBack by rememberUpdatedState(back)
    val onRetry by rememberUpdatedState(retry)
    return Modifier.pointerInput(Unit) {
        fun panelPoint(position: Offset): Offset? {
            val x = position.x * 768f / size.width
            val y = position.y * 1360f / size.height
            val point = floatArrayOf(x, y)
            inverse?.mapPoints(point) ?: return null
            val lx = point[0] + 376f
            val ly = point[1] + 135f
            if (lx < 0f || lx > 752f || ly < 0f || ly > 270f) return null
            return Offset(lx, ly)
        }
        fun buttonAt(position: Offset): Int {
            val local = panelPoint(position) ?: return 0
            if (abs(local.x - 616f) <= 112f && abs(local.y - 133f) <= 39f) return 2
            if (abs(local.x - 616f) <= 112f && abs(local.y - 221f) <= 39f) return 1
            return 0
        }
        awaitEachGesture {
            val first = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            // Only the projected music panel needs manual hit testing; leave touches outside it
            // (for example the result timing card's Apply/Dismiss buttons) unclaimed for Compose.
            if (panelPoint(first.position) == null) return@awaitEachGesture
            val button = buttonAt(first.position)
            first.consume()
            var tap = true
            do {
                val event = awaitPointerEvent(PointerEventPass.Initial)
                val change = event.changes.firstOrNull { it.id == first.id } ?: break
                tap = tap && event.changes.size == 1 &&
                    (change.position - first.position).getDistance() <= viewConfiguration.touchSlop
                event.changes.forEach { it.consume() }
                if (!change.pressed && tap && button == buttonAt(change.position)) {
                    if (button == 1) onBack() else if (button == 2) onRetry()
                }
            } while (event.changes.any { it.pressed })
        }
    }
}

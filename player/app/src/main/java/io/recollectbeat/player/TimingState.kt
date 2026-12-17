package io.recollectbeat.player

import org.json.JSONObject
import java.util.Locale
import kotlin.math.abs
import kotlin.math.round

/** Default minimum timing samples matching the Rust core's calibration threshold. */
internal const val CALIBRATION_MIN_SAMPLES = 50

/** Calibration eligibility reported by the shared Rust core (docs/latency.md). */
internal sealed interface CalibrationState {
    data class Ready(val deltaMs: Int) : CalibrationState
    data object Insufficient : CalibrationState
    data object NoAudio : CalibrationState
    data object MixedOffset : CalibrationState

    companion object {
        /** Tolerant parse of the top-level `calibration` object; unknown statuses yield null. */
        fun parse(json: JSONObject?): CalibrationState? {
            if (json == null) return null
            return when (json.optString("status", "")) {
                "ready" -> {
                    val raw = json.opt("delta_ms")
                    if (raw is Number) Ready(raw.toInt()) else null
                }
                "insufficient" -> Insufficient
                "no_audio" -> NoAudio
                "mixed_offset" -> MixedOffset
                else -> null
            }
        }
    }
}

/** Timing-deviation summary and calibration baseline parsed from one `nativeState` snapshot. */
internal data class TimingState(
    val samples: Int,
    val minSamples: Int,
    val lastMs: Double?,
    val meanMs: Double,
    val medianMs: Double,
    val early: Int,
    val onTime: Int,
    val late: Int,
    val calibration: CalibrationState?,
    /** Offset baseline captured at the start of the run (native `run_offset_ms`). */
    val runOffsetMs: Int?,
) {
    companion object {
        fun parse(json: String): TimingState? = runCatching {
            val root = JSONObject(json)
            val timing = root.optJSONObject("timing") ?: return@runCatching null
            TimingState(
                samples = timing.optInt("samples", 0).coerceAtLeast(0),
                minSamples = timing.optInt("min_samples", CALIBRATION_MIN_SAMPLES).coerceAtLeast(0),
                lastMs = timing.optFiniteDouble("last_ms"),
                meanMs = timing.optFiniteDouble("mean_ms") ?: 0.0,
                medianMs = timing.optFiniteDouble("median_ms") ?: 0.0,
                early = timing.optInt("early", 0).coerceAtLeast(0),
                onTime = timing.optInt("on_time", 0).coerceAtLeast(0),
                late = timing.optInt("late", 0).coerceAtLeast(0),
                calibration = CalibrationState.parse(root.optJSONObject("calibration")),
                runOffsetMs = root.optIntOrNull("run_offset_ms"),
            )
        }.getOrNull()
    }
}

private fun JSONObject.optFiniteDouble(name: String): Double? {
    if (isNull(name)) return null
    val value = optDouble(name)
    return value.takeIf { it.isFinite() }
}

private fun JSONObject.optIntOrNull(name: String): Int? {
    if (isNull(name)) return null
    return (opt(name) as? Number)?.toInt()
}

/** Signed deviation in milliseconds with 0.1 ms precision; 0.0 has no sign, null renders —. */
internal fun formatSignedMs(ms: Double?): String {
    if (ms == null || !ms.isFinite()) return "—"
    val rounded = round(ms * 10.0) / 10.0
    if (rounded == 0.0) return "0.0"
    val magnitude = String.format(Locale.ROOT, "%.1f", abs(rounded))
    return if (rounded > 0.0) "+$magnitude" else "-$magnitude"
}

/** Suggested absolute offset when calibration is ready and the run baseline is known. */
internal fun suggestedOffset(timing: TimingState?): Int? {
    val ready = timing?.calibration as? CalibrationState.Ready ?: return null
    val runOffset = timing.runOffsetMs ?: return null
    return (runOffset + ready.deltaMs).coerceIn(
        PlayerSettings.AUDIO_OFFSET_MIN,
        PlayerSettings.AUDIO_OFFSET_MAX,
    )
}

/** Pure result-screen timing panel state (priority matches the web viewer). */
internal sealed interface TimingPanelState {
    /** Hidden entirely: showTiming off, autoplay, no timing data, or zero samples. */
    data object Hidden : TimingPanelState

    /** Summary only; no calibration suggestion is available. */
    data object SummaryOnly : TimingPanelState

    data object NoAudio : TimingPanelState
    data object MixedOffset : TimingPanelState
    data object Insufficient : TimingPanelState
    data class Applied(val offsetMs: Int) : TimingPanelState
    data object Dismissed : TimingPanelState
    data class Limited(val rawOffsetMs: Int) : TimingPanelState
    data class Ok(val currentOffsetMs: Int) : TimingPanelState
    data class Ready(val targetOffsetMs: Int, val currentOffsetMs: Int) : TimingPanelState
}

internal fun timingPanelState(
    timing: TimingState?,
    showTiming: Boolean,
    autoplay: Boolean,
    currentOffsetMs: Int,
    applied: Boolean,
    dismissed: Boolean,
): TimingPanelState {
    if (!showTiming || autoplay || timing == null || timing.samples <= 0) {
        return TimingPanelState.Hidden
    }
    return when (val calibration = timing.calibration) {
        null -> TimingPanelState.SummaryOnly
        CalibrationState.NoAudio -> TimingPanelState.NoAudio
        CalibrationState.MixedOffset -> TimingPanelState.MixedOffset
        CalibrationState.Insufficient -> TimingPanelState.Insufficient
        is CalibrationState.Ready -> {
            val runOffset = timing.runOffsetMs ?: return TimingPanelState.SummaryOnly
            val raw = runOffset + calibration.deltaMs
            val target = raw.coerceIn(
                PlayerSettings.AUDIO_OFFSET_MIN,
                PlayerSettings.AUDIO_OFFSET_MAX,
            )
            when {
                applied && target == currentOffsetMs -> TimingPanelState.Applied(currentOffsetMs)
                dismissed -> TimingPanelState.Dismissed
                (raw < PlayerSettings.AUDIO_OFFSET_MIN || raw > PlayerSettings.AUDIO_OFFSET_MAX) &&
                    target == currentOffsetMs -> TimingPanelState.Limited(raw)
                target == currentOffsetMs -> TimingPanelState.Ok(currentOffsetMs)
                else -> TimingPanelState.Ready(target, currentOffsetMs)
            }
        }
    }
}

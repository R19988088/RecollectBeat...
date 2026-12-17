package io.recollectbeat.player

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TimingStateTest {
    private fun state(
        samples: Int = 60,
        early: Int = 0,
        onTime: Int = 0,
        late: Int = 60,
        calibration: CalibrationState? = CalibrationState.Ready(17),
        runOffsetMs: Int? = 0,
    ) = TimingState(
        samples = samples,
        minSamples = 50,
        lastMs = 16.6667,
        meanMs = 16.6667,
        medianMs = 16.6667,
        early = early,
        onTime = onTime,
        late = late,
        calibration = calibration,
        runOffsetMs = runOffsetMs,
    )

    private val fullJson = """
        {
          "phase": "ended",
          "timing": {
            "samples": 60,
            "min_samples": 50,
            "last_ms": 16.6667,
            "mean_ms": 16.6667,
            "median_ms": 16.6667,
            "early": 0,
            "on_time": 0,
            "late": 60
          },
          "calibration": {"status": "ready", "delta_ms": 17},
          "audio_driven": true,
          "timing_contaminated": false,
          "run_offset_ms": 40
        }
    """.trimIndent()

    @Test
    fun parse_reads_timing_calibration_and_native_run_baseline() {
        val parsed = requireNotNull(TimingState.parse(fullJson))
        assertEquals(60, parsed.samples)
        assertEquals(50, parsed.minSamples)
        assertEquals(16.6667, parsed.lastMs!!, 1e-9)
        assertEquals(16.6667, parsed.meanMs, 1e-9)
        assertEquals(16.6667, parsed.medianMs, 1e-9)
        assertEquals(0, parsed.early)
        assertEquals(0, parsed.onTime)
        assertEquals(60, parsed.late)
        assertEquals(CalibrationState.Ready(17), parsed.calibration)
        assertEquals(40, parsed.runOffsetMs)
    }

    @Test
    fun parse_tolerates_missing_or_null_fields_and_unknown_status() {
        assertNull(TimingState.parse("""{"phase":"playing"}"""))
        assertNull(TimingState.parse("""{"timing":null}"""))

        val missingCalibration = requireNotNull(
            TimingState.parse("""{"timing":{"samples":3,"min_samples":50,"last_ms":null,"mean_ms":1.0,"median_ms":1.0,"early":1,"on_time":1,"late":1}}"""),
        )
        assertNull(missingCalibration.calibration)
        assertNull(missingCalibration.lastMs)
        assertNull(missingCalibration.runOffsetMs)
        assertEquals(3, missingCalibration.samples)
        assertEquals(50, missingCalibration.minSamples)

        val nullCalibration = requireNotNull(
            TimingState.parse("""{"timing":{"samples":0},"calibration":null,"run_offset_ms":null}"""),
        )
        assertNull(nullCalibration.calibration)
        assertNull(nullCalibration.runOffsetMs)
        assertEquals(0, nullCalibration.samples)

        val unknown = requireNotNull(
            TimingState.parse("""{"timing":{"samples":60},"calibration":{"status":"mystery","delta_ms":9},"run_offset_ms":5}"""),
        )
        assertNull(unknown.calibration)
        assertEquals(5, unknown.runOffsetMs)
        assertFalse(unexpectedApply(unknown))

        val readyWithoutDelta = requireNotNull(
            TimingState.parse("""{"timing":{"samples":60},"calibration":{"status":"ready"},"run_offset_ms":5}"""),
        )
        assertNull(readyWithoutDelta.calibration)
    }

    @Test
    fun parse_keeps_all_calibration_statuses() {
        for ((status, expected) in listOf(
            "insufficient" to CalibrationState.Insufficient,
            "no_audio" to CalibrationState.NoAudio,
            "mixed_offset" to CalibrationState.MixedOffset,
        )) {
            val parsed = requireNotNull(
                TimingState.parse("""{"timing":{"samples":1},"calibration":{"status":"$status"},"run_offset_ms":0}"""),
            )
            assertEquals(expected, parsed.calibration)
        }
    }

    @Test
    fun format_signed_ms_uses_one_decimal_and_no_negative_zero() {
        assertEquals("—", formatSignedMs(null))
        assertEquals("—", formatSignedMs(Double.NaN))
        assertEquals("0.0", formatSignedMs(0.0))
        assertEquals("0.0", formatSignedMs(-0.0))
        assertEquals("0.0", formatSignedMs(0.04))
        assertEquals("+16.7", formatSignedMs(16.6667))
        assertEquals("-16.7", formatSignedMs(-16.6667))
        assertEquals("+8.3", formatSignedMs(8.3333))
    }

    @Test
    fun suggested_offset_requires_ready_calibration_and_native_baseline() {
        assertEquals(57, suggestedOffset(state(calibration = CalibrationState.Ready(17), runOffsetMs = 40)))
        assertEquals(300, suggestedOffset(state(calibration = CalibrationState.Ready(20), runOffsetMs = 300)))
        assertEquals(-300, suggestedOffset(state(calibration = CalibrationState.Ready(-30), runOffsetMs = -290)))
        assertNull(suggestedOffset(state(calibration = CalibrationState.Ready(17), runOffsetMs = null)))
        assertNull(suggestedOffset(state(calibration = CalibrationState.Insufficient, runOffsetMs = 40)))
        assertNull(suggestedOffset(state(calibration = CalibrationState.NoAudio, runOffsetMs = 40)))
        assertNull(suggestedOffset(state(calibration = CalibrationState.MixedOffset, runOffsetMs = 40)))
        assertNull(suggestedOffset(state(calibration = null, runOffsetMs = 40)))
        assertNull(suggestedOffset(null))
    }

    @Test
    fun panel_hides_when_timing_is_disabled_or_no_samples_or_autoplay() {
        val timing = state()
        assertEquals(
            TimingPanelState.Hidden,
            timingPanelState(timing, showTiming = false, autoplay = false, currentOffsetMs = 0, applied = false, dismissed = false),
        )
        assertEquals(
            TimingPanelState.Hidden,
            timingPanelState(timing.copy(samples = 0), showTiming = true, autoplay = false, currentOffsetMs = 0, applied = false, dismissed = false),
        )
        assertEquals(
            TimingPanelState.Hidden,
            timingPanelState(timing, showTiming = true, autoplay = true, currentOffsetMs = 0, applied = false, dismissed = false),
        )
        assertEquals(
            TimingPanelState.Hidden,
            timingPanelState(null, showTiming = true, autoplay = false, currentOffsetMs = 0, applied = false, dismissed = false),
        )
    }

    @Test
    fun non_ready_calibration_states_never_offer_apply() {
        val cases = listOf(
            state(calibration = CalibrationState.NoAudio) to TimingPanelState.NoAudio,
            state(calibration = CalibrationState.MixedOffset) to TimingPanelState.MixedOffset,
            state(samples = 10, calibration = CalibrationState.Insufficient) to TimingPanelState.Insufficient,
            state(calibration = null) to TimingPanelState.SummaryOnly,
            state(calibration = CalibrationState.Ready(17), runOffsetMs = null) to TimingPanelState.SummaryOnly,
        )
        for ((timing, expected) in cases) {
            val panel = timingPanelState(timing, true, false, 0, false, false)
            assertEquals(expected, panel)
            assertFalse(offersApply(panel))
        }
    }

    @Test
    fun ready_state_priority_matches_the_shared_rule() {
        // Baseline 0, delta 17 -> target 17, current 0: ready.
        val readyTiming = state(calibration = CalibrationState.Ready(17), runOffsetMs = 0)
        assertEquals(
            TimingPanelState.Ready(17, 0),
            timingPanelState(readyTiming, true, false, 0, false, false),
        )
        assertTrue(offersApply(timingPanelState(readyTiming, true, false, 0, false, false)))
        // applied && target == current wins before dismissed.
        assertEquals(
            TimingPanelState.Applied(17),
            timingPanelState(readyTiming, true, false, 17, applied = true, dismissed = true),
        )
        // dismissed hides the suggestion, no Apply.
        assertEquals(
            TimingPanelState.Dismissed,
            timingPanelState(readyTiming, true, false, 0, applied = false, dismissed = true),
        )
        // applied with a stale current offset is not "applied".
        assertEquals(
            TimingPanelState.Ready(17, 0),
            timingPanelState(readyTiming, true, false, 0, applied = true, dismissed = false),
        )
        // target == current with delta 0 is OK.
        val okTiming = state(calibration = CalibrationState.Ready(0), runOffsetMs = 100)
        assertEquals(
            TimingPanelState.Ok(100),
            timingPanelState(okTiming, true, false, 100, false, false),
        )
        // delta 0 but current != baseline is not the OK shortcut: it offers the baseline.
        assertEquals(
            TimingPanelState.Ready(100, 50),
            timingPanelState(okTiming, true, false, 50, false, false),
        )
        // raw out of range with target == current is Limited before OK.
        val limitedTiming = state(calibration = CalibrationState.Ready(17), runOffsetMs = 300)
        assertEquals(
            TimingPanelState.Limited(317),
            timingPanelState(limitedTiming, true, false, 300, false, false),
        )
        // raw out of range but target != current offers the clamped target.
        assertEquals(
            TimingPanelState.Ready(300, 0),
            timingPanelState(limitedTiming, true, false, 0, false, false),
        )
    }

    @Test
    fun native_baseline_stays_stable_across_apply_and_next_run() {
        // Applying shifts the setting to target, but the run baseline remains the native value.
        val timing = state(calibration = CalibrationState.Ready(17), runOffsetMs = 40)
        val target = suggestedOffset(timing)
        assertEquals(57, target)
        assertEquals(
            TimingPanelState.Applied(57),
            timingPanelState(timing, true, false, 57, applied = true, dismissed = false),
        )
        assertEquals(57, suggestedOffset(timing))
        // A later run captures the applied setting as its new native baseline.
        val nextRun = timing.copy(runOffsetMs = 57)
        assertEquals(74, suggestedOffset(nextRun))
        assertEquals(
            TimingPanelState.Ready(74, 57),
            timingPanelState(nextRun, true, false, 57, applied = false, dismissed = false),
        )
    }

    private fun offersApply(panel: TimingPanelState): Boolean = panel is TimingPanelState.Ready

    private fun unexpectedApply(timing: TimingState): Boolean =
        offersApply(timingPanelState(timing, true, false, 0, false, false))
}

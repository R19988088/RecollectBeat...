package io.recollectbeat.player

import java.util.concurrent.TimeUnit
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SoundPoolLoadTrackerTest {
    @Test
    fun completion_before_registration_is_observed() {
        val tracker = SoundPoolLoadTracker()
        tracker.complete(4, 0)

        val latch = tracker.register(4)

        assertTrue(latch.await(0, TimeUnit.MILLISECONDS))
        assertTrue(tracker.isReady(4))
    }

    @Test
    fun completion_after_registration_releases_waiter() {
        val tracker = SoundPoolLoadTracker()
        val latch = tracker.register(8)

        assertFalse(latch.await(0, TimeUnit.MILLISECONDS))
        tracker.complete(8, 0)

        assertTrue(latch.await(0, TimeUnit.MILLISECONDS))
        assertTrue(tracker.isReady(8))
    }

    @Test
    fun failed_load_releases_waiter_without_marking_sample_ready() {
        val tracker = SoundPoolLoadTracker()
        val latch = tracker.register(16)
        tracker.complete(16, 1)

        assertTrue(latch.await(0, TimeUnit.MILLISECONDS))
        assertFalse(tracker.isReady(16))
    }

    @Test
    fun removing_a_sample_clears_its_ready_state() {
        val tracker = SoundPoolLoadTracker()
        tracker.complete(32, 0)
        tracker.register(32)
        assertTrue(tracker.isReady(32))

        tracker.remove(32)

        assertFalse(tracker.isReady(32))
    }

    @Test
    fun completion_after_removal_does_not_restore_a_retired_sample() {
        val tracker = SoundPoolLoadTracker()
        val latch = tracker.register(64)
        tracker.remove(64)
        tracker.complete(64, 0)

        assertTrue(latch.await(0, TimeUnit.MILLISECONDS))
        assertFalse(tracker.isReady(64))
    }
}

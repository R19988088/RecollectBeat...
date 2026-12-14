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
    fun completed_samples_stay_ready_for_the_process_lifetime() {
        val tracker = SoundPoolLoadTracker()
        val latch = tracker.register(32)
        tracker.complete(32, 0)

        assertTrue(latch.await(0, TimeUnit.MILLISECONDS))
        assertTrue(tracker.isReady(32))
        tracker.complete(33, 1)
        assertFalse(tracker.isReady(33))
        assertTrue(tracker.isReady(32))
    }
}

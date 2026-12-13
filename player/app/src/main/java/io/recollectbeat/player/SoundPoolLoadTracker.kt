package io.recollectbeat.player

import java.util.concurrent.CountDownLatch

internal class SoundPoolLoadTracker {
    private val lock = Any()
    private val readyIds = HashSet<Int>()
    private val pendingLoads = HashMap<Int, CountDownLatch>()
    private val completedBeforeRegistration = HashMap<Int, Boolean>()
    private val retiredIds = HashSet<Int>()

    fun register(sampleId: Int): CountDownLatch {
        val latch = CountDownLatch(1)
        synchronized(lock) {
            retiredIds.remove(sampleId)
            val completed = completedBeforeRegistration.remove(sampleId)
            if (completed != null) {
                if (completed) readyIds.add(sampleId)
                latch.countDown()
            } else {
                pendingLoads[sampleId] = latch
            }
        }
        return latch
    }

    fun complete(sampleId: Int, status: Int) {
        synchronized(lock) {
            if (retiredIds.remove(sampleId)) return
            val latch = pendingLoads.remove(sampleId)
            if (latch == null) {
                completedBeforeRegistration[sampleId] = status == 0
            } else {
                if (status == 0) readyIds.add(sampleId) else readyIds.remove(sampleId)
                latch.countDown()
            }
        }
    }

    fun isReady(sampleId: Int): Boolean = synchronized(lock) { sampleId in readyIds }

    fun remove(sampleId: Int) {
        synchronized(lock) {
            readyIds.remove(sampleId)
            completedBeforeRegistration.remove(sampleId)
            pendingLoads.remove(sampleId)?.countDown()
            retiredIds.add(sampleId)
        }
    }
}

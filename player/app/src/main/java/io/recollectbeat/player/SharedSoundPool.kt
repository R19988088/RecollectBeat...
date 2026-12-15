package io.recollectbeat.player

import android.media.AudioAttributes
import android.media.SoundPool
import android.util.Log
import java.io.File
import java.util.concurrent.CompletableFuture
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

private const val TAG = "RecollectBeat"

/**
 * Process-lifetime SoundPool shared by UI sounds, judgement hits and previews.
 *
 * Android's SoundPool decodes through NDK MediaCodec. Loading several samples at once can
 * start multiple decoders, and calling `unload` while one is still starting has crashed
 * `LWOmx` on some devices. Loads therefore run one at a time on a single worker and samples
 * are never unloaded; repeated requests for an unchanged file reuse the same load.
 */
internal object SharedSoundPool {
    internal const val LOAD_TIMEOUT_MS = 4_000L

    private data class FileIdentity(val modifiedMs: Long, val bytes: Long)
    private class Entry(val identity: FileIdentity, val id: CompletableFuture<Int>)

    private val pool: SoundPool = SoundPool.Builder()
        .setMaxStreams(32)
        .setAudioAttributes(
            AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_GAME)
                .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                .build(),
        )
        .build()
    private val tracker = SoundPoolLoadTracker()
    private val loader = Executors.newSingleThreadExecutor { runnable ->
        Thread(runnable, "rb-soundpool-loader").apply { isDaemon = true }
    }
    private val lock = Any()
    private val entries = HashMap<String, Entry>()

    init {
        pool.setOnLoadCompleteListener { _, sampleId, status ->
            tracker.complete(sampleId, status)
        }
    }

    /** Starts (or reuses) the serialized load of [path] and resolves to its sample id. */
    fun load(path: String): CompletableFuture<Int> {
        val file = File(path)
        if (!file.isFile) return CompletableFuture.completedFuture(0)
        val identity = FileIdentity(file.lastModified(), file.length())
        synchronized(lock) {
            val cached = entries[path]
            if (cached != null && cached.identity == identity) {
                return cached.id
            }
            val result = CompletableFuture<Int>()
            entries[path] = Entry(identity, result)
            loader.execute {
                val sampleId = try {
                    pool.load(path, 1)
                } catch (error: Throwable) {
                    removeEntry(path, result)
                    result.completeExceptionally(error)
                    return@execute
                }
                if (sampleId == 0) {
                    removeEntry(path, result)
                    result.complete(0)
                    return@execute
                }
                val latch = tracker.register(sampleId)
                var waitedMs = 0L
                while (true) {
                    try {
                        if (latch.await(LOAD_TIMEOUT_MS, TimeUnit.MILLISECONDS)) break
                    } catch (_: InterruptedException) {
                        // A decoder may still own resources. Never start the next load after
                        // interruption; keep this worker serialized until the callback arrives.
                        Log.w(TAG, "SoundPool load interrupted; keeping loads serialized")
                        continue
                    }
                    waitedMs += LOAD_TIMEOUT_MS
                    Log.w(
                        TAG,
                        "SoundPool load still pending after ${waitedMs}ms; keeping loads serialized",
                    )
                }
                // Never unload: a timed-out load may still own a decoder, and unloading it
                // races with NDK MediaCodec teardown on some devices. Keep waiting while a
                // decoder is live so parallel loads cannot race either.
                if (tracker.isReady(sampleId)) {
                    result.complete(sampleId)
                } else {
                    removeEntry(path, result)
                    result.complete(0)
                }
            }
            return result
        }
    }

    private fun removeEntry(path: String, result: CompletableFuture<Int>) {
        synchronized(lock) {
            if (entries[path]?.id === result) entries.remove(path)
        }
    }

    fun isReady(sampleId: Int): Boolean = sampleId != 0 && tracker.isReady(sampleId)

    fun play(sampleId: Int, volume: Float, priority: Int, loop: Int = 0, rate: Float = 1f): Int =
        if (isReady(sampleId)) {
            pool.play(sampleId, volume, volume, priority, loop, rate)
        } else {
            0
        }
}

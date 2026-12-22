package io.recollectbeat.player

import android.util.Log
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.runtime.key
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import io.recollectbeat.player.ui.RecollectBeatTheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.util.concurrent.CompletableFuture
import kotlin.math.roundToLong

private const val TAG = "RecollectBeat"
private const val DUAL_PLAYER_SIDE = 2
private const val HUD_POLL_MS = 50L
// Native decoding posts the new session before returning. Serialize these
// calls across READY changes and screen recreation so the latest request wins.
private val songLoadDispatcher = Dispatchers.IO.limitedParallelism(1)

/** Length of the official Classic start voice (`sfx/ui/countdown.ogg`, SD_CV_BATTLESTART). */
private const val START_VOICE_MS = 2040

/** What `nativeLoadSong` reports; the subject line of the play screen. */
data class SongInfo(
    val title: String,
    val artist: String,
    val difficulty: String,
    val level: Int?,
    val notes: Int,
    val durationS: Double,
    val bpm: String,
)

sealed interface LoadState {
    data object Loading : LoadState

    /** [session] tags this load in `nativeState`; snapshots of any other session are ignored. */
    data class Ready(val song: SongInfo, val session: Long) : LoadState

    data class Failed(val message: UiText) : LoadState
}

enum class Phase { READY, PLAYING, PAUSED, ENDED }

data class JudgementFlash(
    val frame: Int,
    val note: Int,
    val grade: String,
    val x: Int,
    val y: Int,
    val lineY: Int,
    val auxY: Int,
) {
    /** Stable key for deduplication across HUD polls. */
    val key: String get() = "$frame:$note"
}

/** One active hold keep (long or switch-long), re-emitted by the native side on every poll
 *  while the body is held successfully. The caption persists for the keep's whole lifetime
 *  instead of flashing once (user requirement). */
data class KeepCaption(
    val note: Int,
    val x: Int,
    val y: Int,
    val lineY: Int,
    val auxY: Int,
)

/** Latest `nativeState` snapshot; fields default when the native side omits them. */
internal data class HudState(
    /** Load this snapshot belongs to; see [LoadState.Ready.session]. */
    val session: Long,
    val phase: Phase,
    /** AutoPlay run: machine-judged; records and collection are never persisted. */
    val autoplay: Boolean,
    val frame: Int,
    /** Stream lead-in reported by the native clock (wall-clock ms after play()). */
    val leadMs: Int = 0,
    /** Wall-clock ms after play() at which the audible song starts (lead-in minus the `.rb`
     *  1500 ms client lead). Used to land the start voice on the music. */
    val songStartMs: Int = 0,
    val t: Double,
    val score: Int,
    val combo: Int,
    val maxCombo: Int,
    val judgementUnits: Int,
    val reflecLaunches: Int,
    val reflecLimit: Int,
    val resultRate: Int,
    val resultRank: String,
    val resultRankArt: Boolean,
    val resultSide: Int,
    val collection: ResultCollection?,
    val rival: ResultValues?,
    val resultRecordArt: Boolean,
    val resultTitleArt: Boolean,
    val resultStartNs: Long,
    val entranceFrames: Int,
    val entranceLead: Int,
    val entranceSkipped: Boolean,
    val normalClear: Boolean,
    val countsInField: Boolean,
    val scoreInField: Boolean,
    val comboInField: Boolean,
    val displayScore: Int,
    val just: Int,
    val great: Int,
    val good: Int,
    val keep: Int,
    val miss: Int,
    val objects: Int,
    val total: Int,
    val judgements: List<JudgementFlash> = emptyList(),
    val keeps: List<KeepCaption> = emptyList(),
    /** Effective judgement area scale of this load (percent); the result screen marks any
     *  run away from the arcade 100. */
    val judgeAreaPercent: Int = 100,
) {
    companion object {
        fun parse(json: String): HudState? = runCatching {
            val o = JSONObject(json)
            HudState(
                session = o.optLong("session", 0L),
                phase = runCatching { Phase.valueOf(o.getString("phase").uppercase()) }
                    .getOrDefault(Phase.READY),
                autoplay = o.optBoolean("autoplay", false),
                judgeAreaPercent = o.optInt("judge_area_percent", 100),
                frame = o.optInt("frame", 0),
                leadMs = o.optInt("lead_ms", 0),
                songStartMs = o.optInt("song_start_ms", 0),
                t = o.optDouble("t", 0.0),
                score = o.optInt("score", 0),
                combo = o.optInt("combo", 0),
                maxCombo = o.optInt("max_combo", 0),
                judgementUnits = o.optInt("judgement_units"),
                reflecLaunches = o.optInt("reflec_launches"),
                reflecLimit = o.optInt("reflec_limit"),
                resultRate = o.optInt("result_rate", 0),
                resultRank = o.optString("result_rank", "C"),
                resultSide = o.optInt("result_side"),
                collection = o.optJSONObject("collection")?.let(ResultCollection::parse),
                rival = o.optJSONObject("rival")?.let(ResultValues::parse),
                resultRankArt = o.optBoolean("result_rank_art", false),
                resultRecordArt = o.optBoolean("result_record_art", false),
                resultTitleArt = o.optBoolean("result_title_art", false),
                resultStartNs = o.optLong("result_start_ns", 0L),
                entranceFrames = o.optInt("result_entrance_frames"),
                entranceLead = o.optInt("result_entrance_lead"),
                entranceSkipped = o.optBoolean("result_entrance_skipped"),
                normalClear = o.optBoolean("normal_clear", false),
                countsInField = o.optBoolean("counts_in_field", false),
                scoreInField = o.optBoolean("score_in_field", false),
                comboInField = o.optBoolean("combo_in_field", false),
                displayScore = o.optInt("display_score", o.optInt("score", 0)),
                just = o.optInt("just", 0),
                great = o.optInt("great", 0),
                good = o.optInt("good", 0),
                keep = o.optInt("keep", 0),
                miss = o.optInt("miss", 0),
                objects = o.optInt("objects", 0),
                total = o.optInt("total", 0),
                judgements = runCatching {
                    val array = o.optJSONArray("judgements")
                    if (array == null) emptyList() else (0 until array.length()).map { index ->
                        val entry = array.getJSONObject(index)
                        JudgementFlash(
                            frame = entry.getInt("frame"),
                            note = entry.getInt("note"),
                            grade = entry.getString("grade"),
                            x = entry.getInt("x"),
                            y = entry.optInt("y", 1098),
                            lineY = entry.optInt("line_y", entry.optInt("y", 1098)),
                            auxY = entry.optInt("aux_y", entry.optInt("y", 1098)),
                        )
                    }
                }.getOrDefault(emptyList()),
                keeps = runCatching {
                    val array = o.optJSONArray("keeps")
                    if (array == null) emptyList() else (0 until array.length()).map { index ->
                        val entry = array.getJSONObject(index)
                        KeepCaption(
                            note = entry.getInt("note"),
                            x = entry.getInt("x"),
                            y = entry.optInt("y", 1098),
                            lineY = entry.optInt("line_y", entry.optInt("y", 1098)),
                            auxY = entry.optInt("aux_y", entry.optInt("y", 1098)),
                        )
                    }
                }.getOrDefault(emptyList()),
            )
        }.getOrNull()
    }
}

/** Debug-overlay clock rounded once per poll so text updates avoid per-frame formatting. */
internal data class HudClock(val frame: Int, val timeMillis: Long) {
    companion object {
        fun from(frame: Int, t: Double): HudClock {
            val millis = if (t.isFinite()) (t * 1000.0).roundToLong() else 0L
            return HudClock(frame, millis)
        }
    }
}

internal fun formatHudTime(timeMillis: Long): String {
    val negative = timeMillis < 0L
    val magnitude = if (negative) -timeMillis else timeMillis
    val seconds = magnitude / 1000L
    val fraction = magnitude % 1000L
    return buildString(9) {
        if (negative) append('-')
        append(seconds)
        append('.')
        if (fraction < 100L) append('0')
        if (fraction < 10L) append('0')
        append(fraction)
    }
}

/** A screen-facing snapshot with polling-only clock and judgement slots cleared. */
internal fun HudState.screenSnapshot(): HudState =
    if (frame == 0 && t == 0.0 && judgements.isEmpty() && keeps.isEmpty()) {
        this
    } else {
        copy(frame = 0, t = 0.0, judgements = emptyList(), keeps = emptyList())
    }

/** Compares every field that drives PlayScreen's layout and result page, ignoring live slots. */
internal fun HudState.hasSameScreenState(other: HudState): Boolean =
    session == other.session &&
        phase == other.phase &&
        autoplay == other.autoplay &&
        score == other.score &&
        combo == other.combo &&
        maxCombo == other.maxCombo &&
        judgementUnits == other.judgementUnits &&
        reflecLaunches == other.reflecLaunches &&
        reflecLimit == other.reflecLimit &&
        resultRate == other.resultRate &&
        resultRank == other.resultRank &&
        resultRankArt == other.resultRankArt &&
        resultSide == other.resultSide &&
        collection == other.collection &&
        rival == other.rival &&
        resultRecordArt == other.resultRecordArt &&
        resultTitleArt == other.resultTitleArt &&
        resultStartNs == other.resultStartNs &&
        entranceFrames == other.entranceFrames &&
        entranceLead == other.entranceLead &&
        entranceSkipped == other.entranceSkipped &&
        normalClear == other.normalClear &&
        countsInField == other.countsInField &&
        scoreInField == other.scoreInField &&
        comboInField == other.comboInField &&
        displayScore == other.displayScore &&
        just == other.just &&
        great == other.great &&
        good == other.good &&
        keep == other.keep &&
        miss == other.miss &&
        objects == other.objects &&
        total == other.total &&
        judgeAreaPercent == other.judgeAreaPercent

private fun parseLoadReply(json: String): LoadState = runCatching {
    val o = JSONObject(json)
    if (!o.optBoolean("ok", false)) {
        val error = o.optString("error")
        LoadState.Failed(
            if (error.isNotEmpty()) UiText.Raw(error) else UiText.Res(R.string.error_unknown),
        )
    } else {
        LoadState.Ready(
            SongInfo(
                title = o.optString("title", "?"),
                artist = o.optString("artist", ""),
                difficulty = o.optString("difficulty", ""),
                level = if (o.isNull("level")) null else o.optInt("level", 0),
                notes = o.optInt("notes", 0),
                bpm = listOf(o.getInt("min_bpm"), o.getInt("max_bpm")).distinct().joinToString("–"),
                durationS = o.optDouble("duration_s", 0.0),
            ),
            session = o.optLong("session", 0L),
        )
    }
}.getOrElse {
    LoadState.Failed(
        it.message?.let { message -> UiText.Raw(message) }
            ?: UiText.Res(R.string.error_parse_failed),
    )
}

/** Keys the native mixer actually decoded from `nativeInstallHitSfx`'s reply. */
private fun parseInstalledHitSfx(reply: String): Set<String> = runCatching {
    val o = JSONObject(reply)
    if (!o.optBoolean("ok", false)) return@runCatching emptySet()
    val installed = o.optJSONArray("installed") ?: return@runCatching emptySet()
    buildSet {
        for (index in 0 until installed.length()) add(installed.getString(index))
    }
}.getOrDefault(emptySet())

/**
 * Play screen: loads `songDir` at `difficulty`, PLAY overlays the field, a HUD in the bottom
 * band fed by `nativeState`, and a result card. `onExit` returns to song select.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun PlayScreen(
    settings: PlayerSettings,
    onSettings: (PlayerSettings) -> Unit,
    entry: SongEntry,
    difficulty: String,
    previewReleased: CompletableFuture<Unit>,
    sfx: SfxPlayer?,
    onExit: () -> Unit,
) {
    val context = LocalContext.current
    val songDir = entry.dir.absolutePath
    var load by remember { mutableStateOf<LoadState>(LoadState.Loading) }
    // Screen-facing snapshot; polling-only clock and judgement slots live in dedicated states so
    // their 20 Hz updates cannot invalidate the whole play screen.
    var hud by remember { mutableStateOf<HudState?>(null) }
    val hudFrame = remember { mutableIntStateOf(0) }
    val hudClock = remember { mutableStateOf(HudClock(0, 0L)) }
    val judgementFlashes = remember { mutableStateOf<List<JudgementFlash>>(emptyList()) }
    val keepCaptions = remember { mutableStateOf<List<KeepCaption>>(emptyList()) }
    val hudTiming = remember { mutableStateOf<TimingState?>(null) }
    var surfaceView by remember { mutableStateOf<RbSurfaceView?>(null) }
    var pausedByLifecycle by remember { mutableStateOf(false) }
    // Retrying from the pause menu reloads the chart and starts it straight away, skipping
    // the READY panel regardless of the "don't remind" setting.
    var retryAutoPlay by remember { mutableStateOf(false) }
    var requestedPlay by remember { mutableStateOf(false) }
    var installedHitSound by remember { mutableStateOf<String?>(null) }
    var hitSfxFailure by remember { mutableStateOf<UiText?>(null) }
    var hitSfxReloadId by remember { mutableIntStateOf(0) }
    val scope = rememberCoroutineScope()

    // The official Classic start voice (SD_CV_BATTLESTART, 2.04 s) is timed so the shout ends
    // as the music begins instead of firing the moment PLAY is pressed (the stream still has
    // the READY/stage-entry lead-in ahead of the song). `hud.songStartMs` comes from the
    // native clock: clock lead minus the `.rb` client lead, in ms after play().
    fun playStartVoice() {
        val delayMs = ((hud?.songStartMs ?: 0) - START_VOICE_MS).coerceAtLeast(0)
        scope.launch {
            if (delayMs > 0) delay(delayMs.toLong())
            sfx?.play("countdown")
        }
    }

    var reloadId by remember { mutableIntStateOf(0) }
    // Read the same settings that Compose displays. A READY button can change
    // them and request another load in the same UI event.
    LaunchedEffect(songDir, difficulty, previewReleased, settings.playColor, settings.hiSpeed, settings.gaugeRule, settings.dualPlay, settings.justCollection, settings.showOpponent, settings.autoplay, settings.judgeAreaPercent, reloadId) {
        load = LoadState.Loading
        hud = null
        hudFrame.intValue = 0
        hudClock.value = HudClock(0, 0L)
        judgementFlashes.value = emptyList()
        keepCaptions.value = emptyList()
        hudTiming.value = null
        load = withContext(songLoadDispatcher) {
            StartupAssets.awaitReady()
            previewReleased.join()
            runCatching {
                RbPlayer.nativeLoadSong(
                    songDir,
                    difficulty,
                    if (settings.dualPlay) DUAL_PLAYER_SIDE else settings.playColor.chartSide(),
                    if (settings.dualPlay) 1.0f else settings.hiSpeed,
                    context.filesDir.resolve("just_collection").path,
                    settings.justCollection,
                    settings.gaugeRule.nativeName,
                    settings.showOpponent,
                    settings.autoplay,
                    settings.judgeAreaPercent,
                    settings.audioOffsetMs,
                )
            }.fold(
                onSuccess = { reply ->
                    Log.i(TAG, "loadSong: $reply")
                    if (reply == null) {
                        LoadState.Failed(UiText.Res(R.string.play_native_load_unavailable))
                    } else {
                        parseLoadReply(reply)
                    }
                },
                onFailure = {
                    Log.w(TAG, "loadSong failed", it)
                    LoadState.Failed(UiText.Raw(it.message ?: it.javaClass.simpleName))
                },
            )
        }
    }

    // Native hit-sound decoding is not free; unpack/install on IO before the chart can start.
    LaunchedEffect(settings.hitSound, hitSfxReloadId, previewReleased) {
        installedHitSound = null
        hitSfxFailure = null
        val result = withContext(songLoadDispatcher) {
            StartupAssets.awaitReady()
            previewReleased.join()
            runCatching { installHitSfx(context, settings.hitSound) }
        }
        result.onSuccess { installed ->
            Log.i(TAG, "installHitSfx: ${installed.reply}")
            val nativeInstalled = parseInstalledHitSfx(installed.reply)
            val missing = REQUIRED_HIT_SFX - (nativeInstalled intersect installed.soundPoolReady)
            if (missing.isEmpty()) {
                installedHitSound = settings.hitSound
            } else {
                val missingList = missing.sorted().joinToString()
                hitSfxFailure = UiText.Res(
                    R.string.play_hit_sfx_load_failed,
                    listOf(UiText.Raw(missingList)),
                )
                Log.w(TAG, "hit sfx load failed: $missingList")
            }
        }.onFailure {
            hitSfxFailure = UiText.Res(
                R.string.play_hit_sfx_install_failed,
                listOf(UiText.Raw(it.message ?: it.javaClass.simpleName)),
            )
            Log.w(TAG, "hit sfx install failed", it)
        }
    }

    // Volumes double as switches: zero mutes. Rust keeps this config for future sessions too.
    LaunchedEffect(
        settings.hitSfxEnabled,
        settings.hitSfxVolume,
        settings.correctSfxEnabled,
        settings.correctSfxVolume,
    ) {
        applyHitSfxConfig(settings)
    }

    // Renderer/session commands only land once the song is loaded; re-run when values change.
    val songReady = load is LoadState.Ready
    val hitSoundsReady = installedHitSound == settings.hitSound
    // "下次不再提醒" for the READY panel: once the chart is loaded, start playback immediately.
    // `retryAutoPlay` stays set until native reports PLAYING, which keeps the READY panel from
    // flashing during the polls in between.
    LaunchedEffect(
        songReady,
        hitSoundsReady,
        settings.skipReadyPanel,
        hud?.phase,
        retryAutoPlay,
    ) {
        if (
            songReady && hitSoundsReady &&
            (settings.skipReadyPanel || retryAutoPlay || requestedPlay) &&
            hud?.phase == Phase.READY
        ) {
            requestedPlay = false
            RbPlayer.nativePlay()
            playStartVoice()
        }
    }
    LaunchedEffect(songReady, settings.noteSizeSteps) {
        if (songReady) RbPlayer.nativeSetObjectScale(settings.noteScale)
    }
    LaunchedEffect(songReady, settings.judgeTextSize, settings.judgeTextPos) {
        if (songReady) RbPlayer.nativeSetCaptionLayout(settings.judgeTextSize / 100f, settings.judgeTextPos / 100f)
    }
    LaunchedEffect(songReady, settings.multiFxClassic) {
        if (songReady) RbPlayer.nativeSetMultiFxClassic(settings.multiFxClassic)
    }
    LaunchedEffect(songReady, settings.alternateLowerHits, settings.alternateUpperHits) {
        if (songReady) RbPlayer.nativeSetHitStyles(settings.alternateLowerHits, settings.alternateUpperHits)
    }
    LaunchedEffect(songReady, settings.backgroundStyle) {
        if (songReady) RbPlayer.nativeSetBackgroundStyle(settings.backgroundStyle)
    }
    LaunchedEffect(songReady, settings.frameStyle) {
        if (songReady) RbPlayer.nativeSetFrameStyle(settings.frameStyle)
    }
    LaunchedEffect(songReady, settings.laneGuide) {
        if (songReady) RbPlayer.nativeSetLaneGuide(settings.laneGuide)
    }
    LaunchedEffect(songReady, settings.judgeAreaOverlay) {
        if (songReady) RbPlayer.nativeSetJudgeAreaOverlay(settings.judgeAreaOverlay)
    }
    LaunchedEffect(songReady, settings.bigbangShake) {
        if (songReady) RbPlayer.nativeSetBigbangShake(settings.bigbangShake)
    }
    LaunchedEffect(songReady, settings.simBeam, settings.simBeamColor) {
        if (songReady) {
            RbPlayer.nativeSetBeam(
                settings.simBeam,
                (settings.simBeamColor shr 16) and 0xFF,
                (settings.simBeamColor shr 8) and 0xFF,
                settings.simBeamColor and 0xFF,
            )
        }
    }

    // Live-apply the user's audio calibration; positive delays the chart against the audio.
    LaunchedEffect(songReady, settings.audioOffsetMs) {
        if (songReady) RbPlayer.nativeSetAudioOffset(settings.audioOffsetMs)
    }

    // Poll the native snapshot while anything is on screen; it is a cached string, so 20 Hz is
    // cheap. Until the render thread adopts a load, `nativeState` still reports the previous
    // session, so only snapshots tagged with the loaded session are applied.
    LaunchedEffect(Unit) {
        var pollFailureLogged = false
        while (true) {
            val outcome = withContext(Dispatchers.Default) {
                runCatching {
                    val snapshot = RbPlayer.nativeState() ?: error("nativeState returned null")
                    HudState.parse(snapshot) to TimingState.parse(snapshot)
                }
            }
            val parsed = outcome.getOrNull()
            val next = parsed?.first
            val nextTiming = parsed?.second
            if (outcome.isFailure) {
                if (!pollFailureLogged) {
                    pollFailureLogged = true
                    Log.w(TAG, "nativeState poll failed", outcome.exceptionOrNull())
                }
            } else {
                pollFailureLogged = false
            }
            if (next != null && next.session == (load as? LoadState.Ready)?.session) {
                hudFrame.intValue = next.frame
                hudClock.value = HudClock.from(next.frame, next.t)
                judgementFlashes.value = next.judgements
                keepCaptions.value = next.keeps
                hudTiming.value = nextTiming
                val current = hud
                if (current == null || !current.hasSameScreenState(next)) {
                    hud = next.screenSnapshot()
                }
            }
            delay(HUD_POLL_MS)
        }
    }

    // The playfield only takes touches while the chart runs.
    LaunchedEffect(hud?.phase) {
        surfaceView?.acceptTouch = hud?.phase == Phase.PLAYING
        if (hud?.phase == Phase.PLAYING) retryAutoPlay = false
        if (hud?.phase == Phase.ENDED) sfx?.play("result_in")
    }

    val lifecycleOwner = LocalLifecycleOwner.current
    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            when (event) {
                Lifecycle.Event.ON_PAUSE -> if (hud?.phase == Phase.PLAYING) {
                    RbPlayer.nativePause()
                    pausedByLifecycle = true
                }
                // Coming back from the background does NOT resume playback: the pause menu
                // is up (the game stayed paused) and the player taps 继续 explicitly.
                Lifecycle.Event.ON_RESUME -> {
                    pausedByLifecycle = false
                    surfaceView?.requestPeakRefreshRate()
                }
                else -> Unit
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    // The pause menu is the same in debug and normal mode: the back key pauses mid-song (or
    // resumes when the menu is already up) instead of dropping the run.
    val phase = hud?.phase
    androidx.activity.compose.BackHandler(enabled = phase == Phase.PLAYING) {
        RbPlayer.nativePause()
    }
    androidx.activity.compose.BackHandler(enabled = phase == Phase.PAUSED) {
        RbPlayer.nativeResume()
    }
    androidx.activity.compose.BackHandler(enabled = phase != Phase.PLAYING && phase != Phase.PAUSED) {
        RbPlayer.nativeStop()
        onExit()
    }

    val song = (load as? LoadState.Ready)?.song
    // Layout rule, mirroring the original cabinet: the playfield owns the full width, the
    // header and the judgement counters are thin strips inside its vertical margin rather than
    // heavyweight bars squeezing it. The field is scaled width-first and centred vertically,
    // so on taller phones the dead space splits above and below, and on wider phones the
    // vertical overflow clips — the judgement line keeps the maximum size either way because
    // width is what sizes a 768-wide field.
    Box(Modifier.fillMaxSize().background(GameTheme.PanelDarkSolid)) {
        AndroidView(
            modifier = Modifier.fillMaxSize(),
            factory = { context -> RbSurfaceView(context) },
            update = { view -> surfaceView = view },
        )
        // Slim marquee: song title left, difficulty right — one line, translucent, overlays the
        // field's own top margin instead of consuming layout height.
        Row(
            Modifier
                .fillMaxWidth()
                .align(Alignment.TopCenter)
                .padding(horizontal = 12.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                song?.title ?: "RecollectBeat",
                fontFamily = GameSerif,
                color = GameTheme.GoldBright,
                style = MaterialTheme.typography.titleMedium,
                maxLines = 1,
                modifier = Modifier.weight(1f),
            )
            song?.let {
                Text(
                    "${it.difficulty.uppercase()} ${it.level ?: "?"}",
                    fontFamily = GameSerif,
                    color = GameTheme.InkMuted,
                    style = MaterialTheme.typography.titleSmall,
                    modifier = Modifier.padding(start = 8.dp),
                )
            }
            if (hud?.autoplay == true) {
                Text(
                    stringResource(R.string.play_autoplay_tag),
                    fontFamily = GameSerif,
                    color = GameTheme.Gold,
                    style = MaterialTheme.typography.titleSmall,
                    modifier = Modifier.padding(start = 8.dp),
                )
            }
            if (hud?.phase == Phase.PLAYING) {
                // Circled pause button — a bare glyph in the marquee was too easy to miss.
                Surface(
                    modifier = Modifier
                        .padding(start = 10.dp)
                        .size(34.dp)
                        .clickable { RbPlayer.nativePause() },
                    shape = androidx.compose.foundation.shape.CircleShape,
 color = Color(0xB01A1410),
                    border = androidx.compose.foundation.BorderStroke(1.5.dp, GameTheme.Gold),
                ) {
                    // Two hand-drawn pause bars — never an emoji on UI chrome.
                    Row(
                        modifier = Modifier.fillMaxSize(),
                        horizontalArrangement = Arrangement.Center,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(
                            Modifier
                                .width(3.dp)
                                .height(13.dp)
                                .background(GameTheme.GoldBright),
                        )
                        Box(Modifier.width(5.dp))
                        Box(
                            Modifier
                                .width(3.dp)
                                .height(13.dp)
                                .background(GameTheme.GoldBright),
                        )
                    }
                }
            }
        }
        if (settings.showTiming && (hud?.phase == Phase.PLAYING || hud?.phase == Phase.PAUSED)) {
            TimingHud(
                timingState = hudTiming,
                modifier = Modifier.align(Alignment.TopStart).padding(start = 12.dp, top = 36.dp),
            )
        }
        if (hud?.phase == Phase.PLAYING || hud?.phase == Phase.PAUSED) {
            JudgementLayer(
                frameState = hudFrame,
                flashesState = judgementFlashes,
                keepsState = keepCaptions,
                sizePercent = settings.judgeTextSize,
                posPercent = settings.judgeTextPos,
            )
        }
        if (settings.debugMode && phase != null) {
            DebugOverlay(
                phase = phase,
                clockState = hudClock,
                modifier = Modifier.align(Alignment.TopEnd),
            )
        }
        // Centre score block in the original's position (upper-middle of the field), plus the
        // bottom judgement-counter strip, both translucent so the field reads through.
        if (hud?.phase == Phase.PLAYING || hud?.phase == Phase.PAUSED) {
            hud?.let {
                if (!it.scoreInField || !it.comboInField) {
                    ScoreBlock(
                        displayScore = it.displayScore,
                        combo = it.combo,
                        scoreInField = it.scoreInField,
                        comboInField = it.comboInField,
                        modifier = Modifier.align(Alignment.Center).padding(bottom = 260.dp),
                    )
                }
                if (!it.countsInField) {
                    Hud(
                        just = it.just,
                        great = it.great,
                        good = it.good,
                        keep = it.keep,
                        miss = it.miss,
                        modifier = Modifier.align(Alignment.BottomCenter),
                    )
                }
            }
        }
        when (val state = load) {
            is LoadState.Failed -> FailureCard(state.message, Modifier.align(Alignment.Center).padding(24.dp), onRetry = { reloadId++ })
            // `hud != null` is the first snapshot of the loaded session: the surface still shows
            // the previous session's last frame until then, so nothing is drawn over it before.
            is LoadState.Ready -> {
                val sfxFailure = hitSfxFailure
                when {
                    sfxFailure != null -> FailureCard(
                        sfxFailure,
                        Modifier.align(Alignment.Center).padding(24.dp),
                        onRetry = { hitSfxReloadId++ },
                    )
                    hud != null -> when (hud?.phase ?: Phase.READY) {
                        Phase.READY -> if (!settings.skipReadyPanel && !retryAutoPlay) {
                            ReadyPanel(
                                song = song,
                                settings = settings,
                                onSettings = onSettings,
                                onReload = { reloadId++ },
                                onPlay = {
                                    if (hitSoundsReady) {
                                        RbPlayer.nativePlay()
                                        playStartVoice()
                                    } else {
                                        requestedPlay = true
                                    }
                                },
                                modifier = Modifier.align(Alignment.Center).padding(horizontal = 24.dp),
                            )
                        }
                        Phase.ENDED -> hud?.let {
                            ResultEntrance(it) { numberTick ->
                                ResultBoard(
                                    it,
                                    numberTick,
                                    entry,
                                    state.song,
                                    sfx,
                                    onExit,
                                    hudTiming,
                                    settings,
                                    onSettings,
                                )
                            }
                        }
                        Phase.PLAYING, Phase.PAUSED -> Unit
                    }
                }
            }
            LoadState.Loading -> Unit
        }
        // The render thread keeps presenting the previous session while a load decodes and
        // until it adopts the new one: cover the surface for that whole gap, or the last frame
        // of the previous chart (its field, pause or result) shows at the start of the next one.
        if (load !is LoadState.Failed && hud == null) {
            Box(
                Modifier.fillMaxSize().background(GameTheme.PanelDarkSolid),
                contentAlignment = Alignment.Center,
            ) {
                LoadingIndicator()
            }
        }
        if (hud?.phase == Phase.PAUSED) {
            PauseMenu(
                onResume = { RbPlayer.nativeResume() },
                onRetry = {
                    retryAutoPlay = true
                    reloadId++
                },
                onExit = {
                    sfx?.play("back")
                    RbPlayer.nativeStop()
                    onExit()
                },
            )
        }
    }
}

/** Latest timing deviation and run average, isolated so 20 Hz updates only recompose this leaf. */
@Composable
private fun TimingHud(timingState: State<TimingState?>, modifier: Modifier = Modifier) {
    val timing = timingState.value
    if (timing != null && timing.samples > 0) {
        Box(
            modifier
                .background(Color(0xA01A1410))
                .padding(horizontal = 8.dp, vertical = 2.dp),
        ) {
            Text(
                stringResource(
                    R.string.play_timing_hud,
                    formatSignedMs(timing.lastMs),
                    formatSignedMs(timing.meanMs),
                    timing.samples,
                ),
                color = GameTheme.InkLight,
                fontFamily = GameSerif,
                style = MaterialTheme.typography.labelSmall,
                maxLines = 1,
            )
        }
    }
}

/** Pause menu shared by normal and debug mode: the field dims and a centred card offers
 * continue / retry / exit. The game itself is already paused natively when this shows. */
@Composable
private fun PauseMenu(onResume: () -> Unit, onRetry: () -> Unit, onExit: () -> Unit) {
    Box(
        Modifier
            .fillMaxSize()
.background(Color(0xA0000000)),
        contentAlignment = Alignment.Center,
    ) {
        Card {
            Column(
                Modifier.padding(horizontal = 36.dp, vertical = 24.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Text(
                    stringResource(R.string.play_paused_title),
                    fontFamily = GameSerif,
                    color = GameTheme.GoldBright,
                    style = MaterialTheme.typography.headlineSmall,
                )
                Button(onClick = onResume, modifier = Modifier.fillMaxWidth()) {
                    Text(stringResource(R.string.common_resume))
                }
                OutlinedButton(onClick = onRetry, modifier = Modifier.fillMaxWidth()) {
                    Text(stringResource(R.string.common_retry))
                }
                OutlinedButton(onClick = onExit, modifier = Modifier.fillMaxWidth()) {
                    Text(stringResource(R.string.common_back))
                }
            }
        }
    }
}

@Composable
private fun FailureCard(message: UiText, modifier: Modifier = Modifier, onRetry: () -> Unit) {
    val context = LocalContext.current
    Card(modifier = modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(
                stringResource(R.string.play_load_failed),
                style = MaterialTheme.typography.titleMedium,
            )
            Text(message.resolve(context), style = MaterialTheme.typography.bodyMedium)
            Button(onClick = onRetry) { Text(stringResource(R.string.common_retry)) }
        }
    }
}

@Composable
private fun Hud(
    just: Int,
    great: Int,
    good: Int,
    keep: Int,
    miss: Int,
    modifier: Modifier = Modifier,
) {
    // Both gauges are drawn by the shared renderer at simulation cadence.
    val mono = GameSerif
    Column(
        modifier
            .fillMaxWidth()
.background(Color(0xB01A1410))
            .padding(horizontal = 12.dp, vertical = 4.dp),
    ) {
        Row(
            Modifier.fillMaxWidth().padding(top = 2.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text("JUST $just", fontFamily = mono, color = GameTheme.GoldBright, style = MaterialTheme.typography.bodySmall)
            Text("GREAT $great", fontFamily = mono, color = GameTheme.InkLight, style = MaterialTheme.typography.bodySmall)
            Text("GOOD $good", fontFamily = mono, color = GameTheme.InkMuted, style = MaterialTheme.typography.bodySmall)
            Text("KEEP $keep", fontFamily = mono, color = GameTheme.InkLight, style = MaterialTheme.typography.bodySmall)
            Text("MISS $miss", fontFamily = mono, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
        }
    }
}

/** Text rows for skins without the corresponding score or combo artwork. */
@Composable
private fun ScoreBlock(
    displayScore: Int,
    combo: Int,
    scoreInField: Boolean,
    comboInField: Boolean,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        if (!scoreInField) {
            Text(
                displayScore.toString(),
                style = MaterialTheme.typography.displayMedium,
                fontFamily = GameSerif,
 color = Color(0xFFFF6FA8),
            )
            Text(
                stringResource(R.string.play_hud_score),
                style = MaterialTheme.typography.labelSmall,
                fontFamily = GameSerif,
 color = Color(0xCCA04070),
            )
        }
        if (!comboInField) {
            Text(
                combo.toString(),
                style = MaterialTheme.typography.headlineMedium,
                fontFamily = GameSerif,
                color = GameTheme.InkLight,
            )
            Text(
                stringResource(R.string.play_hud_combo),
                style = MaterialTheme.typography.labelSmall,
                fontFamily = GameSerif,
                color = GameTheme.InkMuted,
            )
        }
    }
}

/**
 * READY panel in the original's layout (docs/ui-design.md section D): song info plus the
 * per-song options — HI-SPEED stepper and the カラーセレクト (red / random / blue) — with the
 * start button below. Changing an option rewrites the preference and reloads the chart, exactly
 * like the arcade's per-round choice. PlayColor resolves random once per load.
 */
@Composable
private fun ReadyPanel(
    song: SongInfo?,
    settings: PlayerSettings,
    onSettings: (PlayerSettings) -> Unit,
    onReload: () -> Unit,
    onPlay: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier
            .fillMaxWidth()
            .goldFrame(corner = 14.dp)
            .padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(
            song?.title ?: "",
            style = MaterialTheme.typography.titleLarge,
            fontFamily = GameSerif,
            color = GameTheme.GoldBright,
            maxLines = 1,
        )
        Text(
            listOfNotNull(
                song?.artist,
                song?.difficulty?.uppercase(),
                song?.level?.let { "Lv$it" },
            ).joinToString("  "),
            style = MaterialTheme.typography.bodySmall,
            color = GameTheme.InkMuted,
        )
        OrnamentDivider(Modifier.padding(vertical = 2.dp))
        if (!settings.dualPlay) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    stringResource(R.string.play_ready_hi_speed),
                    fontFamily = GameSerif,
                    color = GameTheme.InkMuted,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.weight(1f),
                )
                // The arcade adjusts in ±0.1 steps (user requirement); 0.5 stays available
                // as a long-press coarse step. Rounding kills float drift after ±0.1 chains.
                HiSpeedButton(
                    label = "−",
                    onStep = { coarse ->
                        val step = if (coarse) PlayerSettings.HI_SPEED_STEP else PlayerSettings.HI_SPEED_FINE
                        // Round to one decimal first, clamp second — chaining .coerceAtLeast
                        // off the `10f` literal instead of the quotient compiles fine and is
                        // wrong, so keep the two steps in separate statements.
                        val stepped = ((settings.hiSpeed - step) * 10).toInt() / 10f
                        onSettings(settings.copy(hiSpeed = stepped.coerceAtLeast(PlayerSettings.HI_SPEED_MIN)))
                        onReload()
                    },
                )
                Text(
                    stringResource(
                        R.string.play_ready_hi_speed_value,
                        String.format(java.util.Locale.ROOT, "%.1f", settings.hiSpeed),
                    ),
                    fontFamily = GameSerif,
                    color = GameTheme.GoldBright,
                    style = MaterialTheme.typography.titleMedium,
                    modifier = Modifier.padding(horizontal = 4.dp),
                )
                HiSpeedButton(
                    label = "＋",
                    onStep = { coarse ->
                        val step = if (coarse) PlayerSettings.HI_SPEED_STEP else PlayerSettings.HI_SPEED_FINE
                        val stepped = ((settings.hiSpeed + step) * 10).toInt() / 10f
                        onSettings(settings.copy(hiSpeed = stepped.coerceAtMost(PlayerSettings.HI_SPEED_MAX)))
                        onReload()
                    },
                )
            }
            Text(
                stringResource(R.string.play_ready_hi_speed_hint),
                fontFamily = GameSerif,
                color = GameTheme.InkMuted,
                style = MaterialTheme.typography.labelSmall,
                modifier = Modifier.align(Alignment.End),
            )
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    stringResource(R.string.play_ready_player_side),
                    fontFamily = GameSerif,
                    color = GameTheme.InkMuted,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.weight(1f),
                )
                ColorOrb(stringResource(PlayColor.Red.labelRes), Color(0xFFFF5FA2), settings.playColor == PlayColor.Red) {
                    onSettings(settings.copy(playColor = PlayColor.Red)); onReload()
                }
                ColorOrb(
                    stringResource(PlayColor.Random.labelRes),
                    Color(0xFF9A9A9A),
                    settings.playColor == PlayColor.Random,
                ) {
                    onSettings(settings.copy(playColor = PlayColor.Random)); onReload()
                }
                ColorOrb(stringResource(PlayColor.Blue.labelRes), Color(0xFF53A8FF), settings.playColor == PlayColor.Blue) {
                    onSettings(settings.copy(playColor = PlayColor.Blue)); onReload()
                }
            }
        }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    stringResource(R.string.play_ready_gauge),
                    fontFamily = GameSerif,
                    color = GameTheme.InkMuted,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.weight(1f),
                )
                for (rule in GaugeRule.entries) {
                    ColorOrb(
                        label = stringResource(rule.labelRes),
 color = if (rule == GaugeRule.Hard) Color(0xFFE2453C) else Color(0xFF53A8FF),
                        selected = settings.gaugeRule == rule,
                    ) {
                        onSettings(settings.copy(gaugeRule = rule)); onReload()
                    }
                }
            }
            Text(
                stringResource(R.string.play_ready_gauge_hard_hint),
                fontFamily = GameSerif,
                color = GameTheme.InkMuted,
                style = MaterialTheme.typography.labelSmall,
                modifier = Modifier.align(Alignment.End),
            )
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    stringResource(R.string.settings_autoplay),
                    fontFamily = GameSerif,
                    color = GameTheme.InkMuted,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.weight(1f),
                )
                androidx.compose.material3.Switch(
                    checked = settings.autoplay,
                    onCheckedChange = {
                        onSettings(settings.copy(autoplay = it))
                        onReload()
                    },
                )
            }
            Text(
                stringResource(R.string.settings_autoplay_hint),
                fontFamily = GameSerif,
                color = GameTheme.InkMuted,
                style = MaterialTheme.typography.labelSmall,
                modifier = Modifier.align(Alignment.End),
            )
            // 画面震动 is the arcade's bigbang object effect switch (customize page 4). It is
            // renderer-only, so it applies at once and needs no reload.
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    stringResource(R.string.play_ready_screen_shake),
                    fontFamily = GameSerif,
                    color = GameTheme.InkMuted,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.weight(1f),
                )
                androidx.compose.material3.Switch(
                    checked = settings.bigbangShake,
                    onCheckedChange = { onSettings(settings.copy(bigbangShake = it)) },
                )
            }
            Text(
                stringResource(R.string.play_ready_screen_shake_hint),
                fontFamily = GameSerif,
                color = GameTheme.InkMuted,
                style = MaterialTheme.typography.labelSmall,
                modifier = Modifier.align(Alignment.End),
            )
        Box(Modifier.fillMaxWidth().padding(top = 4.dp), contentAlignment = Alignment.Center) {
            GameSkinButton(
                label = stringResource(R.string.play_ready_start),
                onClick = onPlay,
                base = uiBitmap("main_decide_bt_base"),
            )
        }
        Row(
            Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.Center,
        ) {
            androidx.compose.material3.Checkbox(
                checked = settings.skipReadyPanel,
                onCheckedChange = { onSettings(settings.copy(skipReadyPanel = it)) },
            )
            Text(
                stringResource(R.string.play_ready_start_directly),
                style = MaterialTheme.typography.bodySmall,
                color = GameTheme.InkMuted,
            )
        }
    }
}

/** HI-SPEED stepper button: tap steps ±0.1 (the arcade's granularity), long-press ±0.5. */
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
private fun HiSpeedButton(label: String, onStep: (coarse: Boolean) -> Unit) {
    Box(
        modifier = Modifier
            .goldFrame(8.dp)
            .combinedClickable(
                onClick = { onStep(false) },
                onLongClick = { onStep(true) },
            )
            .padding(horizontal = 14.dp, vertical = 6.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            fontFamily = GameSerif,
            color = GameTheme.GoldBright,
            style = MaterialTheme.typography.titleMedium,
        )
    }
}

/** Small round colour-select button in the spirit of the arcade's orb radio buttons. */
@Composable
private fun ColorOrb(label: String, color: Color, selected: Boolean, onClick: () -> Unit) {
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        modifier = Modifier.selectable(selected = selected, role = Role.RadioButton, onClick = onClick)
            .padding(horizontal = 8.dp),
    ) {
        Box(
            Modifier
                .width(34.dp)
                .height(34.dp)
                .background(
                    brush = androidx.compose.ui.graphics.Brush.radialGradient(
                        listOf(color.copy(alpha = 1f), color.copy(alpha = 0.55f)),
                    ),
                    shape = androidx.compose.foundation.shape.CircleShape,
                )
                .then(
                    if (selected) {
                        Modifier.border(
                            2.dp,
                            GameTheme.GoldBright,
                            androidx.compose.foundation.shape.CircleShape,
                        )
                    } else {
                        Modifier.border(
                            1.dp,
 Color(0x66FFFFFF),
                            androidx.compose.foundation.shape.CircleShape,
                        )
                    }
                ),
        )
        Text(
            label,
            style = MaterialTheme.typography.labelSmall,
            color = if (selected) GameTheme.GoldBright else GameTheme.InkMuted,
        )
    }
}

// ---- judgement text overlay ----

// The overlay uses the width-first playfield transform from rbviewer-core/layout.rs.
private const val PLAY_W = 768f
private const val PLAY_H = 1360f

@Composable
private fun JudgementLayer(
    frameState: State<Int>,
    flashesState: State<List<JudgementFlash>>,
    keepsState: State<List<KeepCaption>>,
    sizePercent: Int,
    posPercent: Int,
) {
    val flashes = flashesState.value
    val keeps = keepsState.value
    if (flashes.isEmpty() && keeps.isEmpty()) return
    // Persistent KEEP captions do not animate, so only active flashes read the clock.
    JudgementOverlay(
        flashes = flashes,
        keeps = keeps,
        sizePercent = sizePercent,
        posPercent = posPercent,
        frame = if (flashes.isEmpty()) 0 else frameState.value,
    )
}

/**
 * Draws the text fallback for grades missing from the imported animation pack, plus the
 * persistent KEEP captions of active holds. The native snapshot supplies the live slots.
 *
 * User-tuned geometry: captions sit inside the zone between the judgement line and the
 * judgement-point rings, centred at `posPercent` of the way from the line toward the ring line
 * (50 = equal margins, the default) and scaled by `sizePercent` of the hand-authored base size.
 */
@Composable
private fun JudgementOverlay(
    flashes: List<JudgementFlash>,
    keeps: List<KeepCaption>,
    sizePercent: Int,
    posPercent: Int,
    frame: Int,
) {
    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize()) {
        val w = constraints.maxWidth.toFloat()
        val h = constraints.maxHeight.toFloat()
        if (w <= 0f || h <= 0f) return@BoxWithConstraints
        // Must mirror the renderer's Fit::WidthFirst (crates/rbviewer-core/src/layout.rs):
        // width fills exactly; vertical slack centres (tall portrait surfaces) while an
        // overflowing field stays flush with the bottom. Any drift here makes captions float
        // away from the judgement line — e.g. stale bottom-flush math pushes them below it.
        val scale = w / PLAY_W
        val ox = 0f
        val panelH = PLAY_H * scale
        val oy = if (panelH <= h) (h - panelH) * 0.5f else h - panelH
        val density = androidx.compose.ui.platform.LocalDensity.current
        // Base 26 logical px: measured on device, 14 logical renders as ~15px of ink height
        // and reads tiny against the ~370px-tall caption zone (user feedback). The original's
        // captions are far chunkier. `logicalPx * scale` is already in PHYSICAL pixels —
        // feeding it to `.sp` would multiply by the display density a second time, which is
        // exactly why the earlier version ballooned on high-density phones. Convert physical
        // px → dp → sp instead.
        val captionPx = 26f * scale * sizePercent / 100f
        val captionSp = with(density) { captionPx.toDp().toSp() }
        val captionStyle = androidx.compose.ui.text.TextStyle(
            fontFamily = GameSerif,
            fontWeight = androidx.compose.ui.text.font.FontWeight.Bold,
            fontSize = captionSp,
            // CJK fonts pad ascent/descent far beyond the ink; without trimming, centring the
            // line box leaves the visible glyphs pressed against the zone bottom (same lesson
            // as the select-screen frame text, f25807f).
            lineHeight = captionSp,
            lineHeightStyle = androidx.compose.ui.text.style.LineHeightStyle(
                alignment = androidx.compose.ui.text.style.LineHeightStyle.Alignment.Center,
                trim = androidx.compose.ui.text.style.LineHeightStyle.Trim.Both,
            ),
            platformStyle = androidx.compose.ui.text.PlatformTextStyle(
                includeFontPadding = false,
            ),
            textAlign = TextAlign.Center,
        )
        val posFrac = posPercent / 100f

        @Composable
        fun caption(
            text: String,
            color: Color,
            alpha: Float,
            xLogical: Int,
            lineY: Int,
            auxY: Int,
        ) {
            val cx = ox + xLogical * scale
            // Centre of the zone slot; the box below is re-centred on it, so top and bottom
            // margins inside the zone are equal at posFrac 0.5 by construction.
            val zoneMid = lineY + (auxY - lineY) * posFrac
            val cy = oy + zoneMid * scale
            // Box height in physical px: 1.6× the caption size gives the trim enough slack
            // while staying inside the zone at posFrac 0.5 for any reasonable size setting.
            val boxHeight = captionPx * 1.6f
            Box(
                modifier = Modifier
                    .align(Alignment.TopStart)
                    .graphicsLayer {
                        translationX = cx - with(density) { 160.dp.toPx() } / 2f
                        translationY = cy - boxHeight / 2f
                    }
                    .width(160.dp)
                    .height(with(density) { boxHeight.toDp() }),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = text,
                    style = captionStyle,
                    color = color.copy(alpha = alpha),
                    maxLines = 1,
                    softWrap = false,
                )
            }
        }

        Box(Modifier.fillMaxSize()) {
            // KEEP captions persist for the whole successful-hold interval (user requirement);
            // duplicated slots collapse visually because the native side emits one per object.
            keeps.forEach { keep ->
                key("keep${keep.note}") {
                    caption(
                        text = "KEEP",
                        color = judgementColor("KEEP"),
                        alpha = 0.92f,
                        xLogical = keep.x,
                        lineY = keep.lineY,
                        auxY = keep.auxY,
                    )
                }
            }
            flashes.forEach { flash ->
                key(flash.key) {
                    val age = (frame - flash.frame).coerceIn(0, 29)
                    val progress = age / 30f
                    val alpha = when {
                        // gmparts/judge_miss reaches full opacity on the fifth displayed frame.
                        flash.grade == "MISS" -> (0.1f + age * 0.225f).coerceAtMost(1f)
                        progress < 0.15f -> progress / 0.15f
                        progress < 0.66f -> 1f
                        else -> (1f - progress) / 0.34f
                    }
                    caption(
                        text = flash.grade,
                        color = judgementColor(flash.grade),
                        alpha = alpha,
                        xLogical = flash.x,
                        lineY = flash.lineY,
                        auxY = flash.auxY,
                    )
                }
            }
        }
    }
}

private fun judgementColor(grade: String): Color = when (grade) {
    "JUST" -> GameTheme.GoldBright
    "GREAT" -> Color(0xFF7FE3C8)
    "GOOD" -> Color(0xFF8FA8D8)
    // Approximation: the arcade's KEEP reads yellow-green on video captures; tuned into the
    // parchment palette here.
    "KEEP" -> Color(0xFFB8E36B)
    "MISS" -> Color(0xFFE5B5FF)
 else -> Color(0xFFE35B5B)
}

/** Debug-mode overlay: exact chart time/frame for capture alignment, pause control, and a
 * snapshot dump button. The dump is the renderer-owner's own JSON (scene + diagnostics);
 * files land in `files/debug-dumps/` and are pulled with adb run-as or the device-files shell. */
@Composable
private fun DebugOverlay(
    phase: Phase,
    clockState: State<HudClock>,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var status by remember { mutableStateOf<UiText?>(null) }
    Column(
        modifier = modifier.padding(8.dp),
        horizontalAlignment = Alignment.End,
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        DebugClockText(clockState, phase)
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            OutlinedButton(
                onClick = {
                    if (phase == Phase.PLAYING) RbPlayer.nativePause() else RbPlayer.nativeResume()
                },
            ) { Text(if (phase == Phase.PLAYING) "⏸" else "▶", fontSize = 12.sp) }
            OutlinedButton(
                onClick = {
                    scope.launch {
                        status = UiText.Raw("…")
                        val result = withContext(Dispatchers.IO) {
                            runCatching {
                                val json = RbPlayer.nativeDebugJson()
                                if (json == null) {
                                    UiText.Res(R.string.debug_snapshot_unavailable)
                                } else {
                                    // Private dir: the app-specific external dir is unwritable on
                                    // HyperOS 3. Pull the file with `adb shell run-as` (debug builds).
                                    val dir = java.io.File(context.filesDir, "debug-dumps").apply { mkdirs() }
                                    val file = java.io.File(dir, "dump-${System.currentTimeMillis()}.json")
                                    file.writeText(json)
                                    UiText.Raw(file.name)
                                }
                            }.getOrElse {
                                UiText.Res(
                                    R.string.debug_dump_failed,
                                    listOf(UiText.Raw(it.message ?: it.javaClass.simpleName)),
                                )
                            }
                        }
                        status = result
                        Log.i(TAG, "debug dump: $result")
                    }
                },
            ) { Text(stringResource(R.string.debug_dump_button), fontSize = 12.sp) }
        }
        status?.let {
            Text(
                it.resolve(context),
                color = Color(0xFF80FF80),
                fontFamily = FontFamily.Monospace,
                fontSize = 10.sp,
            )
        }
    }
}

@Composable
private fun DebugClockText(clockState: State<HudClock>, phase: Phase) {
    val clock = clockState.value
    Text(
        "t=${formatHudTime(clock.timeMillis)} f=${clock.frame} $phase",
        color = Color(0xFF80FF80),
        fontFamily = FontFamily.Monospace,
        fontSize = 12.sp,
    )
}

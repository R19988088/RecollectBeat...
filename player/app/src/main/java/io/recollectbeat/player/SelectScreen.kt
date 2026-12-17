package io.recollectbeat.player

import android.content.Context
import android.graphics.BitmapFactory
import android.util.Log
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.StringRes
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyHorizontalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.basicMarquee
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.util.concurrent.CompletableFuture
import kotlin.math.roundToInt
import org.json.JSONArray
import org.json.JSONObject

private const val TAG = "RecollectBeat"

/** Candidate bitmap names in lookup order; duplicate fallback names are dropped. */
internal fun uiBitmapCandidates(name: String, fallbacks: List<String>): List<String> =
    (listOf(name) + fallbacks).distinct()

/** Device-local skin files for one bitmap name, in archive-texture then skin-ui order. */
internal fun uiBitmapSkinFiles(skinRoot: File, name: String, archive: String?): List<File> =
    listOfNotNull(
        archive?.let { File(skinRoot, "anim/textures/$it/$name.png") },
        File(skinRoot, "ui/$name.png"),
    )

/**
 * Loads the first available bitmap in priority order: for each candidate name, archive texture
 * file, skin ui file, then the bundled asset; a failed decode falls through to the next tier.
 */
internal fun <T> firstUiBitmap(
    candidates: List<String>,
    skinRoot: File,
    archive: String?,
    decodeFile: (File) -> T?,
    loadBundled: (String) -> T?,
): T? = candidates.firstNotNullOfOrNull { candidate ->
    uiBitmapSkinFiles(skinRoot, candidate, archive).firstNotNullOfOrNull { file ->
        if (!file.isFile) null else decodeFile(file)
    } ?: loadBundled(candidate)
}

/** Cache shared chrome across the visible cards, including imported bitmap bindings. */
private object UiBitmaps {
    private val cache = HashMap<String, ImageBitmap?>()
    var revision by mutableStateOf(0)
        private set

    /** Drops every cached chrome bitmap so a freshly imported skin is picked up. */
    fun clear() {
        cache.clear()
        revision++
    }

    /** Chrome lookup: archive texture, then skin ui, then bundled asset, per candidate name
     * (localized variant before the base asset). A missing or undecodable file falls through. */
    fun load(
        context: Context,
        name: String,
        archive: String?,
        fallbacks: List<String> = emptyList(),
    ): ImageBitmap? {
        val candidates = uiBitmapCandidates(name, fallbacks)
        return cache.getOrPut("${archive.orEmpty()}/${candidates.joinToString("/")}") {
            firstUiBitmap(
                candidates = candidates,
                skinRoot = skinDir(context),
                archive = archive,
                decodeFile = { file ->
                    runCatching { BitmapFactory.decodeFile(file.path)?.asImageBitmap() }.getOrNull()
                },
                loadBundled = { candidate -> loadBundled(context, candidate) },
            )
        }
    }

    private fun loadBundled(context: Context, name: String): ImageBitmap? =
        runCatching {
            context.assets.open("ui/$name.png").use { BitmapFactory.decodeStream(it) }
                ?.asImageBitmap()
        }.getOrNull()
}

@Composable
internal fun uiBitmap(
    name: String,
    archive: String? = null,
    fallbacks: List<String> = emptyList(),
): ImageBitmap? {
    val context = LocalContext.current
    return remember(name, archive, fallbacks, UiBitmaps.revision) {
        UiBitmaps.load(context, name, archive, fallbacks)
    }
}

/** Import pipeline state shared by the settings import page. Kept outside composition so a
 *  running import survives closing and reopening the dialog; `version` bumps on every
 *  completion and keys the inventory recount. */
private object ImportCenter {
    val running = mutableStateMapOf<String, Boolean>()
    val results = mutableStateMapOf<String, UiText>()
    var version by mutableIntStateOf(0)
        private set

    val scope = kotlinx.coroutines.CoroutineScope(kotlinx.coroutines.SupervisorJob() + Dispatchers.Main)

    /** Serial per key: a second pick for the same kind while one runs is dropped. */
    fun start(key: String, work: () -> UiText, onDone: (UiText) -> Unit = {}) {
        if (running[key] == true) return
        running[key] = true
        scope.launch {
            val text = withContext(Dispatchers.IO) {
                runCatching(work).getOrElse {
                    UiText.Res(
                        R.string.error_failed_reason,
                        listOf(UiText.Raw(it.message ?: it.javaClass.simpleName)),
                    )
                }
            }
            running[key] = false
            results[key] = text
            Log.i(TAG, "import $key: $text")
            version++
            onDone(text)
        }
    }
}

private data class Inventory(val songCount: Int, val skinCount: Int, val hitCount: Int)

/** Appends up to two error details to an import result with a localized suffix template. */
private fun importResult(base: UiText, errors: List<UiText>): UiText = when (errors.size) {
    0 -> base
    1 -> UiText.Res(R.string.import_result_with_error, listOf(base, errors[0]))
    else -> UiText.Res(R.string.import_result_with_errors, listOf(base, errors[0], errors[1]))
}

private fun languageLabel(language: AppLanguage, context: Context): String =
    context.getString(
        when (language) {
            AppLanguage.System -> R.string.language_system
            AppLanguage.ZhCn -> R.string.language_name_zh_cn
            AppLanguage.En -> R.string.language_name_en
            AppLanguage.Ja -> R.string.language_name_ja
        },
    )

private fun sortLabel(context: Context, mode: SongSortMode): String =
    mode.labelRes?.let { context.getString(it) } ?: "BPM"

/**
 * Owns one audition MediaPlayer at a time. It never releases a player while prepareAsync is
 * still in flight: NDK MediaCodec teardown can race a pending prepare on some devices. A
 * superseded selection waits for that prepare to finish before reusing the player, and
 * disposal defers release until then. `stopAndRelease` completes its returned future only
 * after the native player is released so play-screen SoundPool decoding cannot overlap it.
 */
private class PreviewPlayback(private val handler: android.os.Handler) {
    private data class Request(val path: String, val startMs: Int)

    private var player: android.media.MediaPlayer? = null
    private var preparing = false
    private var pending: Request? = null
    private var releaseWhenPrepared = false
    private val releaseWaiters = mutableListOf<CompletableFuture<Unit>>()

    private val stopRunnable = Runnable {
        val current = player ?: return@Runnable
        runCatching { if (current.isPlaying) current.pause() }
    }

    fun play(path: String?, startSeconds: Double) {
        handler.removeCallbacks(stopRunnable)
        val startMs = (startSeconds * 1000).toInt()
        pending = path?.let { Request(it, startMs) }
        releaseWhenPrepared = false
        val current = player
        when {
            current == null -> pending?.let(::begin)
            preparing -> Unit
            else -> {
                runCatching { current.reset() }
                pending?.let { begin(it) }
            }
        }
    }

    private fun begin(request: Request) {
        pending = request
        val current = player ?: runCatching { android.media.MediaPlayer() }.getOrNull() ?: return
        player = current
        preparing = true
        current.setOnPreparedListener { prepared ->
            if (player !== prepared) return@setOnPreparedListener
            preparing = false
            if (releaseWhenPrepared) {
                releaseWhenPrepared = false
                pending = null
                releaseNow()
                return@setOnPreparedListener
            }
            val next = pending
            pending = null
            if (next == null || next != request) {
                runCatching { prepared.reset() }
                next?.let(::begin)
                return@setOnPreparedListener
            }
            runCatching {
                if (request.startMs > 0) prepared.seekTo(request.startMs)
                prepared.start()
                handler.removeCallbacks(stopRunnable)
                handler.postDelayed(stopRunnable, 10_000)
            }
        }
        current.setOnErrorListener { failed, _, _ ->
            if (player === failed) {
                preparing = false
                releaseWhenPrepared = false
                pending = null
                releaseNow()
            }
            true
        }
        val started = runCatching {
            current.setDataSource(request.path)
            current.prepareAsync()
        }
        if (started.isFailure && player === current) {
            preparing = false
            releaseNow()
        }
    }

    fun stopAndRelease(): CompletableFuture<Unit> {
        handler.removeCallbacks(stopRunnable)
        pending = null
        val released = CompletableFuture<Unit>()
        if (preparing) {
            releaseWhenPrepared = true
            releaseWaiters += released
            return released
        }
        releaseWaiters += released
        releaseNow()
        return released
    }

    private fun releaseNow() {
        val current = player
        player = null
        if (current != null) {
            current.setOnPreparedListener(null)
            current.setOnErrorListener(null)
            runCatching { current.release() }
        }
        releaseWaiters.forEach { it.complete(Unit) }
        releaseWaiters.clear()
    }
}

/** Look up only the supplied poses. A skin can override any subset of a bundled flipbook. */
@Composable
internal fun uiFrameOverrides(archive: String, names: List<String>): List<ImageBitmap?> {
    val context = LocalContext.current
    return remember(context, archive, names, UiBitmaps.revision) {
        val skin = skinDir(context)
        val files = buildSet {
            File(skin, "anim/textures/$archive").list()?.let { addAll(it) }
            File(skin, "ui").list()?.let { addAll(it) }
        }
        names.map { name -> if ("$name.png" in files) UiBitmaps.load(context, name, archive) else null }
    }
}

/** Decodes a cover bitmap downsampled to ~256 px on the long edge. */
internal fun decodeCover(file: File): ImageBitmap? = runCatching {
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeFile(file.absolutePath, bounds)
    val longEdge = maxOf(bounds.outWidth, bounds.outHeight)
    var sample = 1
    while (longEdge / (sample * 2) >= 256) sample *= 2
    val opts = BitmapFactory.Options().apply { inSampleSize = sample }
    BitmapFactory.decodeFile(file.absolutePath, opts)?.asImageBitmap()
}.getOrNull()

/** Which art family a difficulty uses (WHITE HARD shares the purple HARD family). */
fun difficultyFamily(diff: String): String =
    if (diff == "b" || diff == "m" || diff == "h") diff else "wh"

/** Difficulty hues from the arcade screenshots: BASIC green, MEDIUM amber, HARD red, etc. */
private fun difficultyColor(diff: String): Color = when (diff) {
    "b" -> Color(0xFF4FC46A)
    "m" -> Color(0xFFE8A13A)
    "h" -> Color(0xFFE05244)
    "s" -> Color(0xFF4E9DF5)
    "w" -> Color(0xFFE8E9ED)
 else -> Color(0xFFE05244)
}


/** Digit tint for the purple WH glyph variant: white on blue, dark on silver. */
internal fun digitTint(diff: String): ColorFilter? = when (diff) {
    "s" -> ColorFilter.tint(Color.White, BlendMode.SrcIn)
    "w" -> ColorFilter.tint(Color(0xFF3A3440), BlendMode.SrcIn)
    else -> null
}

/** Banner tint for the purple WH banner variant so it follows the SPECIAL/WHITE HARD hue. */
internal fun bannerTint(diff: String): ColorFilter? = when (diff) {
    "s" -> ColorFilter.tint(difficultyColor("s"), BlendMode.SrcIn)
    "w" -> ColorFilter.tint(difficultyColor("w"), BlendMode.SrcIn)
    else -> null
}

/**
 * Compose-drawn difficulty orb. The bundled `*_dif_base_*` PNGs only cover green/amber/red/
 * purple, while the arcade palette also needs blue SPECIAL and silver WHITE HARD; drawing the
 * orb keeps every difficulty on the same gold-rimmed language.
 */
@Composable
internal fun DifficultyOrb(
    diff: String,
    active: Boolean,
    modifier: Modifier = Modifier,
    dimWhenInactive: Boolean = true,
) {
    val hue = difficultyColor(diff)
    val alpha = if (active || !dimWhenInactive) 1f else 0.45f
    Canvas(modifier.alpha(alpha)) {
        val center = Offset(size.width / 2f, size.height / 2f)
        val radius = size.minDimension / 2f
        if (active) {
            drawCircle(hue.copy(alpha = 0.18f), radius = radius, center = center)
            drawCircle(
                hue.copy(alpha = 0.38f),
                radius = radius * 0.96f,
                center = center,
                style = Stroke(width = radius * 0.08f),
            )
        }
        drawCircle(GameTheme.GoldDim, radius = radius * 0.98f, center = center)
        drawCircle(
            brush = Brush.radialGradient(
                colors = listOf(
                    Color.White.copy(alpha = 0.55f),
                    hue,
                    hue.copy(alpha = 0.72f),
 Color(0xFF201608),
                ),
                center = Offset(size.width * 0.36f, size.height * 0.30f),
                radius = radius * 1.5f,
            ),
            radius = radius * 0.86f,
            center = center,
        )
        drawCircle(
            GameTheme.GoldBright.copy(alpha = if (active) 1f else 0.6f),
            radius = radius * 0.86f,
            center = center,
            style = Stroke(width = radius * 0.065f),
        )
        drawCircle(
            Color.White.copy(alpha = if (active) 0.55f else 0.3f),
            radius = radius * 0.16f,
            center = Offset(size.width * 0.37f, size.height * 0.28f),
        )
    }
}

data class BrowsePick(val song: SongEntry, val diff: String)

/** Sort orders for the song grid; [SongSortMode.Level] uses the active browse difficulty. */
enum class SongSortMode(@StringRes val labelRes: Int?) {
    Title(R.string.select_sort_title),
    Artist(R.string.select_sort_artist),
    Level(R.string.select_sort_level),
    Record(R.string.select_sort_record),
    Bpm(null),
}

/** Record condition of the filter panel; [rank] applies only to [RankAtLeast]. */
enum class RecordKind(@StringRes val labelRes: Int) {
    Any(R.string.select_filter_record_any),
    Unplayed(R.string.select_filter_record_unplayed),
    Played(R.string.select_filter_record_played),
    RankAtLeast(R.string.select_filter_record_rank_at_least),
}

/** Rank labels by `nativeRankIndex` (rbsim `ResultRate::rank`). */
private val RANK_LABELS = listOf("C", "B", "A", "AA", "AAA", "AAA+", "S")

/**
 * Soft filter of the song grid: everything here is package/record data, no folder structure.
 * A single bound is a degenerate interval (that exact value); an empty pair is unbounded.
 * Unknown values (level, BPM, record) never satisfy a bound that is set.
 */
data class SongFilter(
    val levelMin: Int? = null,
    val levelMax: Int? = null,
    val bpmMin: Double? = null,
    val bpmMax: Double? = null,
    val tags: Set<String> = emptySet(),
    val artistQuery: String = "",
    val recordKind: RecordKind = RecordKind.Any,
    val recordRank: Int = 4,
) {
    /** How many conditions differ from the default; drives the 筛选 button badge. */
    fun activeCount(): Int =
        listOf(
            levelMin != null || levelMax != null,
            bpmMin != null || bpmMax != null,
            tags.isNotEmpty(),
            artistQuery.isNotBlank(),
            recordKind != RecordKind.Any,
        ).count { it }

    /** [rate] is the best achievement basis points at [diff], null when never played. */
    fun matches(song: SongEntry, diff: String, rate: Int?, rankIndex: (Int) -> Int): Boolean {
        if (levelMin != null || levelMax != null) {
            val level = song.levelAt(diff) ?: return false
            val lo = levelMin ?: levelMax!!
            val hi = levelMax ?: levelMin!!
            if (level < minOf(lo, hi) || level > maxOf(lo, hi)) return false
        }
        if (bpmMin != null || bpmMax != null) {
            val bpm = song.bpm ?: return false
            val lo = bpmMin ?: bpmMax!!
            val hi = bpmMax ?: bpmMin!!
            if (bpm < minOf(lo, hi) || bpm > maxOf(lo, hi)) return false
        }
        if (tags.isNotEmpty() && song.tags.none { it in tags }) return false
        if (artistQuery.isNotBlank() &&
            !song.artist.contains(artistQuery.trim(), ignoreCase = true)
        ) {
            return false
        }
        return when (recordKind) {
            RecordKind.Any -> true
            RecordKind.Unplayed -> rate == null
            RecordKind.Played -> rate != null
            RecordKind.RankAtLeast -> rate != null && rankIndex(rate) >= recordRank
        }
    }
}

/** Level at [diff], but only when the song actually carries a chart for that difficulty. */
private fun SongEntry.levelAt(diff: String): Int? =
    if (charts.containsKey(diff)) levels[diff] else null

/**
 * Title and artist sort ascending; level and record sort descending (matching the web viewer's
 * level sort, `library.mjs` `filtered()`), with unknown values last; BPM ascends.
 * [rates] maps package path to best-rate basis points at [diff] (absent = unplayed).
 */
private fun songComparator(
    sort: SongSortMode,
    diff: String,
    rates: Map<String, Int>,
): Comparator<SongEntry> {
    val byTitle = compareBy(String.CASE_INSENSITIVE_ORDER) { song: SongEntry -> song.title }
    return when (sort) {
        SongSortMode.Title -> byTitle
        SongSortMode.Artist ->
            compareBy(String.CASE_INSENSITIVE_ORDER) { song: SongEntry -> song.artist }.then(byTitle)

        SongSortMode.Level ->
            Comparator<SongEntry> { a, b ->
                val levelA = a.levelAt(diff)
                val levelB = b.levelAt(diff)
                when {
                    levelA == null && levelB == null -> 0
                    levelA == null -> 1
                    levelB == null -> -1
                    else -> levelB.compareTo(levelA)
                }
            }.then(byTitle)

        SongSortMode.Record ->
            Comparator<SongEntry> { a, b ->
                val rateA = rates[a.dir.absolutePath]
                val rateB = rates[b.dir.absolutePath]
                when {
                    rateA == null && rateB == null -> 0
                    rateA == null -> 1
                    rateB == null -> -1
                    else -> rateB.compareTo(rateA)
                }
            }.then(byTitle)

        SongSortMode.Bpm ->
            Comparator<SongEntry> { a, b ->
                val bpmA = a.bpm
                val bpmB = b.bpm
                when {
                    bpmA == null && bpmB == null -> 0
                    bpmA == null -> 1
                    bpmB == null -> -1
                    else -> bpmA.compareTo(bpmB)
                }
            }.then(byTitle)
    }
}

/** Geometry of the horizontal song grid mapped to the quick scrollbar. */
internal data class ScrollbarGeometry(
    val totalColumns: Int,
    val visibleColumns: Int,
    val firstColumn: Int,
) {
    val maxFirstColumn: Int get() = (totalColumns - visibleColumns).coerceAtLeast(0)
}

internal fun scrollbarGeometry(
    itemCount: Int,
    rows: Int,
    firstVisibleItemIndex: Int,
    visibleItemCount: Int,
): ScrollbarGeometry {
    val rowCount = rows.coerceAtLeast(1)
    val total = ((itemCount.coerceAtLeast(0) + rowCount - 1) / rowCount).coerceAtLeast(1)
    val visible = ((visibleItemCount.coerceAtLeast(0) + rowCount - 1) / rowCount).coerceIn(1, total)
    val maxFirst = (total - visible).coerceAtLeast(0)
    val first = (firstVisibleItemIndex.coerceAtLeast(0) / rowCount).coerceIn(0, maxFirst)
    return ScrollbarGeometry(total, visible, first)
}

/** Item index to hand to LazyGridState.scrollToItem for a pointer fraction across the track. */
internal fun scrollbarTargetIndex(
    geometry: ScrollbarGeometry,
    fraction: Float,
    rows: Int,
    itemCount: Int,
): Int {
    if (itemCount <= 0) return 0
    val first = if (geometry.maxFirstColumn == 0) {
        0
    } else {
        (fraction.coerceIn(0f, 1f) * geometry.maxFirstColumn).roundToInt()
    }
    return (first * rows.coerceAtLeast(1)).coerceAtMost(itemCount - 1)
}

/** A thumb along the bottom of the grid: press or drag anywhere to jump to that column. */
@Composable
private fun QuickScrollbar(
    gridState: LazyGridState,
    rows: Int,
    itemCount: Int,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    val scrollbarDescription = stringResource(R.string.select_quick_scrollbar)
    Canvas(
        modifier
            .height(24.dp)
            .pointerInput(gridState, rows, itemCount) {
                fun seek(x: Float) {
                    if (itemCount <= 0) return
                    val width = size.width
                    if (width <= 0) return
                    val visible = gridState.layoutInfo.visibleItemsInfo.size
                    val geometry = scrollbarGeometry(itemCount, rows, gridState.firstVisibleItemIndex, visible)
                    val target = scrollbarTargetIndex(geometry, x / width, rows, itemCount)
                    scope.launch { gridState.scrollToItem(target) }
                }
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    seek(down.position.x)
                    down.consume()
                    horizontalDrag(down.id) { change ->
                        seek(change.position.x)
                        change.consume()
                    }
                }
            }
            .semantics { contentDescription = scrollbarDescription }
    ) {
        if (itemCount <= 0) return@Canvas
        val visible = gridState.layoutInfo.visibleItemsInfo.size
        val geometry = scrollbarGeometry(itemCount, rows, gridState.firstVisibleItemIndex, visible)
        val width = size.width
        val trackHeight = 4.dp.toPx()
        val thumbHeight = 10.dp.toPx()
        val centerY = size.height / 2
        drawRoundRect(
            color = GameTheme.GoldDim.copy(alpha = 0.45f),
            topLeft = Offset(0f, centerY - trackHeight / 2),
            size = Size(width, trackHeight),
            cornerRadius = CornerRadius(trackHeight / 2),
        )
        val thumbWidth = maxOf(32.dp.toPx(), width * geometry.visibleColumns / geometry.totalColumns)
            .coerceAtMost(width)
        val fraction = if (geometry.maxFirstColumn == 0) 0f else geometry.firstColumn.toFloat() / geometry.maxFirstColumn
        val left = (width - thumbWidth) * fraction
        drawRoundRect(
            brush = Brush.horizontalGradient(
                listOf(GameTheme.Gold, GameTheme.GoldBright, GameTheme.Gold),
                startX = left,
                endX = left + thumbWidth,
            ),
            topLeft = Offset(left, centerY - thumbHeight / 2),
            size = Size(thumbWidth, thumbHeight),
            cornerRadius = CornerRadius(thumbHeight / 2),
        )
    }
}

/**
 * Browse state of the song select, held by the app root so it survives select→play→select
 * navigation (the select tree is disposed on the way out). The browse difficulty is not here:
 * it is a persisted setting ([PlayerSettings.currentDifficulty]).
 */
class SelectUiState {
    /** Current classification folder; null = the library root (folder cards + root songs). */
    var folder by mutableStateOf<String?>(null)
    /** Selected package by directory path (ids repeat across folders). */
    var browsePath by mutableStateOf<String?>(null)
    var query by mutableStateOf("")
    /** Whether the grid spans the whole library (the default) instead of the current folder. */
    var allLibrary by mutableStateOf(true)
    var sortMode by mutableStateOf(SongSortMode.Title)
    var filter by mutableStateOf(SongFilter())
}

/**
 * Song-select screen (A2): detail panel over a card grid. Layout proportions follow the arcade
 * structure documented in `.agents/workfile/main/analysis/web-select-layout.md` §6: card 322:152,
 * detail panel 752:270, H/WH share the third slot.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun SelectScreen(
    state: SelectUiState,
    settings: PlayerSettings,
    onSettings: (PlayerSettings) -> Unit,
    sfx: SfxPlayer?,
    onDecide: (SongEntry, String, CompletableFuture<Unit>) -> Unit,
) {
    val context = LocalContext.current
    val languageTag = LocalAppLocale.current
    val scope = rememberCoroutineScope()
    var library by remember { mutableStateOf<Library?>(null) }
    var showSettings by remember { mutableStateOf(false) }
    var showFilter by remember { mutableStateOf(false) }
    var moveError by remember { mutableStateOf<UiText?>(null) }
    // Long-press card menu: the song the menu is for, plus the dialogs it opens.
    var menuSong by remember { mutableStateOf<SongEntry?>(null) }
    var newFolderTarget by remember { mutableStateOf<SongEntry?>(null) }
    var scoresSong by remember { mutableStateOf<SongEntry?>(null) }
    var confirmClearSong by remember { mutableStateOf<SongEntry?>(null) }
    var recordsVersion by remember { mutableIntStateOf(0) }

    fun rescan() {
        scope.launch {
            library = withContext(Dispatchers.IO) {
                scanLibrary(songsDir(context))
            }
        }
    }

    androidx.compose.runtime.LaunchedEffect(Unit) { rescan() }

    val lib = library
    val all = lib?.allSongs.orEmpty()
    val browseSong = state.browsePath?.let { path -> all.firstOrNull { it.dir.absolutePath == path } }

    // Audition playback: selecting a song plays its recorded preview point (the arcade
    // cut offset) for up to ten seconds, or the head of the audio when no offset is
    // recorded. Each selection owns a fresh MediaPlayer so a late prepareAsync callback
    // can only touch the instance it belongs to.
    val previewHandler = androidx.compose.runtime.remember {
        android.os.Handler(android.os.Looper.getMainLooper())
    }
    val previewPlayback = androidx.compose.runtime.remember {
        PreviewPlayback(previewHandler)
    }
    androidx.compose.runtime.DisposableEffect(previewPlayback) {
        onDispose {
            previewPlayback.stopAndRelease()
        }
    }
    androidx.compose.runtime.LaunchedEffect(browseSong?.dir?.absolutePath) {
        val song = browseSong
        previewPlayback.play(song?.audioFile?.absolutePath, song?.previewStart ?: 0.0)
    }
    // One browse difficulty for the whole grid, persisted in settings: every card shows it.
    val activeDiff = settings.currentDifficulty
    // Folder of each package by path, for search-result badges outside their folder.
    val folderOf = remember(lib) {
        buildMap<String, String?> {
            lib?.rootSongs?.forEach { put(it.dir.absolutePath, null) }
            lib?.folders?.forEach { folder -> folder.songs.forEach { put(it.dir.absolutePath, folder.name) } }
        }
    }
    val scoped = when {
        state.allLibrary -> all
        state.folder == UNCLASSIFIED_FOLDER -> lib?.rootSongs.orEmpty()
        state.folder != null -> lib?.folders?.firstOrNull { it.name == state.folder }?.songs.orEmpty()
        else -> lib?.rootSongs.orEmpty()
    }
    val searched = if (state.query.isBlank()) {
        scoped
    } else {
        val needle = state.query.trim().lowercase()
        scoped.filter { song ->
            song.title.lowercase().contains(needle) ||
                song.artist.lowercase().contains(needle) ||
                song.tags.any { it.lowercase().contains(needle) } ||
                song.id.lowercase() == needle
        }
    }
    // Best-rate basis points per package at the browse difficulty, for the record sort and
    // filter. Rebuilt when the library or the difficulty changes; reads are in-memory prefs.
    val rates = remember(lib, activeDiff) {
        lib?.allSongs?.mapNotNull { song ->
            Records.bestRate(context, song.id, activeDiff)?.let { song.dir.absolutePath to it }
        }?.toMap().orEmpty()
    }
    val list = searched
        // Only songs carrying a chart at the browse difficulty are listed at all.
        .filter { activeDiff in it.charts }
        .filter { state.filter.matches(it, activeDiff, rates[it.dir.absolutePath]) { rate -> RbPlayer.nativeRankIndex(rate) } }
        .sortedWith(songComparator(state.sortMode, activeDiff, rates))
    // Folder cards matching a root-view search (the songs themselves come from `list`).
    val matchingFolders = if (state.folder == null && !state.allLibrary && state.query.isNotBlank()) {
        val needle = state.query.trim().lowercase()
        lib?.folders?.filter { it.name.lowercase().contains(needle) }.orEmpty()
    } else {
        emptyList()
    }

    //The detail panel's coefficient/level toggle is a browse-time display mode.
    var skillRateMode by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf(false) }
    // The main_base bitmap prints its own "BPM" label, so the slot carries the value only.
    // The scan already resolved each package's BPM (package field or chart head).
    val bpmText = browseSong?.bpm?.let { bpm ->
        if (bpm == bpm.toInt().toDouble()) bpm.toInt().toString()
        else String.format(java.util.Locale.ROOT, "%.1f", bpm)
    } ?: "—"

    fun cycleDifficulty() {
        val next = DIFFS[(DIFFS.indexOf(activeDiff) + 1) % DIFFS.size]
        onSettings(settings.copy(currentDifficulty = next))
    }

    fun moveSongTo(song: SongEntry, folder: String?) {
        scope.launch {
            val problem = withContext(Dispatchers.IO) {
                movePackage(songsDir(context), song, folder)
            }
            if (problem == null) {
                val parent = folder?.let { File(songsDir(context), it) } ?: songsDir(context)
                val newPath = File(parent, song.dir.name).absolutePath
                if (state.browsePath == song.dir.absolutePath) state.browsePath = newPath
                moveError = null
                sfx?.play("confirm")
            } else {
                moveError = problem
            }
            rescan()
        }
    }

    // Keep bottom-edge controls (the quick scrollbar) out of the immersive gesture area.
    Column(Modifier.fillMaxSize().padding(bottom = 48.dp)) {
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                "RecollectBeat",
                style = MaterialTheme.typography.titleLarge,
                fontFamily = GameSerif,
                fontStyle = androidx.compose.ui.text.font.FontStyle.Italic,
                color = GameTheme.GoldBright,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = { sfx?.play("open"); showSettings = true }) {
                Text(stringResource(R.string.select_open_settings), color = GameTheme.Gold, fontFamily = GameSerif)
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OutlinedTextField(
                value = state.query,
                onValueChange = { state.query = it },
                modifier = Modifier.weight(1f),
                singleLine = true,
                label = { Text(stringResource(R.string.select_search_label)) },
            )
            TextButton(
                onClick = {
                    state.allLibrary = !state.allLibrary
                    sfx?.play("cycle")
                },
            ) {
                Text(
                    stringResource(R.string.select_all_library),
                    color = if (state.allLibrary) GameTheme.GoldBright else GameTheme.InkMuted,
                    fontFamily = GameSerif,
                )
            }
            SelectMenuButton(
                value = sortLabel(context, state.sortMode),
                options = SongSortMode.entries.map { it to sortLabel(context, it) },
                selected = state.sortMode,
                onSelect = {
                    state.sortMode = it
                    sfx?.play("cycle")
                },
            )
            TextButton(onClick = {
                showFilter = true
                sfx?.play("open")
            }) {
                val count = state.filter.activeCount()
                Text(
                    if (count == 0) {
                        stringResource(R.string.select_filter_label)
                    } else {
                        stringResource(R.string.select_filter_label_count, count)
                    },
                    color = if (count == 0) GameTheme.Gold else GameTheme.GoldBright,
                    fontFamily = GameSerif,
                )
            }
        }
        // Browse difficulty for the whole grid: switching it here re-skins every card.
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 2.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            for (diff in DIFFS) {
                val selected = diff == activeDiff
                TextButton(
                    onClick = {
                        if (!selected) {
                            onSettings(settings.copy(currentDifficulty = diff))
                            sfx?.play("cycle")
                        }
                    },
                    contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 2.dp, vertical = 8.dp),
                    modifier = Modifier.weight(1f),
                ) {
                    Text(
                        DIFF_NAMES[diff] ?: diff,
                        color = if (selected) GameTheme.GoldBright else GameTheme.InkMuted,
                        fontFamily = GameSerif,
                        style = MaterialTheme.typography.labelSmall,
                        maxLines = 1,
                        softWrap = false,
                    )
                }
            }
        }
        if (state.folder != null && !state.allLibrary) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                TextButton(onClick = {
                    state.folder = null
                    sfx?.play("back")
                }) {
                    Text(stringResource(R.string.select_back_all), color = GameTheme.Gold, fontFamily = GameSerif)
                }
                val folderName = state.folder.orEmpty()
                val folderLabel = if (folderName == UNCLASSIFIED_FOLDER) {
                    stringResource(R.string.folder_unclassified)
                } else {
                    folderName
                }
                Text(
                    stringResource(R.string.select_folder_path, folderLabel),
                    color = GameTheme.InkMuted,
                    fontFamily = GameSerif,
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
        }
        OrnamentDivider(Modifier.padding(horizontal = 16.dp, vertical = 4.dp))

        when {
            library == null -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator()
            }
            lib != null && lib.songCount == 0 -> EmptyLibrary()
            else -> {
                if (state.folder == null && !state.allLibrary) {
                    val shownFolders = if (state.query.isNotBlank()) {
                        matchingFolders
                    } else {
                        lib?.folders.orEmpty()
                    }
                    val showRootChip = lib != null && lib.rootSongs.isNotEmpty()
                    if (shownFolders.isNotEmpty() || showRootChip) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .horizontalScroll(rememberScrollState())
                                .padding(horizontal = 12.dp, vertical = 2.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            if (showRootChip) {
                                FolderChip(
                                    name = UNCLASSIFIED_FOLDER,
                                    count = lib.rootSongs.size,
                                    selected = false,
                                ) {
                                    state.folder = UNCLASSIFIED_FOLDER
                                    sfx?.play("open")
                                }
                            }
                            shownFolders.forEach { folder ->
                                FolderChip(name = folder.name, count = folder.songs.size, selected = false) {
                                    state.folder = folder.name
                                    sfx?.play("open")
                                }
                            }
                        }
                    }
                }
                DetailPanel(
                    song = browseSong,
                    diff = browseSong?.takeIf { activeDiff in it.charts }?.let { activeDiff },
                    bpmText = bpmText,
                    skillRateMode = skillRateMode,
                    onToggleSkillRate = { sfx?.play("cycle"); skillRateMode = !skillRateMode },
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 12.dp)
                        .aspectRatio(752f / 270f),
                    onSelect = { key ->
                        sfx?.play("cycle")
                        onSettings(settings.copy(currentDifficulty = key))
                    },
                    onCycle = {
                        sfx?.play("cycle")
                        cycleDifficulty()
                    },
                    onDecide = {
                        val song = browseSong
                        if (song != null && activeDiff in song.charts) {
                            sfx?.play("decide")
                            onDecide(
                                song,
                                activeDiff,
                                previewPlayback.stopAndRelease(),
                            )
                        }
                    },
                )
                if (moveError != null) {
                    Text(
                        moveError!!.resolve(context),
                        color = GameTheme.InkMuted,
                        fontFamily = GameSerif,
                        style = MaterialTheme.typography.bodySmall,
                        modifier = Modifier.padding(horizontal = 16.dp),
                    )
                }
                if (list.isEmpty()) {
                    Box(
                        Modifier.fillMaxWidth().padding(vertical = 24.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            stringResource(R.string.select_no_matching_songs),
                            color = GameTheme.InkMuted,
                            fontFamily = GameSerif,
                        )
                    }
                }
                val gridState = androidx.compose.foundation.lazy.grid.rememberLazyGridState()
                BoxWithConstraints(Modifier.fillMaxWidth().weight(1f).padding(horizontal = 12.dp).clipToBounds()) {
                    val (columnPitch, rowPitch) = MenuMovies.cardPitch
                    // Width sets the card density exactly as before (720dp of usable width is
                    // the reference 3x248 layout); the row count adapts to the leftover height
                    // instead of being hardwired to 3. When even the minimum row count
                    // overflows, the cards squash vertically rather than crop.
                    val cardScale = maxWidth / 744f
                    val paddingY = cardScale * 8f
                    val scrollbarReserve = 24.dp
                    val freeH = (maxHeight - paddingY - scrollbarReserve).value.coerceAtLeast(0f)
                    val scale = cardScale.value
                    val idealRowH = scale * rowPitch
                    val rowGap = scale * (rowPitch - 152f)
                    val maxRows = maxOf(1, ((freeH + rowGap) / idealRowH).toInt().coerceAtLeast(1))
                    var rows = maxRows
                    var cardHf = scale * 152f
                    while (rows > 1 && rows * cardHf + (rows - 1) * rowGap > freeH) {
                        rows -= 1
                    }
                    if (rows * cardHf + (rows - 1) * rowGap > freeH) {
                        cardHf = maxOf((freeH - (rows - 1) * rowGap) / rows, 1f)
                    }
                    val width = cardScale * 322
                    val columnGap = cardScale * (columnPitch - 322f)
                    val density = androidx.compose.ui.platform.LocalDensity.current
                    val pitchPx = with(density) { (width.roundToPx() + columnGap.roundToPx()).coerceAtLeast(1).toFloat() }
                    val fling = remember(gridState, pitchPx) { CardColumnFling(gridState, pitchPx) }
                    val cardOrigin = remember { System.nanoTime() }
                    if (MenuMovies.cardMovies.any { it }) CardMovie(-1, false, cardOrigin, Modifier.requiredSize(1.dp))
                    CardSelectionFrame(gridState, browseSong?.dir?.absolutePath, cardOrigin)
                    LazyHorizontalGrid(
                        rows = GridCells.Fixed(rows),
                        state = gridState,
                        flingBehavior = fling,
                        contentPadding = androidx.compose.foundation.layout.PaddingValues(top = cardScale * 2, bottom = cardScale * 6),
                        modifier = Modifier.fillMaxWidth().height((rows * cardHf + (rows - 1) * rowGap).dp + paddingY),
                        horizontalArrangement = Arrangement.spacedBy(columnGap),
                        verticalArrangement = Arrangement.spacedBy(cardScale * (rowPitch - 152f)),
                    ) {
                        items(list, key = { it.dir.absolutePath }) { song ->
                            val selected = state.browsePath == song.dir.absolutePath
                            SongCard(
                                song = song,
                                selected = selected,
                                dual = settings.dualPlay,
                                cardOrigin = cardOrigin,
                                browseDiff = activeDiff,
                                skillMode = skillRateMode,
                                recordsVersion = recordsVersion,
                                folderName = if (state.allLibrary) folderOf[song.dir.absolutePath] else null,
                                onClick = {
                                    if (selected) {
                                        sfx?.play("cycle")
                                        cycleDifficulty()
                                    } else {
                                        sfx?.play("select")
                                        state.browsePath = song.dir.absolutePath
                                    }
                                },
                                onLongPress = {
                                    sfx?.play("open")
                                    menuSong = song
                                },
                                modifier = Modifier.width(width).height(cardHf.dp),
                            )
                        }
                    }
                    QuickScrollbar(
                        gridState = gridState,
                        rows = rows,
                        itemCount = list.size,
                        modifier = Modifier.align(Alignment.BottomCenter).fillMaxWidth(),
                    )
                }
            }
        }
    }

    newFolderTarget?.let { target ->
        var folderName by remember(target) { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { newFolderTarget = null },
            title = {
                ProvideLocalized(languageTag) {
                    Text(
                        stringResource(R.string.select_new_category_folder),
                        fontFamily = GameSerif,
                        color = GameTheme.GoldBright,
                    )
                }
            },
            text = {
                ProvideLocalized(languageTag) {
                    OutlinedTextField(
                        value = folderName,
                        onValueChange = { folderName = it },
                        singleLine = true,
                        label = { Text(stringResource(R.string.select_folder_name)) },
                        isError = folderName.isNotEmpty() && !isValidFolderName(folderName.trim()),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                ProvideLocalized(languageTag) {
                    TextButton(
                        enabled = isValidFolderName(folderName.trim()),
                        onClick = {
                            newFolderTarget = null
                            moveSongTo(target, folderName.trim())
                        },
                    ) {
                        Text(
                            stringResource(R.string.select_move),
                            color = GameTheme.GoldBright,
                            fontFamily = GameSerif,
                        )
                    }
                }
            },
            dismissButton = {
                ProvideLocalized(languageTag) {
                    TextButton(onClick = { newFolderTarget = null }) {
                        Text(
                            stringResource(R.string.common_cancel),
                            color = GameTheme.Gold,
                            fontFamily = GameSerif,
                        )
                    }
                }
            },
        )
    }

    menuSong?.let { song ->
        val currentFolder = folderOf[song.dir.absolutePath]
        AlertDialog(
            onDismissRequest = { menuSong = null },
            title = {
                ProvideLocalized(languageTag) {
                    Column {
                        Text(song.title, fontFamily = GameSerif, color = GameTheme.GoldBright)
                        if (song.artist.isNotBlank()) {
                            Text(
                                song.artist,
                                fontFamily = GameSerif,
                                color = GameTheme.InkMuted,
                                style = MaterialTheme.typography.bodySmall,
                            )
                        }
                    }
                }
            },
            text = {
                ProvideLocalized(languageTag) {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            stringResource(R.string.select_move_to),
                            color = GameTheme.InkMuted,
                            fontFamily = GameSerif,
                            style = MaterialTheme.typography.bodySmall,
                        )
                        Row(
                            Modifier.horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            FolderChip(
                                name = UNCLASSIFIED_FOLDER,
                                count = lib?.rootSongs?.size ?: 0,
                                selected = currentFolder == null,
                            ) {
                                menuSong = null
                                moveSongTo(song, null)
                            }
                            lib?.folders?.forEach { folder ->
                                FolderChip(
                                    name = folder.name,
                                    count = folder.songs.size,
                                    selected = currentFolder == folder.name,
                                ) {
                                    menuSong = null
                                    moveSongTo(song, folder.name)
                                }
                            }
                            FolderChip(
                                name = stringResource(R.string.select_new_ellipsis),
                                count = 0,
                                selected = false,
                            ) {
                                menuSong = null
                                newFolderTarget = song
                            }
                        }
                        Row(
                            Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            TextButton(
                                onClick = {
                                    menuSong = null
                                    scoresSong = song
                                    sfx?.play("open")
                                },
                                modifier = Modifier.weight(1f),
                            ) {
                                Text(
                                    stringResource(R.string.select_view_scores),
                                    color = GameTheme.Gold,
                                    fontFamily = GameSerif,
                                )
                            }
                            TextButton(
                                onClick = {
                                    menuSong = null
                                    confirmClearSong = song
                                    sfx?.play("open")
                                },
                                modifier = Modifier.weight(1f),
                            ) {
                                Text(
                                    stringResource(R.string.select_clear_scores),
                                    color = MaterialTheme.colorScheme.error,
                                    fontFamily = GameSerif,
                                )
                            }
                        }
                    }
                }
            },
            confirmButton = {},
            dismissButton = {
                ProvideLocalized(languageTag) {
                    TextButton(onClick = { menuSong = null }) {
                        Text(
                            stringResource(R.string.common_cancel),
                            color = GameTheme.Gold,
                            fontFamily = GameSerif,
                        )
                    }
                }
            },
        )
    }

    scoresSong?.let { song ->
        AlertDialog(
            onDismissRequest = { scoresSong = null },
            title = {
                ProvideLocalized(languageTag) {
                    Column {
                        Text(
                            stringResource(R.string.select_scores_title),
                            fontFamily = GameSerif,
                            color = GameTheme.GoldBright,
                        )
                        Text(
                            song.title,
                            fontFamily = GameSerif,
                            color = GameTheme.InkMuted,
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                }
            },
            text = {
                ProvideLocalized(languageTag) {
                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        song.availableDiffs.forEach { diff ->
                            val score = Records.bestScore(context, song.id, diff)
                            val rate = Records.bestRate(context, song.id, diff)
                            val combo = Records.bestCombo(context, song.id, diff)
                            val area = Records.bestJudgeArea(context, song.id, diff)
                            val rank = rate?.let { RbPlayer.nativeRankIndex(it) }
                                ?.let { RANK_LABELS.getOrNull(it) }
                            Row(
                                Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    DIFF_NAMES[diff] ?: diff,
                                    fontFamily = GameSerif,
                                    color = GameTheme.Gold,
                                    style = MaterialTheme.typography.bodyMedium,
                                    modifier = Modifier.weight(1f),
                                )
                                if (score == null && rate == null) {
                                    Text(
                                        stringResource(R.string.select_filter_record_unplayed),
                                        fontFamily = GameSerif,
                                        color = GameTheme.InkMuted,
                                        style = MaterialTheme.typography.bodySmall,
                                    )
                                } else {
                                    val comboText = combo?.let {
                                        pluralStringResource(R.plurals.select_score_combo, it, it)
                                    }
                                    val areaText = if (area != null && area != 100) {
                                        stringResource(R.string.select_score_judge_area, area)
                                    } else {
                                        null
                                    }
                                    val parts = listOfNotNull(
                                        score?.toString(),
                                        rate?.let {
                                            String.format(java.util.Locale.ROOT, "%.2f%%", it / 100.0)
                                        },
                                        rank,
                                        comboText,
                                        areaText,
                                    )
                                    Text(
                                        parts.joinToString(" · "),
                                        fontFamily = GameSerif,
                                        color = GameTheme.InkLight,
                                        style = MaterialTheme.typography.bodySmall,
                                    )
                                }
                            }
                        }
                    }
                }
            },
            confirmButton = {
                ProvideLocalized(languageTag) {
                    TextButton(onClick = { scoresSong = null }) {
                        Text(
                            stringResource(R.string.common_close),
                            color = GameTheme.GoldBright,
                            fontFamily = GameSerif,
                        )
                    }
                }
            },
        )
    }

    confirmClearSong?.let { song ->
        AlertDialog(
            onDismissRequest = { confirmClearSong = null },
            title = {
                ProvideLocalized(languageTag) {
                    Text(
                        stringResource(R.string.select_clear_scores),
                        fontFamily = GameSerif,
                        color = GameTheme.GoldBright,
                    )
                }
            },
            text = {
                ProvideLocalized(languageTag) {
                    Text(
                        stringResource(R.string.select_clear_scores_confirm, song.title),
                        fontFamily = GameSerif,
                        color = GameTheme.InkLight,
                    )
                }
            },
            confirmButton = {
                ProvideLocalized(languageTag) {
                    TextButton(onClick = {
                        Records.clearSong(context, song.id)
                        recordsVersion++
                        confirmClearSong = null
                        sfx?.play("confirm")
                        rescan()
                    }) {
                        Text(
                            stringResource(R.string.common_clear),
                            color = MaterialTheme.colorScheme.error,
                            fontFamily = GameSerif,
                        )
                    }
                }
            },
            dismissButton = {
                ProvideLocalized(languageTag) {
                    TextButton(onClick = { confirmClearSong = null }) {
                        Text(
                            stringResource(R.string.common_cancel),
                            color = GameTheme.Gold,
                            fontFamily = GameSerif,
                        )
                    }
                }
            },
        )
    }

    if (showFilter) {
        FilterDialog(
            initial = state.filter,
            songs = all,
            onConfirm = { filter ->
                state.filter = filter
                showFilter = false
                sfx?.play("close")
            },
            onDismiss = { showFilter = false },
        )
    }

    if (showSettings) {
        SettingsDialog(
            settings = settings,
            onChange = onSettings,
            onLibraryChanged = { rescan() },
            onDismiss = { sfx?.play("close"); showSettings = false },
        )
    }
}

/** Compact single-line gold-framed dropdown. */
@Composable
private fun <T> SelectMenuButton(
    value: String,
    options: List<Pair<T, String>>,
    selected: T,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    /** Runs on every option tap, selection or not — used for hit-sound previews. */
    onPreview: ((T) -> Unit)? = null,
) {
    var expanded by remember { mutableStateOf(false) }
    Box(modifier) {
        Row(
            Modifier
                .goldFrame(8.dp)
                .clickable { expanded = true }
                .padding(horizontal = 9.dp, vertical = 5.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                value,
                style = MaterialTheme.typography.labelMedium,
                fontFamily = GameSerif,
                color = GameTheme.GoldBright,
                maxLines = 1,
            )
            Text(
                "▾",
                style = MaterialTheme.typography.labelSmall,
                color = GameTheme.GoldDim,
                modifier = Modifier.padding(start = 2.dp),
            )
        }
        DropdownMenu(
            expanded = expanded,
            onDismissRequest = { expanded = false },
            containerColor = GameTheme.PanelDarkSolid,
            shape = RoundedCornerShape(8.dp),
            border = BorderStroke(1.dp, GameTheme.LineGold),
        ) {
            options.forEach { (option, optionLabel) ->
                DropdownMenuItem(
                    text = {
                        Text(
                            optionLabel,
                            fontFamily = GameSerif,
                            color = if (option == selected) GameTheme.GoldBright else GameTheme.InkLight,
                        )
                    },
                    onClick = {
                        expanded = false
                        onPreview?.invoke(option)
                        if (option != selected) onSelect(option)
                    },
                )
            }
        }
    }
}

@Composable
private fun SettingsDialog(
    settings: PlayerSettings,
    onChange: (PlayerSettings) -> Unit,
    onLibraryChanged: () -> Unit,
    onDismiss: () -> Unit,
) {
    val languageTag = LocalAppLocale.current
    // Original-style pagination (docs/ui-design.md section F): page 1 display, page 2 audio,
    // page 3 calibration/debug, page 4 import.
    var page by remember { mutableStateOf(1) }
    AlertDialog(
        onDismissRequest = onDismiss,
        confirmButton = {
            ProvideLocalized(languageTag) {
                TextButton(onClick = onDismiss) {
                    Text(
                        stringResource(R.string.common_close),
                        color = GameTheme.Gold,
                        fontFamily = GameSerif,
                    )
                }
            }
        },
        title = {
            ProvideLocalized(languageTag) {
                Text(
                    stringResource(R.string.settings_title),
                    fontFamily = GameSerif,
                    color = GameTheme.GoldBright,
                )
            }
        },
        containerColor = GameTheme.PanelDarkSolid,
        text = {
            ProvideLocalized(languageTag) {
            val context = LocalContext.current
            Column(
                Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    listOf(
                        1 to stringResource(R.string.settings_tab_display),
                        2 to stringResource(R.string.settings_tab_audio),
                        3 to stringResource(R.string.settings_tab_judgement),
                        4 to stringResource(R.string.settings_tab_import),
                    ).forEach { (index, label) ->
                        SettingChoice(
                            label = label,
                            selected = page == index,
                            onClick = { page = index },
                            modifier = Modifier.weight(1f),
                        )
                    }
                }

                if (page == 1) {
                SettingsGroup(stringResource(R.string.settings_tab_display))

                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_dual_play), Modifier.weight(1f))
                    Switch(
                        checked = settings.dualPlay,
                        onCheckedChange = { onChange(settings.copy(dualPlay = it)) },
                    )
                }
                SettingsHint(stringResource(R.string.settings_dual_play_hint))

                if (!settings.dualPlay) {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        SettingsLabel(stringResource(R.string.settings_play_color), Modifier.weight(1f))
                        SelectMenuButton(
                            value = context.getString(settings.playColor.labelRes),
                            options = PlayColor.entries.map { it to context.getString(it.labelRes) },
                            selected = settings.playColor,
                            onSelect = { onChange(settings.copy(playColor = it)) },
                        )
                    }
                    SettingsHint(stringResource(R.string.settings_play_color_hint))
                }

                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_show_opponent), Modifier.weight(1f))
                    Switch(
                        checked = settings.showOpponent,
                        onCheckedChange = { onChange(settings.copy(showOpponent = it)) },
                        enabled = !settings.dualPlay,
                    )
                }
                SettingsHint(
                    stringResource(
                        if (settings.dualPlay) {
                            R.string.settings_show_opponent_dual_hint
                        } else {
                            R.string.settings_show_opponent_hint
                        },
                    ),
                )

                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_autoplay), Modifier.weight(1f))
                    Switch(
                        checked = settings.autoplay,
                        onCheckedChange = { onChange(settings.copy(autoplay = it)) },
                    )
                }
                SettingsHint(stringResource(R.string.settings_autoplay_hint))

                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_skip_ready_panel), Modifier.weight(1f))
                    Switch(
                        checked = settings.skipReadyPanel,
                        onCheckedChange = { onChange(settings.copy(skipReadyPanel = it)) },
                    )
                }
                SettingsHint(stringResource(R.string.settings_skip_ready_panel_hint))

                SettingsLabel(
                    stringResource(
                        R.string.settings_hi_speed_value,
                        String.format(
                            java.util.Locale.ROOT,
                            "%.1f",
                            if (settings.dualPlay) 1.0f else settings.hiSpeed,
                        ),
                    ),
                )
                if (settings.dualPlay) {
                    SettingsHint(stringResource(R.string.settings_hi_speed_dual_hint))
                }
                // 0.1 granularity matches the original's ±0.1 fine tuning (user request);
                // the READY stepper keeps 0.5 as the long-press coarse step.
                Slider(
                    value = if (settings.dualPlay) 1.0f else settings.hiSpeed,
                    enabled = !settings.dualPlay,
                    onValueChange = { raw ->
                        // Round in integer tenths: /step*step float math drifts below the
                        // intended value and toInt() then truncates it a notch too low.
                        val stepped = (raw * 10).roundToInt() / 10f
                        onChange(
                            settings.copy(
                                hiSpeed = stepped.coerceIn(
                                    PlayerSettings.HI_SPEED_MIN,
                                    PlayerSettings.HI_SPEED_MAX,
                                ),
                            ),
                        )
                    },
                    valueRange = PlayerSettings.HI_SPEED_MIN..PlayerSettings.HI_SPEED_MAX,
                    steps = 29,
                )

                SettingsLabel(stringResource(R.string.settings_note_size_value, settings.noteSizeSteps))
                SettingsHint(stringResource(R.string.settings_note_size_hint))
                Slider(
                    value = settings.noteSizeSteps.toFloat(),
                    onValueChange = { raw ->
                        onChange(
                            settings.copy(
                                noteSizeSteps = raw.roundToInt().coerceIn(
                                    PlayerSettings.NOTE_SIZE_MIN,
                                    PlayerSettings.NOTE_SIZE_MAX,
                                ),
                            ),
                        )
                    },
                    valueRange =
                        PlayerSettings.NOTE_SIZE_MIN.toFloat()..PlayerSettings.NOTE_SIZE_MAX.toFloat(),
                    steps = 3,
                )
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    SettingsHint(stringResource(R.string.settings_note_size_min))
                    SettingsHint(stringResource(R.string.settings_note_size_max))
                }

                // Judgement captions: user request — they read oversized and low on phones,
                // so both size and zone position are tunable. Position is the fraction inside
                // the caption zone from the judgement line toward the ring line; 50 centres
                // the caption with equal margins.
                SettingsLabel(stringResource(R.string.settings_judge_text_size_value, settings.judgeTextSize))
                Slider(
                    value = settings.judgeTextSize.toFloat(),
                    onValueChange = { raw ->
                        onChange(
                            settings.copy(
                                judgeTextSize = raw.roundToInt().coerceIn(
                                    PlayerSettings.JUDGE_TEXT_SIZE_MIN,
                                    PlayerSettings.JUDGE_TEXT_SIZE_MAX,
                                ),
                            ),
                        )
                    },
                    valueRange =
                        PlayerSettings.JUDGE_TEXT_SIZE_MIN.toFloat()..PlayerSettings.JUDGE_TEXT_SIZE_MAX.toFloat(),
                    steps = 14,
                )
                SettingsLabel(stringResource(R.string.settings_judge_text_pos_value, settings.judgeTextPos))
                SettingsHint(stringResource(R.string.settings_judge_text_pos_hint))
                Slider(
                    value = settings.judgeTextPos.toFloat(),
                    onValueChange = { raw ->
                        onChange(
                            settings.copy(
                                judgeTextPos = raw.roundToInt().coerceIn(
                                    PlayerSettings.JUDGE_TEXT_POS_MIN,
                                    PlayerSettings.JUDGE_TEXT_POS_MAX,
                                ),
                            ),
                        )
                    },
                    valueRange =
                        PlayerSettings.JUDGE_TEXT_POS_MIN.toFloat()..PlayerSettings.JUDGE_TEXT_POS_MAX.toFloat(),
                    steps = 11,
                )

                // Judgement area: one factor scales every touch rectangle (width and height
                // together); timing windows are untouched. Applies to the next song loaded;
                // a run away from 100% is marked on the result screen and in the record.
                SettingsLabel(stringResource(R.string.settings_judge_area_value, settings.judgeAreaPercent))
                SettingsHint(stringResource(R.string.settings_judge_area_hint))
                Slider(
                    value = settings.judgeAreaPercent.toFloat(),
                    onValueChange = { raw ->
                        onChange(
                            settings.copy(
                                judgeAreaPercent = raw.roundToInt().coerceIn(
                                    PlayerSettings.JUDGE_AREA_MIN,
                                    PlayerSettings.JUDGE_AREA_MAX,
                                ),
                            ),
                        )
                    },
                    valueRange =
                        PlayerSettings.JUDGE_AREA_MIN.toFloat()..PlayerSettings.JUDGE_AREA_MAX.toFloat(),
                    steps = 19,
                )

                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_just_collection_marker), Modifier.weight(1f))
                    Switch(
                        checked = settings.justCollection,
                        onCheckedChange = { onChange(settings.copy(justCollection = it)) },
                    )
                }

                // Stage background/frame movies are imported skin animations, not bundled:
                // like the hit-sound picker, offer only the styles actually on the device.
                val backgroundStyles = remember { scanAnimStyles(context, "gmbg", 3) }
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_stage_background), Modifier.weight(1f))
                    val bgOptions = listOf(-1 to context.getString(R.string.settings_background_default)) +
                        backgroundStyles.map { it to context.getString(R.string.settings_style_number, it + 1) }
                    SelectMenuButton(
                        value = bgOptions.firstOrNull { it.first == settings.backgroundStyle }?.second
                            ?: context.getString(R.string.settings_background_default),
                        options = bgOptions,
                        selected = settings.backgroundStyle,
                        onSelect = { onChange(settings.copy(backgroundStyle = it)) },
                    )
                }
                if (backgroundStyles.isEmpty()) {
                    SettingsHint(stringResource(R.string.settings_stage_background_empty_hint))
                }

                val frameStyles = remember { scanAnimStyles(context, "gmframe", 6) }
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_stage_frame), Modifier.weight(1f))
                    val frameOptions = listOf(-1 to context.getString(R.string.settings_frame_none)) +
                        frameStyles.map { it to context.getString(R.string.settings_style_number, it + 1) }
                    SelectMenuButton(
                        value = frameOptions.firstOrNull { it.first == settings.frameStyle }?.second
                            ?: context.getString(R.string.settings_frame_none),
                        options = frameOptions,
                        selected = settings.frameStyle,
                        onSelect = { onChange(settings.copy(frameStyle = it)) },
                    )
                }
                if (frameStyles.isEmpty()) {
                    SettingsHint(stringResource(R.string.settings_stage_frame_empty_hint))
                }

                SettingsLabel(stringResource(R.string.settings_multi_fx))
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    SettingChoice(
                        label = stringResource(R.string.settings_multi_fx_standard),
                        selected = !settings.multiFxClassic,
                        onClick = { onChange(settings.copy(multiFxClassic = false)) },
                        modifier = Modifier.weight(1f),
                    )
                    SettingChoice(
                        label = stringResource(R.string.settings_multi_fx_classic),
                        selected = settings.multiFxClassic,
                        onClick = { onChange(settings.copy(multiFxClassic = true)) },
                        modifier = Modifier.weight(1f),
                    )
                }

                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_alternate_lower_hits), Modifier.weight(1f))
                    Switch(
                        checked = settings.alternateLowerHits,
                        onCheckedChange = { onChange(settings.copy(alternateLowerHits = it)) },
                    )
                }
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_alternate_upper_hits), Modifier.weight(1f))
                    Switch(
                        checked = settings.alternateUpperHits,
                        onCheckedChange = { onChange(settings.copy(alternateUpperHits = it)) },
                    )
                }

                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_lane_guide), Modifier.weight(1f))
                    Switch(
                        checked = settings.laneGuide,
                        onCheckedChange = { onChange(settings.copy(laneGuide = it)) },
                    )
                }
                SettingsHint(stringResource(R.string.settings_lane_guide_hint))

                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_judge_area_overlay), Modifier.weight(1f))
                    Switch(
                        checked = settings.judgeAreaOverlay,
                        onCheckedChange = { onChange(settings.copy(judgeAreaOverlay = it)) },
                    )
                }
                SettingsHint(stringResource(R.string.settings_judge_area_overlay_hint))

                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_sim_beam), Modifier.weight(1f))
                    Switch(
                        checked = settings.simBeam,
                        onCheckedChange = { onChange(settings.copy(simBeam = it)) },
                    )
                }
                SettingsHint(stringResource(R.string.settings_sim_beam_hint))
                if (settings.simBeam) {
                    Row(
                        Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        SettingsLabel(stringResource(R.string.settings_beam_color), Modifier.weight(1f))
                        listOf(
                            0xFFC833 to context.getString(R.string.settings_beam_gold),
                            0xFF4D9E to context.getString(R.string.settings_beam_pink),
                            0x53A8FF to context.getString(R.string.settings_beam_blue),
                            0xEEEEEE to context.getString(R.string.settings_beam_white),
                        ).forEach { (rgb, label) ->
                            SettingChoice(
                                label = label,
                                selected = settings.simBeamColor == rgb,
                                onClick = { onChange(settings.copy(simBeamColor = rgb)) },
                            )
                        }
                    }
                }
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_language), Modifier.weight(1f))
                    SelectMenuButton(
                        value = languageLabel(settings.language, context),
                        options = AppLanguage.entries.map { it to languageLabel(it, context) },
                        selected = settings.language,
                        onSelect = { onChange(settings.copy(language = it)) },
                    )
                }
                }

                if (page == 2) {
                SettingsGroup(stringResource(R.string.settings_tab_audio))

                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_hit_sound), Modifier.weight(1f))
                    Switch(
                        checked = settings.hitSfxEnabled,
                        onCheckedChange = { onChange(settings.copy(hitSfxEnabled = it)) },
                    )
                }
                SettingsLabel(stringResource(R.string.settings_volume_value, settings.hitSfxVolume))
                Slider(
                    value = settings.hitSfxVolume.toFloat(),
                    onValueChange = { raw ->
                        onChange(
                            settings.copy(
                                hitSfxVolume = raw.roundToInt().coerceIn(
                                    PlayerSettings.SFX_VOLUME_MIN,
                                    PlayerSettings.SFX_VOLUME_MAX,
                                ),
                            ),
                        )
                    },
                    valueRange =
                        PlayerSettings.SFX_VOLUME_MIN.toFloat()..PlayerSettings.SFX_VOLUME_MAX.toFloat(),
                    enabled = settings.hitSfxEnabled,
                )

                // Hit sound family picker: everything dropped under files/sfx/hit/ shows
                // by bare name (docs/assets.md); empty dir collapses to the synth default.
                val hitSounds = remember { scanHitSounds(context) }
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_hit_sound_set), Modifier.weight(1f))
                    val defaultHitSound = context.getString(R.string.settings_hit_sound_default)
                    SelectMenuButton(
                        value = settings.hitSound.ifEmpty { defaultHitSound },
                        options = listOf("" to defaultHitSound) + hitSounds.map { it to it },
                        selected = settings.hitSound,
                        onSelect = { onChange(settings.copy(hitSound = it)) },
                        // Tapping an option must sound it right away (user request), even when
                        // it is already the selected family.
                        onPreview = { HitSoundPreview.play(context, it) },
                    )
                }
                if (hitSounds.isEmpty()) {
                    SettingsHint(stringResource(R.string.settings_hit_sound_empty_hint))
                }

                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_correct_sound), Modifier.weight(1f))
                    Switch(
                        checked = settings.correctSfxEnabled,
                        onCheckedChange = { onChange(settings.copy(correctSfxEnabled = it)) },
                    )
                }
                SettingsLabel(stringResource(R.string.settings_volume_value, settings.correctSfxVolume))
                Slider(
                    value = settings.correctSfxVolume.toFloat(),
                    onValueChange = { raw ->
                        onChange(
                            settings.copy(
                                correctSfxVolume = raw.roundToInt().coerceIn(
                                    PlayerSettings.SFX_VOLUME_MIN,
                                    PlayerSettings.SFX_VOLUME_MAX,
                                ),
                            ),
                        )
                    },
                    valueRange =
                        PlayerSettings.SFX_VOLUME_MIN.toFloat()..PlayerSettings.SFX_VOLUME_MAX.toFloat(),
                    enabled = settings.correctSfxEnabled,
                )

                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_ui_sounds), Modifier.weight(1f))
                    Switch(
                        checked = settings.uiSounds,
                        onCheckedChange = { onChange(settings.copy(uiSounds = it)) },
                    )
                }

                }

                if (page == 3) {
                SettingsGroup(stringResource(R.string.settings_calibration_group))

                val offsetMin = PlayerSettings.AUDIO_OFFSET_MIN
                val offsetMax = PlayerSettings.AUDIO_OFFSET_MAX
                val decreaseOffset = stringResource(R.string.settings_audio_offset_decrease)
                val increaseOffset = stringResource(R.string.settings_audio_offset_increase)
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(
                        stringResource(R.string.settings_audio_offset_value, settings.audioOffsetMs),
                        Modifier.weight(1f),
                    )
                    TextButton(
                        onClick = {
                            onChange(
                                settings.copy(
                                    audioOffsetMs = (settings.audioOffsetMs - 1)
                                        .coerceIn(offsetMin, offsetMax),
                                ),
                            )
                        },
                        enabled = settings.audioOffsetMs > offsetMin,
                        modifier = Modifier.semantics { contentDescription = decreaseOffset },
                    ) {
                        Text("−1", color = GameTheme.Gold, fontFamily = GameSerif)
                    }
                    TextButton(
                        onClick = { onChange(settings.copy(audioOffsetMs = 0)) },
                    ) {
                        Text(
                            stringResource(R.string.settings_audio_offset_reset),
                            color = GameTheme.Gold,
                            fontFamily = GameSerif,
                        )
                    }
                    TextButton(
                        onClick = {
                            onChange(
                                settings.copy(
                                    audioOffsetMs = (settings.audioOffsetMs + 1)
                                        .coerceIn(offsetMin, offsetMax),
                                ),
                            )
                        },
                        enabled = settings.audioOffsetMs < offsetMax,
                        modifier = Modifier.semantics { contentDescription = increaseOffset },
                    ) {
                        Text("+1", color = GameTheme.Gold, fontFamily = GameSerif)
                    }
                }
                SettingsHint(stringResource(R.string.settings_audio_offset_hint))
                Slider(
                    value = settings.audioOffsetMs.toFloat(),
                    onValueChange = { raw ->
                        onChange(
                            settings.copy(
                                audioOffsetMs = raw.roundToInt().coerceIn(offsetMin, offsetMax),
                            ),
                        )
                    },
                    valueRange = offsetMin.toFloat()..offsetMax.toFloat(),
                    steps = 599,
                )

                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_show_timing), Modifier.weight(1f))
                    Switch(
                        checked = settings.showTiming,
                        onCheckedChange = { onChange(settings.copy(showTiming = it)) },
                    )
                }
                SettingsHint(stringResource(R.string.settings_show_timing_hint))

                SettingsGroup(stringResource(R.string.settings_debug_group))

                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.settings_debug_mode), Modifier.weight(1f))
                    Switch(
                        checked = settings.debugMode,
                        onCheckedChange = { onChange(settings.copy(debugMode = it)) },
                    )
                }
                SettingsHint(stringResource(R.string.settings_debug_mode_hint))
                }

                if (page == 4) {
                SettingsGroup(stringResource(R.string.settings_tab_import))

                val zipMime = arrayOf("application/zip", "application/octet-stream", "*/*")
                val rootFolderLabel = stringResource(R.string.folder_unclassified)

                var classifyKey by remember { mutableStateOf(ClassifyKey.Tags) }
                // Import destination, encoded as auto | root | folder:<name> | new.
                var targetChoice by remember { mutableStateOf("auto") }
                var newFolderName by remember { mutableStateOf("") }
                val existingFolders = androidx.compose.runtime.produceState(
                    initialValue = emptyList<String>(),
                    ImportCenter.version,
                ) {
                    value = withContext(Dispatchers.IO) {
                        scanLibrary(songsDir(context)).folders.map { it.name }
                    }
                }.value
                val importTarget: ImportTarget = when {
                    targetChoice == "root" -> ImportTarget.Root
                    targetChoice == "new" -> ImportTarget.Folder(newFolderName.trim())
                    targetChoice.startsWith("folder:") ->
                        ImportTarget.Folder(targetChoice.removePrefix("folder:"))
                    else -> ImportTarget.Auto(classifyKey)
                }
                val newFolderInvalid = targetChoice == "new" && !isValidFolderName(newFolderName.trim())

                Row(
                    Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    SettingsLabel(stringResource(R.string.import_classify_by), Modifier.weight(1f))
                    SelectMenuButton(
                        value = context.getString(classifyKey.labelRes),
                        options = ClassifyKey.entries.map { it to context.getString(it.labelRes) },
                        selected = classifyKey,
                        onSelect = { classifyKey = it },
                    )
                }
                Row(
                    Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    SettingsLabel(stringResource(R.string.import_target), Modifier.weight(1f))
                    val options = buildList<Pair<String, String>> {
                        add("auto" to context.getString(R.string.import_target_auto))
                        add("root" to rootFolderLabel)
                        existingFolders.forEach { add("folder:$it" to it) }
                        add("new" to context.getString(R.string.import_target_new_folder))
                    }
                    SelectMenuButton(
                        value = options.firstOrNull { it.first == targetChoice }?.second
                            ?: context.getString(R.string.import_target_auto),
                        options = options,
                        selected = targetChoice,
                        onSelect = { targetChoice = it },
                    )
                }
                if (targetChoice == "new") {
                    OutlinedTextField(
                        value = newFolderName,
                        onValueChange = { newFolderName = it },
                        singleLine = true,
                        label = { Text(stringResource(R.string.import_new_folder_name)) },
                        isError = newFolderInvalid,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    if (newFolderInvalid) {
                        SettingsHint(stringResource(R.string.import_new_folder_invalid, rootFolderLabel))
                    }
                }
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    SettingsLabel(stringResource(R.string.import_organize), Modifier.weight(1f))
                    if (ImportCenter.running["organize"] == true) {
                        CircularProgressIndicator(
                            Modifier.height(18.dp).width(18.dp),
                            strokeWidth = 2.dp,
                        )
                    } else {
                        TextButton(
                            enabled = !newFolderInvalid,
                            onClick = {
                                ImportCenter.start(
                                    "organize",
                                    work = {
                                        val r = organizeLibrary(songsDir(context), classifyKey)
                                        importResult(
                                            UiText.Res(
                                                R.string.import_organize_result,
                                                listOf(
                                                    UiText.Res(classifyKey.labelRes),
                                                    r.moved,
                                                    r.stayed,
                                                ),
                                            ),
                                            r.errors,
                                        )
                                    },
                                    onDone = { onLibraryChanged() },
                                )
                            },
                        ) {
                            Text(
                                stringResource(R.string.import_organize_button),
                                color = GameTheme.Gold,
                                fontFamily = GameSerif,
                            )
                        }
                    }
                }
                val organizeResult = ImportCenter.results["organize"]
                if (organizeResult != null) {
                    SettingsHint(organizeResult)
                } else {
                    SettingsHint(stringResource(R.string.import_organize_hint))
                }

                // Inventory recounts whenever an import finishes anywhere in this session.
                val inventory = androidx.compose.runtime.produceState<Inventory?>(
                    initialValue = null,
                    ImportCenter.version,
                ) {
                    value = withContext(Dispatchers.IO) {
                        val songCount = scanLibrary(songsDir(context)).songCount
                        val skinCount = skinDir(context).walk().count { it.isFile }
                        val hitRoot = File(sfxDir(context), "hit")
                        val hitCount = hitRoot.listFiles()?.size ?: 0
                        Inventory(songCount, skinCount, hitCount)
                    }
                }.value
                if (inventory == null) {
                    SettingsHint(stringResource(R.string.import_inventory_loading))
                } else {
                    Text(
                        stringResource(
                            R.string.import_inventory_stats,
                            inventory.songCount,
                            inventory.skinCount,
                            inventory.hitCount,
                        ),
                        style = MaterialTheme.typography.bodySmall,
                        color = GameTheme.InkMuted,
                    )
                }

                val treeImporter = rememberLauncherForActivityResult(
                    ActivityResultContracts.OpenDocumentTree(),
                ) { uri ->
                    if (uri != null) {
                        ImportCenter.start(
                            "songsDir",
                            work = {
                                val r = importTree(context, uri, songsDir(context), importTarget)
                                importResult(
                                    UiText.Res(
                                        R.string.import_result_songs,
                                        listOf(r.songs, r.files),
                                    ),
                                    r.errors,
                                )
                            },
                            onDone = { onLibraryChanged() },
                        )
                    }
                }
                val zipSongImporter = rememberLauncherForActivityResult(
                    ActivityResultContracts.OpenDocument(),
                ) { uri ->
                    if (uri != null) {
                        ImportCenter.start(
                            "songsZip",
                            work = {
                                val r = importZip(context, uri, songsDir(context), importTarget)
                                importResult(
                                    UiText.Res(
                                        R.string.import_result_songs,
                                        listOf(r.songs, r.files),
                                    ),
                                    r.errors,
                                )
                            },
                            onDone = { onLibraryChanged() },
                        )
                    }
                }
                val skinZipImporter = rememberLauncherForActivityResult(
                    ActivityResultContracts.OpenDocument(),
                ) { uri ->
                    if (uri != null) {
                        ImportCenter.start(
                            "skin",
                            work = {
                                val r = importSkinZip(context, uri, skinDir(context))
                                // Atlases live in native memory; reload so the skin applies
                                // without a restart, then drop the cached chrome bitmaps.
                                val log = installSkin(context)
                                Log.i(TAG, "skin reload: $log")
                                UiBitmaps.clear()
                                importResult(
                                    UiText.Plural(
                                        R.plurals.import_result_files,
                                        r.files,
                                        listOf(r.files),
                                    ),
                                    r.errors,
                                )
                            },
                        )
                    }
                }
                val sfxZipImporter = rememberLauncherForActivityResult(
                    ActivityResultContracts.OpenDocument(),
                ) { uri ->
                    if (uri != null) {
                        ImportCenter.start(
                            "sfx",
                            work = {
                                val r = importSfxZip(context, uri, sfxDir(context))
                                importResult(
                                    UiText.Plural(
                                        R.plurals.import_result_files,
                                        r.files,
                                        listOf(r.files),
                                    ),
                                    r.errors,
                                )
                            },
                        )
                    }
                }

                @Composable
                fun importRow(key: String, title: String, action: () -> Unit) {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        SettingsLabel(title, Modifier.weight(1f))
                        if (ImportCenter.running[key] == true) {
                            CircularProgressIndicator(
                                Modifier.height(18.dp).width(18.dp),
                                strokeWidth = 2.dp,
                            )
                        } else {
                            TextButton(onClick = action) {
                                Text(
                                    stringResource(R.string.import_button_select),
                                    color = GameTheme.Gold,
                                    fontFamily = GameSerif,
                                )
                            }
                        }
                    }
                    ImportCenter.results[key]?.let { SettingsHint(it) }
                }

                importRow("songsDir", stringResource(R.string.import_row_songs_dir)) {
                    if (!newFolderInvalid) treeImporter.launch(null)
                }
                importRow("songsZip", stringResource(R.string.import_row_songs_zip)) {
                    if (!newFolderInvalid) zipSongImporter.launch(zipMime)
                }
                importRow("skin", stringResource(R.string.import_row_skin)) {
                    skinZipImporter.launch(zipMime)
                }
                importRow("sfx", stringResource(R.string.import_row_sfx)) {
                    sfxZipImporter.launch(zipMime)
                }
                SettingsHint(stringResource(R.string.import_overwrite_hint))
                }
            }
            }
        },
    )
}

@Composable
private fun SettingsGroup(title: String) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        OrnamentDivider()
        Text(
            title,
            style = MaterialTheme.typography.titleSmall,
            fontFamily = GameSerif,
            color = GameTheme.GoldBright,
        )
    }
}

@Composable
private fun SettingsLabel(text: String, modifier: Modifier = Modifier) {
    Text(
        text,
        modifier = modifier,
        style = MaterialTheme.typography.bodyMedium,
        color = GameTheme.InkLight,
        fontFamily = GameSerif,
    )
}

@Composable
private fun SettingsHint(text: String) {
    Text(
        text,
        style = MaterialTheme.typography.bodySmall,
        color = GameTheme.InkMuted,
    )
}

@Composable
private fun SettingsHint(text: UiText) {
    SettingsHint(text.resolve(LocalContext.current))
}

@Composable
private fun SettingChoice(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier
            .clip(RoundedCornerShape(8.dp))
            .background(if (selected) GameTheme.GoldDim.copy(alpha = 0.45f) else GameTheme.PanelDark)
            .border(
                1.dp,
                if (selected) GameTheme.GoldBright else GameTheme.LineGold,
                RoundedCornerShape(8.dp),
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 9.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            style = MaterialTheme.typography.bodyMedium,
            color = if (selected) GameTheme.GoldBright else GameTheme.InkMuted,
            fontFamily = GameSerif,
        )
    }
}

/**
 * Soft-filter editor: everything is package/record data, independent of folders. Bounds are
 * typed as text; one bound alone means that exact value (a degenerate interval).
 */
@Composable
private fun FilterDialog(
    initial: SongFilter,
    songs: List<SongEntry>,
    onConfirm: (SongFilter) -> Unit,
    onDismiss: () -> Unit,
) {
    var levelMin by remember { mutableStateOf(initial.levelMin?.toString() ?: "") }
    var levelMax by remember { mutableStateOf(initial.levelMax?.toString() ?: "") }
    var bpmMin by remember { mutableStateOf(initial.bpmMin?.toString() ?: "") }
    var bpmMax by remember { mutableStateOf(initial.bpmMax?.toString() ?: "") }
    var tags by remember { mutableStateOf(initial.tags) }
    var artistQuery by remember { mutableStateOf(initial.artistQuery) }
    var recordKind by remember { mutableStateOf(initial.recordKind) }
    var recordRank by remember { mutableIntStateOf(initial.recordRank) }

    fun confirm() {
        fun intOf(text: String): Int? = text.trim().toIntOrNull()
        fun doubleOf(text: String): Double? = text.trim().toDoubleOrNull()?.takeIf { it.isFinite() }
        onConfirm(
            SongFilter(
                levelMin = intOf(levelMin),
                levelMax = intOf(levelMax),
                bpmMin = doubleOf(bpmMin),
                bpmMax = doubleOf(bpmMax),
                tags = tags,
                artistQuery = artistQuery,
                recordKind = recordKind,
                recordRank = recordRank,
            ),
        )
    }

    @Composable
    fun chipRow(labels: List<Pair<String, Boolean>>, onToggle: (Int) -> Unit) {
        labels.chunked(3).forEach { row ->
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                row.forEachIndexed { offset, (label, selected) ->
                    SettingChoice(
                        label = label,
                        selected = selected,
                        onClick = { onToggle(labels.indexOf(row[offset]) ) },
                        modifier = Modifier.weight(1f),
                    )
                }
                repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }

    val languageTag = LocalAppLocale.current
    AlertDialog(
        onDismissRequest = onDismiss,
        title = {
            ProvideLocalized(languageTag) {
                Text(
                    stringResource(R.string.select_filter_label),
                    fontFamily = GameSerif,
                    color = GameTheme.GoldBright,
                )
            }
        },
        text = {
            ProvideLocalized(languageTag) {
                val context = LocalContext.current
                Column(
                    Modifier
                        .fillMaxWidth()
                        .verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    SettingsLabel(stringResource(R.string.select_filter_level))
                    SettingsHint(stringResource(R.string.select_filter_bounds_hint))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedTextField(
                            value = levelMin,
                            onValueChange = { levelMin = it },
                            label = { Text(stringResource(R.string.select_filter_min)) },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                            modifier = Modifier.weight(1f),
                        )
                        OutlinedTextField(
                            value = levelMax,
                            onValueChange = { levelMax = it },
                            label = { Text(stringResource(R.string.select_filter_max)) },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                            modifier = Modifier.weight(1f),
                        )
                    }
                    SettingsLabel("BPM")
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedTextField(
                            value = bpmMin,
                            onValueChange = { bpmMin = it },
                            label = { Text(stringResource(R.string.select_filter_min)) },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                            modifier = Modifier.weight(1f),
                        )
                        OutlinedTextField(
                            value = bpmMax,
                            onValueChange = { bpmMax = it },
                            label = { Text(stringResource(R.string.select_filter_max)) },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                            modifier = Modifier.weight(1f),
                        )
                    }
                    SettingsLabel(stringResource(R.string.select_filter_score))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        RecordKind.entries.forEach { kind ->
                            SettingChoice(
                                label = context.getString(kind.labelRes),
                                selected = recordKind == kind,
                                onClick = { recordKind = kind },
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }
                    if (recordKind == RecordKind.RankAtLeast) {
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            RANK_LABELS.forEachIndexed { index, label ->
                                SettingChoice(
                                    label = label,
                                    selected = recordRank == index,
                                    onClick = { recordRank = index },
                                    modifier = Modifier.weight(1f),
                                )
                            }
                        }
                    }
                    // Tag options come from the library itself: whatever tags the packages
                    // carry is what can be picked; a library without tags shows no section.
                    val tagCounts = remember(songs) {
                        songs.flatMap { it.tags }.groupingBy { it }.eachCount()
                            .entries.sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
                    }
                    if (tagCounts.isNotEmpty()) {
                        SettingsLabel(stringResource(R.string.select_filter_tags))
                        SettingsHint(stringResource(R.string.select_filter_tags_hint))
                        val tagNames = tagCounts.map { it.key }
                        chipRow(
                            labels = tagCounts.map { (tag, count) ->
                                context.getString(R.string.select_filter_tag_chip, tag, count) to (tag in tags)
                            },
                        ) { index ->
                            val tag = tagNames[index]
                            tags = if (tag in tags) tags - tag else tags + tag
                        }
                    }
                    SettingsLabel(stringResource(R.string.select_filter_artist))
                    OutlinedTextField(
                        value = artistQuery,
                        onValueChange = { artistQuery = it },
                        singleLine = true,
                        placeholder = { Text(stringResource(R.string.select_filter_artist_any)) },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        },
        confirmButton = {
            ProvideLocalized(languageTag) {
                TextButton(onClick = ::confirm) {
                    Text(
                        stringResource(R.string.common_confirm),
                        color = GameTheme.GoldBright,
                        fontFamily = GameSerif,
                    )
                }
            }
        },
        dismissButton = {
            ProvideLocalized(languageTag) {
                Row {
                    TextButton(onClick = {
                        levelMin = ""
                        levelMax = ""
                        bpmMin = ""
                        bpmMax = ""
                        tags = emptySet()
                        artistQuery = ""
                        recordKind = RecordKind.Any
                    }) {
                        Text(
                            stringResource(R.string.select_filter_clear_all),
                            color = GameTheme.InkMuted,
                            fontFamily = GameSerif,
                        )
                    }
                    TextButton(onClick = onDismiss) {
                        Text(
                            stringResource(R.string.common_cancel),
                            color = GameTheme.Gold,
                            fontFamily = GameSerif,
                        )
                    }
                }
            }
        },
    )
}

/** One classification folder on the root view: name plus its package count. */
@Composable
private fun FolderChip(name: String, count: Int, selected: Boolean, onClick: () -> Unit) {
    val displayName = if (name == UNCLASSIFIED_FOLDER) {
        stringResource(R.string.folder_unclassified)
    } else {
        name
    }
    val label = pluralStringResource(R.plurals.select_folder_chip, count, count, displayName)
    Box(
        Modifier
            .border(1.dp, GameTheme.Gold, RoundedCornerShape(8.dp))
            .background(GameTheme.PanelDarkSolid, RoundedCornerShape(8.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            color = if (selected) GameTheme.GoldBright else GameTheme.Gold,
            fontFamily = GameSerif,
            style = MaterialTheme.typography.bodyMedium,
            maxLines = 1,
        )
    }
}

@Composable
private fun EmptyLibrary() {
    Column(
        Modifier.fillMaxSize().padding(32.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            stringResource(R.string.select_empty_library_title),
            style = MaterialTheme.typography.titleLarge,
            fontFamily = GameSerif,
            color = GameTheme.GoldBright,
        )
        OrnamentDivider(Modifier.padding(horizontal = 60.dp))
        Text(
            stringResource(R.string.select_empty_library_hint),
            style = MaterialTheme.typography.bodyMedium,
            color = GameTheme.InkMuted,
        )
    }
}

/** Detail panel: arcade `main_base` proportions (752:270) with slot-accurate absolute layout. */
@Composable
private fun DetailPanel(
    song: SongEntry?,
    diff: String?,
    bpmText: String,
    skillRateMode: Boolean = false,
    onToggleSkillRate: () -> Unit = {},
    modifier: Modifier = Modifier,
    onSelect: (String) -> Unit,
    onCycle: () -> Unit,
    onDecide: () -> Unit,
) {
    val base = uiBitmap("main_base")
    val decideBase = uiBitmap("main_decide_bt_base")
    BoxWithConstraints(modifier.clipToBounds()) {
        val w = maxWidth
        val h = maxHeight
        // Text is sized from the box, not from a fixed sp: the card keeps the bitmap aspect, so
        // a fixed size overflows the dashed frames on high-density phones (and looked tiny on
        // the 3K tablet). 9.8% of the card height is the frame height's comfortable fill.
        val titleSize = with(androidx.compose.ui.platform.LocalDensity.current) { (h * 0.062f).toSp() }
        val artistSize = with(androidx.compose.ui.platform.LocalDensity.current) { (h * 0.056f).toSp() }
        val bpmSize = with(androidx.compose.ui.platform.LocalDensity.current) { (h * 0.048f).toSp() }
        if (base != null) {
            Image(
                bitmap = base,
                contentDescription = null,
                modifier = Modifier.fillMaxSize(),
                contentScale = ContentScale.FillBounds,
            )
        }
        // Cover parchment measured on the original main_base (752x270): x 0.020-0.352,
        // y 0.044-0.963. The difficulty-colored jacket plate (main_mj_base, 218x218) centers
        // inside it (approximation: exact arcade inset unmeasured); the jacket leaves the
        // plate's dark rim visible, ~1.8% of the plate per side.
        val plateKey = when (diff) {
            "b" -> "main_mj_base_b"
            "m" -> "main_mj_base_m"
            "w" -> "main_mj_base_wh"
            else -> "main_mj_base_h" // h and the unmapped s both fall back to the red plate
        }
        Box(
            Modifier
                .offset(x = w * 0.0413f, y = h * 0.0996f)
                .width(w * 0.2899f)
                .height(h * 0.8074f),
            contentAlignment = Alignment.Center,
        ) {
            uiBitmap(plateKey)?.let {
                Image(
                    bitmap = it,
                    contentDescription = null,
                    modifier = Modifier.fillMaxSize(),
                    contentScale = ContentScale.FillBounds,
                )
            }
            val cover = remember(song?.coverFile) { song?.coverFile?.let(::decodeCover) }
            val jacketModifier = Modifier
                .fillMaxWidth(0.963f)
                .fillMaxHeight(0.963f)
            when {
                cover != null -> Image(
                    bitmap = cover,
                    contentDescription = null,
                    modifier = jacketModifier,
                    contentScale = ContentScale.Crop,
                )
                else -> uiBitmap("mj_none")?.let {
                    Image(
                        bitmap = it,
                        contentDescription = null,
                        modifier = jacketModifier,
                        contentScale = ContentScale.Fit,
                    )
                }
            }
        }
        // Slots measured on the original main_base (752x270): frame column x 0.352-0.658;
        // BPM y 0.093-0.170, MUSIC y 0.241-0.348, ARTIST y 0.419-0.526, DIFFICULTY y 0.596-0.904.
        // Both skins share this geometry (docs/assets.md).
        Box(
            Modifier
                .offset(x = w * 0.352f, y = h * 0.093f)
                .width(w * 0.292f)
                .height(h * 0.077f),
            contentAlignment = Alignment.CenterStart,
        ) {
            Text(
                bpmText,
                style = frameText(bpmSize),
                color = GameTheme.ArcadeInk,
                maxLines = 1,
                overflow = TextOverflow.Clip,
                // The bitmap prints "BPM |" at the frame's left; the value starts after it.
                modifier = Modifier.padding(start = 52.dp),
            )
        }
        Box(
            Modifier
                .offset(x = w * 0.352f, y = h * 0.241f)
                .width(w * 0.292f)
                .height(h * 0.107f),
            contentAlignment = Alignment.CenterStart,
        ) {
            Text(
                song?.title ?: "",
                style = frameText(titleSize),
                color = GameTheme.ArcadeInk,
                maxLines = 1,
                overflow = TextOverflow.Clip,
                modifier = Modifier
                    .padding(start = 6.dp)
                    .basicMarquee(),
            )
        }
        Box(
            Modifier
                .offset(x = w * 0.352f, y = h * 0.419f)
                .width(w * 0.292f)
                .height(h * 0.107f),
            contentAlignment = Alignment.CenterStart,
        ) {
            Text(
                song?.artist ?: "",
                style = frameText(artistSize),
                color = GameTheme.ArcadeInk,
                maxLines = 1,
                overflow = TextOverflow.Clip,
                modifier = Modifier
                    .padding(start = 6.dp)
                    .basicMarquee(),
            )
        }
        Box(Modifier.offset(x = w * 0.352f, y = h * 0.596f)
            .width(w * 0.296f).height(h * 0.36f)
            .clickable(enabled = song != null, onClick = onCycle))
        DifficultySlots(song, diff, w / 752, skillRateMode, onToggleSkillRate, onSelect)
        // DECIDE: right 2%, bottom 5%, width 28.5%, height 29.6%.
        Box(
            Modifier
                .align(Alignment.BottomEnd)
                .offset(x = -w * 0.02f, y = -h * 0.05f)
                .width(w * 0.285f)
                .height(h * 0.296f)
                .clickable(enabled = song != null && diff != null, onClick = onDecide),
            contentAlignment = Alignment.Center,
        ) {
            if (decideBase != null) {
                Image(
                    bitmap = decideBase,
                    contentDescription = null,
                    modifier = Modifier.fillMaxSize(),
                    contentScale = ContentScale.Fit,
                    alpha = if (song != null && diff != null) 1f else 0.4f,
                )
            }
            Text(
                stringResource(R.string.select_decide_start),
                style = MaterialTheme.typography.titleSmall,
                fontFamily = GameSerif,
                maxLines = 1,
                color = if (song != null && diff != null) {
                    MaterialTheme.colorScheme.onSurface
                } else {
                    MaterialTheme.colorScheme.onSurface.copy(alpha = 0.4f)
                },
            )
        }
    }
}

/** indexes the level glyphs from zero. */
@Composable
internal fun levelGlyph(diff: String, level: Int?, archive: String = "music"): ImageBitmap? =
    level?.takeIf { it in 1..16 }?.let {
        uiBitmap("main_difas_${difficultyFamily(diff)}_${"%02d".format(java.util.Locale.ROOT, it - 1)}", archive)
    }

/**, /. Coefficient digits bind `main_skillas_<a|b>_<family>_<digit>`
 * on the panel and `match_skillas_*` on the cards; the exported archives only carry the
 * placeholder glyphs, so a missing match texture falls back to the main one either way.
 * `a` is the wide single-digit sprite of main_difas, `b` the narrow pair digit. */
@Composable
internal fun skillGlyph(diff: String, wide: Char, digit: Int, archive: String = "music"): ImageBitmap? =
    digit.takeIf { it in 0..9 }?.let {
        val suffix = "${wide}_${difficultyFamily(diff)}_${"%02d".format(java.util.Locale.ROOT, it)}"
        uiBitmap("match_skillas_$suffix", "matching") ?: uiBitmap("main_skillas_$suffix", archive)
    }

/** Line style for text inside the bitmap frames: CJK fonts carry ascent/descent padding far
 * taller than the glyphs, so a frame-height box centers the padded line and the visible ink
 * slides to the bottom edge. Removing font padding and pinning the line height makes
 * CenterStart true vertical centering with equal margins above and below. */
private val frameLineStyle = androidx.compose.ui.text.style.LineHeightStyle(
    alignment = androidx.compose.ui.text.style.LineHeightStyle.Alignment.Center,
    trim = androidx.compose.ui.text.style.LineHeightStyle.Trim.Both,
)

private fun frameText(size: androidx.compose.ui.unit.TextUnit, weight: androidx.compose.ui.text.font.FontWeight? = null) =
    androidx.compose.ui.text.TextStyle(
        fontFamily = GameSerif,
        fontSize = size,
        lineHeight = size,
        fontWeight = weight,
        lineHeightStyle = frameLineStyle,
        platformStyle = androidx.compose.ui.text.PlatformTextStyle(includeFontPadding = false),
    )

/** Song card 322:152 with arcade slot percentages (analysis §6): cover/text/orb positions. */
@Composable
private fun SongCard(
    song: SongEntry,
    selected: Boolean,
    dual: Boolean,
    cardOrigin: Long,
    browseDiff: String?,
    skillMode: Boolean = false,
    /** Bumped when records are cleared so cached rank badges recompose. */
    recordsVersion: Int = 0,
    /** Folder the song lives in, shown as a badge when the grid spans folders. */
    folderName: String? = null,
    onClick: () -> Unit,
    onLongPress: () -> Unit = {},
    modifier: Modifier = Modifier,
) {
    val family = difficultyFamily(browseDiff ?: song.preferredDiff() ?: "b")
    val orbDiff = browseDiff ?: song.preferredDiff() ?: "b"
    val context = LocalContext.current
    val rank = remember(song.id, orbDiff, recordsVersion) {
        Records.bestRate(context, song.id, orbDiff)?.let(RbPlayer::nativeRankIndex)
    }
    // / : unlike the panel orbs the card digits do not roll — the toggle
    // instantly rebinds level glyphs to coefficient glyphs. A song without a valid
    // coefficient hides the digits exactly like a negative counter target.
    val coefficient = if (skillMode) song.skillCoefficients[orbDiff]?.coerceIn(1, 99) else null
    val singleDigit = when {
        skillMode -> if (coefficient != null && coefficient < 10) skillGlyph(orbDiff, 'a', coefficient) else null
        else -> levelGlyph(orbDiff, song.levels[orbDiff])
    }
    val tensDigit = if (skillMode && coefficient != null && coefficient >= 10) {
        skillGlyph(orbDiff, 'b', coefficient / 10 % 10)
    } else null
    val unitsDigit = if (skillMode && coefficient != null && coefficient >= 10) {
        skillGlyph(orbDiff, 'b', coefficient % 10)
    } else null
    var touches by remember { androidx.compose.runtime.mutableIntStateOf(0) }
    BoxWithConstraints(
        modifier
            .combinedClickable(interactionSource = null, indication = null, onClick = {
                touches++
                onClick()
            }, onLongClick = {
                touches++
                onLongPress()
            })
            .cardTouch(touches),
    ) {
        val w = maxWidth
        val h = maxHeight
        // Text is sized from the box, not from a fixed sp: the card keeps the bitmap aspect, so
        // a fixed size overflows the dashed frames on high-density phones (and looked tiny on
        // the 3K tablet). 9.8% of the card height is the frame height's comfortable fill.
        val titleSize = with(androidx.compose.ui.platform.LocalDensity.current) { (h * 0.118f).toSp() }
        val artistSize = with(androidx.compose.ui.platform.LocalDensity.current) { (h * 0.104f).toSp() }
        val bpmSize = with(androidx.compose.ui.platform.LocalDensity.current) { (h * 0.048f).toSp() }
        CardBase(song, orbDiff, family, dual, cardOrigin, w, h)
        if (folderName != null) {
            Text(
                folderName,
                color = GameTheme.GoldBright,
                fontFamily = GameSerif,
                style = MaterialTheme.typography.labelSmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(end = w * 0.03f, top = h * 0.04f)
                    .width(w * 0.4f),
            )
        }
        // Jacket inside the bitmap's red frame (measured x 5.1-43.5%, y 10.2-91.4%), inset
        // by the frame stroke so the art does not cover the border.
        Box(
            Modifier
                .offset(x = w * 0.062f, y = h * 0.12f)
                .width(w * 0.362f)
                .aspectRatio(1f),
        ) {
            val cover = remember(song.coverFile) { song.coverFile?.let(::decodeCover) }
            when {
                cover != null -> Image(
                    bitmap = cover,
                    contentDescription = song.title,
                    modifier = Modifier.fillMaxSize(),
                    contentScale = ContentScale.Crop,
                )
                else -> uiBitmap("mjs_none")?.let {
                    Image(
                        bitmap = it,
                        contentDescription = null,
                        modifier = Modifier.fillMaxSize(),
                        contentScale = ContentScale.Fit,
                    )
                }
            }
        }
        // Text inside the bitmap's dashed boxes, measured on card_base (644x304):
        // title x 45.5-92.1% y 15.5-27.0%, artist x same y 39.1-50.7%. The text centres
        // vertically in its box; before this it was drawn at arbitrary offsets and never sat
        // inside the frames. Serif face throughout — the arcade typesets everything in it.
        // Geometry contract: the self-drawn SVGs were aligned to the original textures
        // pixel-for-pixel (docs/assets.md), so these fractions fit either skin.
        Box(
            Modifier
                .offset(x = w * 0.444f, y = h * 0.158f)
                .width(w * 0.457f)
                .height(h * 0.125f),
            contentAlignment = Alignment.CenterStart,
        ) {
            Text(
                song.title,
                style = frameText(titleSize, androidx.compose.ui.text.font.FontWeight.Bold),
                maxLines = 1,
                overflow = TextOverflow.Clip,
                modifier = Modifier
                    .padding(horizontal = 6.dp)
                    .basicMarquee(),
            )
        }
        Box(
            Modifier
                .offset(x = w * 0.444f, y = h * 0.362f)
                .width(w * 0.457f)
                .height(h * 0.125f),
            contentAlignment = Alignment.CenterStart,
        ) {
            Text(
                song.artist,
                style = frameText(artistSize),
                maxLines = 1,
                overflow = TextOverflow.Clip,
                modifier = Modifier
                    .padding(horizontal = 6.dp)
                    .basicMarquee(),
            )
        }
        if (rank != null) {
            // the 322x152 card is centred at (170,90) in music/card.
            // The rank and base keep their template origins after load_bitmap.
            val backing = uiBitmap("match_card_rank_base", "matching")
            val grade = uiBitmap("match_card_rank_0$rank", "matching")
            if (backing != null) {
                Image(backing, null, Modifier
                    .offset(w * (143f / 322f), h * (78f / 152f))
                    .width(w * (backing.width / 322f)).height(h * (backing.height / 152f)),
                    contentScale = ContentScale.FillBounds)
            }
            val label = listOf("C", "B", "A", "AA", "AAA", "AAA+", "S")[rank]
            val slot = Modifier.offset(w * (179f / 322f), h * (81f / 152f))
            if (grade != null) {
                Image(grade, label, slot.width(w * (grade.width / 322f)).height(h * (grade.height / 152f)),
                    contentScale = ContentScale.FillBounds)
            } else {
                Box(slot.width(w * (38f / 322f)).height(h * (20f / 152f)),
                    contentAlignment = Alignment.Center) {
                    Text(label, style = frameText(titleSize, androidx.compose.ui.text.font.FontWeight.Bold),
                        maxLines = 1)
                }
            }
        }
        // Orb: right 9.3%, bottom 15%, width 13%, square; level digits inside.
        // Orb inside the bitmap's dashed square, measured at x 75.6-93.2%, y 59.2-90.8% —
        // inset a touch so the orb graphic does not overlap the dashes.
        Box(
            Modifier
                .offset(x = w * 0.748f, y = h * 0.59f)
                .width(w * 0.15f)
                .aspectRatio(1f),
            contentAlignment = Alignment.Center,
        ) {
            DifficultyOrb(
                diff = orbDiff,
                active = selected,
                modifier = Modifier.fillMaxSize(),
                dimWhenInactive = false,
            )
            // music/card keeps the 36x32 main_difas quad centred in the 52px orb base; the
            // two-digit coefficient pair shifts 9px left and 8px right of centre.
            if (singleDigit != null) {
                Image(
                    bitmap = singleDigit,
                    contentDescription = null,
                    modifier = Modifier.fillMaxHeight(32f / 52f).aspectRatio(36f / 32f),
                    contentScale = ContentScale.Fit,
                    colorFilter = digitTint(orbDiff),
                )
            }
            if (tensDigit != null && unitsDigit != null) {
                // Digit quads are 20x32 like the panel pair; inside the orb the tens glyph
                // centre sits 9/52 of the orb width left of centre, the units 8/52 right.
                BoxWithConstraints(Modifier.fillMaxSize()) {
                    val orbW = maxWidth
                    Image(
                        bitmap = tensDigit,
                        contentDescription = null,
                        modifier = Modifier
                            .align(Alignment.Center)
                            .offset(x = -orbW * (9f / 52f))
                            .fillMaxHeight(32f / 52f)
                            .aspectRatio(20f / 32f),
                        contentScale = ContentScale.Fit,
                    )
                    Image(
                        bitmap = unitsDigit,
                        contentDescription = null,
                        modifier = Modifier
                            .align(Alignment.Center)
                            .offset(x = orbW * (8f / 52f))
                            .fillMaxHeight(32f / 52f)
                            .aspectRatio(20f / 32f),
                        contentScale = ContentScale.Fit,
                    )
                }
            }
        }

    }
}

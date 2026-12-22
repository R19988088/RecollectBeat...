package io.recollectbeat.player

import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.nio.BufferUnderflowException
import java.nio.ByteBuffer
import java.nio.ByteOrder
import org.xml.sax.InputSource
import java.util.zip.ZipInputStream
import javax.xml.parsers.DocumentBuilderFactory
import java.io.StringReader

/** Raised when a `.rb` file cannot be turned into a playable song package. */
internal class RbFormatException(message: String) : Exception(message)

/**
 * A converted Reflec Beat plus `.rb` song: canonical package files keyed by their flat
 * file name inside the song directory (`song.json`, `notes_*.json`, `cover.png`, `audio.m4a`).
 */
internal data class RbPackageFiles(
    val id: String,
    val title: String,
    val artist: String,
    val files: LinkedHashMap<String, ByteArray>,
)

/**
 * Reader for Reflec Beat plus `.rb` song files.
 *
 * A `.rb` is a ZIP archive whose entries (`info`, `note_bas`, `note_med`, `note_har`, `bgm`,
 * `pre`, `artwork`, `artwork2x`, `title_*`, `artist_*`) are individually wrapped in the
 * [RbCipher] envelope. Some archives in the wild are repacked with plain entries; both are
 * accepted. `info` is an XML property list, `note_*` are RBFF binary charts, `bgm` is an
 * M4A/AAC audio file and the artwork entries are PNG images.
 *
 * [convert] produces the canonical community package (`song.json` + `notes_basic/medium/hard.json`
 * + `audio.m4a` + `cover.png`) so the rest of the app never has to know about `.rb`.
 */
internal object RbPackage {
    /** Canonical output names for the three `.rb` chart entries, keyed by difficulty slot. */
    private val CHART_ENTRIES = linkedMapOf(
        "b" to Pair("note_bas", "notes_basic.json"),
        "m" to Pair("note_med", "notes_medium.json"),
        "h" to Pair("note_har", "notes_hard.json"),
    )
    private const val RBFF_MAGIC = 0x46464252 // "RBFF" little-endian
    private const val FORMAT_TYPE_OLD = 14 // community chart format version for the pre-v20 data

    /**
     * ReflecBeat client lead: `.rb` charts are authored on a timeline that starts 1500 ms into
     * the `bgm` audio (the original client starts the audio 1.5 s before chart time 0, which is
     * also the RB editor's fixed `CLIENT_LEAD_MS`). The converter keeps RBFF times untouched and
     * records the offset as `song.json` `client_lead_ms`, which the native session applies when
     * it places the song under the chart clock.
     */
    const val CLIENT_LEAD_MS = 1500

    fun isRbFileName(name: String): Boolean = name.endsWith(".rb", ignoreCase = true)

    /** Whether a ZIP listing (entry names) is itself a single `.rb` archive. */
    fun looksLikeRbEntries(names: Collection<String>): Boolean {
        val flat = names.map { it.replace('\\', '/').substringAfterLast('/') }.toSet()
        return "info" in flat && ("note_bas" in flat || "note_med" in flat || "note_har" in flat)
    }

    /**
     * Converts the raw bytes of one `.rb` file into canonical package files.
     *
     * @param fallbackName song id/title fallback when `info` is missing or unreadable
     *                     (the `.rb` file name without extension).
     * @throws RbFormatException when the archive holds no readable chart.
     */
    fun convert(rbBytes: ByteArray, fallbackName: String): RbPackageFiles {
        val entries = readEntries(rbBytes)
        if (entries.isEmpty()) throw RbFormatException("empty .rb archive")
        val decoded = decodeEntries(entries)

        val info = decoded["info"]?.let { runCatching { parseInfoPlist(it) }.getOrNull() } ?: emptyMap()
        val id = info["ID"]?.takeIf { it.isNotBlank() } ?: fallbackName
        val title = info["MusicName"]?.takeIf { it.isNotBlank() } ?: id
        val artist = info["ArtistName"].orEmpty()

        val files = LinkedHashMap<String, ByteArray>()
        val charts = JSONObject()
        val levels = JSONObject()
        var firstBpm: Double? = null
        for ((slot, entriesForSlot) in CHART_ENTRIES) {
            val (entryName, fileName) = entriesForSlot
            val raw = decoded[entryName] ?: continue
            val chart = runCatching { parseRbff(raw) }.getOrNull() ?: continue
            if (chart.notes.isEmpty()) continue // placeholder header-only chart
            files[fileName] = chartToJson(chart).toString(2).toByteArray(Charsets.UTF_8)
            charts.put(slot, fileName)
            info[levelKey(slot)]?.let { level -> level.toIntOrNull()?.let { levels.put(slot, it) } }
            if (firstBpm == null) firstBpm = chart.bpm.toDouble()
        }
        if (files.isEmpty()) throw RbFormatException("no readable RBFF chart in .rb")

        decoded["bgm"]?.let { bgm ->
            when (audioExtension(bgm)) {
                "m4a" -> files["audio.m4a"] = bgm
                else -> {}
            }
        }
        val cover = decoded["artwork2x"] ?: decoded["artwork"]
        if (cover != null) {
            when (imageExtension(cover)) {
                "png" -> files["cover.png"] = cover
                "jpg" -> files["cover.jpg"] = cover
                else -> {}
            }
        }

        val manifest = JSONObject()
        manifest.put("format", 1)
        manifest.put("id", id)
        manifest.put("title", title)
        manifest.put("artist", artist)
        manifest.put("charts", charts)
        if (levels.length() > 0) manifest.put("levels", levels)
        firstBpm?.let { manifest.put("bpm", it) }
        manifest.put("audio", if (files.containsKey("audio.m4a")) "audio.m4a" else JSONObject.NULL)
        manifest.put("client_lead_ms", CLIENT_LEAD_MS)
        val coverName = when {
            files.containsKey("cover.png") -> "cover.png"
            files.containsKey("cover.jpg") -> "cover.jpg"
            else -> null
        }
        manifest.put("cover", coverName ?: JSONObject.NULL)
        files["song.json"] = manifest.toString(2).toByteArray(Charsets.UTF_8)

        return RbPackageFiles(id = id, title = title, artist = artist, files = files)
    }

    private fun levelKey(slot: String): String = when (slot) {
        "b" -> "Basic"
        "m" -> "Medium"
        else -> "Hard"
    }

    // ---- archive & cipher -------------------------------------------------------------------------

    /** Reads the flat entry map of a `.rb` ZIP; entry directory prefixes are dropped. */
    private fun readEntries(rbBytes: ByteArray): Map<String, ByteArray> {
        val entries = LinkedHashMap<String, ByteArray>()
        ZipInputStream(ByteArrayInputStream(rbBytes)).use { zip ->
            while (true) {
                val entry = zip.nextEntry ?: break
                if (entry.isDirectory) continue
                val name = entry.name.replace('\\', '/').substringAfterLast('/')
                if (name.isEmpty()) continue
                entries[name] = zip.readBytes()
            }
        }
        return entries
    }

    /**
     * Decrypts the wrapped entries with whichever key (K2, then K1) turns `note_bas` into a
     * readable RBFF chart; archives with plain entries keep their raw bytes. Every entry is
     * validated by its expected magic so a wrong key can never leak into the package.
     */
    private fun decodeEntries(entries: Map<String, ByteArray>): Map<String, ByteArray> {
        val probeName = entries.keys.firstOrNull { it.startsWith("note_") }
        val probe = probeName?.let { entries[it] }
        val cipher = if (probe != null) {
            listOf(RbCipher.keyK2, RbCipher.keyK1).firstOrNull { bf ->
                RbCipher.decryptEntry(probe, bf)?.let { startsWith(it, "RBFF") } == true
            }
        } else {
            val info = entries["info"]
            if (info != null) {
                listOf(RbCipher.keyK2, RbCipher.keyK1).firstOrNull { bf ->
                    RbCipher.decryptEntry(info, bf)?.let { looksLikeInfo(it) } == true
                }
            } else {
                null
            }
        }
        val decoded = LinkedHashMap<String, ByteArray>()
        for ((name, raw) in entries) {
            val byKey = cipher?.let { RbCipher.decryptEntry(raw, it) }
            val plain = if (looksValid(name, raw)) raw else null
            val chosen = when {
                plain != null -> plain
                byKey != null && looksValid(name, byKey) -> byKey
                else -> null
            }
            if (chosen != null) decoded[name] = chosen
        }
        return decoded
    }

    private fun startsWith(data: ByteArray, magic: String): Boolean {
        if (data.size < magic.length) return false
        for (i in magic.indices) {
            if (data[i].toInt() and 0xFF != magic[i].code) return false
        }
        return true
    }

    private fun looksLikeInfo(data: ByteArray): Boolean =
        startsWith(data, "<?xml") || startsWith(data, "bplist") || startsWith(data, "{")

    private fun looksValid(name: String, data: ByteArray): Boolean = when {
        name.startsWith("note_") -> startsWith(data, "RBFF")
        name == "info" -> looksLikeInfo(data)
        name == "bgm" || name.startsWith("bgm_") || name == "pre" -> audioExtension(data) != null
        name.startsWith("artwork") || name.startsWith("title_") || name.startsWith("artist_") ->
            imageExtension(data) != null
        else -> data.isNotEmpty()
    }

    private fun audioExtension(data: ByteArray): String? = when {
        data.size >= 8 && data[4].toInt() == 'f'.code && data[5].toInt() == 't'.code &&
            data[6].toInt() == 'y'.code && data[7].toInt() == 'p'.code -> "m4a"
        startsWith(data, "ID3") -> "mp3"
        startsWith(data, "OggS") -> "ogg"
        else -> null
    }

    private fun imageExtension(data: ByteArray): String? = when {
        data.size >= 4 && (data[0].toInt() and 0xFF) == 0x89 && data[1].toInt() == 0x50 &&
            data[2].toInt() == 0x4E && data[3].toInt() == 0x47 -> "png"
        data.size >= 3 && (data[0].toInt() and 0xFF) == 0xFF && (data[1].toInt() and 0xFF) == 0xD8 -> "jpg"
        else -> null
    }

    // ---- info.plist -------------------------------------------------------------------------------

    /**
     * Reads the scalar entries of the top-level `<dict>` of the XML property list shipped as
     * `info`. Nested containers (`Options`) are skipped; only string/integer values are read.
     */
    internal fun parseInfoPlist(data: ByteArray): Map<String, String> {
        val factory = DocumentBuilderFactory.newInstance()
        factory.isNamespaceAware = false
        factory.isExpandEntityReferences = false
        // Real plists carry a `<!DOCTYPE plist PUBLIC ...>` header, so the DOCTYPE itself must
        // stay allowed; instead the external DTD is never fetched (resolver returns an empty
        // document) and general/parameter entities are disabled.
        runCatching { factory.setFeature("http://apache.org/xml/features/nonvalidating/load-external-dtd", false) }
        runCatching { factory.setFeature("http://xml.org/sax/features/external-general-entities", false) }
        runCatching { factory.setFeature("http://xml.org/sax/features/external-parameter-entities", false) }
        val builder = factory.newDocumentBuilder()
        builder.setEntityResolver { _, _ -> InputSource(StringReader("")) }
        val document = builder.parse(ByteArrayInputStream(data))
        val plist = document.getElementsByTagName("plist").item(0) ?: return emptyMap()
        var dict: org.w3c.dom.Node? = plist.firstChild
        while (dict != null && dict.nodeName != "dict") dict = dict.nextSibling
        if (dict == null) return emptyMap()
        // Walk the top-level <dict> children: alternating <key> and scalar value elements.
        val result = LinkedHashMap<String, String>()
        var child = dict.firstChild
        var key: String? = null
        while (child != null) {
            when (child.nodeName) {
                "key" -> key = child.textContent
                "#text", "#comment" -> {}
                "string", "integer", "real" -> {
                    val name = key
                    if (name != null) result[name] = child.textContent.trim()
                    key = null
                }
                else -> key = null // nested containers / booleans are not read
            }
            child = child.nextSibling
        }
        return result
    }

    // ---- RBFF -------------------------------------------------------------------------------------

    internal data class RbNote(
        val startTime: Int,
        val flyTime: Int,
        val number: Int,
        val fromNote: Int,
        val reflect: IntArray,
        val sameTimeReflects: Int,
        val color: Int,
        val isTop: Int,
        val type: Int,
        val longTime: Int,
        val position: Int,
        val flags: Int,
        val chainLast: Int,
        val chainNext: Int,
        val chainId: Int,
        val chainDelta: Int,
    )

    internal data class RbBpm(val time: Int, val bpm: Float)

    internal data class RbChartData(
        val version: Int,
        val bpm: Float,
        val length: Int,
        val notes: List<RbNote>,
        val bpms: List<RbBpm>,
    )

    /**
     * Parses an RBFF binary chart. Versions 6/7 use the legacy fixed 32-byte header and
     * 40-byte note records (no lane or length; converted as plain taps); versions 8–19 use the
     * variable-length record layout (`note_bas/med/har` of every RB plus `.rb` is 11, 13 or 14).
     */
    internal fun parseRbff(bytes: ByteArray): RbChartData {
        if (bytes.size < 8 || !startsWith(bytes, "RBFF")) throw RbFormatException("not an RBFF chart")
        val bb = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
        val version = bb.getInt(4)
        try {
            return when (version) {
                in 6..7 -> parseRbffLegacy(bb, bytes, version)
                20 -> throw RbFormatException("RBFF version 20 is not a .rb chart")
                in 8..19 -> parseRbffModern(bb, version)
                else -> throw RbFormatException("unsupported RBFF version $version")
            }
        } catch (e: IndexOutOfBoundsException) {
            throw RbFormatException("truncated RBFF chart")
        } catch (e: BufferUnderflowException) {
            throw RbFormatException("truncated RBFF chart")
        }
    }

    private fun parseRbffModern(bb: ByteBuffer, version: Int): RbChartData {
        if (bb.limit() < 44) throw RbFormatException("truncated RBFF chart")
        val bpm = bb.getFloat(16)
        val length = bb.getInt(20)
        val noteCount = bb.getShort(28).toInt() and 0xFFFF
        val bpmCount = bb.getShort(30).toInt() and 0xFFFF
        val slideCount = bb.getInt(36)
        bb.position(44)
        val notes = ArrayList<RbNote>(noteCount)
        repeat(noteCount) {
            val startTime = bb.int
            val flyTime = bb.int
            val number = bb.u16
            val fromNote = bb.u16
            val reflectCount = bb.u16
            if (reflectCount > 64) throw RbFormatException("bad reflect count $reflectCount")
            val reflect = IntArray(reflectCount) { bb.u16 }
            val sameTimeReflects = bb.u8
            val color = bb.u8
            val isTop = bb.u8
            val type = bb.u8
            val longTime = bb.u16
            val position = bb.u16
            bb.u16 // vo flag
            bb.skip(2)
            val flags = bb.int
            bb.skip(1)
            bb.skip(7)
            var chainLast = -1
            var chainNext = -1
            var chainId = 0
            var chainDelta = 0
            if (flags and 0x08 != 0) {
                chainLast = bb.u16
                chainNext = bb.u16
                chainId = bb.u8
                bb.skip(1)
                chainDelta = bb.u16
                bb.skip(4)
            }
            notes += RbNote(
                startTime = startTime,
                flyTime = flyTime,
                number = number,
                fromNote = fromNote,
                reflect = reflect,
                sameTimeReflects = sameTimeReflects,
                color = color,
                isTop = isTop,
                type = type,
                longTime = longTime,
                position = position,
                flags = flags,
                chainLast = chainLast,
                chainNext = chainNext,
                chainId = chainId,
                chainDelta = chainDelta,
            )
        }
        val bpms = ArrayList<RbBpm>(bpmCount)
        repeat(bpmCount) {
            val base = bb.position()
            if (base + 36 > bb.limit()) throw RbFormatException("truncated RBFF chart")
            val time = bb.getInt(base + 4)
            val value = bb.getFloat(base + 16)
            bb.position(base + 36)
            bpms += RbBpm(time, value)
        }
        val slideBytes = slideCount.toLong() * 16L
        if (slideCount < 0 || bb.position() + slideBytes > bb.limit()) {
            throw RbFormatException("truncated RBFF chart")
        }
        return RbChartData(version = version, bpm = bpm, length = length, notes = notes, bpms = bpms)
    }

    /** Legacy (RB 1.x) layout: 32-byte header, fixed 40-byte records, no lane/length fields. */
    private fun parseRbffLegacy(bb: ByteBuffer, bytes: ByteArray, version: Int): RbChartData {
        if (bytes.size < 32) throw RbFormatException("truncated RBFF chart")
        val bpm = bb.getFloat(16)
        val noteCount = bb.getInt(20)
        val length = bb.getInt(24)
        if (noteCount < 0 || 32L + noteCount.toLong() * 40L > bytes.size) {
            throw RbFormatException("truncated RBFF chart")
        }
        val notes = ArrayList<RbNote>(noteCount)
        repeat(noteCount) { i ->
            val off = 32 + i * 40
            val startTime = bb.getInt(off)
            val flyTime = bb.getInt(off + 4)
            val number = bb.u16At(off + 8)
            val linkStart = bb.u16At(off + 10)
            val pointCount = bb.get(off + 13).toInt() and 0xFF
            val reflect = ArrayList<Int>(8)
            for (r in 0 until minOf(8, pointCount)) {
                val v = bb.u16At(off + 14 + 2 * r)
                if (v == 0xFFFF) break
                reflect += v
            }
            val side = bb.get(off + 30).toInt() and 0xFF
            val fromNote = if (linkStart != 0xFFFF && linkStart != number && linkStart < i) linkStart else 0xFFFF
            notes += RbNote(
                startTime = startTime,
                flyTime = flyTime,
                number = number,
                fromNote = fromNote,
                reflect = reflect.toIntArray(),
                sameTimeReflects = 0,
                color = side and 1,
                isTop = 0,
                type = 0,
                longTime = 0,
                position = 0xFFFF,
                flags = if (fromNote == 0xFFFF) 0x10 else 0,
                chainLast = -1,
                chainNext = -1,
                chainId = 0,
                chainDelta = 0,
            )
        }
        return RbChartData(version = version, bpm = bpm, length = length, notes = notes, bpms = emptyList())
    }

    private val ByteBuffer.int: Int get() = getInt()
    private val ByteBuffer.u16: Int get() = getShort().toInt() and 0xFFFF
    private val ByteBuffer.u8: Int get() = get().toInt() and 0xFF
    private fun ByteBuffer.skip(n: Int) {
        if (position() + n > limit()) throw BufferUnderflowException()
        position(position() + n)
    }
    private fun ByteBuffer.u16At(offset: Int): Int = getShort(offset).toInt() and 0xFFFF

    // ---- RBFF → community chart JSON ----------------------------------------------------------------

    /**
     * Converts a parsed RBFF chart into the community chart JSON read by `rbchart`/the game.
     * `type` 2 (RB plus slide object) becomes community kind 3 (slide, the wide object);
     * `position` values outside lanes 0–6 (0xFFFF random, 0xFFFD sentinel) become -1; chain
     * links that would violate the loader's ordering rules are dropped to -1.
     */
    internal fun chartToJson(chart: RbChartData): JSONObject {
        val n = chart.notes.size
        val notes = JSONArray()
        var generated = 0
        for (i in 0 until n) {
            val note = chart.notes[i]
            val kind = when (note.type) {
                0 -> 0
                1 -> if (note.longTime > 0) 1 else 0
                2 -> 3
                else -> throw RbFormatException("unknown RBFF note type ${note.type}")
            }
            val source = if (note.fromNote == 0xFFFF) -1 else note.fromNote
            if (source != -1 && source >= i) throw RbFormatException("bad source on note $i")
            val magic = note.flags and 0xFF
            if (magic and 0x10 != 0) generated += 1
            val position = if (note.position in 0..6) note.position else -1
            val chained = magic and 0x08 != 0
            val chainLast = if (chained && note.chainLast != 0xFFFF && note.chainLast < i) note.chainLast else -1
            val chainNext = if (chained && note.chainNext != 0xFFFF && note.chainNext > i && note.chainNext < n) {
                note.chainNext
            } else {
                -1
            }
            val obj = JSONObject()
            obj.put("starttime", note.startTime)
            obj.put("flytime", note.flyTime)
            obj.put("id", i)
            obj.put("source", source)
            obj.put("numreflectnotes", note.reflect.size)
            obj.put("reflectnotes", JSONArray(note.reflect.toList()))
            obj.put("numalsoreflectednotes", note.sameTimeReflects)
            obj.put("side", note.color and 1)
            obj.put("istop", if (note.isTop in 0..1) note.isTop else 0)
            obj.put("type", kind)
            obj.put("lolength", if (kind == 1) note.longTime else 0)
            obj.put("position", position)
            obj.put("isset", 0)
            obj.put("magicnumber", magic)
            obj.put("chainlastid", chainLast)
            obj.put("chainnextid", chainNext)
            obj.put("chainid", if (chained) note.chainId else 0)
            obj.put("chaindeltatime", if (chained) note.chainDelta else 0)
            notes.put(obj)
        }
        val bpms = JSONArray()
        for ((i, bpm) in chart.bpms.withIndex()) {
            val value = bpm.bpm.toString().toDoubleOrNull() ?: bpm.bpm.toDouble()
            val obj = JSONObject()
            obj.put("type", 3)
            obj.put("id", i)
            obj.put("time", bpm.time)
            obj.put("event", value)
            bpms.put(obj)
        }
        val chartJson = JSONObject()
        chartJson.put("header", RBFF_MAGIC)
        chartJson.put("type", FORMAT_TYPE_OLD)
        chartJson.put("startbpm", chart.bpm.toString().toDoubleOrNull() ?: chart.bpm.toDouble())
        chartJson.put("length", chart.length)
        chartJson.put("numnotes", n)
        chartJson.put("numbpmchanges", chart.bpms.size)
        chartJson.put("numgeneratednotes", generated)
        chartJson.put("numsopoints", 0)
        chartJson.put("notes", notes)
        chartJson.put("bpmchanges", bpms)
        chartJson.put("sopoints", JSONArray())
        return chartJson
    }
}
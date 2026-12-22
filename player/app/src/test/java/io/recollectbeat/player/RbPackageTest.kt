package io.recollectbeat.player

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.file.Files
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

class RbPackageTest {

    private fun tempRoot(): File = Files.createTempDirectory("rb-package-test").toFile()

    // Android's org.json has no keySet(); iterate keys() instead.
    private fun JSONObject.keySet(): Set<String> = keys().asSequence().toSet()

    private fun resource(name: String): ByteArray =
        javaClass.getResourceAsStream(name)?.use { it.readBytes() }
            ?: throw IllegalStateException("missing test resource $name")

    // ---- synthetic RBFF builders ----------------------------------------------------------

    private class NoteSpec(
        val start: Int,
        val fly: Int,
        val from: Int = 0xFFFF,
        val reflect: List<Int> = emptyList(),
        val sameTimeReflects: Int = 0,
        val color: Int = 0,
        val isTop: Int = 0,
        val type: Int = 0,
        val long: Int = 0,
        val position: Int = 0xFFFF,
        val flags: Int = 0x10,
        val chain: IntArray? = null,
    )

    private fun rbffV14(bpm: Float, endTime: Int, notes: List<NoteSpec>, bpms: List<Pair<Int, Float>>): ByteArray {
        val out = ByteArrayOutputStream()
        fun u8(v: Int) = out.write(v and 0xFF)
        fun u16(v: Int) { u8(v); u8(v ushr 8) }
        fun i32(v: Int) { u16(v and 0xFFFF); u16((v ushr 16) and 0xFFFF) }
        fun f32(v: Float) = i32(java.lang.Float.floatToRawIntBits(v))
        out.write("RBFF".toByteArray(Charsets.US_ASCII))
        i32(14)
        i32(0)
        i32(0)
        f32(bpm)
        i32(endTime)
        u16(0)
        u16(0)
        u16(notes.size)
        u16(bpms.size)
        u16(0)
        u16(0)
        i32(0) // slide count
        i32(0)
        notes.forEachIndexed { index, n ->
            i32(n.start)
            i32(n.fly)
            u16(index)
            u16(n.from)
            u16(n.reflect.size)
            n.reflect.forEach { u16(it) }
            u8(n.sameTimeReflects)
            u8(n.color)
            u8(n.isTop)
            u8(n.type)
            u16(n.long)
            u16(n.position)
            u16(0) // vo flag
            u16(0)
            i32(n.flags)
            u8(0)
            repeat(7) { u8(0) }
            n.chain?.let { c ->
                u16(c[0]); u16(c[1]); u8(c[2]); u8(0); u16(c[3]); i32(0)
            }
        }
        bpms.forEachIndexed { index, (time, value) ->
            u8(3); u8(0); u16(index); i32(time)
            i32(0); i32(0) // value sits at +16
            f32(value)
            i32(0); i32(0); i32(0); i32(0) // event record is 36 bytes
        }
        return out.toByteArray()
    }

    private fun zipOf(entries: Map<String, ByteArray>): ByteArray {
        val bytes = ByteArrayOutputStream()
        ZipOutputStream(bytes).use { zip ->
            for ((name, body) in entries) {
                zip.putNextEntry(ZipEntry(name))
                zip.write(body)
                zip.closeEntry()
            }
        }
        return bytes.toByteArray()
    }

    private val infoXml = """
        <?xml version="1.0" encoding="UTF-8"?>
        <plist version="1.0"><dict>
        <key>ID</key><integer>120000001</integer>
        <key>MusicName</key><string>Test Song</string>
        <key>ArtistName</key><string>Tester</string>
        <key>Basic</key><integer>4</integer>
        <key>Medium</key><integer>7</integer>
        <key>Hard</key><integer>10</integer>
        </dict></plist>
    """.trimIndent().toByteArray(Charsets.UTF_8)

    // ---- real encrypted sample ------------------------------------------------------------

    @Test
    fun converts_real_encrypted_rb_archive() {
        val bytes = resource("/rb/7colors-mini.rb")
        assertTrue(RbPackage.isRbFileName("7 Colors.rb"))
        assertTrue(RbPackage.looksLikeRbEntries(listOf("info", "note_bas", "note_med", "note_har")))

        val pkg = RbPackage.convert(bytes, "7 Colors")

        assertEquals("100000724", pkg.id)
        assertEquals("7 Colors", pkg.title)
        assertEquals("kors k feat.吉河順央", pkg.artist)
        val manifest = JSONObject(String(pkg.files.getValue("song.json"), Charsets.UTF_8))
        assertEquals(1, manifest.getInt("format"))
        // RBFF chart times start 1500 ms into the audio (the original client's lead-in).
        assertEquals(RbPackage.CLIENT_LEAD_MS, manifest.getInt("client_lead_ms"))
        assertEquals(1500, manifest.getInt("client_lead_ms"))
        assertEquals(setOf("b", "m", "h"), manifest.getJSONObject("charts").keySet())
        assertEquals("notes_basic.json", manifest.getJSONObject("charts").getString("b"))
        assertEquals("notes_medium.json", manifest.getJSONObject("charts").getString("m"))
        assertEquals("notes_hard.json", manifest.getJSONObject("charts").getString("h"))
        assertEquals(3, manifest.getJSONObject("levels").getInt("b"))
        assertEquals(6, manifest.getJSONObject("levels").getInt("m"))
        assertEquals(9, manifest.getJSONObject("levels").getInt("h"))
        assertTrue(pkg.files.containsKey("cover.png"))
        assertFalse(pkg.files.containsKey("audio.m4a")) // mini archive keeps no bgm

        val hard = JSONObject(String(pkg.files.getValue("notes_hard.json"), Charsets.UTF_8))
        assertEquals(0x46464252, hard.getInt("header"))
        assertEquals(14, hard.getInt("type"))
        assertEquals(156.0, hard.getDouble("startbpm"), 1e-6)
        val notes = hard.getJSONArray("notes")
        assertEquals(hard.getInt("numnotes"), notes.length())
        assertTrue(notes.length() > 0)
        var generated = 0
        for (i in 0 until notes.length()) {
            val note = notes.getJSONObject(i)
            assertEquals(i, note.getInt("id"))
            assertTrue(note.getInt("side") in 0..1)
            assertTrue(note.getInt("type") in listOf(0, 1, 3))
            assertTrue(note.getInt("flytime") >= 0)
            if (note.getInt("magicnumber") and 0x10 != 0) generated += 1
            if (note.getInt("type") == 1) assertTrue(note.getInt("lolength") > 0)
            else assertEquals(0, note.getInt("lolength"))
        }
        assertEquals(hard.getInt("numgeneratednotes"), generated)
        assertEquals(hard.getInt("numbpmchanges"), hard.getJSONArray("bpmchanges").length())
        assertEquals(0, hard.getInt("numsopoints"))
    }

    @Test
    fun rejects_garbage_as_rb() {
        try {
            RbPackage.convert("not a zip".toByteArray(), "junk")
            fail("garbage must be rejected")
        } catch (expected: Exception) {
            // expected
        }
    }

    // ---- plain-entry archive + synthetic RBFF ---------------------------------------------

    @Test
    fun converts_plain_archive_with_slide_long_chain_and_bpm_changes() {
        val rbff = rbffV14(
            bpm = 120f,
            endTime = 60000,
            notes = listOf(
                NoteSpec(start = 1000, fly = 500, position = 2), // tap
                NoteSpec(start = 2000, fly = 500, type = 1, long = 300, position = 4), // long
                NoteSpec(start = 3000, fly = 500, type = 2, position = 3), // slide (RB plus type 2)
                NoteSpec(start = 3500, fly = 500, from = 0, reflect = listOf(0), flags = 0x20), // reflected
                NoteSpec(start = 4000, fly = 500, flags = 0x18, chain = intArrayOf(0xFFFF, 2, 0, 1500)), // bad next
                NoteSpec(start = 4500, fly = 500, flags = 0x18, chain = intArrayOf(4, 0xFFFF, 1, 1500)), // good last
            ),
            bpms = listOf(1000 to 120f, 2000 to 150f),
        )
        assertEquals(44 + (38 * 3 + 40 + 50 + 50) + 36 * 2, rbff.size)
        val archive = zipOf(
            mapOf(
                "info" to infoXml,
                "note_bas" to rbff,
                "artwork" to byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47, 1, 2, 3),
                "bgm" to byteArrayOf(0, 0, 0, 0x18, 'f'.code.toByte(), 't'.code.toByte(), 'y'.code.toByte(), 'p'.code.toByte(), 0),
            ),
        )

        val pkg = RbPackage.convert(archive, "fallback")

        assertEquals("120000001", pkg.id)
        assertEquals("Test Song", pkg.title)
        assertEquals("Tester", pkg.artist)
        assertEquals("audio.m4a", JSONObject(String(pkg.files.getValue("song.json"), Charsets.UTF_8)).getString("audio"))
        val chart = JSONObject(String(pkg.files.getValue("notes_basic.json"), Charsets.UTF_8))
        val notes = chart.getJSONArray("notes")
        assertEquals(6, notes.length())

        val long = notes.getJSONObject(1)
        assertEquals(1, long.getInt("type"))
        assertEquals(300, long.getInt("lolength"))
        assertEquals(4, long.getInt("position"))

        val slide = notes.getJSONObject(2)
        assertEquals(3, slide.getInt("type")) // RB plus slide object -> community slide kind
        assertEquals(3, slide.getInt("position"))

        val reflected = notes.getJSONObject(3)
        assertEquals(0, reflected.getInt("source"))
        assertEquals(1, reflected.getInt("numreflectnotes"))
        assertEquals(0, reflected.getJSONArray("reflectnotes").getInt(0))

        // The chain link pointing backwards is dropped; the forward one survives.
        val badChain = notes.getJSONObject(4)
        assertEquals(-1, badChain.getInt("chainlastid"))
        assertEquals(-1, badChain.getInt("chainnextid"))
        val goodChain = notes.getJSONObject(5)
        assertEquals(4, goodChain.getInt("chainlastid"))
        assertEquals(-1, goodChain.getInt("chainnextid"))
        assertEquals(1, goodChain.getInt("chainid"))
        assertEquals(1500, goodChain.getInt("chaindeltatime"))

        assertEquals(2, chart.getInt("numbpmchanges"))
        val change = chart.getJSONArray("bpmchanges").getJSONObject(1)
        assertEquals(3, change.getInt("type"))
        assertEquals(1, change.getInt("id"))
        assertEquals(2000, change.getInt("time"))
        assertEquals(150.0, change.getDouble("event"), 1e-6)
        assertEquals(120.0, chart.getDouble("startbpm"), 1e-6)
        assertEquals(60000, chart.getInt("length"))
    }

    @Test
    fun empty_placeholder_charts_are_dropped() {
        val headerOnly = rbffV14(bpm = 100f, endTime = 1000, notes = emptyList(), bpms = emptyList())
        val playable = rbffV14(bpm = 100f, endTime = 1000, notes = listOf(NoteSpec(start = 0, fly = 100)), bpms = emptyList())
        val archive = zipOf(mapOf("info" to infoXml, "note_bas" to playable, "note_med" to headerOnly, "note_har" to headerOnly))

        val pkg = RbPackage.convert(archive, "fallback")

        val charts = JSONObject(String(pkg.files.getValue("song.json"), Charsets.UTF_8)).getJSONObject("charts")
        assertEquals(setOf("b"), charts.keySet())
    }

    // ---- import wiring --------------------------------------------------------------------

    @Test
    fun zip_import_converts_rb_entries_and_bare_rb_archives() {
        val root = tempRoot()
        val mini = resource("/rb/7colors-mini.rb")
        // A container zip holding one .rb file plus a normal community package.
        val archive = zipOf(
            mapOf(
                "pack/7 Colors.rb" to mini,
                "pack/Normal/song.json" to """{"format":1,"id":"n1","title":"Normal","charts":{"h":"notes_hard.json"}}""".toByteArray(),
                "pack/Normal/notes_hard.json" to "{}".toByteArray(),
            ),
        )
        val result = importZipStream(
            open = { ByteArrayInputStream(archive) },
            dest = root,
            target = ImportTarget.Root,
        )
        assertEquals(2, result.songs)
        assertTrue(File(root, "7 Colors/song.json").isFile)
        assertTrue(File(root, "7 Colors/notes_hard.json").isFile)
        assertTrue(File(root, "7 Colors/cover.png").isFile)
        assertTrue(File(root, "Normal/song.json").isFile)

        // The picked file itself is a `.rb`: imported whole under its display name.
        val single = importZipStream(
            open = { ByteArrayInputStream(mini) },
            dest = root,
            target = ImportTarget.Root,
            archiveName = "7 Colors (single)",
        )
        assertEquals(1, single.songs)
        assertTrue(File(root, "7 Colors (single)/song.json").isFile)

        val library = scanLibrary(root)
        val titles = library.rootSongs.map { it.title }.toSet()
        assertEquals(setOf("7 Colors", "Normal"), titles)
        val song = library.rootSongs.first { it.title == "7 Colors" }
        assertEquals(mapOf("b" to "notes_basic.json", "m" to "notes_medium.json", "h" to "notes_hard.json"), song.charts)
        root.deleteRecursively()
    }

    @Test
    fun info_plist_reader_skips_nested_containers() {
        val xml = """
            <?xml version="1.0" encoding="UTF-8"?>
            <plist version="1.0"><dict>
            <key>ID</key><integer>42</integer>
            <key>Options</key><dict><key>Basic</key><integer>99</integer></dict>
            <key>MusicName</key><string>Hello &amp; Goodbye</string>
            </dict></plist>
        """.trimIndent().toByteArray()
        val info = RbPackage.parseInfoPlist(xml)
        assertEquals("42", info["ID"])
        assertEquals("Hello & Goodbye", info["MusicName"])
        assertEquals(null, info["Basic"])
    }

    /**
     * Opt-in sweep over a real `.rb` collection: set `RB_CORPUS_DIR` to a folder of `.rb`
     * files (recursively scanned) and every one must convert; set `RB_CORPUS_OUT` to also
     * write the converted packages to disk. Skipped when the variables are absent.
     */
    @Test
    fun converts_whole_corpus_when_requested() {
        val dir = System.getenv("RB_CORPUS_DIR")?.let(::File)
        org.junit.Assume.assumeTrue(dir != null && dir.isDirectory)
        val out = System.getenv("RB_CORPUS_OUT")?.let(::File)
        val rbFiles = dir!!.walkTopDown().filter { it.isFile && RbPackage.isRbFileName(it.name) }.toList()
        assertTrue("no .rb files under $dir", rbFiles.isNotEmpty())
        val failures = ArrayList<String>()
        var converted = 0
        var charts = 0
        rbFiles.forEachIndexed { index, file ->
            try {
                val pkg = RbPackage.convert(file.readBytes(), file.nameWithoutExtension)
                converted += 1
                charts += JSONObject(String(pkg.files.getValue("song.json"), Charsets.UTF_8)).getJSONObject("charts").length()
                if (out != null) {
                    val dest = File(out, "%04d_%s".format(index, file.nameWithoutExtension.replace(Regex("[^A-Za-z0-9._-]"), "_")))
                    dest.mkdirs()
                    for ((name, body) in pkg.files) File(dest, name).writeBytes(body)
                }
            } catch (e: Exception) {
                failures += "${file.absolutePath}: ${e.message}"
            }
        }
        println("RB corpus: ${rbFiles.size} files, converted=$converted charts=$charts failures=${failures.size}")
        assertTrue(failures.take(40).joinToString("\n"), failures.isEmpty())
    }
}
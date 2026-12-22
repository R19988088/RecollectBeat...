package io.recollectbeat.player

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.file.Files
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

class SongLibraryTest {

    private fun tempRoot(): File = Files.createTempDirectory("rb-library-test").toFile()

    private fun writePackage(dir: File, songJson: String, chartBody: String = "{}"): File {
        dir.mkdirs()
        File(dir, "song.json").writeText(songJson)
        File(dir, "notes_hard.json").writeText(chartBody)
        return dir
    }

    private fun manifest(
        id: String,
        title: String,
        version: Int = 0,
        tags: List<String> = emptyList(),
        artist: String = "",
        bpm: Double? = null,
    ): String {
        val extra = buildString {
            if (tags.isNotEmpty()) {
                append(",\"tags\":[")
                append(tags.joinToString(",") { "\"${it.replace("\\", "\\\\").replace("\"", "\\\"")}\"" })
                append("]")
            }
            if (bpm != null) append(",\"bpm\":").append(bpm)
        }
        return """{"format":1,"id":"$id","title":"$title","artist":"$artist","version":$version,""" +
            """"levels":{"h":10},"charts":{"h":"notes_hard.json"},"cover":null,"audio":null$extra}"""
    }

    @Test
    fun scan_reads_one_folder_level_and_merges_a_physical_unclassified_folder() {
        val root = tempRoot()
        writePackage(File(root, "Root Song"), manifest("r1", "Root Song", version = 1))
        writePackage(File(root, "VOLZZA/Old Song"), manifest("v1", "Old Song", version = 5))
        writePackage(File(root, UNCLASSIFIED_FOLDER + "/Loose Song"), manifest("l1", "Loose Song"))
        // A package whose directory name looks like a classification folder is still a package.
        writePackage(File(root, "东方"), manifest("t1", "Touhou Song", tags = listOf("东方")))
        // A broken package and an empty folder are skipped.
        File(root, "Broken").mkdirs()
        File(root, "Empty").mkdirs()
        File(root, "notes.txt").writeText("not a package")

        val library = scanLibrary(root)

        assertEquals(listOf("Loose Song", "Root Song", "Touhou Song"), library.rootSongs.map { it.title })
        assertEquals(listOf("VOLZZA"), library.folders.map { it.name })
        assertEquals(listOf("Old Song"), library.folders[0].songs.map { it.title })
        assertEquals(4, library.songCount)
        root.deleteRecursively()
    }

    @Test
    fun scan_reads_tags_and_bpm_and_falls_back_to_the_chart_head() {
        val root = tempRoot()
        writePackage(
            File(root, "With Bpm"),
            manifest("w1", "With Bpm", tags = listOf("ひなビタ"), bpm = 148.28),
            chartBody = """{"header":1,"type":20,"startbpm":100.0}""",
        )
        writePackage(
            File(root, "Head Bpm"),
            manifest("h1", "Head Bpm", tags = listOf("东方")),
            chartBody = """{"header":1,"type":20,"startbpm":172.3,"notes":[]}""",
        )

        val library = scanLibrary(root)
        val withBpm = library.rootSongs.first { it.title == "With Bpm" }
        val headBpm = library.rootSongs.first { it.title == "Head Bpm" }

        assertEquals(listOf("ひなビタ"), withBpm.tags)
        assertEquals(148.28, withBpm.bpm!!, 1e-9)
        assertEquals(listOf("东方"), headBpm.tags)
        assertEquals(172.3, headBpm.bpm!!, 1e-9)
        root.deleteRecursively()
    }

    @Test
    fun classify_uses_the_chosen_key_and_sanitizes_artist_names() {
        val entry = SongEntry(
            dir = File("x"),
            id = "c1",
            title = "Song",
            artist = "DJ Sharpnel ft. a/b: test?",
            version = 6,
            charts = mapOf("h" to "notes_hard.json"),
            levels = emptyMap(),
            type4 = emptyMap(),
            coverFile = null,
            hasAudio = false,
            tags = listOf("悠久のリフレシア", "VOCALOID"),
        )
        // The Tags key files by the first tag; the rest of the list is filter vocabulary.
        assertEquals("悠久のリフレシア", classifyFolder(entry, ClassifyKey.Tags))
        assertEquals("DJ Sharpnel ft. a_b_ test_", classifyFolder(entry, ClassifyKey.Artist))
        assertNull(classifyFolder(entry, ClassifyKey.None))

        val unknown = entry.copy(tags = emptyList(), artist = " ")
        assertNull(classifyFolder(unknown, ClassifyKey.Tags))
        assertNull(classifyFolder(unknown, ClassifyKey.Artist))
    }

    @Test
    fun folder_names_are_validated_and_capped() {
        assertTrue(isValidFolderName("悠久のリフレシア"))
        assertTrue(!isValidFolderName(""))
        assertTrue(!isValidFolderName(".."))
        assertTrue(!isValidFolderName("a/b"))
        assertTrue(!isValidFolderName(UNCLASSIFIED_FOLDER))
        assertTrue(!isValidFolderName("Unclassified"))
        assertTrue(!isValidFolderName("未分類"))
        assertTrue(!isValidFolderName("x".repeat(81)))

        val longArtist = "a".repeat(120)
        val sanitized = sanitizeFolderName(longArtist)!!
        assertTrue(sanitized.length <= 72)
        assertEquals(sanitized, sanitizeFolderName(longArtist))
        // Two different long credits must not collapse into one folder.
        val other = sanitizeFolderName("b" + "a".repeat(119))!!
        assertTrue(sanitized != other)
    }

    @Test
    fun manifest_lite_reads_tags_leniently() {
        val lite = parseManifestLite("""{"tags":[" 动画 ","动画",""],"artist":"A"}""")
        assertEquals(listOf("动画"), lite.tags)
        assertEquals("A", lite.artist)
        assertEquals(ManifestLite(emptyList(), ""), parseManifestLite("not json"))
    }

    @Test
    fun organize_files_root_packages_and_refuses_to_overwrite() {
        val root = tempRoot()
        writePackage(File(root, "Gen1"), manifest("g1", "Gen1", version = 1, tags = listOf("REFLEC BEAT")))
        writePackage(File(root, "Gen5"), manifest("g5", "Gen5", version = 5, tags = listOf("VOLZZA")))
        writePackage(File(root, "Mystery"), manifest("m1", "Mystery", version = 0))
        writePackage(File(root, "VOLZZA/Gen5"), manifest("g5b", "Gen5 Again", version = 5, tags = listOf("VOLZZA")))

        val result = organizeLibrary(root, ClassifyKey.Tags)

        assertEquals(1, result.moved)
        assertEquals(2, result.stayed)
        assertEquals(1, result.errors.size)
        val library = scanLibrary(root)
        // Gen5 stayed at the root: its target folder already holds a package of the same name.
        assertEquals(listOf("Gen5", "Mystery"), library.rootSongs.map { it.title })
        assertEquals(listOf("REFLEC BEAT", "VOLZZA"), library.folders.map { it.name })
        assertEquals(listOf("Gen5 Again"), library.folders.first { it.name == "VOLZZA" }.songs.map { it.title })
        root.deleteRecursively()
    }

    @Test
    fun move_package_between_root_and_folders() {
        val root = tempRoot()
        val pkg = writePackage(File(root, "Mover"), manifest("mv1", "Mover", version = 2))
        val entry = scanLibrary(root).rootSongs.single()

        assertEquals(null, movePackage(root, entry, "limelight"))
        assertTrue(File(root, "limelight/Mover/song.json").isFile)
        assertTrue(!pkg.exists())

        val moved = scanLibrary(root).folders.single().songs.single()
        assertEquals(null, movePackage(root, moved, null))
        assertTrue(File(root, "Mover/song.json").isFile)

        val back = scanLibrary(root).rootSongs.single()
        assertEquals(null, movePackage(root, back, null))
        assertTrue(movePackage(root, back, "..") != null)
        assertTrue(movePackage(root, back, UNCLASSIFIED_FOLDER) != null)
        root.deleteRecursively()
    }

    @Test
    fun zip_import_files_packages_by_the_resolved_target() {
        val root = tempRoot()
        val bytes = ByteArrayOutputStream()
        ZipOutputStream(bytes).use { zip ->
            fun put(name: String, body: String) {
                zip.putNextEntry(ZipEntry(name))
                zip.write(body.toByteArray(Charsets.UTF_8))
                zip.closeEntry()
            }
            put("pack/Gen6/song.json", manifest("z6", "Gen6", version = 6, tags = listOf("悠久のリフレシア")))
            put("pack/Gen6/notes_hard.json", "{}")
            put("pack/Gen6/nested/junk.txt", "junk")
            put("pack/Plain/song.json", manifest("z1", "Plain", version = 1, tags = listOf("REFLEC BEAT")))
            put("pack/Plain/notes_hard.json", "{}")
            put("pack/Plain/cover.png", "png")
            put("../evil/song.json", manifest("ze", "Evil", version = 2))
            put("../evil/notes_hard.json", "{}")
        }
        val data = bytes.toByteArray()

        val result = importZipStream(
            open = { ByteArrayInputStream(data) },
            dest = root,
            target = ImportTarget.Auto(ClassifyKey.Tags),
        )

        assertEquals(2, result.songs)
        assertEquals(5, result.files)
        assertTrue(File(root, "悠久のリフレシア/Gen6/song.json").isFile)
        assertTrue(!File(root, "悠久のリフレシア/Gen6/nested").exists())
        assertTrue(File(root, "REFLEC BEAT/Plain/song.json").isFile)
        assertTrue(File(root, "REFLEC BEAT/Plain/cover.png").isFile)
        assertTrue(!File(root.parentFile, "evil").exists())

        val again = scanLibrary(root)
        assertEquals(2, again.songCount)
        root.deleteRecursively()
    }

    @Test
    fun scan_synthesizes_song_json_for_a_package_without_manifest() {
        val root = tempRoot()
        val dir = File(root, "No Manifest").apply { mkdirs() }
        File(dir, "notes_hard.json").writeText("""{"header":1,"type":20,"startbpm":128.0}""")
        File(dir, "notes_white_hard.json").writeText("{}")
        File(dir, "aaa.ogg").writeText("audio")
        File(dir, "audio.ogg").writeText("audio")
        File(dir, "jacket.png").writeText("png")
        File(dir, "cover.png").writeText("png")
        File(dir, "readme.txt").writeText("not a package file")

        val song = scanLibrary(root).rootSongs.single()

        assertEquals("No Manifest", song.title)
        assertEquals("No Manifest", song.id)
        assertEquals(mapOf("h" to "notes_hard.json", "w" to "notes_white_hard.json"), song.charts)
        assertEquals("audio.ogg", song.audioFile?.name)
        assertEquals("cover.png", song.coverFile?.name)
        assertEquals(128.0, song.bpm!!, 1e-9)

        val manifest = File(dir, "song.json")
        assertTrue(manifest.isFile)
        val json = JSONObject(manifest.readText())
        assertEquals(1, json.getInt("format"))
        assertEquals("", json.getString("artist"))
        assertEquals("audio.ogg", json.getString("audio"))
        assertEquals("cover.png", json.getString("cover"))
        assertEquals("notes_hard.json", json.getJSONObject("charts").getString("h"))
        assertTrue(!json.has("bpm"))
        root.deleteRecursively()
    }

    @Test
    fun an_existing_manifest_is_never_replaced_and_chartless_directories_are_not_packages() {
        val root = tempRoot()
        val dir = writePackage(File(root, "Keep"), manifest("k1", "Original"))
        val before = File(dir, "song.json").readText()
        File(root, "Broken").apply {
            mkdirs()
            File(this, "song.json").writeText("not json")
            File(this, "notes_hard.json").writeText("{}")
        }
        File(root, "Audio Only").apply {
            mkdirs()
            File(this, "song.ogg").writeText("ogg")
        }

        val library = scanLibrary(root)

        assertEquals(listOf("Original"), library.rootSongs.map { it.title })
        assertEquals(before, File(dir, "song.json").readText())
        assertEquals("not json", File(root, "Broken/song.json").readText())
        assertTrue(!File(root, "Audio Only/song.json").exists())
        root.deleteRecursively()
    }

    @Test
    fun zip_import_accepts_packages_without_song_json() {
        val root = tempRoot()
        val bytes = ByteArrayOutputStream()
        ZipOutputStream(bytes).use { zip ->
            fun put(name: String, body: String) {
                zip.putNextEntry(ZipEntry(name))
                zip.write(body.toByteArray(Charsets.UTF_8))
                zip.closeEntry()
            }
            put("pack/No Manifest/notes_hard.json", "{}")
            put("pack/No Manifest/audio.ogg", "ogg")
            put("pack/No Manifest/extras/notes_special.json", "{}")
            put("pack/With Manifest/song.json", manifest("wm1", "With Manifest"))
            put("pack/With Manifest/notes_hard.json", "{}")
        }

        val result = importZipStream(
            open = { ByteArrayInputStream(bytes.toByteArray()) },
            dest = root,
            target = ImportTarget.Root,
        )

        assertEquals(2, result.songs)
        assertTrue(File(root, "No Manifest/notes_hard.json").isFile)
        assertTrue(File(root, "No Manifest/audio.ogg").isFile)
        assertTrue(!File(root, "No Manifest/extras").exists())

        val library = scanLibrary(root)
        assertEquals(setOf("No Manifest", "With Manifest"), library.rootSongs.map { it.title }.toSet())
        val inferred = library.rootSongs.first { it.title == "No Manifest" }
        assertEquals(mapOf("h" to "notes_hard.json"), inferred.charts)
        assertEquals("audio.ogg", inferred.audioFile?.name)
        assertTrue(File(root, "No Manifest/song.json").isFile)
        root.deleteRecursively()
    }

    @Test
    fun zip_import_to_a_named_folder_and_to_the_root() {
        val root = tempRoot()
        fun archive(): ByteArray {
            val bytes = ByteArrayOutputStream()
            ZipOutputStream(bytes).use { zip ->
                zip.putNextEntry(ZipEntry("Pkg/song.json"))
                zip.write(manifest("n1", "Named", version = 3).toByteArray(Charsets.UTF_8))
                zip.closeEntry()
                zip.putNextEntry(ZipEntry("Pkg/notes_hard.json"))
                zip.write("{}".toByteArray(Charsets.UTF_8))
                zip.closeEntry()
            }
            return bytes.toByteArray()
        }

        val intoFolder = importZipStream(
            open = { ByteArrayInputStream(archive()) },
            dest = root,
            target = ImportTarget.Folder("自制谱"),
        )
        assertTrue(File(root, "自制谱/Pkg/song.json").isFile)

        val intoRoot = importZipStream(
            open = { ByteArrayInputStream(archive()) },
            dest = root,
            target = ImportTarget.Root,
        )
        assertTrue(File(root, "Pkg/song.json").isFile)
        assertEquals(2, intoFolder.songs + intoRoot.songs)
        root.deleteRecursively()
    }
}

// The examples of the gallery, which are files in assets/examples of the repository. The twin of
// Sources/GalleryCore/GalleryExample.swift.

package io.github.andy_sheng.echarts.gallery

import android.content.res.AssetManager
import android.util.Base64
import java.io.IOException
import org.json.JSONArray
import org.json.JSONObject

/** The files that the app carries: those of `assets` in the repository, `echarts.js` and `thumbnails`. */
object GalleryFiles {
    lateinit var assets: AssetManager

    fun read(path: String): ByteArray = assets.open(path).use { it.readBytes() }

    fun readText(path: String): String = String(read(path), Charsets.UTF_8)
}

/** One example: the JavaScript of the official editor, and the size of its chart */
class GalleryExample(
    /** Also the name of its file. The ones of the website start with `official-`. */
    val name: String,
    val category: String,
    /** The other categories under which the website shows it */
    val alsoIn: List<String>,
    val summary: String,
    val width: Double,
    val height: Double,
) {
    /** Whether it is on the website. The others came with the port. */
    val isOfficial get() = name.startsWith(PREFIX)

    /** The summary of an official example is its Chinese and its English title. */
    val title: String
    val subtitle: String

    init {
        val parts = summary.split(" — ")
        val hasTitles = isOfficial && parts.size == 2
        title = if (hasTitles) parts[0] else name.removePrefix(PREFIX)
        subtitle = if (hasTitles) parts[1] else summary
    }

    /** The source, with the data that the website loads from a file in the place of its name: up to 30 MB */
    @Throws(IOException::class)
    fun readSource(): String = expand(GalleryFiles.readText("examples/$name.js"), GalleryFiles::read)

    /** A page of its own that runs [source] as the editor of the website does: assets/gallery/page.html. An error of the source
     * is in `window.__error` of the page. */
    @Throws(IOException::class)
    fun webPage(source: String, theme: String?, locale: String, decal: Boolean): String {
        // It would end the script early.
        fun inline(script: String) = script.replace("</script", "<\\/script")
        fun literal(text: String?) = if (text == null) "null" else "'$text'"
        // The source comes last, because it may have braces of its own.
        return listOf(
            "width" to width.toInt().toString(), "height" to height.toInt().toString(), "isStatic" to "false",
            "theme" to literal(theme), "locale" to literal(locale), "decal" to decal.toString(),
            "echarts" to inline(GalleryFiles.readText("echarts.js")), "source" to inline(source),
        ).fold(GalleryFiles.readText("gallery/page.html")) { page, (name, value) -> page.replace("{{$name}}", value) }
    }

    companion object {
        private const val PREFIX = "official-"

        /** All examples, in the order of the gallery */
        val all: List<GalleryExample> by lazy { parse(GalleryFiles.readText("examples/index.json")) }

        fun named(name: String): GalleryExample? = all.firstOrNull { it.name == name }

        internal fun parse(index: String): List<GalleryExample> = JSONArray(index).objects().map {
            GalleryExample(
                it.getString("name"), it.getString("category"),
                it.optJSONArray("alsoIn")?.let { also -> List(also.length(), also::getString) } ?: emptyList(),
                it.getString("summary"), it.getDouble("width"), it.getDouble("height")
            )
        }

        private val template = Regex("""\{\{(?:(string|base64):)?([\w./-]+)\}\}""")

        /** `{{path}}` stands for a file in `assets`, `{{string:path}}` for a string with its text and `{{base64:path}}` for its
         * bytes. */
        internal fun expand(source: String, read: (String) -> ByteArray): String {
            val parts = ArrayList<String>()
            var end = 0
            for (match in template.findAll(source)) {
                parts.add(source.substring(end, match.range.first))
                end = match.range.last + 1
                val bytes = read(match.groupValues[2])
                parts.add(
                    when (match.groupValues[1]) {
                        "string" -> JSONObject.quote(String(bytes, Charsets.UTF_8))
                        "base64" -> Base64.encodeToString(bytes, Base64.NO_WRAP)
                        else -> String(bytes, Charsets.UTF_8)
                    }
                )
            }
            if (parts.isEmpty()) return source
            parts.add(source.substring(end))
            // (All at once, because the memory for 30 MB is not there twice.)
            return parts.joinTo(StringBuilder(parts.sumOf { it.length }), "").toString()
        }
    }
}

internal fun JSONArray.objects(): List<JSONObject> = List(length(), ::getJSONObject)

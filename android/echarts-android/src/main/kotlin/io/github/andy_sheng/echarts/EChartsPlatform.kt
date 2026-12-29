// What the core needs from Android: text widths, images, timers, logging, links, option callbacks.
// Everything runs on the thread of the charts, normally the main looper.

package io.github.andy_sheng.echarts

import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Paint
import android.graphics.Typeface
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.util.Base64
import android.util.Log
import java.io.File

/** A function inside an option, like a `formatter`. The core calls it with the upstream arguments as
 * JSON values (maps, lists, strings, numbers); what it returns goes back the same way. */
typealias EChartsFunction = (List<Any?>) -> Any?

/** The [Platform] of Android. [EChartsChart] installs one; give it a [Context] so links open. */
open class EChartsPlatform(private val context: Context? = null) : Platform {

    private val handler = Handler(Looper.getMainLooper())
    private val pending = HashMap<Double, Runnable>()
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)

    override fun measureText(text: String, font: String): Double {
        CssFont.apply(font, paint)
        return paint.measureText(text).toDouble()
    }

    override fun imageSize(src: String): DoubleArray? {
        val bitmap = EChartsImages.load(src) ?: return null
        return doubleArrayOf(bitmap.width.toDouble(), bitmap.height.toDouble())
    }

    override fun log(message: String) {
        Log.i("ECharts", message)
    }

    override fun openLink(link: String, target: String) {
        val context = context ?: return
        try {
            context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(link)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        } catch (_: Exception) {
            log("No activity opens $link")
        }
    }

    override fun scheduleTimer(id: Double, delay: Double) {
        val work = Runnable {
            pending.remove(id)
            Native.timerFired(id)
        }
        pending[id] = work
        handler.postDelayed(work, delay.toLong().coerceAtLeast(0))
    }

    override fun cancelTimer(id: Double) {
        pending.remove(id)?.let(handler::removeCallbacks)
    }

    override fun call(id: Double, argumentsJson: String): String? = CallbackRegistry.invoke(id, argumentsJson)
}

/** `"italic bold 12px sans-serif"` onto a [Paint]: size in the units of the chart, family and style. */
internal object CssFont {

    private class Parsed(val size: Float, val typeface: Typeface)

    private val cache = HashMap<String, Parsed>()

    fun apply(font: String, paint: Paint) {
        val parsed = cache.getOrPut(font) { parse(font) }
        paint.textSize = parsed.size
        paint.typeface = parsed.typeface
    }

    private fun parse(font: String): Parsed {
        var size = 12f
        var bold = false
        var italic = false
        var familyFrom = -1
        val tokens = font.split(' ', '\t').filter { it.isNotEmpty() }
        var consumed = 0
        for (token in tokens) {
            when {
                token.endsWith("px") || token.contains("px/") -> {
                    size = token.substringBefore("px").toFloatOrNull() ?: 12f
                    consumed += 1
                    familyFrom = consumed
                }
                familyFrom < 0 -> {
                    // Styles come before the size: normal, italic, bold, a weight number, …
                    if (token == "bold" || token == "bolder" || (token.toIntOrNull() ?: 0) >= 600) bold = true
                    if (token == "italic" || token == "oblique") italic = true
                    consumed += 1
                }
            }
        }
        val family = if (familyFrom in 1..tokens.lastIndex) {
            tokens.drop(familyFrom).joinToString(" ").split(',')[0].trim().trim('"', '\'')
        } else ""
        val base = when (family) {
            "", "sans-serif" -> Typeface.SANS_SERIF
            "serif" -> Typeface.SERIF
            "monospace" -> Typeface.MONOSPACE
            else -> Typeface.create(family, Typeface.NORMAL)
        }
        val style = when {
            bold && italic -> Typeface.BOLD_ITALIC
            bold -> Typeface.BOLD
            italic -> Typeface.ITALIC
            else -> Typeface.NORMAL
        }
        return Parsed(size, Typeface.create(base, style))
    }
}

/** The bitmaps behind image URLs. A data URI or a file decodes here; put anything you load yourself —
 * an HTTP download, an asset — with [put], then call [Native.imageLoaded] with the same source. */
object EChartsImages {

    private val cache = HashMap<String, Bitmap>()

    /** Makes [src] drawable and known to [Platform.imageSize]. */
    fun put(src: String, bitmap: Bitmap) {
        cache[src] = bitmap
    }

    fun load(src: String): Bitmap? {
        cache[src]?.let { return it }
        val decoded = decode(src) ?: return null
        cache[src] = decoded
        return decoded
    }

    // TODO: remote URLs are not loaded here, as in the Apple host; the app downloads and `put`s them.
    private fun decode(src: String): Bitmap? = try {
        when {
            src.startsWith("data:") -> {
                val base64 = src.substringAfter("base64,", "")
                if (base64.isEmpty()) null
                else Base64.decode(base64, Base64.DEFAULT).let { BitmapFactory.decodeByteArray(it, 0, it.size) }
            }
            src.startsWith("file://") -> BitmapFactory.decodeFile(Uri.parse(src).path)
            src.startsWith("/") && File(src).exists() -> BitmapFactory.decodeFile(src)
            else -> null
        }
    } catch (_: Exception) {
        null
    }
}

/** The functions inside options, under the ids that went over the border as `{"$callback": id}`. */
internal object CallbackRegistry {

    private val functions = HashMap<Double, EChartsFunction>()
    private var nextId = 1.0

    fun register(function: EChartsFunction): Double {
        val id = nextId
        nextId += 1
        functions[id] = function
        return id
    }

    /** A chart that is disposed lets go of the functions of its options. */
    fun remove(ids: List<Double>) {
        for (id in ids) functions.remove(id)
    }

    fun invoke(id: Double, argumentsJson: String): String? {
        val function = functions[id] ?: return null
        val arguments = OptionJson.decode(argumentsJson) as? List<Any?> ?: emptyList()
        val result = function(arguments) ?: return null
        return OptionJson.encodeFragment(result)
    }
}

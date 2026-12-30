// The picture of a `<canvas>` that an example draws for a pattern. The twin of
// Sources/GalleryCore/Script/ScriptCanvas.swift.

package io.github.andy_sheng.echarts.gallery.script

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.RectF
import android.graphics.Typeface
import android.util.Base64
import java.io.ByteArrayOutputStream
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.roundToInt

/** Replays the calls that the prelude has recorded in [ops], and returns the picture as a `data:` URL. */
internal fun scriptCanvasDataURL(
    width: Double, height: Double, ops: List<*>, parseColor: (String) -> DoubleArray?,
): String? {
    if (width !in 1.0..4096.0 || height !in 1.0..4096.0) return null
    val bitmap = Bitmap.createBitmap(width.toInt(), height.toInt(), Bitmap.Config.ARGB_8888)
    val painter = ScriptCanvasPainter(Canvas(bitmap), parseColor)
    for (op in ops) {
        val call = op as? List<*> ?: continue
        painter.perform(call.firstOrNull() as? String ?: continue, call.drop(1))
    }
    val png = ByteArrayOutputStream()
    bitmap.compress(Bitmap.CompressFormat.PNG, 100, png)
    bitmap.recycle()
    return "data:image/png;base64," + Base64.encodeToString(png.toByteArray(), Base64.NO_WRAP)
}

private class ScriptCanvasPainter(private val canvas: Canvas, private val parseColor: (String) -> DoubleArray?) {

    private data class State(
        val fill: String = "#000", val stroke: String = "#000", val alpha: Double = 1.0, val lineWidth: Float = 1f,
        val cap: Paint.Cap = Paint.Cap.BUTT, val join: Paint.Join = Paint.Join.MITER,
        val font: String = "10px sans-serif", val align: String = "start", val baseline: String = "alphabetic",
    )

    private var state = State()
    private val stack = ArrayList<State>()
    private val path = Path()

    private fun paint(fills: Boolean) = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        val rgba = parseColor(if (fills) state.fill else state.stroke) ?: doubleArrayOf(0.0, 0.0, 0.0, 1.0)
        color = Color.argb(
            (rgba[3] * state.alpha * 255).roundToInt().coerceIn(0, 255), rgba[0].roundToInt(), rgba[1].roundToInt(),
            rgba[2].roundToInt()
        )
        style = if (fills) Paint.Style.FILL else Paint.Style.STROKE
        strokeWidth = state.lineWidth
        strokeCap = state.cap
        strokeJoin = state.join
    }

    fun perform(name: String, arguments: List<Any?>) {
        fun n(index: Int): Float = (arguments.getOrNull(index) as? Double ?: 0.0).toFloat()
        val rect = RectF(n(0), n(1), n(0) + n(2), n(1) + n(3))
        when (name) {
            "set" -> set(arguments.firstOrNull() as? String ?: "", arguments.getOrNull(1))
            "save" -> {
                stack.add(state)
                canvas.save()
            }
            "restore" -> if (stack.isNotEmpty()) {
                state = stack.removeAt(stack.size - 1)
                canvas.restore()
            }
            // (The path of a canvas in a page has the coordinates of the time of each call. No example moves in between.)
            "translate" -> canvas.translate(n(0), n(1))
            "rotate" -> canvas.rotate(n(0) * 180 / PI.toFloat())
            "scale" -> canvas.scale(n(0), n(1))
            "beginPath" -> path.rewind()
            "closePath" -> path.close()
            "moveTo" -> path.moveTo(n(0), n(1))
            "lineTo" -> path.lineTo(n(0), n(1))
            "rect" -> path.addRect(rect, Path.Direction.CW)
            "arc" -> arc(n(0), n(1), n(2), n(3).toDouble(), n(4).toDouble(), arguments.getOrNull(5) == true)
            "quadraticCurveTo" -> path.quadTo(n(0), n(1), n(2), n(3))
            "bezierCurveTo" -> path.cubicTo(n(0), n(1), n(2), n(3), n(4), n(5))
            "fill", "stroke" -> canvas.drawPath(path, paint(name == "fill"))
            "clip" -> canvas.clipPath(path)
            "fillRect" -> canvas.drawRect(rect, paint(true))
            "strokeRect" -> canvas.drawRect(rect, paint(false))
            "clearRect" -> canvas.drawRect(rect, Paint().apply { xfermode = PorterDuffXfermode(PorterDuff.Mode.CLEAR) })
            "fillText", "strokeText" -> text(arguments.firstOrNull() as? String ?: "", n(1), n(2), name == "fillText")
        }
    }

    private fun arc(x: Float, y: Float, radius: Float, start: Double, end: Double, counterclockwise: Boolean) {
        val oval = RectF(x - radius, y - radius, x + radius, y + radius)
        val turn = 2 * PI
        var sweep = end - start
        if (counterclockwise) sweep = if (sweep <= -turn) -turn else -((-sweep % turn + turn) % turn)
        else sweep = if (sweep >= turn) turn else (sweep % turn + turn) % turn
        val from = (start * 180 / PI).toFloat()
        if (abs(sweep) < turn) return path.arcTo(oval, from, (sweep * 180 / PI).toFloat(), false)
        // (An arc of a whole turn is empty for a Path.)
        val half = if (sweep < 0) -180f else 180f
        path.arcTo(oval, from, half, false)
        path.arcTo(oval, from + half, half, false)
    }

    private fun set(name: String, value: Any?) {
        val text = value as? String ?: ""
        val number = value as? Double ?: 0.0
        state = when (name) {
            "fillStyle" -> state.copy(fill = text)
            "strokeStyle" -> state.copy(stroke = text)
            "lineWidth" -> state.copy(lineWidth = number.toFloat())
            "lineCap" -> state.copy(
                cap = when (text) {
                    "round" -> Paint.Cap.ROUND
                    "square" -> Paint.Cap.SQUARE
                    else -> Paint.Cap.BUTT
                }
            )
            "lineJoin" -> state.copy(
                join = when (text) {
                    "round" -> Paint.Join.ROUND
                    "bevel" -> Paint.Join.BEVEL
                    else -> Paint.Join.MITER
                }
            )
            "globalAlpha" -> state.copy(alpha = number)
            "font" -> state.copy(font = text)
            "textAlign" -> state.copy(align = text)
            "textBaseline" -> state.copy(baseline = text)
            else -> state
        }
    }

    private fun text(text: String, x: Float, y: Float, fills: Boolean) {
        val paint = paint(fills)
        paint.textSize = Regex("""[\d.]+(?=px)""").find(state.font)?.value?.toFloatOrNull() ?: 10f
        paint.typeface = if ("bold" in state.font) Typeface.DEFAULT_BOLD else Typeface.DEFAULT
        paint.textAlign = when (state.align) {
            "center" -> Paint.Align.CENTER
            "right", "end" -> Paint.Align.RIGHT
            else -> Paint.Align.LEFT
        }
        val metrics = paint.fontMetrics
        val dy = when (state.baseline) {
            "middle" -> -(metrics.ascent + metrics.descent) / 2
            "top", "hanging" -> -metrics.ascent
            "bottom", "ideographic" -> -metrics.descent
            else -> 0f
        }
        canvas.drawText(text, x, y + dy, paint)
    }
}

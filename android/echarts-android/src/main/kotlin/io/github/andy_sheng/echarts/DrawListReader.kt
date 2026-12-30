// Replays a draw list on an android.graphics.Canvas. The reference for what each instruction means is
// Sources/ECharts/Painter/DrawListReader.swift, the Swift player — keep the behavior in sync.
//
// Android notes, mirrored from the Core Graphics player where the APIs differ:
//   * `setShadowLayer` follows the current matrix, so the frame-unit shadow is mapped through the
//     inverse; the radius is `(blur / 2 - 0.5) / 0.57735` (sigma to radius), and the shadow's alpha is
//     the color's times the paint's. The shadow of a shader or a bitmap would have their colors, so it is
//     drawn before them, by a paint of its own.
//   * Patterns are `BitmapShader`s; a direction that does not repeat is cut by clipping (`DECAL` would
//     need API 31).
//   * Dashes are `DashPathEffect`, blend modes are PorterDuff where possible and `BlendMode` on 29+.
//   * Compound rects are one `Path`, so a translucent paint does not add up where they overlap.

package io.github.andy_sheng.echarts

import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.BlendMode
import android.graphics.BlurMaskFilter
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.DashPathEffect
import android.graphics.LinearGradient
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PorterDuff
import android.graphics.PorterDuffColorFilter
import android.graphics.PorterDuffXfermode
import android.graphics.RadialGradient
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.os.Build

/** One line of text: the size is in the units of the chart, the typeface carries family and style. */
internal class FontResource(val size: Float, val typeface: Typeface)

class DrawListReaderException(message: String) : Exception(message)

/** Takes the frames of one chart and draws the last one. Surfaces keep pixels from frame to frame. */
class DrawListReader {

    var width = 0.0; private set
    var height = 0.0; private set
    var dpr = 1.0; private set

    /** The background of the chart as a color int, or 0 for none. */
    var background = 0; private set

    private val paths = HashMap<Int, Path>()
    private val texts = HashMap<Int, String>()
    private val fonts = HashMap<Int, FontResource>()
    private val rects = HashMap<Int, FloatArray>()
    private val images = HashMap<Int, Bitmap>()
    private val surfaces = HashMap<Int, Bitmap>()

    private var drawing = IntArray(0)
    private var drawingFrom = 0

    /** The number of resources of each kind, for tests. */
    val resourceCounts: Map<String, Int>
        get() = mapOf(
            "paths" to paths.size, "texts" to texts.size, "fonts" to fonts.size, "rects" to rects.size,
            "images" to images.size, "surfaces" to surfaces.size
        )

    private fun float(word: Int): Float = Float.fromBits(word)

    private fun fail(at: Int): Nothing = throw DrawListReaderException("malformed draw list at word $at")

    // ------------------------------------------------------------------ Frames

    /** Take over the next frame: execute its resource section and keep its drawing section for [draw]. */
    fun load(frame: IntArray) {
        if (frame.size < DrawListFormat.HEADER_WORDS || frame[0] != DrawListFormat.MAGIC) {
            throw DrawListReaderException("not a draw list")
        }
        if (frame[1] != DrawListFormat.VERSION) throw DrawListReaderException("unknown version ${frame[1]}")
        width = float(frame[2]).toDouble()
        height = float(frame[3]).toDouble()
        dpr = float(frame[4]).toDouble()
        background = frame[5]
        val resourcesEnd = DrawListFormat.HEADER_WORDS + frame[6]
        if (resourcesEnd + frame[7] != frame.size) fail(6)

        var i = DrawListFormat.HEADER_WORDS
        while (i < resourcesEnd) {
            if (i + 1 >= resourcesEnd || frame[i + 1] < 1 || i + 2 + frame[i + 1] > resourcesEnd) fail(i)
            val end = i + 2 + frame[i + 1]
            execute(frame, op = frame[i], id = frame[i + 2], from = i + 3, to = end)
            i = end
        }
        drawing = frame
        drawingFrom = resourcesEnd
    }

    /** Draw the last frame, without its background, onto a canvas whose units are pixels of the frame. Can be called
     *  again for the same frame. */
    fun draw(canvas: Canvas) = replay(drawing, drawingFrom, drawing.size, canvas, dpr.toFloat())

    // ------------------------------------------------------------------ Resources

    private fun execute(a: IntArray, op: Int, id: Int, from: Int, to: Int) {
        when (op) {
            DrawListFormat.DEFINE_PATH -> paths[id] = readPath(a, from, to)
            DrawListFormat.DELETE_PATH -> paths.remove(id)
            DrawListFormat.DEFINE_TEXT -> texts[id] = readString(a, from, to)
            DrawListFormat.DELETE_TEXT -> texts.remove(id)
            DrawListFormat.DEFINE_FONT -> {
                if (to - from < 4) fail(from)
                val size = float(a[from])
                val bold = a[from + 1] and 1 != 0
                val italic = a[from + 1] and 2 != 0
                val style = when {
                    bold && italic -> Typeface.BOLD_ITALIC
                    bold -> Typeface.BOLD
                    italic -> Typeface.ITALIC
                    else -> Typeface.NORMAL
                }
                val family = when (a[from + 2]) {
                    0 -> Typeface.SANS_SERIF
                    1 -> Typeface.SERIF
                    2 -> CssFont.monospace
                    else -> Typeface.create(readString(a, from + 3, to), Typeface.NORMAL)
                }
                fonts[id] = FontResource(size, Typeface.create(family, style))
            }
            DrawListFormat.DELETE_FONT -> fonts.remove(id)
            DrawListFormat.DEFINE_RECTS -> {
                rects[id] = FloatArray(to - from) { float(a[from + it]) }
            }
            DrawListFormat.DEFINE_SQUARES -> {
                if (to - from < 1) fail(from)
                val size = float(a[from])
                val centers = (to - from - 1) / 2
                val packed = FloatArray(centers * 4)
                for (k in 0 until centers) {
                    packed[k * 4] = float(a[from + 1 + k * 2]) - size / 2
                    packed[k * 4 + 1] = float(a[from + 2 + k * 2]) - size / 2
                    packed[k * 4 + 2] = size
                    packed[k * 4 + 3] = size
                }
                rects[id] = packed
            }
            DrawListFormat.DELETE_RECTS -> rects.remove(id)
            DrawListFormat.DEFINE_IMAGE_URL -> {
                val image = EChartsImages.image(readString(a, from, to))
                if (image != null) images[id] = image else images.remove(id)
            }
            DrawListFormat.DEFINE_IMAGE_PIXELS -> {
                if (to - from < 2) fail(from)
                val w = a[from]
                val h = a[from + 1]
                if (w < 1 || h < 1 || to - from < 2 + w * h) fail(from)
                val colors = IntArray(w * h) { a[from + 2 + it] }
                images[id] = Bitmap.createBitmap(colors, w, h, Bitmap.Config.ARGB_8888)
            }
            DrawListFormat.DEFINE_IMAGE_SCENE -> {
                if (to - from < 3) fail(from)
                val w = float(a[from]).toDouble()
                val h = float(a[from + 1]).toDouble()
                val sceneDpr = float(a[from + 2])
                val bitmap = makeSurface(w * sceneDpr, h * sceneDpr) ?: return
                replay(a, from + 3, to, Canvas(bitmap), sceneDpr)
                images[id] = bitmap
            }
            DrawListFormat.DELETE_IMAGE -> images.remove(id)
            DrawListFormat.UPDATE_SURFACE -> {
                if (to - from < 2) fail(from)
                val surface = surfaces.getOrPut(id) { makeSurface(width * dpr, height * dpr) ?: return }
                val fade = if (a[from] and 1 != 0) 0f else float(a[from + 1])
                if (fade <= 0f) {
                    surface.eraseColor(0)
                } else if (fade < 1f) {
                    // Multiply all pixels by `fade`.
                    Canvas(surface).drawColor(Color.argb((fade * 255).toInt(), 0, 0, 0), PorterDuff.Mode.DST_IN)
                }
                replay(a, from + 2, to, Canvas(surface), dpr.toFloat())
            }
            DrawListFormat.DELETE_SURFACE -> surfaces.remove(id)
            else -> fail(from - 3)
        }
    }

    private fun makeSurface(pixelWidth: Double, pixelHeight: Double): Bitmap? {
        val w = pixelWidth.toInt()
        val h = pixelHeight.toInt()
        if (w < 1 || h < 1) return null
        return Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
    }

    private fun readPath(a: IntArray, from: Int, to: Int): Path {
        val path = Path()
        var i = from
        while (i < to) {
            val verb = a[i]
            if (i == from && verb != DrawListFormat.MOVE) fail(i)
            i += 1
            val count = when (verb) {
                DrawListFormat.MOVE, DrawListFormat.LINE -> 2
                DrawListFormat.QUAD -> 4
                DrawListFormat.CUBIC -> 6
                DrawListFormat.CLOSE -> 0
                else -> fail(i - 1)
            }
            if (i + count > to) fail(i)
            fun p(k: Int) = float(a[i + k])
            when (verb) {
                DrawListFormat.MOVE -> path.moveTo(p(0), p(1))
                DrawListFormat.LINE -> path.lineTo(p(0), p(1))
                DrawListFormat.QUAD -> path.quadTo(p(0), p(1), p(2), p(3))
                DrawListFormat.CUBIC -> path.cubicTo(p(0), p(1), p(2), p(3), p(4), p(5))
                DrawListFormat.CLOSE -> path.close()
            }
            i += count
        }
        return path
    }

    private fun readString(a: IntArray, from: Int, to: Int): String {
        if (from >= to) fail(from)
        val length = a[from]
        if (to - from < 1 + (length + 1) / 2) fail(from)
        val units = CharArray(length) {
            (a[from + 1 + it / 2] ushr (it % 2 * 16) and 0xFFFF).toChar()
        }
        return String(units)
    }

    // ------------------------------------------------------------------ Drawing

    /** What PAINT_* set: exactly one of a color, a gradient shader, or a pattern. */
    private class PaintSource {
        var color = 0
        var shader: Shader? = null
        /** The alpha of the source: the color's, the stops' (already in the shader), or the pattern's. */
        var alpha = 1f
        /** A pattern that does not repeat in a direction is clipped to its tile. */
        var patternClip: RectF? = null

        fun reset() {
            color = 0
            shader = null
            alpha = 1f
            patternClip = null
        }
    }

    private class StrokeResource {
        var lineWidth = 0f
        var cap = Paint.Cap.BUTT
        var join = Paint.Join.MITER
        var miterLimit = 10f
        /** Lengths of lines and gaps, or null */
        var dash: FloatArray? = null
        var dashOffset = 0f

        /** For a paint. The path is drawn [scale] times as large. */
        fun applyTo(p: Paint, scale: Float = 1f) {
            p.strokeWidth = lineWidth * scale
            p.strokeCap = cap
            p.strokeJoin = join
            p.strokeMiter = miterLimit
            p.pathEffect = dash?.let { lengths ->
                DashPathEffect(FloatArray(lengths.size) { lengths[it] * scale }, dashOffset * scale)
            }
        }
    }

    /** The transform from the units of the chart to the pixels of the frame, tracked for the shadow, which Android maps by
     *  the current matrix, and for a surface. (A canvas of a window does not tell its matrix.) */
    private class ReplayState(val matrix: Matrix) {
        val stack = ArrayList<Matrix>()
        fun save() = stack.add(Matrix(matrix))
        fun restore() = stack.removeLastOrNull()?.let { matrix.set(it) }
    }

    /** [canvas] has pixels as units, [scale] of them are one unit of the chart. */
    private fun replay(a: IntArray, from: Int, to: Int, canvas: Canvas, scale: Float) {
        val i = IntHolder(from)
        val before = canvas.save()
        canvas.scale(scale, scale)
        replayLoop(a, i, to, canvas, ReplayState(Matrix().apply { setScale(scale, scale) }))
        canvas.restoreToCount(before)
        if (i.value != to) fail(i.value)
    }

    private class IntHolder(var value: Int)

    /** What SAVE keeps and RESTORE brings back, next to the canvas state. */
    private class GState(
        val opacity: Float, val shadowBlur: Float, val shadowX: Float, val shadowY: Float,
        val shadowColor: Int, val blend: Any?
    )

    /** Returns at [to] or behind the END_LAYER that belongs to the present layer. */
    private fun replayLoop(a: IntArray, i: IntHolder, to: Int, canvas: Canvas, state: ReplayState) {
        val paint = PaintSource()
        val stroke = StrokeResource()
        var opacity = 1f
        var shadowBlur = 0f; var shadowX = 0f; var shadowY = 0f; var shadowColor = 0
        var blend: Any? = null // PorterDuffXfermode, BlendMode (29+), or null for source-over
        val saved = ArrayList<GState>()

        val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG)
        val strokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
        val textPaint = Paint(Paint.ANTI_ALIAS_FLAG)
        var ownShadow: OwnShadow? = null

        /** The paint for a fill or stroke: source, opacity, blend and shadow applied. The shape is drawn [scale] times as
         *  large, and [matrix] takes it to pixels. */
        fun prepared(stroking: Boolean, scale: Float, matrix: Matrix): Paint {
            val p = if (stroking) strokePaint else fillPaint
            if (stroking) stroke.applyTo(p, scale)
            val alpha = (if (paint.shader != null) paint.alpha else Color.alpha(paint.color) / 255f) * opacity
            var coverage = 1f
            if (stroking && (alpha < 1f || blend != null)) {
                // Skia draws a line that is not wider than a pixel segment by segment, a wider one as one shape. So the
                // thousands of thin lines of one path would add up where they cross, which they do not on a canvas of a
                // page. Such a line gets a bit more than a pixel, and is as faint as Skia would have made it.
                val width = stroke.lineWidth * scaleOf(state.matrix)
                if (width > 0f && width <= 1f) {
                    coverage = width
                    p.strokeWidth *= 1.001f / width
                }
            }
            if (paint.shader != null) {
                p.shader = paint.shader
                p.color = Color.BLACK
                p.alpha = (alpha.coerceIn(0f, 1f) * coverage * 255).toInt()
            } else {
                p.shader = null
                p.color = paint.color
                p.alpha = (Color.alpha(paint.color) * opacity * coverage).toInt().coerceIn(0, 255)
            }
            applyBlend(p, blend)
            ownShadow = applyShadow(p, shadowBlur, shadowX, shadowY, shadowColor, alpha, matrix, paint.shader != null)
            return p
        }

        /** Draws with [p], and before that the shadow that [applyShadow] could not give to it. */
        fun drawWith(p: Paint, draw: (Paint) -> Unit) {
            ownShadow?.let {
                canvas.save()
                canvas.translate(it.dx, it.dy)
                draw(it.paint)
                canvas.restore()
            }
            draw(p)
        }

        fun drawShape(path: Path, stroking: Boolean) = withPatternClip(canvas, paint) {
            val toPixels = Matrix(state.matrix)
            val inverse = Matrix()
            var scale = 1f
            if (stroking) {
                scale = scaleOf(state.matrix)
                toPixels.setScale(scale, scale)
            }
            if (Color.alpha(shadowColor) == 0 || !toPixels.invert(inverse)) {
                canvas.drawPath(path, prepared(stroking, 1f, state.matrix))
                return@withPatternClip
            }
            // A symbol is a shape of one unit under a large transform. Android blurs a shadow in units, and by half of one at
            // least, so that of a symbol would be much too wide. So not the canvas is scaled, but the shape: a fill gets the
            // whole transform, and a line only its scale, because its width follows the transform in each direction.
            val shape = Path()
            path.transform(toPixels, shape)
            val shader = paint.shader
            val local = Matrix()
            shader?.getLocalMatrix(local)
            shader?.setLocalMatrix(Matrix(local).apply { postConcat(toPixels) })
            canvas.save()
            canvas.concat(inverse)
            drawWith(prepared(stroking, scale, Matrix(state.matrix).apply { preConcat(inverse) })) { canvas.drawPath(shape, it) }
            canvas.restore()
            shader?.setLocalMatrix(local)
        }

        while (i.value < to) {
            val at = i.value
            val op = a[at] and 0xFF
            val count = a[at] ushr 8
            val s = at + 1
            i.value = s + count
            if (i.value > to) fail(at)
            fun need(n: Int) { if (count < n) fail(at) }
            fun f(k: Int) = float(a[s + k])
            fun matrixOf(k: Int) = Matrix().apply {
                setValues(floatArrayOf(f(k), f(k + 2), f(k + 4), f(k + 1), f(k + 3), f(k + 5), 0f, 0f, 1f))
            }
            fun stops(fromArg: Int): Pair<IntArray, FloatArray> {
                val n = (count - fromArg) / 2
                val colors = IntArray(n)
                val offsets = FloatArray(n)
                for (k in 0 until n) {
                    offsets[k] = f(fromArg + k * 2)
                    colors[k] = a[s + fromArg + k * 2 + 1]
                }
                return colors to offsets
            }

            when (op) {
                DrawListFormat.SAVE -> {
                    saved.add(GState(opacity, shadowBlur, shadowX, shadowY, shadowColor, blend))
                    canvas.save()
                    state.save()
                }
                DrawListFormat.RESTORE -> {
                    saved.removeLastOrNull()?.let {
                        opacity = it.opacity
                        shadowBlur = it.shadowBlur; shadowX = it.shadowX; shadowY = it.shadowY
                        shadowColor = it.shadowColor
                        blend = it.blend
                    }
                    canvas.restore()
                    state.restore()
                }
                DrawListFormat.TRANSFORM -> {
                    need(6)
                    val m = matrixOf(0)
                    canvas.concat(m)
                    state.matrix.preConcat(m)
                }
                DrawListFormat.OPACITY -> {
                    need(1)
                    opacity = f(0)
                }
                DrawListFormat.SHADOW -> {
                    need(4)
                    shadowColor = a[s + 3]
                    shadowBlur = f(0); shadowX = f(1); shadowY = f(2)
                }
                DrawListFormat.BLEND -> {
                    need(1)
                    blend = blendOf(a[s])
                }
                DrawListFormat.CLIP_PATH -> {
                    need(1)
                    val path = paths[a[s]] ?: Path()
                    if (count >= 7) {
                        val transformed = Path()
                        path.transform(matrixOf(1), transformed)
                        canvas.clipPath(transformed)
                    } else {
                        canvas.clipPath(path)
                    }
                }
                DrawListFormat.CLIP_ALL -> canvas.clipRect(0f, 0f, 0f, 0f)

                DrawListFormat.PAINT_COLOR -> {
                    need(1)
                    paint.reset()
                    paint.color = a[s]
                }
                DrawListFormat.PAINT_LINEAR_GRADIENT -> {
                    need(4)
                    paint.reset()
                    val (colors, offsets) = stops(4)
                    if (colors.size >= 2) {
                        paint.shader = LinearGradient(f(0), f(1), f(2), f(3), colors, offsets, Shader.TileMode.CLAMP)
                    } else if (colors.size == 1) {
                        paint.color = colors[0]
                    }
                }
                DrawListFormat.PAINT_RADIAL_GRADIENT -> {
                    need(3)
                    paint.reset()
                    val (colors, offsets) = stops(3)
                    val radius = f(2)
                    if (colors.size >= 2 && radius > 0) {
                        paint.shader = RadialGradient(f(0), f(1), radius, colors, offsets, Shader.TileMode.CLAMP)
                    } else if (colors.isNotEmpty()) {
                        paint.color = colors[0]
                    }
                }
                DrawListFormat.PAINT_PATTERN -> {
                    need(8)
                    paint.reset()
                    val bitmap = images[a[s]]
                    if (bitmap != null) {
                        val repeat = a[s + 1]
                        val repeatX = repeat and 1 != 0
                        val repeatY = repeat and 2 != 0
                        val shader = BitmapShader(
                            bitmap,
                            if (repeatX) Shader.TileMode.REPEAT else Shader.TileMode.CLAMP,
                            if (repeatY) Shader.TileMode.REPEAT else Shader.TileMode.CLAMP
                        )
                        // The image, one unit per pixel, is scaled, then rotated, then moved.
                        val local = Matrix()
                        local.setScale(f(6), f(7))
                        local.postRotate(Math.toDegrees(f(5).toDouble()).toFloat())
                        local.postTranslate(f(3), f(4))
                        shader.setLocalMatrix(local)
                        paint.shader = shader
                        paint.alpha = f(2)
                        // CLAMP would smear the edge pixels; cut the directions that do not repeat.
                        if (!repeatX || !repeatY) {
                            val wide = 1e7f
                            paint.patternClip = RectF(
                                if (repeatX) -wide else f(3),
                                if (repeatY) -wide else f(4),
                                if (repeatX) wide else f(3) + bitmap.width * f(6),
                                if (repeatY) wide else f(4) + bitmap.height * f(7)
                            )
                        }
                    }
                }
                DrawListFormat.STROKE_STYLE -> {
                    need(4)
                    stroke.lineWidth = f(0)
                    stroke.cap = when (a[s + 1] and 0xFF) {
                        1 -> Paint.Cap.ROUND
                        2 -> Paint.Cap.SQUARE
                        else -> Paint.Cap.BUTT
                    }
                    stroke.join = when (a[s + 1] ushr 8 and 0xFF) {
                        1 -> Paint.Join.ROUND
                        2 -> Paint.Join.BEVEL
                        else -> Paint.Join.MITER
                    }
                    stroke.miterLimit = f(2)
                    val lengths = FloatArray(count - 4) { f(4 + it) }
                    stroke.dash = if (lengths.isEmpty() || lengths.all { it == 0f }) null
                        else if (lengths.size % 2 == 0) lengths else lengths + lengths
                    stroke.dashOffset = f(3)
                }

                DrawListFormat.FILL_PATH -> {
                    need(1)
                    val path = paths[a[s]] ?: fail(at)
                    drawShape(path, stroking = false)
                }
                DrawListFormat.STROKE_PATH -> {
                    need(1)
                    val path = paths[a[s]] ?: fail(at)
                    drawShape(path, stroking = true)
                }
                DrawListFormat.FILL_RECTS -> {
                    need(2)
                    val packed = rects[a[s]] ?: fail(at)
                    if (a[s + 1] == 1) {
                        // One path: where they overlap, a translucent paint does not add up.
                        val union = Path()
                        var k = 0
                        while (k + 3 < packed.size) {
                            val x = packed[k]; val y = packed[k + 1]; val w = packed[k + 2]; val h = packed[k + 3]
                            k += 4
                            // One missing datum must not poison the batch.
                            if (x.isFinite() && y.isFinite() && w.isFinite() && h.isFinite()) {
                                union.addRect(x, y, x + w, y + h, Path.Direction.CW)
                            }
                        }
                        drawShape(union, stroking = false)
                    } else {
                        val p = prepared(stroking = false, 1f, state.matrix)
                        var k = 0
                        while (k + 3 < packed.size) {
                            val x = packed[k]; val y = packed[k + 1]; val w = packed[k + 2]; val h = packed[k + 3]
                            k += 4
                            if (ownShadow == null) canvas.drawRect(x, y, x + w, y + h, p)
                            else drawWith(p) { canvas.drawRect(x, y, x + w, y + h, it) }
                        }
                    }
                }
                DrawListFormat.DRAW_TEXT -> {
                    need(6)
                    val text = texts[a[s]] ?: fail(at)
                    val font = fonts[a[s + 1]] ?: fail(at)
                    textPaint.typeface = font.typeface
                    textPaint.textSize = font.size
                    if (a[s + 5] == 1) {
                        textPaint.style = Paint.Style.STROKE
                        stroke.applyTo(textPaint)
                    } else {
                        textPaint.style = Paint.Style.FILL
                        textPaint.pathEffect = null
                    }
                    textPaint.shader = null
                    textPaint.color = paint.color
                    textPaint.alpha = (Color.alpha(paint.color) * opacity).toInt().coerceIn(0, 255)
                    applyBlend(textPaint, blend)
                    val alpha = Color.alpha(paint.color) / 255f * opacity
                    applyShadow(textPaint, shadowBlur, shadowX, shadowY, shadowColor, alpha, state.matrix)
                    // One positioned run; alignment and baseline as `ctx.fillText` with textAlign/Baseline.
                    val width = textPaint.measureText(text)
                    val dx = when (a[s + 4] and 0xFF) {
                        1 -> -width / 2
                        2 -> -width
                        else -> 0f
                    }
                    val metrics = textPaint.fontMetrics
                    val dy = when (a[s + 4] ushr 8 and 0xFF) {
                        1 -> -metrics.ascent          // top: the baseline sits `ascent` below y
                        2 -> -(metrics.ascent + metrics.descent) / 2
                        3 -> -metrics.descent
                        else -> 0f                    // alphabetic
                    }
                    canvas.drawText(text, f(2) + dx, f(3) + dy, textPaint)
                }
                DrawListFormat.DRAW_IMAGE -> {
                    need(9)
                    // Not there: the host has not loaded it.
                    val bitmap = images[a[s]]
                    if (bitmap != null) {
                        val source = if (f(3) == 0f) null else Rect(
                            f(1).toInt(), f(2).toInt(), (f(1) + f(3)).toInt(), (f(2) + f(4)).toInt()
                        )
                        val dest = RectF(f(5), f(6), f(5) + f(7), f(6) + f(8))
                        val p = fillPaint
                        p.shader = null
                        p.pathEffect = null
                        p.color = Color.BLACK
                        p.alpha = (opacity.coerceIn(0f, 1f) * 255).toInt()
                        p.isFilterBitmap = true
                        applyBlend(p, blend)
                        // (In pixels, as in drawShape: an image can be a symbol.)
                        val scale = scaleOf(state.matrix)
                        if (Color.alpha(shadowColor) == 0 || scale <= 0f || !scale.isFinite()) {
                            p.clearShadowLayer()
                            canvas.drawBitmap(bitmap, source, dest, p)
                        } else {
                            canvas.save()
                            canvas.scale(1 / scale, 1 / scale)
                            val matrix = Matrix(state.matrix).apply { preScale(1 / scale, 1 / scale) }
                            ownShadow = applyShadow(p, shadowBlur, shadowX, shadowY, shadowColor, opacity, matrix, true)
                            dest.set(dest.left * scale, dest.top * scale, dest.right * scale, dest.bottom * scale)
                            drawWith(p) { canvas.drawBitmap(bitmap, source, dest, it) }
                            canvas.restore()
                        }
                    }
                }

                DrawListFormat.BEGIN_LAYER -> {
                    // An empty surface of the size of the frame; the transform and the clip stay, the
                    // inner replay starts with fresh paint, opacity, shadow and blend.
                    val before = canvas.saveCount
                    val depth = state.stack.size
                    val resume = Matrix(state.matrix)
                    canvas.saveLayer(null, null)
                    replayLoop(a, i, to, canvas, state)
                    canvas.restoreToCount(before)
                    while (state.stack.size > depth) state.stack.removeAt(state.stack.size - 1)
                    state.matrix.set(resume)
                    paint.reset()
                    stroke.lineWidth = 0f
                    stroke.cap = Paint.Cap.BUTT
                    stroke.join = Paint.Join.MITER
                    stroke.miterLimit = 10f
                    stroke.dash = null
                }
                DrawListFormat.END_LAYER -> return
                DrawListFormat.DRAW_SURFACE -> {
                    need(1)
                    val surface = surfaces[a[s]]
                    val inverse = Matrix()
                    if (surface != null && state.matrix.invert(inverse)) {
                        // Over the whole frame, in raw pixels, whatever the transform is.
                        canvas.save()
                        canvas.concat(inverse)
                        canvas.drawBitmap(surface, 0f, 0f, null)
                        canvas.restore()
                    }
                }
                else -> fail(at)
            }
        }
    }

    private inline fun withPatternClip(canvas: Canvas, paint: PaintSource, draw: () -> Unit) {
        val clip = paint.patternClip
        if (clip == null) {
            draw()
            return
        }
        canvas.save()
        canvas.clipRect(clip)
        draw()
        canvas.restore()
    }

    private val matrixValues = FloatArray(9)

    /** How many units of its target are one of [matrix], as the mean of the directions */
    private fun scaleOf(matrix: Matrix): Float {
        matrix.getValues(matrixValues)
        val determinant = matrixValues[0] * matrixValues[4] - matrixValues[1] * matrixValues[3]
        return kotlin.math.sqrt(kotlin.math.abs(determinant))
    }

    private fun applyBlend(p: Paint, blend: Any?) {
        when {
            blend == null -> {
                p.xfermode = null
                if (Build.VERSION.SDK_INT >= 29) p.blendMode = null
            }
            blend is PorterDuffXfermode -> p.xfermode = blend
            Build.VERSION.SDK_INT >= 29 && blend is BlendMode -> p.blendMode = blend
            else -> p.xfermode = null
        }
    }

    /** 0 source-over … 19 xor of the BLEND instruction. */
    private fun blendOf(mode: Int): Any? = when (mode) {
        1 -> PorterDuffXfermode(PorterDuff.Mode.ADD)       // lighter
        2 -> PorterDuffXfermode(PorterDuff.Mode.MULTIPLY)
        3 -> PorterDuffXfermode(PorterDuff.Mode.SCREEN)
        4 -> PorterDuffXfermode(PorterDuff.Mode.OVERLAY)
        5 -> PorterDuffXfermode(PorterDuff.Mode.DARKEN)
        6 -> PorterDuffXfermode(PorterDuff.Mode.LIGHTEN)
        7 -> on29(BlendMode.COLOR_DODGE)
        8 -> on29(BlendMode.COLOR_BURN)
        9 -> on29(BlendMode.HARD_LIGHT)
        10 -> on29(BlendMode.SOFT_LIGHT)
        11 -> on29(BlendMode.DIFFERENCE)
        12 -> on29(BlendMode.EXCLUSION)
        13 -> on29(BlendMode.HUE)
        14 -> on29(BlendMode.SATURATION)
        15 -> on29(BlendMode.COLOR)
        16 -> on29(BlendMode.LUMINOSITY)
        17 -> PorterDuffXfermode(PorterDuff.Mode.DST_OUT)  // destination-out
        18 -> PorterDuffXfermode(PorterDuff.Mode.SRC)      // copy
        19 -> PorterDuffXfermode(PorterDuff.Mode.XOR)
        else -> null
    }

    /** These modes exist only from API 29; below, the draw falls back to source-over. */
    private fun on29(mode: BlendMode): Any? = if (Build.VERSION.SDK_INT >= 29) mode else null

    /** A shadow of a shape or a bitmap with colors of its own: the same drawn with [paint], and moved */
    private class OwnShadow(val paint: Paint, val dx: Float, val dy: Float)

    /** The shadow is in the units of the frame, whatever the transform is — but `setShadowLayer`
     *  follows the current matrix, so the offset goes through the inverse and the radius is divided by
     *  the scale. `sourceAlpha` is the paint's: the shadow's alpha is the color's times the paint's, so what is
     *  transparent has no shadow. With [hasColors], the paint gets no shadow, but it is returned. */
    private fun applyShadow(
        p: Paint, blur: Float, dx: Float, dy: Float, color: Int, sourceAlpha: Float, matrix: Matrix, hasColors: Boolean = false
    ): OwnShadow? {
        p.clearShadowLayer()
        val alpha = (Color.alpha(color) * sourceAlpha.coerceIn(0f, 1f)).toInt().coerceIn(0, 255)
        val scale = scaleOf(matrix)
        val inverse = Matrix()
        if (alpha == 0 || scale <= 0f || !scale.isFinite() || !matrix.invert(inverse)) return null
        // Wanted in device pixels: offset * dpr, and the canvas blur as the radius of Android, which blurs by
        // 0.57735 * radius + 0.5 units.
        val offset = floatArrayOf(dx * dpr.toFloat(), dy * dpr.toFloat())
        inverse.mapVectors(offset)
        val sigma = blur * dpr.toFloat() / 2
        val radius = (sigma / scale - 0.5f).coerceAtLeast(0.01f) / 0.57735f
        if (!hasColors) {
            p.setShadowLayer(radius, offset[0], offset[1], (color and 0xFFFFFF) or (alpha shl 24))
            return null
        }
        val shadow = Paint(p)
        // The color, as opaque as the source with the alpha of the paint
        shadow.colorFilter = PorterDuffColorFilter(color, PorterDuff.Mode.SRC_IN)
        shadow.maskFilter = BlurMaskFilter(radius, BlurMaskFilter.Blur.NORMAL)
        return OwnShadow(shadow, offset[0], offset[1])
    }
}

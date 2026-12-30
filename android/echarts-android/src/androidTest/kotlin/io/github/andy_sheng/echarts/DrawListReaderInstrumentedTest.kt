// The Canvas player over a hand-built frame, checked pixel by pixel on the device.

package io.github.andy_sheng.echarts

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import androidx.test.ext.junit.runners.AndroidJUnit4
import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class DrawListReaderInstrumentedTest {

    private fun f(value: Float): Int = value.toRawBits()

    @Test
    fun aFrameReplaysOntoABitmap() {
        val resources = intArrayOf(
            // A square path from 10,10 to 90,90.
            DrawListFormat.DEFINE_PATH, 14, 1,
            DrawListFormat.MOVE, f(10f), f(10f),
            DrawListFormat.LINE, f(90f), f(10f),
            DrawListFormat.LINE, f(90f), f(90f),
            DrawListFormat.LINE, f(10f), f(90f),
            DrawListFormat.CLOSE,
            // One rect in the top left corner.
            DrawListFormat.DEFINE_RECTS, 5, 1, f(0f), f(0f), f(8f), f(8f),
        )
        val drawing = intArrayOf(
            DrawListFormat.PAINT_COLOR or (1 shl 8), Color.RED,
            DrawListFormat.FILL_PATH or (1 shl 8), 1,
            DrawListFormat.PAINT_COLOR or (1 shl 8), Color.BLUE,
            DrawListFormat.FILL_RECTS or (2 shl 8), 1, 0,
        )
        val frame = intArrayOf(
            DrawListFormat.MAGIC, DrawListFormat.VERSION,
            f(100f), f(100f), f(1f), Color.WHITE, resources.size, drawing.size,
        ) + resources + drawing

        val reader = DrawListReader()
        reader.load(frame)
        assertEquals(100.0, reader.width, 0.0)
        assertEquals(1.0, reader.dpr, 0.0)
        assertEquals(Color.WHITE, reader.background)

        val bitmap = Bitmap.createBitmap(100, 100, Bitmap.Config.ARGB_8888)
        bitmap.eraseColor(reader.background)
        reader.draw(Canvas(bitmap))

        assertEquals(Color.RED, bitmap.getPixel(50, 50))
        assertEquals(Color.BLUE, bitmap.getPixel(4, 4))
        assertEquals(Color.WHITE, bitmap.getPixel(95, 95))
    }

    /** The shadow does not depend on the transform: a symbol is a small shape that is scaled. */
    @Test
    fun theShadowOfAScaledShape() {
        val size = 40f
        /** A square of [units] in the middle, scaled to 40 × 40 */
        fun square(units: Float, paint: IntArray, stroking: Boolean): Bitmap {
            val u = f(units)
            val resources = intArrayOf(
                DrawListFormat.DEFINE_PATH, 14, 1,
                DrawListFormat.MOVE, f(0f), f(0f), DrawListFormat.LINE, u, f(0f), DrawListFormat.LINE, u, u,
                DrawListFormat.LINE, f(0f), u, DrawListFormat.CLOSE,
            )
            val scale = f(size / units)
            return draw(resources, intArrayOf(
                DrawListFormat.TRANSFORM or (6 shl 8), scale, f(0f), f(0f), scale, f(30f), f(30f),
                DrawListFormat.SHADOW or (4 shl 8), f(8f), f(4f), f(4f), Color.BLACK,
            ) + paint + intArrayOf((if (stroking) DrawListFormat.STROKE_PATH else DrawListFormat.FILL_PATH) or (1 shl 8), 1))
        }
        fun assertSame(what: String, stroking: Boolean = false, paint: (units: Float) -> IntArray) {
            val expected = square(size, paint(size), stroking)
            assertNotEquals("$what has a shadow", Color.WHITE, expected.getPixel(73, 73))
            for (units in listOf(1f, 400f)) {
                val scaled = square(units, paint(units), stroking)
                for (y in 0 until 100) for (x in 0 until 100) {
                    val (a, b) = expected.getPixel(x, y) to scaled.getPixel(x, y)
                    val difference = maxOf(
                        abs(Color.red(a) - Color.red(b)), abs(Color.green(a) - Color.green(b)), abs(Color.blue(a) - Color.blue(b)))
                    assertTrue("$what of $units units at $x, $y: ${Integer.toHexString(a)} ${Integer.toHexString(b)}", difference <= 6)
                }
            }
        }
        assertSame("a color") { intArrayOf(DrawListFormat.PAINT_COLOR or (1 shl 8), Color.RED) }
        assertSame("a gradient") {
            intArrayOf(
                DrawListFormat.PAINT_LINEAR_GRADIENT or (8 shl 8), f(0f), f(0f), f(it), f(0f), f(0f), Color.RED, f(1f), Color.BLUE)
        }
        assertSame("a dashed line", stroking = true) {
            intArrayOf(
                DrawListFormat.PAINT_COLOR or (1 shl 8), Color.BLUE,
                DrawListFormat.STROKE_STYLE or (6 shl 8), f(it / 10), 0, f(10f), f(it / 20), f(it / 5), f(it / 10))
        }
    }

    /** As on a canvas of a page: one path covers a pixel once, however thin its lines are and however often they cross it. */
    @Test
    fun theLinesOfAPathDoNotAddUp() {
        fun strokeOf(times: Int, width: Float): Int {
            var path = intArrayOf()
            repeat(times) { path += intArrayOf(DrawListFormat.MOVE, f(0f), f(50.5f), DrawListFormat.LINE, f(100f), f(50.5f)) }
            val resources = intArrayOf(DrawListFormat.DEFINE_PATH, path.size + 1, 1) + path
            val drawing = intArrayOf(
                DrawListFormat.PAINT_COLOR or (1 shl 8), Color.argb(51, 0, 0, 0),
                DrawListFormat.STROKE_STYLE or (4 shl 8), f(width), 0, f(10f), f(0f),
                DrawListFormat.STROKE_PATH or (1 shl 8), 1,
            )
            return Color.red(draw(resources, drawing).getPixel(50, 50))
        }
        assertEquals(204.0, strokeOf(1, 1f).toDouble(), 3.0)
        assertEquals(204.0, strokeOf(20, 1f).toDouble(), 3.0)
        assertEquals("half of a pixel", 230.0, strokeOf(1, 0.5f).toDouble(), 3.0)
        assertEquals("half of a pixel", 230.0, strokeOf(20, 0.5f).toDouble(), 3.0)
    }

    /** What a frame of 100 × 100 looks like */
    private fun draw(resources: IntArray, drawing: IntArray): Bitmap {
        val reader = DrawListReader()
        reader.load(
            intArrayOf(
                DrawListFormat.MAGIC, DrawListFormat.VERSION,
                f(100f), f(100f), f(1f), Color.WHITE, resources.size, drawing.size,
            ) + resources + drawing
        )
        val bitmap = Bitmap.createBitmap(100, 100, Bitmap.Config.ARGB_8888)
        bitmap.eraseColor(Color.WHITE)
        reader.draw(Canvas(bitmap))
        return bitmap
    }

    /** As on a canvas of a page: the shadow is as opaque as what it belongs to. */
    @Test
    fun theShadowOfATransparentColor() {
        /** The pixel below and inside of a rect with a black shadow */
        fun shadowOf(color: Int): Pair<Int, Int> {
            val resources = intArrayOf(DrawListFormat.DEFINE_RECTS, 5, 1, f(10f), f(10f), f(80f), f(40f))
            val drawing = intArrayOf(
                DrawListFormat.SHADOW or (4 shl 8), f(0f), f(0f), f(40f), Color.BLACK,
                DrawListFormat.PAINT_COLOR or (1 shl 8), color,
                DrawListFormat.FILL_RECTS or (2 shl 8), 1, 0,
            )
            val bitmap = draw(resources, drawing)
            return bitmap.getPixel(50, 75) to bitmap.getPixel(50, 25)
        }
        assertEquals(Color.BLACK to Color.RED, shadowOf(Color.RED))
        assertEquals("nothing is there", Color.WHITE to Color.WHITE, shadowOf(Color.TRANSPARENT))
        assertEquals("half of it", 127.0, Color.red(shadowOf(Color.argb(128, 255, 0, 0)).first).toDouble(), 4.0)
    }

    /** As on a canvas of a page: the color of a shadow is its own, whatever paints the shape. */
    @Test
    fun theShadowOfAGradient() {
        /** The pixels below a rect with a blue shadow, on the left and on the right */
        fun shadowOf(from: Int, to: Int): Pair<Int, Int> {
            val resources = intArrayOf(DrawListFormat.DEFINE_RECTS, 5, 1, f(0f), f(10f), f(100f), f(40f))
            val bitmap = draw(resources, intArrayOf(
                DrawListFormat.SHADOW or (4 shl 8), f(0f), f(0f), f(40f), Color.BLUE,
                DrawListFormat.PAINT_LINEAR_GRADIENT or (8 shl 8), f(0f), f(0f), f(100f), f(0f), f(0f), from, f(1f), to,
                DrawListFormat.FILL_RECTS or (2 shl 8), 1, 0,
            ))
            return bitmap.getPixel(1, 75) to bitmap.getPixel(98, 75)
        }
        assertEquals(Color.BLUE to Color.BLUE, shadowOf(Color.RED, Color.GREEN))
        val (left, right) = shadowOf(Color.RED, Color.argb(0, 255, 0, 0))
        assertTrue("it is as faint as the gradient: ${Integer.toHexString(left)} ${Integer.toHexString(right)}",
            Color.red(left) < 10 && Color.red(right) > 245)
    }

    @Test
    fun theShadowOfAnImage() {
        val resources = intArrayOf(DrawListFormat.DEFINE_IMAGE_PIXELS, 5, 1, 2, 1, Color.RED, Color.TRANSPARENT)
        val bitmap = draw(resources, intArrayOf(
            DrawListFormat.SHADOW or (4 shl 8), f(4f), f(0f), f(40f), Color.BLUE,
            DrawListFormat.DRAW_IMAGE or (9 shl 8), 1, f(0f), f(0f), f(0f), f(0f), f(0f), f(10f), f(100f), f(40f),
        ))
        assertEquals(Color.RED to Color.BLUE, bitmap.getPixel(10, 25) to bitmap.getPixel(10, 75))
        assertEquals("beside it", Color.WHITE to Color.WHITE, bitmap.getPixel(95, 25) to bitmap.getPixel(95, 75))
    }

    /** Also on a phone whose user has chosen a font for everything */
    @Test
    fun theLettersOfAMonospacedFontAreEquallyWide() {
        for (font in listOf("40px monospace", "bold 40px monospace")) {
            assertEquals(font, EChartsPlatform.measureText("iiii", font), EChartsPlatform.measureText("MMMM", font), 0.01)
        }
    }
}

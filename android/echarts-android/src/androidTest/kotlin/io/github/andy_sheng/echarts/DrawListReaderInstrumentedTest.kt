// The Canvas player over a hand-built frame, checked pixel by pixel on the device.

package io.github.andy_sheng.echarts

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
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
}

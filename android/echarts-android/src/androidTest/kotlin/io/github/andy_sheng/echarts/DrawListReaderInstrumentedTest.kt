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
}

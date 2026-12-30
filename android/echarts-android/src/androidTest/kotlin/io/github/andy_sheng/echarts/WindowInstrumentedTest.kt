// What the GPU paints in a window is what the bitmap of the chart has.

package io.github.andy_sheng.echarts

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Rect
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import android.view.PixelCopy
import android.widget.FrameLayout
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class WindowInstrumentedTest : ChartTest() {

    private val behind = Color.rgb(255, 240, 200)
    private val density = context.resources.displayMetrics.density

    private fun inWindow(body: (TestActivity, EChartsView) -> Unit) {
        ActivityScenario.launch(TestActivity::class.java).use { scenario ->
            lateinit var activity: TestActivity
            lateinit var view: EChartsView
            scenario.onActivity {
                activity = it
                view = EChartsView(it)
                val parent = FrameLayout(it)
                parent.setBackgroundColor(behind)
                parent.addView(view, FrameLayout.LayoutParams((340 * density).toInt(), (300 * density).toInt()).apply {
                    topMargin = (60 * density).toInt()
                    leftMargin = 7
                })
                it.setContentView(parent)
            }
            wait { if (view.isLaidOut) true else null }
            body(activity, view)
        }
    }

    /** The pixels of the view on the screen */
    private fun screen(activity: TestActivity, view: EChartsView): Bitmap {
        val pixels = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
        val done = CountDownLatch(1)
        var result = -1
        onMain {
            val at = IntArray(2)
            view.getLocationInWindow(at)
            val place = Rect(at[0], at[1], at[0] + view.width, at[1] + view.height)
            PixelCopy.request(activity.window, place, pixels, { result = it; done.countDown() }, Handler(Looper.getMainLooper()))
        }
        assertTrue(done.await(5, TimeUnit.SECONDS))
        assertEquals(PixelCopy.SUCCESS, result)
        return pixels
    }

    /** The part of the pixels that differ clearly. Edges are smoothed in another way. */
    private fun difference(activity: TestActivity, view: EChartsView): Double {
        // The last frame stays, also of an animation without an end.
        onMain { view.chart.setVisible(false) }
        SystemClock.sleep(80)
        val shown = screen(activity, view)
        val expected = Bitmap.createBitmap(shown.width, shown.height, Bitmap.Config.ARGB_8888)
        onMain {
            val canvas = Canvas(expected)
            canvas.drawColor(behind)
            canvas.drawBitmap(view.chart.bitmap!!, 0f, 0f, null)
            view.chart.setVisible(true)
        }
        val a = IntArray(shown.width * shown.height).also { shown.getPixels(it, 0, shown.width, 0, 0, shown.width, shown.height) }
        val b = IntArray(a.size).also { expected.getPixels(it, 0, shown.width, 0, 0, shown.width, shown.height) }
        return a.indices.count { i ->
            (0..16 step 8).any { abs((a[i] shr it and 255) - (b[i] shr it and 255)) > 48 }
        }.toDouble() / a.size
    }

    private fun show(view: EChartsView, body: EChartsChart.() -> Unit) {
        onMain { view.chart.body() }
        SystemClock.sleep(80)
    }

    @Test
    fun theExamplesOfTheDemo() = inWindow { activity, view ->
        val assets = InstrumentationRegistry.getInstrumentation().context.assets
        fun text(name: String) = assets.open(name).bufferedReader().use { it.readText() }
        EChartsChart.registerMap("island", text("maps/island.json"))
        val differences = assets.list("examples")!!.sorted().associateWith { name ->
            show(view) {
                setOptionJson(text("examples/$name"), notMerge = true)
                setOption(mapOf("animation" to false))
            }
            difference(activity, view)
        }
        Log.i("WindowTest", differences.toList().sortedByDescending { it.second }.joinToString { "%s %.4f".format(it.first, it.second) })
        assertTrue(differences.size > 40)
        assertEquals(emptyMap<String, Double>(), differences.filter { it.value > 0.01 })
    }

    @Test
    fun aBlendModeErasesOnlyTheChart() = inWindow { activity, view ->
        fun circle(x: Int, style: Map<String, Any?>) = mapOf(
            "type" to "circle", "shape" to mapOf("cx" to x, "cy" to 150, "r" to 60), "style" to style
        )
        show(view) {
            setOption(mapOf("backgroundColor" to "#336699", "graphic" to listOf(
                circle(100, mapOf("fill" to "#ffcc00", "shadowBlur" to 20, "shadowColor" to "#000", "shadowOffsetY" to 10)),
                circle(140, mapOf("fill" to "#000", "blend" to "destination-out"))
            )))
        }
        val shown = screen(activity, view)
        assertEquals("the parent is seen through the hole", behind, shown.getPixel((160 * density).toInt(), (150 * density).toInt()))
        assertEquals(Color.rgb(0x33, 0x66, 0x99), shown.getPixel((300 * density).toInt(), (20 * density).toInt()))
        val different = difference(activity, view)
        assertTrue("$different", different < 0.005)
    }

    @Test
    fun aProgressiveSeriesIsOnASurface() = inWindow { activity, view ->
        show(view) {
            setOption(mapOf(
                "animation" to false, "xAxis" to emptyMap<String, Any?>(), "yAxis" to emptyMap<String, Any?>(),
                "series" to listOf(mapOf(
                    "type" to "scatter", "symbolSize" to 4, "progressive" to 200, "progressiveThreshold" to 500,
                    "data" to List(3000) { listOf(it % 60, it / 60) }
                ))
            ))
        }
        wait { if (view.chart.wantsFrames) null else true }
        assertEquals(1, view.chart.reader.resourceCounts["surfaces"])
        val different = difference(activity, view)
        assertTrue("$different", different < 0.01)
    }

    @Test
    fun aResolutionOfItsOwn() = inWindow { activity, view ->
        show(view) {
            setOption(mapOf("animation" to false, "backgroundColor" to "#336699", "title" to mapOf("text" to "Title")))
        }
        onMain { view.devicePixelRatio = 1.0 }
        SystemClock.sleep(80)
        onMain { assertEquals(340, view.chart.bitmap!!.width) }
        assertEquals(Color.rgb(0x33, 0x66, 0x99), screen(activity, view).getPixel(view.width - 20, view.height - 20))
    }
}

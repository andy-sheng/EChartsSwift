// Fingers on a chart in a scroll view: who gets the gesture, and what the chart does with it.

package io.github.andy_sheng.echarts

import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.widget.LinearLayout
import android.widget.ScrollView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class TouchInstrumentedTest : ChartTest() {

    private val density = context.resources.displayMetrics.density

    /** Moves the fingers from one place to the other. The places are in dp from the corner of [view]. */
    private fun drag(view: View, vararg fingers: Pair<Pair<Int, Int>, Pair<Int, Int>>, steps: Int = 20) {
        val corner = IntArray(2)
        onMain { view.getLocationOnScreen(corner) }
        val began = SystemClock.uptimeMillis()
        fun send(action: Int, count: Int, part: Float) {
            val ids = Array(count) { MotionEvent.PointerProperties().apply { id = it; toolType = MotionEvent.TOOL_TYPE_FINGER } }
            val places = Array(count) {
                val (from, to) = fingers[it]
                MotionEvent.PointerCoords().apply {
                    x = corner[0] + (from.first + (to.first - from.first) * part) * density
                    y = corner[1] + (from.second + (to.second - from.second) * part) * density
                    pressure = 1f
                    size = 1f
                }
            }
            val event = MotionEvent.obtain(
                began, SystemClock.uptimeMillis(), action, count, ids, places, 0, 0, 1f, 1f, 0, 0,
                InputDevice.SOURCE_TOUCHSCREEN, 0
            )
            InstrumentationRegistry.getInstrumentation().sendPointerSync(event)
            event.recycle()
        }
        fun other(action: Int, index: Int) = action or (index shl MotionEvent.ACTION_POINTER_INDEX_SHIFT)
        send(MotionEvent.ACTION_DOWN, 1, 0f)
        for (i in 1 until fingers.size) send(other(MotionEvent.ACTION_POINTER_DOWN, i), i + 1, 0f)
        for (step in 1..steps) {
            SystemClock.sleep(12)
            send(MotionEvent.ACTION_MOVE, fingers.size, step / steps.toFloat())
        }
        // (A finger that rests before it goes up does not throw the list.)
        SystemClock.sleep(150)
        send(MotionEvent.ACTION_MOVE, fingers.size, 1f)
        for (i in fingers.size - 1 downTo 1) send(other(MotionEvent.ACTION_POINTER_UP, i), i + 1, 1f)
        send(MotionEvent.ACTION_UP, 1, 1f)
    }

    private fun bars(vararg more: Pair<String, Any?>) = mapOf(
        "animation" to false,
        "grid" to mapOf("left" to 40, "right" to 20, "top" to 20, "bottom" to 40),
        "xAxis" to mapOf("data" to listOf("a", "b", "c", "d", "e", "f", "g", "h", "i", "j")),
        "yAxis" to emptyMap<String, Any?>(),
        "series" to listOf(mapOf("type" to "bar", "data" to listOf(1, 2, 3, 4, 5, 6, 7, 8, 9, 10))),
        *more
    )

    @Test
    fun aChartWithUnitsOfItsOwn() = onMain {
        val view = EChartsView(context)
        view.pixelsPerUnit = 0.5
        view.layout(0, 0, 350, 200)
        assertEquals(700.0, view.chart.width, 0.0)
        assertEquals(400.0, view.chart.height, 0.0)
        assertEquals("sharp in the view", 0.5, view.chart.devicePixelRatio, 0.0)
        view.chart.setOption(bars())

        val places = ArrayList<Any?>()
        view.chart.zr.on("mousedown") { places += it["offsetX"]; places += it["offsetY"] }
        val now = SystemClock.uptimeMillis()
        val event = MotionEvent.obtain(now, now, MotionEvent.ACTION_DOWN, 100f, 50f, 0)
        view.dispatchTouchEvent(event)
        event.recycle()
        assertEquals(listOf(200.0, 100.0), places.map { (it as Number).toDouble() })

        view.pixelsPerUnit = null
        assertEquals(350.0 / density, view.chart.width, 0.01)
        view.dispose()
    }

    @Test
    fun aDragScrollsTheListUnlessTheChartUsesIt() {
        ActivityScenario.launch(TestActivity::class.java).use { scenario ->
            lateinit var scroller: ScrollView
            lateinit var plain: EChartsView
            lateinit var zoomed: EChartsView
            scenario.onActivity { activity ->
                plain = EChartsView(activity)
                zoomed = EChartsView(activity)
                val height = (240 * density).toInt()
                scroller = ScrollView(activity).apply {
                    // (below the bar of the system)
                    setPadding(0, (60 * density).toInt(), 0, 0)
                    addView(LinearLayout(activity).apply {
                        orientation = LinearLayout.VERTICAL
                        addView(plain, LinearLayout.LayoutParams.MATCH_PARENT, height)
                        addView(zoomed, LinearLayout.LayoutParams.MATCH_PARENT, height)
                        addView(View(activity), LinearLayout.LayoutParams.MATCH_PARENT, 6 * height)
                    })
                }
                activity.setContentView(scroller)
            }
            val clicks = ArrayList<Any?>()
            val tips = ArrayList<Any?>()
            onMain {
                plain.chart.setOption(bars("tooltip" to mapOf("trigger" to "axis")))
                plain.chart.on("click") { clicks.add(it["name"]) }
                plain.chart.on("showTip") { tips.add(it["dataIndex"]) }
                zoomed.chart.setOption(bars("dataZoom" to listOf(mapOf("type" to "inside", "start" to 20, "end" to 80))))
            }
            wait { if (zoomed.chart.bitmap != null) true else null }
            fun scrolled(): Int {
                var y = 0
                onMain { y = scroller.scrollY; scroller.scrollTo(0, 0) }
                return (y / density).toInt()
            }

            // Along the empty space above the bars: the tooltip follows the finger, and nothing scrolls.
            drag(plain, (60 to 30) to (200 to 32))
            assertEquals(0, scrolled())
            val followed = tips.map { (it as Number).toInt() }
            assertTrue("$followed", followed.toSet().size >= 3 && followed == followed.sorted())

            // Up and down, the list scrolls, and it does not matter that the finger is on a bar. That is no click.
            val last = (plain.width / density).toInt() - 50
            drag(plain, (last to 190) to (last to 60))
            assertTrue(scrolled() > 80)
            assertEquals(emptyList<Any?>(), clicks)

            // The zoom keeps every drag, and a pinch with two fingers changes its range.
            fun range(): List<Double> {
                var zoom: Map<*, *> = emptyMap<String, Any?>()
                onMain { zoom = (zoomed.chart.option!!["dataZoom"] as List<*>)[0] as Map<*, *> }
                return listOf("start", "end").map { (zoom[it] as Number).toDouble() }
            }
            assertEquals(listOf(20.0, 80.0), range())
            drag(zoomed, (200 to 40) to (150 to 160))
            assertEquals(0, scrolled())
            val moved = range()
            assertTrue("$moved", moved[0] > 21 && Math.abs(moved[1] - moved[0] - 60) < 1e-6)
            drag(zoomed, (150 to 80) to (90 to 40), (210 to 120) to (270 to 160))
            assertEquals(0, scrolled())
            val pinched = range()
            assertTrue("$pinched", pinched[1] - pinched[0] < 45 && pinched[0] > moved[0])

            // A chart that is switched off lets the touches through.
            tips.clear()
            onMain { plain.isEnabled = false }
            drag(plain, (60 to 30) to (200 to 32))
            assertEquals(emptyList<Any?>(), tips)
            onMain {
                plain.dispose()
                zoomed.dispose()
            }
        }
    }
}

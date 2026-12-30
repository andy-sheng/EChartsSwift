// A whole chart over the border on the device: it draws, answers touch, calls back and lets go.
// rust/crates/ffi/tests/api.rs runs the same story through the plain C interface.

package io.github.andy_sheng.echarts

import android.graphics.Color
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class EChartsChartInstrumentedTest : ChartTest() {

    @Test
    fun theViewDescribesTheChart() = onMain {
        val view = EChartsView(context)
        view.chart.setOption(mapOf("series" to listOf(mapOf("type" to "pie", "data" to listOf(1, 2)))))
        view.layout(0, 0, 600, 400)
        assertNull(view.contentDescription)
        assertFalse(view.isImportantForAccessibility)
        view.chart.setOption(mapOf("aria" to mapOf("enabled" to true), "title" to mapOf("text" to "Sales")))
        val label = view.contentDescription!!
        assertTrue("$label", "Sales" in label)
        assertTrue(view.isImportantForAccessibility)
        view.contentDescription = "Of the app"
        assertEquals("Of the app", view.contentDescription)
        view.dispose()
    }

    /** An app sets the option in `onCreate`, long before there is a size. */
    @Test
    fun theFirstLayoutOfAViewPlaysTheAnimation() = onMain {
        val view = EChartsView(context)
        val chart = view.chart
        chart.setOption(mapOf("xAxis" to mapOf("data" to listOf("a")), "yAxis" to emptyMap<String, Any?>(),
            "series" to listOf(mapOf("type" to "bar", "data" to listOf(1)))))
        assertFalse(chart.wantsFrames)
        assertNull(chart.getImage())
        view.layout(0, 0, 600, 400)
        fun frames() = generateSequence { if (chart.wantsFrames) chart.frame() else null }.take(300).count()
        val first = frames()
        assertTrue("$first", first > 20)
        // The next size is there at once.
        view.layout(0, 0, 400, 400)
        val second = frames()
        assertTrue("$second", second < 20)
        assertEquals(400, chart.bitmap!!.width)
        view.dispose()
    }

    @Test
    fun aViewHasAThemeAndALocale() = onMain {
        val view = EChartsView(context, theme = mapOf("backgroundColor" to "#102030"), locale = "ZH")
        view.chart.setOption(mapOf("aria" to mapOf("enabled" to true), "animation" to false,
            "series" to listOf(mapOf("type" to "pie", "data" to listOf(1)))))
        view.layout(0, 0, 300, 300)
        assertEquals(0xff102030.toInt(), view.chart.getImage()!!.getPixel(1, 1))
        assertTrue(view.chart.ariaLabel!!, view.chart.ariaLabel!!.contains("饼图"))
        view.dispose()
    }

    @Test
    fun aChartDrawsAnswersTouchAndLetsGo() {
        val results = HashMap<String, Any?>()
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val context = InstrumentationRegistry.getInstrumentation().targetContext
            val chart = EChartsChart(context, 300.0, 300.0, 2.0)
            val formatted = ArrayList<Any?>()
            chart.setOption(
                mapOf(
                    "animation" to false,
                    "backgroundColor" to "#ffffff",
                    "xAxis" to mapOf(
                        "type" to "category",
                        "data" to listOf("a", "b", "c"),
                        "axisLabel" to mapOf(
                            "formatter" to { arguments: List<Any?> ->
                                formatted.add(arguments.firstOrNull())
                                "${arguments.firstOrNull()}"
                            },
                        ),
                    ),
                    "yAxis" to emptyMap<String, Any?>(),
                    "series" to listOf(mapOf("type" to "bar", "data" to listOf(3, 1, 2))),
                )
            )
            var frames = 0
            while (chart.wantsFrames && frames < 300) {
                chart.frame()
                frames += 1
            }
            results["frames settle"] = !chart.wantsFrames
            results["formatted"] = formatted.toList()
            val bitmap = chart.bitmap
            results["bitmap size"] = bitmap?.let { it.width to it.height }

            val clicks = ArrayList<Map<String, Any?>>()
            chart.on("click") { clicks.add(it) }
            val bar = chart.convertToPixel(mapOf("seriesIndex" to 0), listOf(0, 1.5)) as? List<*>
            results["bar found"] = bar != null
            if (bar != null) {
                val x = (bar[0] as Number).toDouble()
                val y = (bar[1] as Number).toDouble()
                results["bar touch used"] = chart.touch(TouchPhase.BEGAN, doubleArrayOf(1.0, x, y))
                chart.touch(TouchPhase.ENDED, doubleArrayOf(1.0, x, y))
                results["bar pixel"] = bitmap?.getPixel((x * 2).toInt(), (y * 2).toInt())
                results["contains bar"] = chart.containPixel(mapOf("gridIndex" to 0), x, y)
            }
            results["clicks"] = clicks.toList()
            val corner = doubleArrayOf(2.0, 1.0, 1.0)
            results["empty touch used"] = chart.touch(TouchPhase.BEGAN, corner)
            chart.touch(TouchPhase.CANCELLED, corner)

            chart.dispose()
            results["disposed"] = chart.isDisposed
            results["wants frames after"] = chart.wantsFrames
        }

        assertEquals(true, results["frames settle"])
        assertEquals(listOf("a", "b", "c"), (results["formatted"] as List<*>).take(3))
        assertEquals(600 to 600, results["bitmap size"])
        assertEquals(true, results["bar found"])
        assertEquals("nothing drags a bar, so a list may scroll", false, results["bar touch used"])
        assertEquals(true, results["contains bar"])
        assertNotNull(results["bar pixel"])
        assertNotEquals(Color.WHITE, results["bar pixel"])
        val clicks = results["clicks"] as List<*>
        assertEquals(1, clicks.size)
        val params = clicks[0] as Map<*, *>
        assertEquals(0, params["seriesIndex"])
        assertEquals(false, results["empty touch used"])
        assertEquals(true, results["disposed"])
        assertEquals(false, results["wants frames after"])
    }
}

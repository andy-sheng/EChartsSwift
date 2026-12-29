// Functions, events and values that cross the border on the device. Tests/EChartsTests/EChartsChartTests.swift has the
// same story for Swift.

package io.github.andy_sheng.echarts

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.lang.ref.WeakReference
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class FunctionsInstrumentedTest {

    /** Runs [body] with a chart on the main thread, where charts live, and throws what it throws. */
    private fun withChart(theme: Any? = null, body: EChartsChart.() -> Unit) {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        var thrown: Throwable? = null
        instrumentation.runOnMainSync {
            try {
                val chart = EChartsChart(instrumentation.targetContext, 400.0, 300.0, 1.0, theme)
                chart.body()
                chart.dispose()
            } catch (error: Throwable) {
                thrown = error
            }
        }
        thrown?.let { throw it }
    }

    private fun EChartsChart.runFrames() {
        var frames = 0
        while (wantsFrames && frames < 300) {
            frame()
            frames += 1
        }
        assertTrue("the chart sleeps when nothing changes", frames < 300)
    }

    private fun EChartsChart.click(x: Double, y: Double) {
        mouseMove(x, y)
        mouseDown(x, y)
        mouseUp(x, y)
        runFrames()
    }

    private fun EChartsChart.pixel(vararg value: Any?): List<Double> =
        (convertToPixel(mapOf("seriesIndex" to 0), value.asList()) as List<*>).map { (it as Number).toDouble() }

    private fun bars(vararg more: Pair<String, Any?>): Map<String, Any?> = mapOf(
        "animation" to false,
        "xAxis" to mapOf("type" to "category", "data" to listOf("a", "b", "c")),
        "yAxis" to emptyMap<String, Any?>(),
        "series" to listOf(mapOf("type" to "bar", "data" to listOf(3, 1, 2))),
    ) + more

    private fun numbers(value: Any?) = (value as List<*>).map { (it as Number).toDouble() }

    @Test
    fun renderItemCallsTheFunctionsOfItsApi() = withChart {
        val boxes = ArrayList<List<Double>>()
        val counts = ArrayList<Any?>()
        val renderItem: EChartsFunction = { (params, api) ->
            api as Map<*, *>
            @Suppress("UNCHECKED_CAST")
            val context = (params as Map<*, *>)["context"] as MutableMap<String, Any?>
            counts.add(context["count"])
            context["count"] = counts.size
            val top = numbers(api.call("coord", listOf(api.call("value", 0), api.call("value", 1))))
            val size = numbers(api.call("size", listOf(1, api.call("value", 1))))
            boxes.add(top + size[1])
            mapOf(
                "type" to "rect",
                "shape" to mapOf("x" to top[0] - 10, "y" to top[1], "width" to 20, "height" to size[1]),
                "style" to api.call("style", mapOf("fill" to "#ff0000")),
            )
        }
        setOption(bars("series" to mapOf("type" to "custom", "data" to listOf(3, 1, 2), "renderItem" to renderItem)))
        runFrames()
        assertEquals(listOf(null, 1, 2), counts)
        for ((index, value) in listOf(3, 1, 2).withIndex()) {
            assertEquals(pixel(index, value), boxes[index].take(2))
        }
        var clicks = 0
        on("click") { clicks += 1 }
        click(boxes[0][0], boxes[0][1] + 5)
        assertEquals("the rectangle is where it was put", 1, clicks)
    }

    @Test
    fun aFunctionThatIsCalledTooLateReturnsNothing() = withChart {
        var saved: EChartsFunction? = null
        val renderItem: EChartsFunction = { (_, api) ->
            @Suppress("UNCHECKED_CAST")
            saved = (api as Map<*, *>)["value"] as EChartsFunction
            assertEquals(3, saved!!(listOf(1)))
            null
        }
        setOption(bars("series" to mapOf("type" to "custom", "data" to listOf(3), "renderItem" to renderItem)))
        runFrames()
        assertNull(saved!!(listOf(1)))
        dispose()
        assertNull(saved!!(listOf(1)))
    }

    @Test
    fun duringChangesItsElement() = withChart {
        var last = 0.0
        val during: EChartsFunction = { (api) ->
            api as Map<*, *>
            last = (api.call("getTransform", "x") as Number).toDouble()
            api.call("setShape", "width", 20 + last)
            assertEquals(20 + last, (api.call("getShape", "width") as Number).toDouble(), 0.0)
        }
        val renderItem: EChartsFunction = {
            mapOf(
                "type" to "rect", "x" to 100, "during" to during,
                "shape" to mapOf("x" to 10, "y" to 10, "width" to 20, "height" to 20),
                "enterFrom" to mapOf("x" to 0), "enterAnimation" to mapOf("duration" to 100),
            )
        }
        setOption(
            mapOf(
                "xAxis" to emptyMap<String, Any?>(), "yAxis" to emptyMap<String, Any?>(),
                "series" to mapOf("type" to "custom", "data" to listOf(1), "renderItem" to renderItem),
            )
        )
        val end = System.nanoTime() + 2_000_000_000
        while (last < 100 && System.nanoTime() < end) frame()
        assertEquals(100.0, last, 0.0)
    }

    @Test
    fun theCallbackOfATooltipShowsAContentLater() = withChart {
        var painted = 0
        onBitmap = { painted += 1 }
        var given: List<Any?>? = null
        val formatter: EChartsFunction = { arguments ->
            given = arguments
            "loading"
        }
        setOption(bars("tooltip" to mapOf("formatter" to formatter)))
        runFrames()
        val (x, y) = pixel(0, 1.5)
        mouseMove(x, y)
        runFrames()
        frame()
        val before = painted
        @Suppress("UNCHECKED_CAST")
        (given!![2] as EChartsFunction)(listOf(given!![1], "a much longer text than before"))
        runFrames()
        assertTrue("the new content was painted", painted > before)
    }

    @Test
    fun anOptionCanBeSetAgainWithItsFunctionsAndNumbers() = withChart {
        var calls = 0
        val formatter: EChartsFunction = {
            calls += 1
            "L"
        }
        setOption(
            bars(
                "xAxis" to mapOf("data" to listOf("a", "b", "c"), "axisLabel" to mapOf("formatter" to formatter)),
                "series" to mapOf("type" to "line", "data" to listOf(1, Double.NaN, Double.POSITIVE_INFINITY)),
            )
        )
        runFrames()
        val registered = CallbackRegistry.count
        for (i in 0 until 3) {
            calls = 0
            setOption(option!!, notMerge = true)
            runFrames()
            assertTrue(calls > 2)
            assertEquals("the function that was replaced is forgotten", registered, CallbackRegistry.count)
        }
        val data = ((option!!["series"] as List<*>)[0] as Map<*, *>)["data"]
        assertEquals(listOf(1, Double.NaN, Double.POSITIVE_INFINITY), data)
    }

    @Test
    fun theEventOfAnElementAndTheEventsOfTheCanvas() = withChart {
        setOption(bars())
        runFrames()
        val (x, y) = pixel(0, 1.5)
        val events = ArrayList<Map<*, *>>()
        val onCanvas = ArrayList<Map<String, Any?>>()
        on("click") { events.add(it["event"] as Map<*, *>) }
        zr.on("click") { onCanvas.add(it) }
        click(x, y)
        click(398.0, 2.0)
        assertEquals(1, events.size)
        assertEquals(listOf("click", 1), listOf(events[0]["type"], events[0]["which"]))
        assertEquals(listOf(x, y), numbers(listOf(events[0]["offsetX"], events[0]["offsetY"])))
        assertEquals(2, onCanvas.size)
        assertNotNull(onCanvas[0]["target"])
        assertNull(onCanvas[1]["target"])
        assertEquals(listOf<Any?>(398, 2), listOf(onCanvas[1]["offsetX"], onCanvas[1]["offsetY"]))
        zr.off("click")
        click(x, y)
        assertEquals(listOf(2, 2), listOf(events.size, onCanvas.size))
    }

    @Test
    fun theSizeAndClear() = withChart {
        setOption(bars())
        assertEquals(listOf(400.0, 300.0, 1.0), listOf(width, height, devicePixelRatio))
        resize(500.0, 200.0, 2.0)
        assertEquals(listOf(500.0, 200.0, 2.0), listOf(width, height, devicePixelRatio))
        assertEquals("#5070dd", getVisual(mapOf("seriesIndex" to 0), "color"))
        clear()
        assertEquals(emptyList<Any?>(), option!!["series"])
    }

    @Test
    fun aMapAThemeAndATransformAreRegistered() {
        fun region(name: String, x: Int) = mapOf(
            "type" to "Feature", "properties" to mapOf("name" to name),
            "geometry" to mapOf(
                "type" to "Polygon",
                "coordinates" to listOf(listOf(x to 0, x + 10 to 0, x + 10 to 10, x to 10, x to 0).map { it.toList() }),
            ),
        )
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        var rows: Any? = null
        instrumentation.runOnMainSync {
            EChartsChart.installPlatform(instrumentation.targetContext)
            EChartsChart.registerMap(
                "test-squares",
                mapOf("type" to "FeatureCollection", "features" to listOf(region("west", 0), region("east", 10))),
            )
            EChartsChart.registerMap(
                "test-svg",
                """{"svg": "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 200 100'>
                    <rect width='200' height='100'/><rect name='seat' x='20' y='20' width='40' height='40'/></svg>"}"""
                    .replace("\n", " "),
            )
            EChartsChart.registerTheme("test-theme", mapOf("color" to listOf("#123456")))
            EChartsChart.registerTransform("test:sum") { params ->
                val source = params["upstream"] as Map<*, *>
                rows = source.call("cloneRawData")
                val count = source.call("count") as Int
                val sums = (0 until count).map { row ->
                    listOf(
                        source.call("retrieveValue", row, 0),
                        (1..2).sumOf { (source.call("retrieveValue", row, it) as Number).toDouble() },
                    )
                }
                mapOf("dimensions" to listOf("name", "sum"), "data" to sums)
            }
        }
        withChart("test-theme") {
            setOption(mapOf("geo" to mapOf("map" to "test-squares"), "series" to mapOf("type" to "pie", "data" to listOf(1))))
            assertEquals("#123456", getVisual(mapOf("seriesIndex" to 0, "dataIndex" to 0), "color"))
            val (west, east) = listOf("west", "east").map { numbers(convertToPixel("geo", it)) }
            assertTrue(west[0] < east[0])
            setOption(mapOf("geo" to mapOf("map" to "test-svg", "left" to 0, "right" to 0, "top" to 50, "bottom" to 50)))
            assertEquals(listOf(80.0, 130.0), numbers(convertToPixel("geo", "seat")))
        }
        withChart {
            val source = listOf(listOf("name", "a", "b"), listOf("x", 1, 4), listOf("y", 2, 5))
            setOption(
                mapOf(
                    "dataset" to listOf(mapOf("source" to source), mapOf("transform" to mapOf("type" to "test:sum"))),
                    "xAxis" to mapOf("type" to "category"), "yAxis" to emptyMap<String, Any?>(), "animation" to false,
                    "series" to mapOf("type" to "bar", "datasetIndex" to 1, "label" to mapOf("show" to true)),
                )
            )
            runFrames()
            assertEquals(source, rows)
            assertTrue("the axis covers the sum", pixel("y", 7)[1] > 0)
        }
    }

    @Test
    fun aLocaleIsRegisteredOrGiven() {
        val words = mapOf("series" to mapOf("typeNames" to mapOf("pie" to "Tortendiagramm")))
        for (locale in listOf("DE", words)) {
            withChart {
                EChartsChart.registerLocale("de", words)
                val chart = EChartsChart(width = 400.0, height = 300.0, locale = locale)
                chart.setOption(mapOf("aria" to emptyMap<String, Any?>(), "series" to mapOf("type" to "pie", "data" to listOf(1))))
                assertTrue(chart.ariaLabel!!, chart.ariaLabel!!.contains("with type Tortendiagramm"))
                chart.dispose()
            }
        }
    }

    @Test
    fun theFunctionsOfAChartAreForgottenWithIt() {
        class Resource
        var ofItem: WeakReference<Resource>? = null
        var registered = 0
        withChart {
            registered = CallbackRegistry.count
            val resource = Resource()
            ofItem = WeakReference(resource)
            val during: EChartsFunction = { resource.hashCode() }
            val renderItem: EChartsFunction = {
                mapOf("type" to "rect", "shape" to mapOf("width" to 9, "height" to 9), "during" to during)
            }
            setOption(bars("series" to mapOf("type" to "custom", "data" to listOf(1, 2), "renderItem" to renderItem)))
            runFrames()
            assertEquals(registered + 3, CallbackRegistry.count)
        }
        assertEquals(registered, CallbackRegistry.count)
        for (i in 0 until 20) {
            if (ofItem?.get() == null) break
            Runtime.getRuntime().gc()
            Thread.sleep(50)
        }
        assertNull(ofItem?.get())
    }

    @Test
    fun aChartCanBeDisposedInItsCallback() = withChart {
        setOption(bars())
        runFrames()
        val (x, y) = pixel(0, 1.5)
        on("click") { dispose() }
        mouseDown(x, y)
        mouseUp(x, y)
        assertTrue(isDisposed)
        assertFalse(wantsFrames)
    }
}

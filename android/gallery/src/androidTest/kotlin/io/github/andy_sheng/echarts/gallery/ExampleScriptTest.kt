// Example sources in JavaScript, run by QuickJS against charts of the Rust core. The twin of ExampleScriptTests.swift.

package io.github.andy_sheng.echarts.gallery

import android.os.SystemClock
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.andy_sheng.echarts.EChartsChart
import io.github.andy_sheng.echarts.EChartsTypedArray
import io.github.andy_sheng.echarts.TouchPhase
import io.github.andy_sheng.echarts.gallery.script.ExampleScript
import io.github.andy_sheng.echarts.gallery.script.ExampleSource
import java.lang.ref.WeakReference
import java.util.TimeZone
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ExampleScriptTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private lateinit var script: ExampleScript
    private val charts = ArrayList<EChartsChart>()

    private fun <T> onMain(body: () -> T): T {
        var result: Result<T>? = null
        instrumentation.runOnMainSync { result = runCatching(body) }
        return result!!.getOrThrow()
    }

    @Before
    fun setUp() {
        GalleryFiles.assets = instrumentation.targetContext.assets
        // The page makes it on another thread as well.
        script = ExampleScript()
        onMain { ExampleScript.install(instrumentation.targetContext) }
    }

    @After
    fun tearDown() = onMain {
        script.close()
        charts.forEach { it.dispose() }
    }

    private fun chart() = EChartsChart(instrumentation.targetContext, 400.0, 300.0).also { charts.add(it) }

    private fun run(
        source: String, folds: List<ExampleSource.Fold> = emptyList(), isStatic: Boolean = true,
    ): EChartsChart = onMain {
        chart().also {
            script.run(source, folds, it, isStatic = isStatic)
            it.frame()
        }
    }

    private fun failure(source: String): ExampleScript.Failure =
        runCatching { run(source) }.exceptionOrNull() as? ExampleScript.Failure ?: throw AssertionError("no failure")

    private fun first(chart: EChartsChart, component: String): Map<*, *> = onMain {
        (chart.option?.get(component) as List<*>).first() as Map<*, *>
    }

    private fun series(chart: EChartsChart) = first(chart, "series")
    private fun title(chart: EChartsChart) = first(chart, "title")["text"]

    /** What the source has written with `console.log` */
    private fun logged(source: String, isStatic: Boolean = true): List<String> {
        val lines = ArrayList<String>()
        script.onLog = { _, message, _ -> lines.add(message) }
        run(source, isStatic = isStatic)
        return lines
    }

    // ------------------------------------------------------------------ The source decides what is drawn

    @Test
    fun anEditedSourceChangesTheChart() {
        val source = """
            option = {
              xAxis: { type: 'category', data: ['Mon', 'Tue'] },
              yAxis: {},
              series: [{ type: 'bar', data: [120, 200] }]
            };
        """
        var item = series(run(source))
        assertEquals("bar", item["type"])
        assertEquals(listOf(120, 200), item["data"])
        item = series(run(source.replace("'bar'", "'line'")
            .replace("[120, 200]", "[5, 6, 7].map(function (x) { return x * 2; })")))
        assertEquals("line", item["type"])
        assertEquals(listOf(10, 12, 14), item["data"])
    }

    @Test
    fun functionsOfTheOptionAreCalled() {
        val lines = logged("""
            function log(text) { console.log(text); return text; }
            option = {
              xAxis: { type: 'category', data: ['a', 'b'], axisLabel: { formatter: function (v, i) { return log(v + '#' + i); } } },
              yAxis: { axisLabel: { formatter: '{value} kg' } },
              series: [{
                type: 'bar', data: [1, 2],
                label: { show: true, formatter: params => log(params.name + '=' + params.value.toFixed(1)) }
              }]
            };
        """)
        assertEquals(setOf("a#0", "b#1", "a=1.0", "b=2.0"), lines.toSet())
    }

    @Test
    fun renderItemKeepsItsContextAndCallsItsApi() {
        val lines = logged("""
            option = {
              xAxis: { type: 'category', data: ['a', 'b', 'c'] }, yAxis: {},
              series: [{ type: 'custom', data: [5, 6, 7], renderItem: function (params, api) {
                params.context.count = (params.context.count || 0) + 1;
                var point = api.coord([api.value(0), api.value(1)]);
                if (params.context.count === 3) { console.log(api.value(1), point.length, typeof api.style().fill); }
                return { type: 'circle', shape: { cx: point[0], cy: point[1], r: 5 }, style: { fill: 'red' } };
              } }]
            };
        """)
        assertEquals(listOf("7 2 string"), lines)
    }

    @Test
    fun duringChainsTheCallsOfItsApi() {
        val lines = logged("""
            option = {
              xAxis: {}, yAxis: {},
              series: [{ type: 'custom', data: [1], renderItem: function () {
                return { type: 'rect', x: 100, shape: { width: 20, height: 20 }, enterFrom: { x: 0 }, during: function (api) {
                  api.setTransform('y', 5).setShape('width', 30).setStyle('opacity', 0.5).setExtra('seen', 7);
                  console.log(api.getTransform('y'), api.getShape('width'), api.getStyle('opacity'), api.getExtra('seen'));
                } };
              } }]
            };
        """, isStatic = false)
        assertEquals(setOf("5 30 0.5 7"), lines.toSet())
    }

    @Test
    fun anOptionThatComesLater() {
        var count = 0
        script.onFirstOption = { count++ }
        val source = "function set() { myChart.setOption({ title: { text: 'later' } }); }"
        assertEquals(false, onMain { script.run(source + "setTimeout(set, 10); setTimeout(set, 20);", chart = chart()) })
        assertEquals(0, count)
        SystemClock.sleep(300)
        assertEquals(1, onMain { count })
        assertEquals(true, onMain { script.run(source + "set();", chart = chart()) })
        assertEquals(2, count)
    }

    @Test
    fun myChartAndTimers() {
        val chart = run("""
            var n = 0;
            myChart.setOption({ title: { text: 'n0' }, series: [{ type: 'pie', data: [1] }] });
            setInterval(function () { n++; myChart.setOption({ title: { text: 'n' + n } }); }, 10);
        """)
        assertEquals("n0", title(chart))
        SystemClock.sleep(300)
        assertNotEquals("n0", title(chart))
        onMain { script.stop() }
        val last = title(chart)
        SystemClock.sleep(100)
        assertEquals("stop() stops the timers", last, title(chart))
    }

    @Test
    fun promises() {
        val chart = run("""
            (async function () { await null; await new Promise(function (done) { setTimeout(done, 20); }); return 'later'; })()
              .then(function (text) { myChart.setOption({ title: { text: text } }); });
            option = { title: { text: 'now' } };
        """)
        assertEquals("now", title(chart))
        SystemClock.sleep(200)
        assertEquals("later", title(chart))
    }

    @Test
    fun eventsOfTheChartAndOfTheCanvas() {
        val lines = ArrayList<String>()
        script.onLog = { _, message, _ -> lines.add(message) }
        val chart = run("""
            myChart.on('click', 'series', function (params) { console.log('chart', params.name, params.event.offsetX); });
            myChart.getZr().on('click', function (event) { console.log('canvas', event.offsetX, !event.target); });
            option = { series: [{ type: 'pie', radius: '80%', data: [{ name: 'all', value: 1 }] }] };
        """)
        onMain {
            for ((x, y) in listOf(200.0 to 100.0, 2.0 to 2.0)) {
                chart.mouseMove(x, y)
                chart.mouseDown(x, y)
                chart.mouseUp(x, y)
            }
        }
        // The chart comes last, whoever listened first: `zrEventfulCallAtLast` of ECharts.
        assertEquals(listOf("canvas 200 false", "chart all 200", "canvas 2 true"), lines)
    }

    /** The component `graphic` draws what an example adds to the canvas. */
    @Test
    fun anElementOfTheExample() {
        val chart = run("""
            option = { xAxis: {}, yAxis: {}, series: [] };
            var zr = myChart.getZr(), el;
            setTimeout(function () {
              el = new echarts.graphic.Rect({ shape: { x: 10, y: 20, width: 30, height: 40 }, style: { fill: 'red' }, z: 100 });
              zr.add(el);
              el.attr('position', [100, 0]);
            }, 0);
            setTimeout(function () { zr.remove(el); }, 300);
        """)
        fun elements(): List<*> = onMain {
            chart.frame()
            ((chart.option?.get("graphic") as? List<*>)?.firstOrNull() as? Map<*, *>)?.get("elements") as? List<*> ?: emptyList<Any>()
        }
        SystemClock.sleep(100)
        val shown = elements().single() as Map<*, *>
        assertEquals("rect", shown["type"])
        assertEquals(100, shown["x"])
        SystemClock.sleep(400)
        assertEquals(0, elements().size)
    }

    // ------------------------------------------------------------------ Values

    @Test
    fun valuesThatKotlinWritesInAnotherWay() {
        val item = series(run("""
            option = {
              xAxis: {}, yAxis: {},
              series: [{
                type: 'scatter', dimensions: ['x', 'y'], data: new Float32Array([1, 2, 3, 4]),
                itemStyle: { normal: { color: '#123456' } }, name: undefined
              }]
            };
        """))
        // One row after the other, as in echarts.js.
        assertEquals(listOf(1.0, 2.0, 3.0, 4.0), (item["data"] as EChartsTypedArray).numbers.toList())
        // The syntax of ECharts 3.
        assertEquals("#123456", (item["itemStyle"] as Map<*, *>)["color"])
    }

    /** What goes to Kotlin and comes back is the same. */
    @Test
    fun valuesOnTheirWayThroughTheChart() {
        val lines = logged("""
            var f = function () { return 1; };
            myChart.setOption({ xAxis: { type: 'category', data: ['ä', '图表', '😀', '𝒳\u0000z'] }, yAxis: { axisLabel: { formatter: f } },
              series: [{ type: 'line', data: [1, '-', null, 2.5] }] });
            var option = myChart.getOption();
            console.log(option.xAxis[0].data.join('|') === 'ä|图表|😀|𝒳\u0000z');
            console.log(option.series[0].data);
            console.log(option.yAxis[0].axisLabel.formatter === f);
        """)
        assertEquals(listOf("true", "[1,\"-\",null,2.5]", "true"), lines)
    }

    /** As in `official-line-draggable` */
    @Test
    fun anElementIsThisInItsHandlers() {
        val lines = ArrayList<String>()
        script.onLog = { _, message, _ -> lines.add(message) }
        val chart = run("""
            option = { graphic: { elements: [{ type: 'group', children: [{
              type: 'circle', x: 50, y: 60, shape: { r: 10 }, draggable: true,
              ondrag: function (event) { console.log(this.x, this.y, event.offsetX); }
            }] }] } };
        """)
        onMain {
            chart.touch(TouchPhase.BEGAN, doubleArrayOf(0.0, 52.0, 60.0))
            chart.touch(TouchPhase.MOVED, doubleArrayOf(0.0, 72.0, 90.0))
            chart.touch(TouchPhase.ENDED, doubleArrayOf(0.0, 72.0, 90.0))
        }
        assertEquals("70 90 72", lines.first())
    }

    /** The engine keeps the last offset. In 1986 to 1991, China had a summer time. */
    @Test
    fun timeZone() {
        val times = listOf(0L, -1L, -900_001L, 1L, 899_999L, 900_000L) +
            (0 until 4000).map { -400_000_000_000L + it * 600_000_007L } +
            (0 until 400).map { 515_520_000_000L + it * 299_993L }
        val zone = TimeZone.getDefault()
        assertEquals(
            times.joinToString(",") { "${-zone.getOffset(it) / 60000}" },
            logged("console.log(${times}.map(function (t) { return new Date(t).getTimezoneOffset(); }).join(','))").single(),
        )
    }

    @Test
    fun alerts() {
        val lines = ArrayList<String>()
        script.onLog = { level, message, _ -> lines.add("$level $message") }
        run("alert('Conflict!'); alert(1); option = {};")
        assertEquals(listOf("ALERT Conflict!", "ALERT 1"), lines)
    }

    /** What the button for patterns puts over the option of an example */
    @Test
    fun overrides() {
        val chart = onMain {
            chart().also {
                script.run(
                    "option = { series: [{ type: 'pie', data: [1] }] };", chart = it,
                    overrides = mapOf("aria" to mapOf("enabled" to true, "decal" to mapOf("show" to true)))
                )
            }
        }
        val aria = onMain { chart.option?.get("aria") } as Map<*, *>
        assertEquals(true, (aria["decal"] as Map<*, *>)["show"])
    }

    @Test
    fun typedArrays() {
        // The second one starts inside its buffer.
        for ((array, expected) in listOf(
            "new Float64Array([1.5, 2, 3])" to listOf(1.5, 2.0, 3.0),
            "new Float32Array([9, 1, 2]).subarray(1)" to listOf(1.0, 2.0),
            "new Int16Array([-3, 4])" to listOf(-3.0, 4.0), "new Uint8Array([255, 0])" to listOf(255.0, 0.0),
            "new Float32Array()" to emptyList(),
        )) {
            val item = series(run(
                "option = { xAxis: {}, yAxis: {}, series: [{ type: 'scatter', dimensions: ['x', 'y'], data: $array }] };"))
            assertEquals(array, expected, (item["data"] as EChartsTypedArray).numbers.toList())
        }
    }

    /** The columns of a dataset are the keys of its first row, in their order. */
    @Test
    fun theKeysOfARowKeepTheirOrder() {
        val lines = logged("""
            option = {
              dataset: { source: [{ z: 'a', m: 1, b: 7 }] }, xAxis: { type: 'category' }, yAxis: {},
              series: [{ type: 'bar', label: { show: true, formatter: function (p) {
                console.log(p.dimensionNames, p.encode); return '';
              } } }]
            };
        """)
        assertTrue("$lines", lines.first().startsWith("""["z","m","b"]"""))
    }

    @Test
    fun appendDataInParts() {
        val lines = logged("""
            myChart.setOption({ xAxis: { max: 9 }, yAxis: { max: 9 }, series: [{
              type: 'scatter', data: [[1, 1]], symbolSize: function (value) { console.log(value[0]); return 5; }
            }] });
            myChart.appendData({ seriesIndex: 0, data: [[2, 2]] });
            myChart.appendData({ seriesIndex: 0, data: [[3, 3], [4, 4]] });
        """)
        assertEquals(listOf("1", "2", "3", "4"), lines)
    }

    @Test
    fun aCanvasIsAPicture() {
        val color = first(run("""
            var canvas = document.createElement('canvas');
            canvas.width = canvas.height = 40;
            var ctx = canvas.getContext('2d');
            ctx.fillStyle = '#ff0000';
            ctx.arc(20, 20, 20, 0, Math.PI * 2);
            ctx.fill();
            option = { series: [{ type: 'pie', data: [1], itemStyle: { color: { image: canvas, repeat: 'repeat' } } }] };
        """), "series").let { (it["itemStyle"] as Map<*, *>)["color"] as Map<*, *> }
        val image = color["image"] as String
        assertTrue(image, image.startsWith("data:image/png;base64,"))
        val bytes = android.util.Base64.decode(image.substringAfter(","), 0)
        val picture = android.graphics.BitmapFactory.decodeByteArray(bytes, 0, bytes.size)
        assertEquals(android.graphics.Color.RED, picture.getPixel(20, 20))
        assertEquals("outside of the circle", 0, picture.getPixel(1, 1))
    }

    // ------------------------------------------------------------------ Errors

    @Test
    fun errorsNameTheLineOfTheSource() {
        assertEquals(3, failure("var a = 1;\n\noption = { title: { text: missing } };").line)
        assertEquals(2, failure("var a = 1;\noption = { title: { };\n").line)
        assertEquals("Error: no", failure("throw new Error('no');").message)
        // An error in a helper counts for the line that has called it.
        assertEquals(2, failure("\necharts.util.map([1], function () { throw new Error('in it'); });").line)
        assertEquals(2, failure("\nmyChart.dispatchAction({});").line)
    }

    @Test
    fun aFailedRunLeavesTheLastOneRunning() {
        val chart = run("""
            myChart.setOption({ title: { text: 'n0' } });
            var n = 0;
            setInterval(function () { n++; myChart.setOption({ title: { text: 'n' + n } }); }, 10);
        """)
        failure("setInterval(function () {}, 10); option = {")
        failure("myChart.nothing();")
        val before = title(chart)
        SystemClock.sleep(200)
        assertNotEquals(before, title(chart))
    }

    @Test
    fun anErrorOfACallbackIsReportedOnce() {
        val logged = ArrayList<Pair<String, Int?>>()
        script.onLog = { level, message, line -> if (level == ExampleScript.LogLevel.ERROR) logged.add(message to line) }
        run("""
            option = {
              xAxis: { type: 'category', data: ['a', 'b', 'c'] }, yAxis: {},
              series: [{ type: 'bar', data: [1, 2, 3], label: { show: true, formatter: function (p) {
                return p.no.name;
              } } }]
            };""".trimIndent())
        assertEquals("$logged", 1, logged.size)
        assertEquals(4, logged.first().second)
    }

    @Test
    fun anEndlessLoopIsStopped() {
        assertTrue("已停止" in failure("while (true) {}").message!!)
        assertTrue("已停止" in failure("while (true) { try { while (true) {} } catch (e) {} }").message!!)
        // The page goes on with the next source.
        assertEquals("pie", series(run("option = { series: [{ type: 'pie', data: [1] }] };"))["type"])
    }

    @Test
    fun anEndlessRecursionIsAnError() {
        val message = failure("function f() { return f() + 1; } f();").message!!
        assertTrue(message, "stack" in message)
        // One that goes through the app
        run("option = { title: { text: 'x' } }; function g() { myChart.setOption(option); g(); } try { g(); } catch (e) {}")
    }

    /** An error in a formatter of 100 000 points must not take seconds. */
    @Test
    fun aFailingCallbackIsGivenUp() {
        var calls = 0
        script.onLog = { _, message, _ -> if (message == "called") calls += 1 }
        run("""
            option = { xAxis: {}, yAxis: {}, series: [{
              type: 'scatter', data: Array.from({ length: 1000 }, function (_, i) { return [i, i]; }),
              symbolSize: function () { app.calls = (app.calls || 0) + 1; if (app.calls > 20) console.log('called'); return no; }
            }] };
        """)
        assertEquals(0, calls)
    }

    /** Numbers that JavaScript takes as an index or a key */
    @Test
    fun numbersThatAreNoIndex() {
        for (value in listOf("Infinity", "-Infinity", "NaN", "1e300", "0.5")) {
            run("""
                option = { matrix: { x: { data: ['a', 'b'] }, y: { data: ['c'] }, body: { data: [{ coord: [$value, 0], value: 1 }] } } };
            """)
            run("""
                option = { series: [{
                  type: 'sankey', data: [{ name: 'a', depth: $value }, { name: 'b' }], links: [{ source: 'a', target: 'b', value: 1 }],
                  levels: [{ depth: $value }]
                }] };
            """)
            run("clearTimeout($value); myChart.setOption({});")
            failure("myChart.appendData({ seriesIndex: $value, data: [1] });")
        }
    }

    // ------------------------------------------------------------------ Lifetime

    private fun usedPage(closesFirst: Boolean): WeakReference<ExampleScript> {
        val page = ExampleScript()
        onMain {
            val chart = EChartsChart(instrumentation.targetContext, 400.0, 300.0)
            page.run("""
                myChart.on('click', function () {});
                setInterval(function () {}, 10);
                myChart.setOption({
                  xAxis: { data: ['a'] }, yAxis: {},
                  series: [{ type: 'line', data: [1], label: { show: true, formatter: function (p) { return p.name; } } }, {
                    type: 'custom', coordinateSystem: 'none', data: [1],
                    renderItem: function (params, api) { return { type: 'rect', shape: { width: api.getWidth(), height: 9 } }; }
                  }]
                });
                window.kept = [myChart.getOption(), myChart];
                for (var i = 0; i < 200; i++) { myChart.getOption(); }
            """, chart = chart)
            if (closesFirst) page.close()
            chart.dispose()
            page.close()
        }
        return WeakReference(page)
    }

    /** The option leads from the script back to the script, by its functions. */
    @Test
    fun aClosedPageIsFreed() {
        val pages = List(5) { usedPage(closesFirst = it % 2 == 0) }
        // A new one takes the place of the last one that has spoken.
        run("option = {};")
        fun left() = pages.count { it.get() != null }
        for (i in 0 until 20) {
            if (left() == 0) break
            Runtime.getRuntime().gc()
            System.runFinalization()
            SystemClock.sleep(50)
        }
        // (The stack of a thread may still have the last one. What the option keeps would be there five times.)
        assertTrue("${left()} pages are still there", left() <= 1)
    }

    @Test
    fun aFoldedSourceRuns() {
        val source = ExampleSource("option = { series: [{ type: 'pie', data: [${(0 until 900).joinToString(",")}].map(x => x * 2) }] };")
        assertEquals(1, source.folds.size)
        assertEquals(1798, (series(run(source.text, source.folds))["data"] as List<*>).last())
    }

    /** The data of an example is in files, which its source names. */
    @Test
    fun aSourceGetsItsFiles() {
        val source = GalleryExample.named("official-geo-svg-map")!!.readSource()
        assertFalse("{{" in source)
        assertTrue("<svg\\n" in source)
    }
}

// Images of a chart and of a group, and the toolbox: a file to save, and the data to read and change.

package io.github.andy_sheng.echarts

import android.app.Activity
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.os.SystemClock
import android.provider.MediaStore
import android.util.Base64
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

class TestActivity : Activity()

@RunWith(AndroidJUnit4::class)
class ToolboxInstrumentedTest {

    private val context = InstrumentationRegistry.getInstrumentation().targetContext

    private fun onMain(body: () -> Unit) {
        // (An exception on the main thread would end the app and not only the test.)
        var failure: Throwable? = null
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            try { body() } catch (e: Throwable) { failure = e }
        }
        failure?.let { throw it }
    }

    private fun runFrames(chart: EChartsChart) {
        var frames = 0
        while (chart.wantsFrames && frames < 300) {
            chart.frame()
            frames += 1
        }
    }

    private fun make(option: Map<String, Any?>, width: Double = 400.0, height: Double = 300.0): EChartsChart {
        val chart = EChartsChart(context, width, height, 1.0)
        chart.setOption(mapOf("animation" to false) + option)
        runFrames(chart)
        return chart
    }

    private fun rect(color: String, x: Int = 10, width: Int = 80) = mapOf(
        "type" to "rect", "shape" to mapOf("x" to x, "y" to 10, "width" to width, "height" to 80),
        "style" to mapOf("fill" to color)
    )

    private fun size(bitmap: Bitmap?) = bitmap?.let { listOf(it.width, it.height) }

    @Test
    fun anImageOfAChart() = onMain {
        val chart = make(mapOf(
            "graphic" to listOf(rect("#00ff00")), "title" to mapOf("text" to "█████", "left" to 200, "top" to 10)
        ))
        val plain = chart.getImage()!!
        assertEquals(listOf(400, 300), size(plain))
        assertEquals(Color.GREEN, plain.getPixel(50, 50))
        assertEquals(0, plain.getPixel(5, 5))
        assertNotEquals("the title", 0, plain.getPixel(215, 20))

        val options = EChartsImageOptions(pixelRatio = 2.0, backgroundColor = "#0000ff", excludeComponents = listOf("title"))
        val image = chart.getImage(options)!!
        assertEquals(listOf(800, 600), size(image))
        assertEquals(Color.GREEN, image.getPixel(100, 100))
        assertEquals(Color.BLUE, image.getPixel(10, 10))
        assertEquals("without the title", Color.BLUE, image.getPixel(430, 40))

        for (type in EChartsImageOptions.FileType.entries) {
            val url = chart.getDataURL(EChartsImageOptions(type, backgroundColor = "#ffffff"))!!
            assertTrue(url.take(40), url.startsWith("data:${type.mimeType};base64,"))
            val bytes = Base64.decode(url.substringAfter(','), Base64.DEFAULT)
            val about = BitmapFactory.Options()
            assertEquals(listOf(400, 300), size(BitmapFactory.decodeByteArray(bytes, 0, bytes.size, about)))
            assertEquals(type.mimeType, about.outMimeType)
        }
        chart.dispose()
        assertNull(chart.getImage())
    }

    @Test
    fun anImageOfConnectedCharts() = onMain {
        val left = make(mapOf("graphic" to listOf(rect("#ff0000"))), 100.0, 100.0)
        // What sticks out of a chart is cut off.
        val right = make(
            mapOf("graphic" to listOf(rect("#0000ff", x = -50, width = 100)), "backgroundColor" to "#ffff00"), 100.0, 100.0
        )
        left.place = { doubleArrayOf(30.0, 200.0) }
        right.place = { doubleArrayOf(150.0, 220.0) }
        assertEquals("there is no group", listOf(100, 100), size(left.getConnectedImage()))
        left.group = "images"
        right.group = "images"
        EChartsChart.connect("images")
        val options = EChartsImageOptions(pixelRatio = 2.0, connectedBackgroundColor = "#00ff00")
        val image = left.getConnectedImage(options)!!
        assertEquals(listOf(440, 240), size(image))
        assertEquals(Color.RED, image.getPixel(100, 100))
        assertEquals("between them", Color.GREEN, image.getPixel(220, 100))
        assertEquals(Color.BLUE, image.getPixel(250, 140))
        assertEquals("the background of the right one", Color.YELLOW, image.getPixel(400, 140))
        assertEquals("above the right one", Color.GREEN, image.getPixel(300, 20))
        assertNotNull(right.getConnectedDataURL())
        EChartsChart.disconnect("images")
        left.dispose()
        right.dispose()
    }

    /** An option with one feature in the toolbox, whose icon is around the point 10, 10 */
    private fun tool(name: String, feature: Map<String, Any?>) = mapOf(
        "animation" to false,
        "toolbox" to mapOf(
            "left" to 0, "top" to 0, "itemSize" to 20, "padding" to 0,
            "feature" to mapOf(name to mapOf("icon" to "M0,0L10,0L10,10L0,10Z") + feature)
        ),
        "xAxis" to mapOf("data" to listOf("a", "b")), "yAxis" to emptyMap<String, Any?>(),
        "series" to listOf(mapOf("type" to "bar", "name" to "s", "data" to listOf(3, 1)))
    )

    private fun tap(chart: EChartsChart) {
        chart.touch(TouchPhase.BEGAN, doubleArrayOf(1.0, 10.0, 10.0))
        chart.touch(TouchPhase.ENDED, doubleArrayOf(1.0, 10.0, 10.0))
        runFrames(chart)
    }

    @Test
    fun theDataAreShownAndChanged() = onMain {
        val chart = make(tool("dataView", mapOf("lang" to listOf("Data", "Done", "Apply"), "textColor" to "rgba(255, 0, 0, 1)")))
        var shown: EChartsDataView? = null
        var hidden = 0
        chart.onShowDataView = { shown = it }
        chart.onHideDataView = {
            assertTrue(it === shown)
            shown = null
            hidden += 1
        }
        tap(chart)
        val view = shown!!
        assertEquals(listOf("Data", "Done", "Apply"), listOf(view.title, view.closeText, view.refreshText))
        assertEquals(" \ts\na\t3\nb\t1", view.text)
        assertNull(view.html)
        assertEquals(false, view.isReadOnly)
        assertEquals(Color.RED, view.color("textColor"))
        view.close()
        assertEquals(1, hidden)

        tap(chart)
        shown!!.refresh(" \ts\na\t3\nb\t100")
        assertEquals(2, hidden)
        runFrames(chart)
        assertTrue("${chart.option!!["series"]}", "${(chart.option!!["series"] as List<*>)[0]}".contains("100"))
        chart.dispose()
    }

    @Test
    fun theContentOfTheApp() = onMain {
        var changed: Any? = null
        val chart = make(tool("dataView", mapOf(
            "optionToContent" to { arguments: List<Any?> ->
                val series = ((arguments[0] as Map<*, *>)["series"] as List<*>)[0] as Map<*, *>
                "<b>${series["name"]}</b>"
            },
            "contentToOption" to { arguments: List<Any?> ->
                changed = arguments[0]
                mapOf("title" to mapOf("text" to "changed"))
            }
        )))
        var shown: EChartsDataView? = null
        chart.onShowDataView = { shown = it }
        tap(chart)
        assertEquals("<b>s</b>", shown!!.html)
        assertNull(shown!!.text)
        shown!!.refresh("<b>t</b>")
        assertEquals("<b>t</b>", changed)
        assertEquals("changed", ((chart.option!!["title"] as List<*>)[0] as Map<*, *>)["text"])
        chart.dispose()
    }

    @Test
    fun anAnimatedResizeAndASilentOne() = onMain {
        val chart = make(tool("restore", emptyMap()))
        var updates = 0
        chart.on("updated") { updates += 1 }
        chart.resize(300.0, 300.0, 1.0)
        assertEquals(1, updates)
        chart.resize(400.0, 300.0, 1.0, animation = mapOf("duration" to 100), silent = true)
        chart.setTheme(mapOf("backgroundColor" to "#ffffff"), silent = true)
        assertEquals(1, updates)
        chart.setTheme(mapOf("backgroundColor" to "#000000"))
        assertEquals(2, updates)
        chart.showLoading("default", mapOf("text" to "Wait"))
        chart.hideLoading()
        chart.dispose()
    }

    private fun <T : View> all(type: Class<T>, view: View): List<T> = when {
        type.isInstance(view) -> listOf(type.cast(view)!!)
        view is ViewGroup -> (0 until view.childCount).flatMap { all(type, view.getChildAt(it)) }
        else -> emptyList()
    }

    /** Waits until [body] has a result on the main thread. */
    private fun <T : Any> wait(body: () -> T?): T {
        val end = SystemClock.uptimeMillis() + 5000
        while (true) {
            var result: T? = null
            onMain { result = body() }
            result?.let { return it }
            assertTrue("it did not happen in 5 s", SystemClock.uptimeMillis() < end)
            SystemClock.sleep(50)
        }
    }

    @Test
    fun theViewShowsADialogAndSavesAnImage() {
        ActivityScenario.launch(TestActivity::class.java).use { scenario ->
            lateinit var view: EChartsView
            scenario.onActivity { activity ->
                view = EChartsView(activity)
                val density = activity.resources.displayMetrics.density
                val size = FrameLayout.LayoutParams((300 * density).toInt(), (200 * density).toInt())
                size.leftMargin = (20 * density).toInt()
                activity.setContentView(FrameLayout(activity).apply { addView(view, size) })
            }
            val chart = view.chart
            wait { chart.width.takeIf { it > 200 } }
            onMain { assertEquals(20.0, chart.place!!()[0], 0.5) }

            // The dialog is not a child of the activity, so it is taken from the function that the view has set.
            val shown = ArrayList<EChartsDataView>()
            val show = chart.onShowDataView!!
            chart.onShowDataView = { shown.add(it); show(it) }
            onMain {
                chart.setOption(tool("dataView", emptyMap()))
                runFrames(chart)
                tap(chart)
                assertEquals(1, shown.size)
            }
            val dialog = wait { dialogs().firstOrNull() }
            onMain {
                val text = all(EditText::class.java, dialog).single()
                assertEquals(" \ts\na\t3\nb\t1", text.text.toString())
                text.setText(" \ts\na\t3\nb\t50")
                val buttons = all(Button::class.java, dialog)
                assertEquals(listOf("Close", "Refresh"), buttons.map { it.text.toString() })
                buttons[1].performClick()
                assertTrue("${chart.option!!["series"]}", "${(chart.option!!["series"] as List<*>)[0]}".contains("50"))
            }
            wait { if (dialogs().isEmpty()) true else null }

            onMain {
                chart.setOption(tool("saveAsImage", mapOf("name" to "echarts test", "type" to "jpeg")), notMerge = true)
                runFrames(chart)
                tap(chart)
            }
            val resolver = context.contentResolver
            val images = MediaStore.Images.Media.EXTERNAL_CONTENT_URI
            val columns = arrayOf(MediaStore.Images.Media.DISPLAY_NAME, MediaStore.Images.Media.MIME_TYPE)
            val name = "${MediaStore.Images.Media.DISPLAY_NAME} LIKE 'echarts test%'"
            val found = wait {
                resolver.query(images, columns, name, null, null)!!.use {
                    if (it.moveToFirst()) it.getString(0) to it.getString(1) else null
                }
            }
            assertTrue(found.first, found.first.endsWith(".jpeg") || found.first.endsWith(".jpg"))
            assertEquals("image/jpeg", found.second)
            resolver.delete(images, name, null)
            onMain { view.dispose() }
        }
    }

    /** The content of the windows of this process that are not the one of the activity */
    private fun dialogs(): List<View> {
        val global = Class.forName("android.view.WindowManagerGlobal")
        val instance = global.getMethod("getInstance").invoke(null)
        val names = global.getMethod("getViewRootNames").invoke(instance) as Array<*>
        val root = global.getMethod("getRootView", String::class.java)
        return names.map { root.invoke(instance, it) as View }.filter { all(EditText::class.java, it).isNotEmpty() }
    }
}

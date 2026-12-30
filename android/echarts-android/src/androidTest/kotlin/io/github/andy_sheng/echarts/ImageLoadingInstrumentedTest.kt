// Images that load by themselves: data URLs, files, assets and servers, the loader of an app, and what waits for them.
// The same as Tests/EChartsTests/ImageLoadingTests.swift.

package io.github.andy_sheng.echarts

import android.Manifest
import android.content.ContextWrapper
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.Color
import android.os.SystemClock
import android.util.Base64
import androidx.test.ext.junit.runners.AndroidJUnit4
import java.io.ByteArrayOutputStream
import java.io.File
import java.net.ServerSocket
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.concurrent.thread
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ImageLoadingInstrumentedTest : ChartTest() {

    private val logs = ArrayList<String>()
    private var time = 0L

    @Before
    fun setUp() = onMain {
        EChartsChart.installPlatform(context, object : EChartsPlatform(context) {
            override fun log(message: String) {
                logs.add(message)
            }
        })
        EChartsImages.removeAll()
        EChartsImages.now = { time }
    }

    @After
    fun tearDown() = onMain {
        EChartsChart.installPlatform(context, EChartsPlatform(context))
        EChartsImages.now = SystemClock::uptimeMillis
        EChartsImages.loader = EChartsImages::load
        EChartsImages.context = context
    }

    private fun picture(width: Int, height: Int): Bitmap =
        Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.RED) }

    private fun png(bitmap: Bitmap): ByteArray =
        ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()

    private fun dataUrl(bitmap: Bitmap) = "data:image/png;base64," + Base64.encodeToString(png(bitmap), Base64.DEFAULT)

    private fun isRed(chart: EChartsChart, x: Int, y: Int) = chart.getImage()!!.getPixel(x, y) == Color.RED

    /** An image whose width comes from its file, 10 from the right */
    private fun logo(source: String): Map<String, Any?> = mapOf(
        "graphic" to listOf(mapOf("type" to "image", "right" to 10, "top" to 0, "style" to mapOf("image" to source)))
    )

    /** Makes a chart with this logo, waits until it is there, and lets go of the chart. */
    private fun showsLogo(source: String) {
        lateinit var chart: EChartsChart
        onMain { chart = make(logo(source)) }
        waitFor(chart) { isRed(chart, 351, 10) }
        onMain {
            assertFalse("the logo is 40 wide", isRed(chart, 349, 10))
            chart.dispose()
        }
    }

    private fun waitFor(chart: EChartsChart, done: () -> Boolean) {
        wait {
            runFrames(chart)
            if (done()) true else null
        }
    }

    @Test
    fun aSmallImageInTheOptionIsInTheFirstFrame() = onMain {
        val chart = EChartsChart(context, 400.0, 300.0, 1.0)
        chart.setOption(logo(dataUrl(picture(40, 20))) + ("animation" to false))
        chart.frame()
        assertTrue(isRed(chart, 351, 10))
        assertFalse(isRed(chart, 349, 10))
        chart.dispose()
    }

    @Test
    fun everythingWithAnImageWaitsForIt() {
        // Large enough to be decoded beside the main thread
        val red = dataUrl(picture(1200, 600))
        val places = listOf(150 to 100, 250 to 100, 70 to 196, 342 to 298)
        lateinit var chart: EChartsChart
        onMain {
            val icon = mapOf("height" to 20, "backgroundColor" to mapOf("image" to red))
            chart = make(mapOf(
                "grid" to mapOf("left" to 100, "top" to 0, "width" to 200, "height" to 200),
                "xAxis" to mapOf("show" to false, "data" to listOf("a", "b")),
                "yAxis" to mapOf(
                    "max" to 2, "splitLine" to mapOf("show" to false),
                    "axisLabel" to mapOf("margin" to 0, "formatter" to "{icon|}", "rich" to mapOf("icon" to icon))
                ),
                "graphic" to listOf(mapOf(
                    "type" to "image", "right" to 0, "bottom" to 0, "style" to mapOf("image" to red, "height" to 30)
                )),
                "series" to listOf(
                    mapOf("type" to "scatter", "symbol" to "image://$red", "symbolSize" to 20, "data" to listOf(1),
                        "itemStyle" to mapOf("opacity" to 1)),
                    mapOf("type" to "bar", "barWidth" to 100, "data" to listOf(null, 2),
                        "itemStyle" to mapOf("color" to mapOf("image" to red, "repeat" to "repeat")))
                )
            ))
            // The point, the bar, the label of the axis at 0, and the graphic: 60 wide for a height of 30
            assertEquals(emptyList<Any>(), places.filter { (x, y) -> isRed(chart, x, y) })
        }
        waitFor(chart) { places.all { (x, y) -> isRed(chart, x, y) } }
        onMain {
            assertFalse(isRed(chart, 338, 298))
            assertEquals(emptyList<String>(), logs)
            chart.dispose()
        }
    }

    @Test
    fun aFileAndAnAsset() {
        val file = File(context.cacheDir, "red image.png")
        file.writeBytes(png(picture(40, 20)))
        try {
            showsLogo(file.path)
            showsLogo("file://" + file.path.replace(" ", "%20"))
            showsLogo("file:///android_asset/red%20icon.png")
        } finally {
            file.delete()
        }
        onMain { assertEquals(emptyList<String>(), logs) }
    }

    /** A server with the image `/logo.png`, which `/moved.png` leads to */
    private fun withServer(body: (address: String, requests: List<String>) -> Unit) {
        val requests = CopyOnWriteArrayList<String>()
        val image = png(picture(40, 20))
        ServerSocket(0).use { server ->
            thread(isDaemon = true) {
                while (!server.isClosed) {
                    val socket = try { server.accept() } catch (_: Exception) { return@thread }
                    socket.use {
                        val lines = generateSequence(it.getInputStream().bufferedReader()::readLine)
                        val path = lines.takeWhile(String::isNotEmpty).toList()[0].split(' ')[1]
                        requests.add(path)
                        val (head, content) = when (path) {
                            "/logo.png" -> "200 OK" to image
                            "/moved.png" -> "302 Found\r\nLocation: /logo.png" to ByteArray(0)
                            else -> "404 Not Found" to ByteArray(0)
                        }
                        val headers = "HTTP/1.1 $head\r\nContent-Length: ${content.size}\r\nConnection: close\r\n\r\n"
                        it.getOutputStream().run { write(headers.toByteArray() + content); flush() }
                    }
                }
            }
            body("http://127.0.0.1:${server.localPort}", requests)
        }
    }

    @Test
    fun aServer() = withServer { address, requests ->
        showsLogo("$address/logo.png")
        showsLogo("$address/logo.png")
        assertEquals("the second chart has it already", listOf("/logo.png"), requests)
        showsLogo("$address/moved.png")

        val source = "$address/none.png"
        onMain { assertNull(EChartsImages.image(source)) }
        wait { logs.firstOrNull() }
        onMain {
            assertEquals(listOf("The image $source could not be loaded: the server answered with the status 404"), logs)
            assertNull(EChartsImages.image(source))
            time += 31_000
            assertNull(EChartsImages.image(source))
        }
        wait { if (requests.count { it == "/none.png" } == 2) true else null }
        onMain { assertEquals(1, logs.size) }
    }

    @Test
    fun withoutThePermissionThereIsOneMessage() = onMain {
        EChartsImages.context = object : ContextWrapper(context) {
            override fun checkSelfPermission(permission: String) =
                if (permission == Manifest.permission.INTERNET) PackageManager.PERMISSION_DENIED
                else super.checkSelfPermission(permission)
        }
        val chart = make(logo("https://images.test/a.png"))
        chart.setOption(logo("https://images.test/b.png"), notMerge = true)
        runFrames(chart)
        assertEquals("$logs", 1, logs.size)
        assertTrue(logs[0], "android.permission.INTERNET" in logs[0] && "https://images.test/a.png" in logs[0])
        chart.dispose()
    }

    @Test
    fun theLoaderOfAnApp() {
        val asked = ArrayList<String>()
        var later: ((Bitmap?) -> Unit)? = null
        lateinit var chart: EChartsChart
        onMain {
            EChartsImages.loader = { source, done ->
                asked.add(source)
                // Like the loaders of apps, which give bitmaps that only the GPU has
                val hardware = picture(40, 20).copy(Bitmap.Config.HARDWARE, false)
                if (source == "now") done(hardware) else later = done
            }
            val now = make(logo("now"))
            assertTrue("without waiting", isRed(now, 351, 10))
            now.dispose()
            chart = make(logo("later"))
            assertFalse(isRed(chart, 351, 10))
        }
        later!!(picture(40, 20))
        waitFor(chart) { isRed(chart, 351, 10) }
        onMain {
            assertEquals(listOf("now", "later"), asked)
            // What the app gives itself, also when a chart waits for it already
            chart.setOption(logo("given"), notMerge = true)
            runFrames(chart)
            assertFalse(isRed(chart, 351, 10))
            EChartsImages.put("given", picture(40, 20))
            runFrames(chart)
            assertTrue(isRed(chart, 351, 10))
            chart.dispose()
        }
    }

    @Test
    fun theCacheHasALimit() = onMain {
        val limit = EChartsImages.cacheLimit
        val asked = ArrayList<String>()
        EChartsImages.loader = { source, done ->
            asked.add(source)
            done(null)
        }
        EChartsImages.cacheLimit = 100 * 100 * 4 * 2
        for (name in listOf("a", "b", "c")) {
            EChartsImages.put(name, picture(100, 100))
            time += 1000
        }
        assertNull("the oldest one is gone", EChartsImages.image("a"))
        assertNotNull(EChartsImages.image("b"))
        assertNotNull(EChartsImages.image("c"))
        assertEquals(listOf("a"), asked)
        EChartsImages.cacheLimit = limit
    }
}

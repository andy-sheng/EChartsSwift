// What the tests with a chart share.

package io.github.andy_sheng.echarts

import android.os.SystemClock
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertTrue

abstract class ChartTest {

    protected val context = InstrumentationRegistry.getInstrumentation().targetContext

    protected fun onMain(body: () -> Unit) {
        // (An exception on the main thread would end the app and not only the test.)
        var failure: Throwable? = null
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            try { body() } catch (e: Throwable) { failure = e }
        }
        failure?.let { throw it }
    }

    protected fun runFrames(chart: EChartsChart) {
        var frames = 0
        while (chart.wantsFrames && frames < 300) {
            chart.frame()
            frames += 1
        }
    }

    protected fun make(option: Map<String, Any?>, width: Double = 400.0, height: Double = 300.0): EChartsChart {
        val chart = EChartsChart(context, width, height, 1.0)
        chart.setOption(mapOf("animation" to false) + option)
        runFrames(chart)
        return chart
    }

    /** Waits until [body] has a result on the main thread. */
    protected fun <T : Any> wait(body: () -> T?): T {
        val end = SystemClock.uptimeMillis() + 5000
        while (true) {
            var result: T? = null
            onMain { result = body() }
            result?.let { return it }
            assertTrue("it did not happen in 5 s", SystemClock.uptimeMillis() < end)
            SystemClock.sleep(50)
        }
    }
}

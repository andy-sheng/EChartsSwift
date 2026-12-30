// Every example of the gallery runs without an error. The pictures and the times are for a look at them:
//
//     adb pull /sdcard/Android/data/io.github.andy_sheng.echarts.gallery/files/examples

package io.github.andy_sheng.echarts.gallery

import android.content.Intent
import android.graphics.Bitmap
import android.os.SystemClock
import android.util.Log
import android.view.WindowManager
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.andy_sheng.echarts.EChartsChart
import io.github.andy_sheng.echarts.gallery.script.ExampleScript
import io.github.andy_sheng.echarts.gallery.script.ExampleSource
import java.io.File
import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class AllExamplesTest {

    @Test
    fun allExamplesRun() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val context = instrumentation.targetContext
        GalleryFiles.assets = context.assets
        // Some phones stop an app that shows nothing for a while.
        val activity = instrumentation.startActivitySync(
            Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        instrumentation.runOnMainSync {
            activity.window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            ExampleScript.install(context)
        }
        // -e names <regular expression> takes only some.
        val names = Regex(InstrumentationRegistry.getArguments().getString("names") ?: ".")
        // -e wait <milliseconds> looks at each example for that long, for what a timer does.
        val atLeast = InstrumentationRegistry.getArguments().getString("wait")?.toDouble() ?: 0.0
        val examples = GalleryExample.all.filter { names.containsMatchIn(it.name) }
        assertTrue(examples.isNotEmpty())
        val out = File(context.getExternalFilesDir(null), "examples").apply {
            deleteRecursively()
            mkdirs()
        }
        val times = StringBuilder("name\tread\trun\tframe\tdraw\n")
        val errors = LinkedHashMap<String, String>()
        for (example in examples) {
            fun now() = SystemClock.elapsedRealtimeNanos() / 1e6
            val start = now()
            val source = ExampleSource(example.readSource())
            val script = ExampleScript()
            val read = now()
            var run = 0.0
            var frame = 0.0
            lateinit var chart: EChartsChart
            instrumentation.runOnMainSync {
                script.onLog = { level, message, line ->
                    if (level == ExampleScript.LogLevel.ERROR) errors.putIfAbsent(example.name, "$line: $message")
                }
                chart = EChartsChart(context, example.width, example.height, 480 / example.width)
                val began = now()
                try {
                    script.run(source.text, source.folds, chart, isStatic = true, isKnown = true)
                    run = now() - began
                    chart.frame()
                    frame = now() - began - run
                } catch (failure: ExampleScript.Failure) {
                    errors[example.name] = "${failure.line}: ${failure.message}"
                }
            }
            // Until the images are there, big data is painted and nothing moves any more
            val started = now()
            var quiet = 0
            while ((quiet < 4 || now() - started < atLeast) && now() - started < atLeast + 1500) {
                SystemClock.sleep(15)
                instrumentation.runOnMainSync {
                    chart.frame()
                    quiet = if (chart.wantsFrames) 0 else quiet + 1
                }
            }
            val finished = now()
            var bitmap: Bitmap? = null
            instrumentation.runOnMainSync {
                bitmap = chart.bitmap
                script.close()
                chart.dispose()
            }
            times.append(String.format(Locale.ROOT, "%s\t%.0f\t%.0f\t%.0f\t%.0f\n", example.name, read - start, run, frame, now() - finished))
            bitmap?.let { picture ->
                File(out, "${example.name}.png").outputStream().use { picture.compress(Bitmap.CompressFormat.PNG, 100, it) }
            }
        }
        instrumentation.runOnMainSync { activity.finish() }
        File(out, "times.tsv").writeText(times.toString())
        Log.i("AllExamplesTest", "${examples.size} examples, errors: $errors")
        assertEquals(emptyMap<String, String>(), errors)
    }
}

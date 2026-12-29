// All kinds of charts and components on one page, in Compose. Most options are JSON files in the assets; those with
// functions are in Examples.kt.
//
// `adb shell am start -n io.github.andy_sheng.echarts.demo/.MainActivity --es example sankey,tree` shows only these.

package io.github.andy_sheng.echarts.demo

import android.os.Bundle
import android.util.Log
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import io.github.andy_sheng.echarts.EChartsChart
import io.github.andy_sheng.echarts.EChartsView
import io.github.andy_sheng.echarts.compose.EChart

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        EChartsChart.registerMap("island", asset("maps/island.json"))
        val files = assets.list("examples").orEmpty().sorted()
        val names = files.map { it.substringAfter('-').removeSuffix(".json") }
        val only = intent.getStringExtra("example")?.split(',')
        val height = intent.getIntExtra("height", 300)
        setContent {
            LazyColumn(Modifier.fillMaxSize().background(Color.White).safeDrawingPadding()) {
                items((names + FUNCTION_EXAMPLES.keys).filter { only == null || it in only }) { name ->
                    val file = files.getOrNull(names.indexOf(name))
                    Example(name, file?.let { "examples/$it" }, height)
                }
            }
        }
    }

    private fun asset(path: String) = assets.open(path).bufferedReader().use { it.readText() }

    @Composable
    private fun Example(name: String, file: String?, height: Int) {
        val modifier = Modifier.fillMaxWidth().height(height.dp).padding(horizontal = 8.dp)
        val configure = { view: EChartsView -> logEvents(name, view.chart) }
        if (file != null) {
            EChart(json = remember(file) { asset(file) }, modifier, configure = configure)
        } else {
            EChart(FUNCTION_EXAMPLES.getValue(name), modifier, configure = configure)
        }
    }

    private fun logEvents(name: String, chart: EChartsChart) {
        for (event in EVENTS) chart.on(event) { Log.i("EChartsDemo", "$name: $event ${it - "batch"}".take(300)) }
    }
}

private val EVENTS = listOf(
    "click", "legendselectchanged", "legendscroll", "datazoom", "georoam", "graphroam", "brushselected",
    "timelinechanged", "magictypechanged", "restore"
)

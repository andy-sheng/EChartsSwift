// A page of charts, in Compose. The options are plain maps; the tooltip formatter is a Kotlin function
// that crosses into the core.

package io.github.andy_sheng.echarts.demo

import android.os.Bundle
import android.util.Log
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import io.github.andy_sheng.echarts.compose.EChart

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            LazyColumn(Modifier.fillMaxSize()) {
                item {
                    EChart(
                        option = BAR,
                        modifier = Modifier.fillMaxWidth().height(350.dp).padding(8.dp),
                        configure = { view ->
                            view.chart.on("click") { params ->
                                Log.i("EChartsDemo", "clicked $params")
                            }
                        },
                    )
                }
                item {
                    EChart(LINE, Modifier.fillMaxWidth().height(350.dp).padding(8.dp))
                }
                item {
                    EChart(PIE, Modifier.fillMaxWidth().height(350.dp).padding(8.dp))
                }
            }
        }
    }
}

private val WEEK = listOf("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")

private val BAR: Map<String, Any?> = mapOf(
    "backgroundColor" to "#ffffff",
    "tooltip" to mapOf(
        "formatter" to { args: List<Any?> ->
            val params = args.firstOrNull() as? Map<*, *>
            "${params?.get("name")}: ${params?.get("value")}"
        },
    ),
    "xAxis" to mapOf("type" to "category", "data" to WEEK),
    "yAxis" to mapOf("type" to "value"),
    "series" to listOf(
        mapOf("type" to "bar", "data" to listOf(120, 200, 150, 80, 70, 110, 130)),
    ),
)

private val LINE: Map<String, Any?> = mapOf(
    "backgroundColor" to "#ffffff",
    "tooltip" to mapOf("trigger" to "axis"),
    "xAxis" to mapOf("type" to "category", "boundaryGap" to false, "data" to WEEK),
    "yAxis" to mapOf("type" to "value"),
    "series" to listOf(
        mapOf(
            "type" to "line",
            "smooth" to true,
            "areaStyle" to emptyMap<String, Any?>(),
            "data" to listOf(820, 932, 901, 934, 1290, 1330, 1320),
        ),
    ),
)

private val PIE: Map<String, Any?> = mapOf(
    "backgroundColor" to "#ffffff",
    "tooltip" to mapOf("trigger" to "item"),
    "series" to listOf(
        mapOf(
            "name" to "Access",
            "type" to "pie",
            "radius" to listOf("40%", "70%"),
            "itemStyle" to mapOf("borderRadius" to 8, "borderColor" to "#fff", "borderWidth" to 2),
            "data" to listOf(
                mapOf("value" to 1048, "name" to "Search"),
                mapOf("value" to 735, "name" to "Direct"),
                mapOf("value" to 580, "name" to "Email"),
                mapOf("value" to 484, "name" to "Ads"),
                mapOf("value" to 300, "name" to "Video"),
            ),
        ),
    ),
)

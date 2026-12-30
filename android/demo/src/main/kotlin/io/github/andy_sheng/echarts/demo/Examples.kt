// Options with functions of Kotlin, which cross into the core.

package io.github.andy_sheng.echarts.demo

import io.github.andy_sheng.echarts.EChartsFunction
import io.github.andy_sheng.echarts.call

private val WEEK = listOf("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")

/** The text of a tooltip */
private val formatter: EChartsFunction = { arguments ->
    val params = arguments[0] as Map<*, *>
    "${params["name"]}: ${params["value"]} pieces"
}

/** An error bar, drawn with the functions that `renderItem` gets */
private val renderErrorBar: EChartsFunction = { arguments ->
    val api = arguments[1] as Map<*, *>
    fun point(dimension: Int) = (api.call("coord", listOf(api.call("value", 0), api.call("value", dimension))) as List<*>)
        .map { (it as Number).toDouble() }
    val (x, low) = point(1)
    val high = point(2)[1]
    fun line(x1: Double, y1: Double, x2: Double, y2: Double) = mapOf(
        "type" to "line", "shape" to mapOf("x1" to x1, "y1" to y1, "x2" to x2, "y2" to y2),
        "style" to mapOf("stroke" to "#333", "lineWidth" to 1.5)
    )
    mapOf("type" to "group", "children" to listOf(
        line(x, low, x, high), line(x - 6, low, x + 6, low), line(x - 6, high, x + 6, high)
    ))
}

val FUNCTION_EXAMPLES: Map<String, Map<String, Any?>> = mapOf(
    "custom" to mapOf(
        "title" to mapOf("text" to "Custom series: error bars", "left" to "center"),
        "tooltip" to mapOf("trigger" to "item", "formatter" to formatter),
        "grid" to mapOf("left" to 45, "right" to 20, "top" to 60, "bottom" to 35),
        "xAxis" to mapOf("type" to "category", "data" to WEEK),
        "yAxis" to emptyMap<String, Any?>(),
        "series" to listOf(
            mapOf("type" to "bar", "data" to listOf(120, 200, 150, 80, 70, 110, 130)),
            mapOf(
                "type" to "custom", "z" to 3, "renderItem" to renderErrorBar, "encode" to mapOf("x" to 0, "y" to listOf(1, 2)),
                "data" to listOf(120, 200, 150, 80, 70, 110, 130).mapIndexed { i, v -> listOf(i, v - 15 - i, v + 20) }
            )
        )
    )
)

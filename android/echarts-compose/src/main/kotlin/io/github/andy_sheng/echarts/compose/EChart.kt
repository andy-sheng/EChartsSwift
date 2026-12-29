// The chart as a composable. A thin AndroidView around io.github.andy_sheng.echarts.EChartsView: the option is
// state, leaving the composition disposes the chart.

package io.github.andy_sheng.echarts.compose

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView
import io.github.andy_sheng.echarts.EChartsView

/**
 * Shows an ECharts [option]. A changed option merges into the chart like `setOption` upstream; pass
 * [notMerge] to start over instead. [configure] runs once with the fresh view, for event handlers and
 * everything else on [EChartsView.chart].
 */
@Composable
fun EChart(
    option: Map<String, Any?>,
    modifier: Modifier = Modifier,
    notMerge: Boolean = false,
    configure: (EChartsView) -> Unit = {},
) {
    Chart(option, modifier, configure) { view -> view.chart.setOption(option, notMerge = notMerge) }
}

/** [EChart] for an option that is a JSON text */
@Composable
fun EChart(
    json: String,
    modifier: Modifier = Modifier,
    notMerge: Boolean = false,
    configure: (EChartsView) -> Unit = {},
) {
    Chart(json, modifier, configure) { view -> view.chart.setOptionJson(json, notMerge = notMerge) }
}

@Composable
private fun Chart(option: Any, modifier: Modifier, configure: (EChartsView) -> Unit, set: (EChartsView) -> Unit) {
    AndroidView(
        factory = { context -> EChartsView(context).also(configure) },
        modifier = modifier,
        update = { view ->
            // `update` runs on every recomposition; only a changed option goes to the chart.
            if (view.tag !== option) {
                view.tag = option
                set(view)
            }
        },
        onRelease = { view -> view.dispose() },
    )
}

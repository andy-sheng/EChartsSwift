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
    AndroidView(
        factory = { context -> EChartsView(context).also(configure) },
        modifier = modifier,
        update = { view ->
            // `update` runs on every recomposition; only a changed option goes to the chart.
            if (view.tag !== option) {
                view.tag = option
                view.chart.setOption(option, notMerge = notMerge)
            }
        },
        onRelease = { view -> view.dispose() },
    )
}

// The chart as a composable. A thin AndroidView around io.github.andy_sheng.echarts.EChartsView: the option is
// state, leaving the composition disposes the chart.

package io.github.andy_sheng.echarts.compose

import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView
import io.github.andy_sheng.echarts.EChartsView

/**
 * Shows an ECharts [option]. A changed option merges into the chart like `setOption` upstream; pass
 * [notMerge] to start over instead. [theme] is a registered name or a map. [locale] is `"EN"`, `"ZH"`, another registered
 * name or a map; the chart starts anew with another one. [configure] runs once with the fresh view, for event handlers and
 * everything else on [EChartsView.chart].
 */
@Composable
fun EChart(
    option: Map<String, Any?>,
    modifier: Modifier = Modifier,
    notMerge: Boolean = false,
    theme: Any? = null,
    locale: Any? = null,
    configure: (EChartsView) -> Unit = {},
) {
    Chart(option, modifier, theme, locale, configure) { view -> view.chart.setOption(option, notMerge = notMerge) }
}

/** [EChart] for an option that is a JSON text */
@Composable
fun EChart(
    json: String,
    modifier: Modifier = Modifier,
    notMerge: Boolean = false,
    theme: Any? = null,
    locale: Any? = null,
    configure: (EChartsView) -> Unit = {},
) {
    Chart(json, modifier, theme, locale, configure) { view -> view.chart.setOptionJson(json, notMerge = notMerge) }
}

/** What a view shows */
private class Shown(val option: Any?, val theme: Any?)

@Composable
private fun Chart(
    option: Any, modifier: Modifier, theme: Any?, locale: Any?,
    configure: (EChartsView) -> Unit, set: (EChartsView) -> Unit,
) {
    key(locale) {
        AndroidView(
            factory = { context ->
                EChartsView(context, theme = theme, locale = locale).also {
                    it.tag = Shown(null, theme)
                    configure(it)
                }
            },
            modifier = modifier,
            update = { view ->
                // `update` runs on every recomposition; only what changed goes to the chart.
                val shown = view.tag as Shown
                view.tag = Shown(option, theme)
                // (`setTheme` keeps the present theme when it gets none.)
                if (shown.theme != theme) view.chart.setTheme(theme ?: "default")
                if (shown.option !== option) set(view)
            },
            onRelease = { view -> view.dispose() },
        )
    }
}

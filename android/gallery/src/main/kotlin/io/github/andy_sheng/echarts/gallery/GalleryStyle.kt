// The colours of the gallery, which are those of the iOS app, and the symbols of the categories.

package io.github.andy_sheng.echarts.gallery

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.List
import androidx.compose.material.icons.automirrored.outlined.ShowChart
import androidx.compose.material.icons.filled.BarChart
import androidx.compose.material.icons.filled.PieChart
import androidx.compose.material.icons.outlined.AccountTree
import androidx.compose.material.icons.outlined.AutoAwesomeMosaic
import androidx.compose.material.icons.outlined.BubbleChart
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material.icons.outlined.CallSplit
import androidx.compose.material.icons.outlined.CandlestickChart
import androidx.compose.material.icons.outlined.Construction
import androidx.compose.material.icons.outlined.Dataset
import androidx.compose.material.icons.outlined.Draw
import androidx.compose.material.icons.outlined.FilterList
import androidx.compose.material.icons.outlined.Flight
import androidx.compose.material.icons.outlined.GridOn
import androidx.compose.material.icons.outlined.HdrStrong
import androidx.compose.material.icons.outlined.Hub
import androidx.compose.material.icons.outlined.InsertChart
import androidx.compose.material.icons.outlined.LightMode
import androidx.compose.material.icons.outlined.Map
import androidx.compose.material.icons.outlined.Park
import androidx.compose.material.icons.outlined.Pentagon
import androidx.compose.material.icons.outlined.Speed
import androidx.compose.material.icons.outlined.TableChart
import androidx.compose.material.icons.outlined.TextFields
import androidx.compose.material.icons.outlined.Tune
import androidx.compose.material.icons.outlined.ViewDay
import androidx.compose.material.icons.outlined.Waves
import androidx.compose.material.icons.outlined.ZoomIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector

class GalleryStyle(
    val isDark: Boolean,
    val background: Color,
    val card: Color,
    val title: Color,
    val accent: Color,
    val label: Color,
    val secondaryLabel: Color,
    val tertiaryLabel: Color,
    val separator: Color,
    /** Of a button, a field and so on */
    val fill: Color,
    /** The chosen part of a control */
    val chosen: Color,
    val error: Color,
    val comment: Color,
    val string: Color,
    val number: Color,
    val keyword: Color,
) {
    companion object {
        val light = GalleryStyle(
            isDark = false, background = Color(0xFFF3F4FA), card = Color.White, title = Color(0xFF1F2A52),
            accent = Color(0xFFD9365B), label = Color.Black, secondaryLabel = Color(0x993C3C43),
            tertiaryLabel = Color(0x4D3C3C43), separator = Color(0x4A3C3C43), fill = Color(0x1F767680),
            chosen = Color.White, error = Color(0xFFFF3B30), comment = Color(0xFF8E8E93), string = Color(0xFF34C759),
            number = Color(0xFFFF9500), keyword = Color(0xFFAF52DE),
        )
        val dark = GalleryStyle(
            isDark = true, background = Color.Black, card = Color(0xFF1C1C1E), title = Color(0xFFE8EAF2),
            accent = Color(0xFFFF6B88), label = Color.White, secondaryLabel = Color(0x99EBEBF5),
            tertiaryLabel = Color(0x4DEBEBF5), separator = Color(0x99545458), fill = Color(0x3D767680),
            chosen = Color(0xFF636366), error = Color(0xFFFF453A), comment = Color(0xFF8E8E93),
            string = Color(0xFF30D158), number = Color(0xFFFF9F0A), keyword = Color(0xFFBF5AF2),
        )

        val current: GalleryStyle
            @Composable get() = LocalStyle.current
    }
}

private val LocalStyle = staticCompositionLocalOf { GalleryStyle.light }

@Composable
fun GalleryTheme(content: @Composable () -> Unit) {
    val style = if (isSystemInDarkTheme()) GalleryStyle.dark else GalleryStyle.light
    val colors = if (style.isDark) darkColorScheme(primary = style.accent, background = style.background, surface = style.card)
    else lightColorScheme(primary = style.accent, background = style.background, surface = style.card)
    CompositionLocalProvider(LocalStyle provides style) { MaterialTheme(colors, content = content) }
}

/** What stands for the SF Symbols of the iOS app, see assets/gallery/sections.json */
private val symbols = mapOf(
    "line" to Icons.AutoMirrored.Outlined.ShowChart, "bar" to Icons.Filled.BarChart, "pie" to Icons.Filled.PieChart,
    "scatter" to Icons.Outlined.BubbleChart, "map" to Icons.Outlined.Map, "candlestick" to Icons.Outlined.CandlestickChart,
    "radar" to Icons.Outlined.Pentagon, "boxplot" to Icons.Outlined.ViewDay, "heatmap" to Icons.Outlined.GridOn,
    "graph" to Icons.Outlined.Hub, "lines" to Icons.Outlined.Flight, "tree" to Icons.Outlined.AccountTree,
    "treemap" to Icons.Outlined.AutoAwesomeMosaic, "sunburst" to Icons.Outlined.LightMode,
    "parallel" to Icons.AutoMirrored.Outlined.List, "sankey" to Icons.Outlined.CallSplit,
    "funnel" to Icons.Outlined.FilterList, "gauge" to Icons.Outlined.Speed, "pictorialBar" to Icons.Outlined.Park,
    "themeRiver" to Icons.Outlined.Waves, "calendar" to Icons.Outlined.CalendarMonth, "matrix" to Icons.Outlined.TableChart,
    "chord" to Icons.Outlined.HdrStrong, "custom" to Icons.Outlined.Tune, "dataset" to Icons.Outlined.Dataset,
    "dataZoom" to Icons.Outlined.ZoomIn, "graphic" to Icons.Outlined.Draw, "rich" to Icons.Outlined.TextFields,
    "port" to Icons.Outlined.Construction,
)

val GallerySection.symbol: ImageVector get() = symbols[id] ?: Icons.Outlined.InsertChart

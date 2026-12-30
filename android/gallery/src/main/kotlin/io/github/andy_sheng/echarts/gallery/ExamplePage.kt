// One example: its source at the left (or below), its chart at the right (or above), after the editor of the ECharts website.
// The twin of ExampleViewController.swift of the iOS app. ExampleModel.kt does the work.

package io.github.andy_sheng.echarts.gallery

import android.app.Activity
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBackIos
import androidx.compose.material.icons.filled.Contrast
import androidx.compose.material.icons.filled.DarkMode
import androidx.compose.material.icons.outlined.DarkMode
import androidx.compose.material.icons.outlined.KeyboardHide
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView

@Composable
fun ExamplePage(example: GalleryExample, isReady: Boolean, onBack: () -> Unit) {
    val activity = LocalContext.current as Activity
    val style = GalleryStyle.current
    val model = remember(example) { ExampleModel(activity, example) }
    DisposableEffect(model) { onDispose(model::close) }
    LaunchedEffect(model, isReady) { if (isReady) model.isShown = true }

    BoxWithConstraints(Modifier.fillMaxSize().background(style.background)) {
        val isWide = maxWidth >= 900.dp || maxWidth > maxHeight && maxWidth >= 640.dp
        val hasTitles = maxWidth >= 700.dp
        val bars = WindowInsets.systemBars.union(WindowInsets.displayCutout)
        Column(Modifier.fillMaxSize().windowInsetsPadding(bars).consumeWindowInsets(bars).imePadding()) {
            TitleBar(example.title, onBack)
            Panes(isWide, (example.height / example.width).toFloat(), Modifier.weight(1f), model, hasTitles)
            KeyRow(model)
        }
    }
}

@Composable
private fun TitleBar(title: String, onBack: () -> Unit) {
    val style = GalleryStyle.current
    Box(Modifier.fillMaxWidth().height(44.dp)) {
        Row(
            Modifier.align(Alignment.CenterStart).clip(CircleShape).clickable(role = Role.Button, onClick = onBack)
                .padding(start = 12.dp, end = 10.dp, top = 8.dp, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Icon(Icons.AutoMirrored.Filled.ArrowBackIos, null, Modifier.size(18.dp), style.accent)
            Text("示例", color = style.accent, fontSize = 16.sp)
        }
        Text(
            title, Modifier.align(Alignment.Center).padding(horizontal = 84.dp).semantics { heading() }, style.label, 17.sp,
            fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis
        )
    }
}

/** The controls, the chart and the status, and the source. The chart stays in view while the keyboard is up. */
@Composable
private fun Panes(isWide: Boolean, aspect: Float, modifier: Modifier, model: ExampleModel, hasTitles: Boolean) {
    Layout({
        Controls(model, hasTitles)
        ChartCard(model)
        Text(
            model.status.text.ifEmpty { " " }, color = if (model.status.isError) GalleryStyle.current.error
            else GalleryStyle.current.secondaryLabel, fontSize = 12.sp, lineHeight = 16.sp, maxLines = 3,
            overflow = TextOverflow.Ellipsis
        )
        Code(model)
    }, modifier.fillMaxWidth()) { (controls, card, status, code), constraints ->
        val width = constraints.maxWidth
        val height = constraints.maxHeight
        val margin = 12.dp.roundToPx()
        val gap = 8.dp.roundToPx()
        val codeWidth = if (isWide) (width * 0.44f).toInt() else width
        val left = if (isWide) codeWidth + margin else margin
        val chartWidth = (width - left - margin).coerceAtLeast(0)
        val wide = Constraints(minWidth = chartWidth, maxWidth = chartWidth)
        val controlsPart = controls.measure(wide)
        val statusPart = status.measure(wide)
        // In a narrow window the source gets at least 0.8 of what the chart has.
        val room = if (isWide) height - 2 * gap else ((height - 2 * gap) / 1.8f).toInt()
        val cardHeight = minOf((chartWidth * aspect).toInt(), room - controlsPart.height - statusPart.height - 2 * gap)
            .coerceAtLeast(0)
        val cardPart = card.measure(Constraints.fixed(chartWidth, cardHeight))
        val cardTop = gap + controlsPart.height + gap
        val statusTop = cardTop + cardHeight + gap
        val codeTop = if (isWide) 0 else statusTop + statusPart.height + gap
        val codePart = code.measure(Constraints.fixed(codeWidth, (height - codeTop).coerceAtLeast(0)))
        layout(width, height) {
            controlsPart.place(left, gap)
            cardPart.place(left, cardTop)
            statusPart.place(left, statusTop)
            codePart.place(0, codeTop)
        }
    }
}

@Composable
private fun ChartCard(model: ExampleModel) {
    Box(Modifier.clip(RoundedCornerShape(8.dp)).background(Color(model.background)), Alignment.Center) {
        AndroidView({ model.card }, Modifier.fillMaxSize().semantics { contentDescription = "图表" })
        if (model.isLoading) CircularProgressIndicator(Modifier.size(24.dp), Color.Gray, 2.dp)
    }
}

// ---------------------------------------------------------------------- The controls

@Composable
private fun Controls(model: ExampleModel, hasTitles: Boolean) {
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
        Row(Modifier.background(GalleryStyle.current.fill, RoundedCornerShape(9.dp)).padding(2.dp)) {
            Segment("原生", !model.isWeb) { model.choose(isWeb = false) }
            Segment("echarts.js", model.isWeb) { model.choose(isWeb = true) }
        }
        Spacer(Modifier.weight(1f))
        Toggle(
            "深色模式", if (model.isDark) Icons.Filled.DarkMode else Icons.Outlined.DarkMode, model.isDark, hasTitles
        ) { model.choose(isDark = !model.isDark) }
        Toggle("无障碍花纹", Icons.Filled.Contrast, model.hasDecal, hasTitles) { model.choose(hasDecal = !model.hasDecal) }
    }
}

@Composable
private fun Segment(name: String, isChosen: Boolean, onChoose: () -> Unit) {
    val style = GalleryStyle.current
    val shape = RoundedCornerShape(7.dp)
    Box(
        (if (isChosen) Modifier.shadow(2.dp, shape).background(style.chosen, shape) else Modifier).clip(shape)
            .clickable(role = Role.Tab) { if (!isChosen) onChoose() }.semantics { selected = isChosen }
            .height(28.dp).width(88.dp),
        Alignment.Center
    ) {
        Text(
            name, color = style.label, fontSize = 13.sp,
            fontWeight = if (isChosen) FontWeight.SemiBold else FontWeight.Normal
        )
    }
}

/** A switch that fits next to the others on a phone */
@Composable
private fun Toggle(name: String, symbol: ImageVector, isOn: Boolean, hasTitle: Boolean, onToggle: () -> Unit) {
    val style = GalleryStyle.current
    val color = if (isOn) style.accent else style.label
    Row(
        Modifier.clip(CircleShape).background(if (isOn) style.accent.copy(alpha = 0.15f) else style.fill)
            .clickable(role = Role.Switch, onClick = onToggle)
            .semantics {
                contentDescription = name
                selected = isOn
            }
            .height(30.dp).padding(horizontal = 11.dp),
        Arrangement.spacedBy(4.dp), Alignment.CenterVertically
    ) {
        Icon(symbol, null, Modifier.size(16.dp), color)
        if (hasTitle) Text(name, color = color, fontSize = 13.sp)
    }
}

// ---------------------------------------------------------------------- The source

@Composable
private fun Code(model: ExampleModel) {
    val style = GalleryStyle.current
    Column(Modifier.background(style.card)) {
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp), Arrangement.spacedBy(8.dp),
            Alignment.CenterVertically
        ) {
            Text("代码编辑", color = style.label, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
            Text(
                " JS ", Modifier.background(Color(0xFFF7DE1F)), Color.Black, 11.sp, fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace, lineHeight = 14.sp
            )
            Spacer(Modifier.weight(1f))
            Button("还原", style.fill, style.label, model.isEdited, model::reset)
            Button("运行", style.accent, Color.White, true, model::run)
        }
        HorizontalDivider(color = style.separator, thickness = 0.5.dp)
        AndroidView({ model.editor }, Modifier.fillMaxSize(), update = { it.style = style })
    }
}

@Composable
private fun Button(name: String, background: Color, color: Color, isEnabled: Boolean, onClick: () -> Unit) {
    val alpha = if (isEnabled) 1f else 0.35f
    Box(
        Modifier.clip(CircleShape).background(background.copy(alpha = background.alpha * alpha))
            .clickable(isEnabled, role = Role.Button, onClick = onClick).height(28.dp).padding(horizontal = 12.dp),
        Alignment.Center
    ) { Text(name, color = color.copy(alpha = alpha), fontSize = 14.sp) }
}

/** The characters of a script are on the second and third page of the keyboard. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun KeyRow(model: ExampleModel) {
    if (!WindowInsets.isImeVisible) return
    val style = GalleryStyle.current
    val keyboard = LocalSoftwareKeyboardController.current
    Row(
        Modifier.fillMaxWidth().background(style.background).height(44.dp).padding(start = 4.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        for (key in listOf("{", "}", "[", "]", "(", ")", "'", ":", ",", ";", "=")) {
            Box(Modifier.weight(1f).height(44.dp).clickable(role = Role.Button) { model.editor.insert(key) }, Alignment.Center) {
                Text(key, color = style.label, fontSize = 18.sp, fontFamily = FontFamily.Monospace)
            }
        }
        Box(Modifier.width(48.dp).height(44.dp).clickable(role = Role.Button) { keyboard?.hide() }, Alignment.Center) {
            Icon(Icons.Outlined.KeyboardHide, "收起键盘", Modifier.size(22.dp), style.label)
        }
    }
}

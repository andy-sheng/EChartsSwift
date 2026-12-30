// All charts on one page, after the examples page of the ECharts website: the categories in a column at the left (in a row at
// the top of a narrow window), a card for each example. The twin of GalleryViewController.swift of the iOS app.

package io.github.andy_sheng.echarts.gallery

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Cancel
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filter
import androidx.compose.runtime.snapshotFlow
import kotlinx.coroutines.launch

@Composable
fun GalleryPage(query: String, onQuery: (String) -> Unit, grid: LazyGridState, onOpen: (GalleryExample) -> Unit) {
    val style = GalleryStyle.current
    val sections = remember(query) { GallerySection.matching(query) }
    /** The places of the headers in the grid */
    val headers = remember(sections) { sections.runningFold(0) { at, section -> at + 1 + section.examples.size } }

    // The category at the top of the page. One that was tapped stays marked while the page scrolls to it.
    var target by remember { mutableStateOf<String?>(null) }
    val top = with(LocalDensity.current) { 60.dp.roundToPx() }
    val current by remember(sections) {
        derivedStateOf {
            val layout = grid.layoutInfo
            val passed = layout.visibleItemsInfo.lastOrNull {
                it.offset.y + layout.beforeContentPadding <= top && it.index in headers
            }?.index ?: 0
            val index = headers.indexOfLast { it <= maxOf(passed, grid.firstVisibleItemIndex) }
            target ?: sections.getOrNull(index.coerceAtLeast(0))?.id
        }
    }
    val scope = rememberCoroutineScope()
    val open: (GallerySection) -> Unit = { section ->
        scope.launch {
            target = section.id
            try {
                grid.animateScrollToItem(headers[sections.indexOf(section)])
            } finally {
                target = null
            }
        }
    }

    val focus = LocalFocusManager.current
    LaunchedEffect(grid) { snapshotFlow { grid.isScrollInProgress }.filter { it }.collect { focus.clearFocus() } }
    val shownQuery by androidx.compose.runtime.rememberUpdatedState(query)
    LaunchedEffect(grid) { snapshotFlow { shownQuery }.drop(1).collect { grid.scrollToItem(0) } }

    BoxWithConstraints(Modifier.fillMaxSize().background(style.background)) {
        val isWide = maxWidth >= 700.dp
        val sides = WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Top)
        Column(Modifier.windowInsetsPadding(sides)) {
            Box(Modifier.fillMaxWidth().height(44.dp), Alignment.Center) {
                Text(
                    "图表示例", Modifier.semantics { heading() }, style.label, 17.sp, fontWeight = FontWeight.SemiBold)
            }
            if (isWide) {
                Row {
                    CategoryColumn(sections, current, open)
                    VerticalDivider(color = style.separator, thickness = 0.5.dp)
                    ExampleGrid(sections, grid, onOpen)
                }
            } else {
                CategoryRow(sections, current, open)
                HorizontalDivider(color = style.separator, thickness = 0.5.dp)
                ExampleGrid(sections, grid, onOpen)
            }
        }
        SearchField(
            query, onQuery,
            Modifier.align(Alignment.BottomCenter).navigationBarsPadding().imePadding()
                // Below the examples, not below the categories
                .windowInsetsPadding(sides.only(WindowInsetsSides.Horizontal)).padding(start = if (isWide) COLUMN else 0.dp)
                .padding(horizontal = 28.dp, vertical = 12.dp).widthIn(max = 480.dp).fillMaxWidth()
        )
    }
}

@Composable
private fun SearchField(query: String, onQuery: (String) -> Unit, modifier: Modifier) {
    val style = GalleryStyle.current
    Row(
        modifier.shadow(12.dp, CircleShape, ambientColor = Color(0x40000000), spotColor = Color(0x40000000))
            .background(style.card, CircleShape).border(0.5.dp, style.separator, CircleShape).height(48.dp).padding(horizontal = 16.dp),
        Arrangement.spacedBy(8.dp), Alignment.CenterVertically
    ) {
        Icon(Icons.Outlined.Search, null, Modifier.size(20.dp), style.secondaryLabel)
        BasicTextField(
            query, onQuery, Modifier.weight(1f).semantics { contentDescription = "搜索" },
            textStyle = TextStyle(style.label, 16.sp), cursorBrush = SolidColor(style.accent), singleLine = true,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            decorationBox = { field ->
                if (query.isEmpty()) {
                    Text("搜索 ${GalleryExample.all.size} 个示例", color = style.secondaryLabel, fontSize = 16.sp, maxLines = 1)
                }
                field()
            }
        )
        if (query.isNotEmpty()) {
            Icon(
                Icons.Filled.Cancel, "清除", Modifier.clip(CircleShape).clickable { onQuery("") }.size(20.dp),
                style.tertiaryLabel
            )
        }
    }
}

// ---------------------------------------------------------------------- The categories

@Composable
private fun CategoryRow(sections: List<GallerySection>, current: String?, open: (GallerySection) -> Unit) {
    val list = rememberLazyListState()
    KeepInTheMiddle(list, sections, current)
    LazyRow(
        Modifier.height(48.dp), list, PaddingValues(horizontal = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically
    ) {
        items(sections, { it.id }) { Category(it, it.id == current, Modifier, open) }
    }
}

private val COLUMN = 176.dp

@Composable
private fun CategoryColumn(sections: List<GallerySection>, current: String?, open: (GallerySection) -> Unit) {
    val list = rememberLazyListState()
    KeepInTheMiddle(list, sections, current)
    val bottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    LazyColumn(
        Modifier.width(COLUMN).fillMaxHeight(), list,
        PaddingValues(start = 8.dp, end = 8.dp, top = 6.dp, bottom = 6.dp + bottom),
        verticalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        items(sections, { it.id }) { Category(it, it.id == current, Modifier.fillMaxWidth(), open) }
    }
}

@Composable
private fun KeepInTheMiddle(list: LazyListState, sections: List<GallerySection>, current: String?) {
    LaunchedEffect(current, sections) {
        val index = sections.indexOfFirst { it.id == current }
        if (index < 0) return@LaunchedEffect
        val layout = list.layoutInfo
        val size = layout.viewportEndOffset - layout.viewportStartOffset
        val item = layout.visibleItemsInfo.firstOrNull { it.index == index }?.size
            ?: layout.visibleItemsInfo.map { it.size }.average().takeIf { !it.isNaN() }?.toInt() ?: 0
        list.animateScrollToItem(index, -(size - item) / 2 + layout.beforeContentPadding)
    }
}

@Composable
private fun Category(section: GallerySection, isMarked: Boolean, modifier: Modifier, open: (GallerySection) -> Unit) {
    val style = GalleryStyle.current
    Row(
        modifier.clip(RoundedCornerShape(8.dp))
            .background(if (isMarked) style.accent.copy(alpha = 0.1f) else Color.Transparent)
            .clickable(role = Role.Tab) { open(section) }.semantics { selected = isMarked }
            .height(36.dp).padding(horizontal = 10.dp),
        Arrangement.spacedBy(8.dp), Alignment.CenterVertically
    ) {
        Icon(section.symbol, null, Modifier.size(18.dp), if (isMarked) style.accent else style.secondaryLabel)
        Text(
            section.title, color = if (isMarked) style.accent else style.label, fontSize = 14.sp, maxLines = 1,
            fontWeight = if (isMarked) FontWeight.SemiBold else FontWeight.Normal
        )
    }
}

// ---------------------------------------------------------------------- The examples

@Composable
private fun ExampleGrid(sections: List<GallerySection>, grid: LazyGridState, onOpen: (GalleryExample) -> Unit) {
    val style = GalleryStyle.current
    if (sections.isEmpty()) {
        // (In the middle of what the keyboard and the search field leave)
        return Box(Modifier.fillMaxSize().imePadding().padding(bottom = 72.dp), Alignment.Center) { Text("没有找到相关示例", color = style.secondaryLabel) }
    }
    BoxWithConstraints {
        val spacing = if (maxWidth >= 600.dp) 20.dp else 12.dp
        val columns = maxOf(2, ((maxWidth - spacing) / 236.dp).toInt())
        // The last cards can be scrolled out from under the search field.
        val bottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding() + 84.dp
        LazyVerticalGrid(
            GridCells.Fixed(columns), Modifier.fillMaxSize(), grid,
            PaddingValues(start = spacing, end = spacing, bottom = bottom),
            horizontalArrangement = Arrangement.spacedBy(spacing), verticalArrangement = Arrangement.spacedBy(spacing)
        ) {
            for ((index, section) in sections.withIndex()) {
                item(section.id, { GridItemSpan(maxLineSpan) }, "header") {
                    Header(section, Modifier.padding(top = if (index == 0) 0.dp else 28.dp - spacing))
                }
                items(section.examples, { "${section.id}/${it.name}" }, contentType = { "example" }) {
                    Card(it, section, onOpen)
                }
            }
        }
    }
}

@Composable
private fun Header(section: GallerySection, modifier: Modifier) {
    val style = GalleryStyle.current
    Column(modifier.height(44.dp).semantics { heading() }, Arrangement.Bottom) {
        Text(
            buildAnnotatedString {
                append(section.title)
                withStyle(SpanStyle(style.secondaryLabel, 14.sp, FontWeight.Normal)) {
                    append("  ${section.id} · ${section.examples.size}")
                }
            },
            Modifier.padding(bottom = 8.dp), style.label, 20.sp, fontWeight = FontWeight.SemiBold, maxLines = 1
        )
        HorizontalDivider(color = style.separator, thickness = 0.5.dp)
    }
}

@Composable
private fun Card(example: GalleryExample, section: GallerySection, onOpen: (GalleryExample) -> Unit) {
    val style = GalleryStyle.current
    var picture by remember(example.name) { mutableStateOf(GalleryThumbnail.cached(example.name)) }
    LaunchedEffect(example.name) { if (picture == null) picture = GalleryThumbnail.load(example.name) }
    val shape = RoundedCornerShape(8.dp)
    Column(
        Modifier.shadow(3.dp, shape, ambientColor = Color(0x33000000), spotColor = Color(0x33000000)).clip(shape)
            .background(style.card).clickable { onOpen(example) }
    ) {
        val shown = picture
        // The picture need not have the proportions of the card.
        val edge = if (shown == null) Color.Transparent else Color(shown.edge)
        Box(Modifier.fillMaxWidth().aspectRatio(1 / 0.72f).background(edge), Alignment.Center) {
            if (shown == null) Icon(section.symbol, null, Modifier.size(40.dp), style.tertiaryLabel)
            else Image(remember(shown) { shown.image.asImageBitmap() }, null, Modifier.fillMaxSize(), contentScale = ContentScale.Fit)
        }
        Column(Modifier.height(56.dp).padding(horizontal = 12.dp), Arrangement.Center) {
            Text(
                example.title, color = style.title, fontSize = 14.sp, lineHeight = 19.sp, maxLines = 1,
                fontWeight = FontWeight.SemiBold, overflow = TextOverflow.Ellipsis
            )
            Text(
                example.subtitle, color = style.secondaryLabel, fontSize = 12.sp, lineHeight = 17.sp, maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

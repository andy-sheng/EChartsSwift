// The entry of the gallery: the examples of assets/examples as a small copy of the examples page of the ECharts website. All
// charts are on one page (GalleryPage.kt), and each has a page with its source, which can be edited, next to the chart
// (ExamplePage.kt). The source is JavaScript. ExampleScript runs it in QuickJS and hands the option to the Rust core; the same
// source can be run with echarts.js in a WebView to compare. The twin of Sources/EChartsDemoGalleryiOS.

package io.github.andy_sheng.echarts.gallery

import android.content.res.Configuration
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import io.github.andy_sheng.echarts.gallery.script.ExampleScript
import kotlinx.coroutines.delay

class MainActivity : ComponentActivity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        GalleryFiles.assets = applicationContext.assets
        ExampleScript.install(applicationContext)
        enableEdgeToEdge()
        // To open one from a computer: adb shell am start -n <the app>/.MainActivity -e example official-bar-simple
        val first = intent.getStringExtra("example")
        setContent { GalleryTheme { Gallery(first) } }
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        // The bars of the system get the colors for a dark page, or for a light one.
        enableEdgeToEdge()
    }
}

@Composable
private fun Gallery(first: String?) {
    var shown by rememberSaveable { mutableStateOf(first) }
    var query by rememberSaveable { mutableStateOf("") }
    val grid = rememberLazyGridState()
    BackHandler(shown != null) { shown = null }
    // Reading echarts.js takes a moment. It is done for the next page while nothing else happens.
    LaunchedEffect(shown) {
        delay(500)
        ExampleScript.prepare()
    }
    AnimatedContent(
        shown,
        transitionSpec = {
            val move = tween<androidx.compose.ui.unit.IntOffset>(280)
            if (targetState != null) slideInHorizontally(move) { it } togetherWith slideOutHorizontally(move) { -it / 4 }
            else (slideInHorizontally(move) { -it / 4 } togetherWith slideOutHorizontally(move) { it })
                .apply { targetContentZIndex = -1f }
        },
        label = "page",
    ) { name ->
        val example = name?.let(GalleryExample::named)
        if (example == null) GalleryPage(query, { query = it }, grid) { shown = it.name }
        else ExamplePage(example, isReady = !transition.isRunning) { shown = null }
    }
}

// What a page of an example does: it runs the source on the Rust core, or on echarts.js in a web view, and says what came
// out. ExamplePage.kt lays it out. The twin of ExampleViewController.swift of the iOS app.

package io.github.andy_sheng.echarts.gallery

import android.annotation.SuppressLint
import android.app.Activity
import android.graphics.Color
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.View
import android.util.Log
import android.view.ViewGroup
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.andy_sheng.echarts.EChartsView
import io.github.andy_sheng.echarts.gallery.script.ExampleScript
import io.github.andy_sheng.echarts.gallery.script.ExampleSource
import java.io.ByteArrayInputStream
import java.io.IOException
import java.text.DateFormat
import java.util.Date
import java.util.Locale
import org.json.JSONTokener

class ExampleModel(private val activity: Activity, val example: GalleryExample) {

    class Status(val text: String, val isError: Boolean = false)

    val editor = CodeEditorView(activity)
    val card = FitBox(activity, example.width, example.height)

    var status by mutableStateOf(Status(""))
        private set
    var isLoading by mutableStateOf(true)
        private set

    /** The card is wider than the chart while the keyboard is up. It continues the background of the chart. */
    var background by mutableStateOf(Color.WHITE)
        private set
    var isEdited by mutableStateOf(false)
        private set

    // What the controls say
    var isWeb by mutableStateOf(false)
        private set
    var isDark by mutableStateOf(false)
        private set
    var hasDecal by mutableStateOf(false)
        private set

    private var source: ExampleSource? = null
    private var script: ExampleScript? = null
    private var native: EChartsView? = null
    private var web: WebView? = null
    private var isClosed = false

    /** Runs the source a moment after the last key */
    private val handler = Handler(Looper.getMainLooper())
    private val pending = Runnable(::run)
    private var lastDuration = 0.0

    init {
        editor.onChange = ::sourceDidChange
        // A big example takes a while, up to 30 MB.
        Thread(null, {
            val read = try {
                Result.success(ExampleSource(example.readSource()))
            } catch (error: IOException) {
                Result.failure(error)
            } catch (error: OutOfMemoryError) {
                Result.failure(error)
            }
            handler.post { if (!isClosed) sourceIsRead(read) }
        }, "source").start()
        ExampleScript.take { made ->
            if (isClosed) return@take made.close()
            script = made
            start()
        }
    }

    /** The page has slid in. Before that, the work for a chart would stop it. */
    var isShown = false
        set(value) {
            field = value
            start()
        }

    private fun sourceIsRead(read: Result<ExampleSource>) {
        val source = read.getOrNull() ?: return show("读不到 assets/examples/${example.name}.js", isError = true)
        this.source = source
        start()
    }

    private var hasStarted = false

    private fun start() {
        val source = source
        if (hasStarted || !isShown || source == null || script == null) return
        hasStarted = true
        editor.source = source.text
        run()
    }

    fun close() {
        isClosed = true
        handler.removeCallbacks(pending)
        script?.close()
        removeChart()
    }

    // ------------------------------------------------------------------ Source

    private fun sourceDidChange() {
        handler.removeCallbacks(pending)
        isEdited = editor.source != source?.text
        if (lastDuration > SLOW) return show("已修改。这个图表较大，点「运行」生效", isError = false)
        handler.postDelayed(pending, 600)
    }

    fun reset() {
        editor.source = source?.text ?: return
        isEdited = false
        run()
    }

    // ------------------------------------------------------------------ Running

    fun choose(isWeb: Boolean = this.isWeb, isDark: Boolean = this.isDark, hasDecal: Boolean = this.hasDecal) {
        this.isWeb = isWeb
        this.isDark = isDark
        this.hasDecal = hasDecal
        run()
    }

    fun run() {
        handler.removeCallbacks(pending)
        if (!hasStarted || isClosed) return
        if (isWeb) runWeb() else runNative()
    }

    /** A new chart for each run. The last one stays if the source has an error. */
    private fun runNative() {
        val source = source ?: return
        val script = script ?: return
        val start = SystemClock.elapsedRealtimeNanos()
        val new = EChartsView(activity, theme = if (isDark) "dark" else null, locale = "ZH")
        card.size(new)
        editor.errorLine = null
        var callbackError: String? = null
        script.onLog = { level, message, line ->
            if (level == ExampleScript.LogLevel.ERROR) {
                if (callbackError == null) {
                    callbackError = message
                    show(message, line)
                }
            } else if (level == ExampleScript.LogLevel.ALERT) show(message, isError = false)
        }
        script.onFirstOption = null
        val hasOption = try {
            script.run(
                editor.source, source.folds, new.chart,
                if (hasDecal) mapOf("aria" to mapOf("enabled" to true, "decal" to mapOf("show" to true))) else emptyMap(),
                isKnown = !isEdited)
        } catch (failure: ExampleScript.Failure) {
            new.dispose()
            return show(failure.message ?: "", failure.line)
        }
        removeChart()
        native = new
        new.chart.frame()
        card.show(new)
        background = new.chart.reader.background.takeIf { it != 0 } ?: Color.WHITE
        lastDuration = (SystemClock.elapsedRealtimeNanos() - start) / 1e9
        if (callbackError != null) return
        if (!hasOption) {
            script.onFirstOption = { if (callbackError == null) showDone("Rust 核心", lastDuration) }
            return show("已运行，图表还没有内容", isError = false)
        }
        showDone("Rust 核心", lastDuration)
    }

    @SuppressLint("SetJavaScriptEnabled")  // It is the script of the example.
    private fun runWeb() {
        val source = source ?: return
        val start = SystemClock.elapsedRealtimeNanos()
        script?.stop()
        editor.errorLine = null
        removeChart()
        isLoading = true
        val text = editor.source
        val theme = if (isDark) "dark" else null
        val hasDecal = hasDecal
        val new = WebView(activity)
        new.settings.apply {
            javaScriptEnabled = true
            // As wide as the example says
            useWideViewPort = true
            loadWithOverviewMode = true
        }
        new.isVerticalScrollBarEnabled = false
        new.isHorizontalScrollBarEnabled = false
        background = if (isDark) Color.BLACK else Color.WHITE
        new.setBackgroundColor(background)
        new.webViewClient = object : WebViewClient() {
            /** (On another thread. The page may have 30 MB, too much for `loadData`.) */
            override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
                if (request.url.toString() != PAGE) return null
                val page = example.webPage(source.standalone(text), theme, "ZH", hasDecal)
                return WebResourceResponse("text/html", "utf-8", ByteArrayInputStream(page.toByteArray()))
            }

            override fun onPageFinished(view: WebView, url: String) {
                view.evaluateJavascript("window.__error") { result ->
                    if (view !== web) return@evaluateJavascript
                    val message = (JSONTokener(result).nextValue() as? String ?: "").lineSequence().first()
                    if (message.isNotEmpty()) show("echarts.js：$message", isError = true)
                    else showDone("echarts.js", (SystemClock.elapsedRealtimeNanos() - start) / 1e9)
                }
            }
        }
        web = new
        card.show(new)
        new.loadUrl(PAGE)
    }

    private fun removeChart() {
        card.removeAllViews()
        native?.dispose()
        native = null
        web?.destroy()
        web = null
    }

    // ------------------------------------------------------------------ Status

    private fun showDone(engine: String, seconds: Double) {
        val time = DateFormat.getTimeInstance(DateFormat.MEDIUM, Locale.CHINA).format(Date())
        show(String.format(Locale.ROOT, "%s  图表已生成，%.0f ms（%s）", time, seconds * 1000, engine), isError = false)
    }

    private fun show(message: String, line: Int?) {
        editor.errorLine = line
        show(if (line == null) message else "第 $line 行：$message", isError = true)
    }

    private fun show(text: String, isError: Boolean) {
        isLoading = false
        status = Status(text, isError)
        Log.i("Gallery", "${example.name}: $text")
    }

    private companion object {
        /** In seconds. A chart that takes longer is not made again after each key. */
        const val SLOW = 1.0

        /** Nothing is loaded from there. */
        const val PAGE = "https://example.invalid/"
    }
}

/**
 * Shows a chart of [logicalWidth] × [logicalHeight] units in the size that it has in a card of the same proportions. A lower
 * card shows it smaller, as while the keyboard is up; the chart does not notice. A web view scales its page itself.
 */
@SuppressLint("ViewConstructor")
class FitBox(activity: Activity, private val logicalWidth: Double, private val logicalHeight: Double) : ViewGroup(activity) {

    private fun heightFor(width: Int) = Math.round(width * logicalHeight / logicalWidth).toInt()

    /** Gives a chart its size before it is shown, because a script asks for it. */
    fun size(view: EChartsView) {
        val shownWidth = if (width > 0) width else Math.round(logicalWidth).toInt()
        val scale = shownWidth / logicalWidth
        view.pixelsPerUnit = scale
        view.layout(0, 0, shownWidth, heightFor(shownWidth))
        // (Without the errors of the division)
        view.chart.resize(logicalWidth, logicalHeight, scale)
    }

    fun show(view: View) = addView(view)

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val width = MeasureSpec.getSize(widthMeasureSpec)
        val height = MeasureSpec.getSize(heightMeasureSpec)
        for (index in 0 until childCount) {
            getChildAt(index).measure(
                MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY),
                MeasureSpec.makeMeasureSpec(heightFor(width), MeasureSpec.EXACTLY)
            )
        }
        setMeasuredDimension(width, height)
    }

    override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
        val width = right - left
        val height = bottom - top
        val full = heightFor(width)
        val scale = if (full > height && full > 0) height / full.toFloat() else 1f
        for (index in 0 until childCount) {
            val child = getChildAt(index)
            // Another width, when the device was turned
            if (child is EChartsView && child.width != width && width > 0) size(child)
            child.layout(0, 0, width, full)
            child.pivotX = 0f
            child.pivotY = 0f
            child.scaleX = scale
            child.scaleY = scale
            child.translationX = width * (1 - scale) / 2
            child.translationY = (height - full * scale) / 2
        }
    }
}

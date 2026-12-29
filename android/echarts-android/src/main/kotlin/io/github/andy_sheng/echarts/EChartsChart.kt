// One chart over the border: options go in as maps or JSON, frames come back as a bitmap. All calls on
// one thread, normally the main one. [EChartsView] wraps this for layouts; use the chart directly for
// off-screen rendering or a custom view.

package io.github.andy_sheng.echarts

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.roundToInt

/** Touch phases of [EChartsChart.touch]. */
object TouchPhase {
    const val BEGAN = 0
    const val MOVED = 1
    const val ENDED = 2
    const val CANCELLED = 3
}

class EChartsChart(
    context: Context? = null,
    width: Double,
    height: Double,
    /** Pixels per chart unit; a view passes the display density so units are dp. */
    scale: Double = 1.0,
    theme: String? = null,
    /** `"EN"`, `"ZH"` or a name of [registerLocale], or a JSON object with the texts that differ from the English ones. */
    locale: String? = null,
) {
    /** A new frame is drawn into [bitmap]. The same bitmap is reused between frames. */
    var onBitmap: ((Bitmap) -> Unit)? = null

    /** The chart starts or stops animating; while true, call [frame] once per display frame. */
    var onWantsFrames: ((Boolean) -> Unit)? = null

    /** A CSS cursor name like `"pointer"`, for hover on mouse devices. */
    var onCursor: ((String) -> Unit)? = null

    val reader = DrawListReader()

    var wantsFrames = false
        private set

    /** The pixels of the last frame. */
    var bitmap: Bitmap? = null
        private set

    var group: String? = null
        set(value) {
            field = value
            withChart { Native.setGroup(it, value) }
        }

    private var handle = 0L
    private val callbackIds = ArrayList<Double>()
    private val listeners = HashMap<Double, (Map<String, Any?>) -> Unit>()
    private var nextListenerId = 1.0

    private val host = object : ChartHost {
        override fun present(frame: ByteBuffer) {
            val ints = frame.order(ByteOrder.nativeOrder()).asIntBuffer()
            val words = IntArray(ints.remaining())
            ints.get(words)
            reader.load(words)
            val drawn = render()
            onBitmap?.invoke(drawn)
        }

        override fun wantsFrames(wanted: Boolean) {
            wantsFrames = wanted
            onWantsFrames?.invoke(wanted)
        }

        override fun setCursor(cursor: String) {
            onCursor?.invoke(cursor)
        }

        override fun onEvent(id: Double, name: String, paramsJson: String) {
            val params = OptionJson.decode(paramsJson)
            @Suppress("UNCHECKED_CAST")
            listeners[id]?.invoke(params as? Map<String, Any?> ?: emptyMap())
        }
    }

    init {
        installPlatform(context)
        handle = Native.create(host, width, height, scale, theme, locale)
    }

    val isDisposed: Boolean get() = handle == 0L

    /** Lets go of the core side. A detached view only pauses; this is the explicit end of the chart. */
    fun dispose() {
        val chart = handle
        if (chart == 0L) return
        handle = 0
        Native.destroy(chart)
        CallbackRegistry.remove(callbackIds)
        callbackIds.clear()
        listeners.clear()
        wantsFrames = false
    }

    private inline fun <T> withChart(default: T, body: (Long) -> T): T =
        if (handle == 0L) default else body(handle)

    private inline fun withChart(body: (Long) -> Unit) {
        if (handle != 0L) body(handle)
    }

    // ------------------------------------------------------------------ Options

    /** The option as a map; [EChartsFunction] values anywhere inside become callbacks. */
    fun setOption(
        option: Map<String, Any?>,
        notMerge: Boolean = false,
        lazyUpdate: Boolean = false,
        silent: Boolean = false,
        replaceMerge: List<String>? = null,
    ) {
        val registered = ArrayList<Double>()
        val json = OptionJson.encode(option, registered)
        callbackIds.addAll(registered)
        setOptionJson(json, notMerge, lazyUpdate, silent, replaceMerge)
    }

    /** The option as a JSON text, for options that already are one. */
    fun setOptionJson(
        json: String,
        notMerge: Boolean = false,
        lazyUpdate: Boolean = false,
        silent: Boolean = false,
        replaceMerge: List<String>? = null,
    ) {
        var flags = 0
        if (notMerge) flags = flags or Native.NOT_MERGE
        if (lazyUpdate) flags = flags or Native.LAZY_UPDATE
        if (silent) flags = flags or Native.SILENT
        withChart { Native.setOption(it, json, flags, replaceMerge?.joinToString(",")) }
    }

    /**
     * More data for a series, while the chart shows or still paints the data before. Only the new data is painted,
     * which ECharts supports for the series with progressive rendering; the extents of the axes stay as they are
     * until the next update. [data] is a list of items, or a map of columns for a dataset of columns.
     */
    fun appendData(seriesIndex: Int, data: Any) {
        val registered = ArrayList<Double>()
        val json = OptionJson.encode(data, registered)
        callbackIds.addAll(registered)
        withChart { Native.appendData(it, seriesIndex, json) }
    }

    /**
     * The same for a typed array, without JSON: the values of the first item, then the ones of the second and so on,
     * or the flat coordinates of a `lines` series. The data of the series in the option has to be an
     * [EChartsTypedArray] as well, which can be empty, with the `dimensions` of the items next to it.
     */
    fun appendData(seriesIndex: Int, numbers: DoubleArray) {
        withChart { Native.appendNumbers(it, seriesIndex, numbers) }
    }

    /** The current option. Functions that went in come back as null. */
    val option: Map<String, Any?>?
        get() = withChart(null) { chart ->
            @Suppress("UNCHECKED_CAST")
            Native.getOption(chart)?.let { OptionJson.decode(it) as? Map<String, Any?> }
        }

    /** The description of the chart for accessibility that the component `aria` of the option has made. */
    val ariaLabel: String?
        get() = withChart(null) { Native.getAriaLabel(it) }

    // ------------------------------------------------------------------ Life

    fun resize(width: Double, height: Double, scale: Double) {
        withChart { Native.resize(it, width, height, scale) }
    }

    /** One step of the animations; call while [wantsFrames]. */
    fun frame() {
        withChart { Native.frame(it) }
    }

    /** A hidden chart stops its clock; it catches up when it is visible again. */
    fun setVisible(visible: Boolean) {
        withChart { Native.setVisible(it, visible) }
    }

    fun dispatchAction(action: Map<String, Any?>, silent: Boolean = false, flush: Boolean = false) {
        withChart { Native.dispatchAction(it, OptionJson.encode(action, ArrayList()), silent, flush) }
    }

    // ------------------------------------------------------------------ Events

    /** Subscribes [handler] to the ECharts event [name]; [query] narrows it like upstream. The result
     * identifies the subscription for [off]. */
    fun on(name: String, query: Any? = null, handler: (Map<String, Any?>) -> Unit): Double {
        val id = nextListenerId
        nextListenerId += 1
        listeners[id] = handler
        withChart { Native.on(it, name, query?.let(OptionJson::encodeFragment), id) }
        return id
    }

    /** Takes a subscription off: one by its [id], every handler of [name], or everything. */
    fun off(name: String? = null, id: Double = -1.0) {
        if (id >= 0) listeners.remove(id) else if (name == null) listeners.clear()
        withChart { Native.off(it, name, id) }
    }

    // ------------------------------------------------------------------ Input
    // Coordinates in chart units (dp), y down. which: 0 none, 1 left, 2 middle, 3 right.
    // modifiers: 1 shift, 2 ctrl, 4 alt.

    fun mouseMove(x: Double, y: Double, which: Int = 0, modifiers: Int = 0) {
        withChart { Native.mouseMove(it, x, y, which, modifiers) }
    }

    /** Returns whether a context menu (which = 3) was prevented. */
    fun mouseDown(x: Double, y: Double, which: Int = 1, modifiers: Int = 0): Boolean =
        withChart(false) { Native.mouseDown(it, x, y, which, modifiers) }

    fun mouseUp(x: Double, y: Double, which: Int = 1, modifiers: Int = 0, clickCount: Int = 1) {
        withChart { Native.mouseUp(it, x, y, which, modifiers, clickCount) }
    }

    fun mouseExit(x: Double, y: Double, buttonHeld: Boolean = false) {
        withChart { Native.mouseExit(it, x, y, buttonHeld) }
    }

    /** Returns whether the chart used the scroll, so an outer scroller can take the rest. */
    fun wheel(x: Double, y: Double, dx: Double, dy: Double, precise: Boolean = true, modifiers: Int = 0): Boolean =
        withChart(false) { Native.wheel(it, x, y, dx, dy, precise, modifiers) }

    fun pinch(x: Double, y: Double, scale: Double) {
        withChart { Native.pinch(it, x, y, scale) }
    }

    /** Tell the core the view runs its own pinch recognizer, so two-finger touches are not zoomed twice. */
    fun setHostRecognizesPinches(hostDoes: Boolean) {
        withChart { Native.setHostRecognizesPinches(it, hostDoes) }
    }

    /** The changed touches of one gesture phase as `id, x, y` triples ([TouchPhase]). Returns whether
     * the chart used the gesture, so a scroll container can take the ones it does not. */
    fun touch(
        phase: Int, touches: DoubleArray, clickCount: Int = 1, which: Int = 0, modifiers: Int = 0,
    ): Boolean = withChart(false) { Native.touch(it, phase, touches, clickCount, which, modifiers) }

    // ------------------------------------------------------------------ Coordinates

    fun convertToPixel(finder: Map<String, Any?>, value: Any?): Any? = convert(finder, value, Native::convertToPixel)

    fun convertFromPixel(finder: Map<String, Any?>, value: Any?): Any? = convert(finder, value, Native::convertFromPixel)

    private fun convert(finder: Map<String, Any?>, value: Any?, which: (Long, String, String) -> String?): Any? =
        withChart(null) { chart ->
            which(chart, OptionJson.encodeFragment(finder), OptionJson.encodeFragment(value))
                ?.let(OptionJson::decode)
        }

    fun containPixel(finder: Map<String, Any?>, x: Double, y: Double): Boolean =
        withChart(false) { Native.containPixel(it, OptionJson.encodeFragment(finder), x, y) }

    // ------------------------------------------------------------------ Looks

    fun showLoading(cfg: Map<String, Any?>? = null) {
        withChart { Native.showLoading(it, cfg?.let { c -> OptionJson.encodeFragment(c) }) }
    }

    fun hideLoading() {
        withChart { Native.hideLoading(it) }
    }

    fun setTheme(theme: String?) {
        withChart { Native.setTheme(it, theme) }
    }

    // ------------------------------------------------------------------ Frames

    /** Draws the last frame into [bitmap] (reused while the size holds) and returns it. */
    fun render(): Bitmap {
        val w = (reader.width * reader.dpr).roundToInt().coerceAtLeast(1)
        val h = (reader.height * reader.dpr).roundToInt().coerceAtLeast(1)
        var target = bitmap
        if (target == null || target.width != w || target.height != h) {
            target = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
            bitmap = target
        }
        target.eraseColor(reader.background)
        val canvas = Canvas(target)
        canvas.save()
        canvas.scale(reader.dpr.toFloat(), reader.dpr.toFloat())
        reader.draw(canvas)
        canvas.restore()
        return target
    }

    companion object {
        private val platformInstalled = ThreadLocal.withInitial { false }

        /** Installs the [EChartsPlatform] of this thread, once. Creating a chart does it; call it
         * yourself only to install a subclass first. */
        fun installPlatform(context: Context?, platform: EChartsPlatform? = null) {
            if (platformInstalled.get() == true && platform == null) return
            Native.setPlatform(platform ?: EChartsPlatform(context))
            platformInstalled.set(true)
        }

        /** Charts of the same connected group share highlights and tooltips. */
        fun connect(group: String) = Native.connect(group)

        fun disconnect(group: String) = Native.disconnect(group)

        fun registerTheme(name: String, theme: Map<String, Any?>) =
            Native.registerTheme(name, OptionJson.encode(theme, ArrayList()))

        /**
         * Registers the texts of a language, to be named as `locale` at creation, where the name is not case-sensitive.
         * `"EN"` and `"ZH"` are always there. The map is the object of a file in `src/i18n` of ECharts, like
         * `{time: {month: […], …}, legend, toolbox, series, aria}`; what it leaves out is English.
         */
        fun registerLocale(name: String, locale: Map<String, Any?>) =
            Native.registerLocale(name, OptionJson.encode(locale, ArrayList()))

        /**
         * Registers a transform for datasets, whose name has a namespace like `"ecStat:regression"`. It gets
         * `{upstreamList: [source, …], config}` and returns `{data, dimensions}` or a list of them. A source is
         * `{sourceFormat, startIndex, data, dimensions}`, where the first `startIndex` rows of `data` are the header.
         */
        fun registerTransform(type: String, transform: (Map<String, Any?>) -> Any?) {
            // It stays as long as the core knows the transform.
            val id = CallbackRegistry.register { arguments ->
                @Suppress("UNCHECKED_CAST")
                transform(arguments.firstOrNull() as? Map<String, Any?> ?: emptyMap())
            }
            Native.registerTransform(type, id)
        }

        /**
         * Registers a map, to be named as `map` of a `geo` or of a map series before the option is set. [mapJson] is the
         * text of a GeoJSON, or `{"svg": "<svg …"}` for a map whose regions are the elements of an SVG with a `name`.
         */
        fun registerMap(name: String, mapJson: String) = Native.registerMap(name, mapJson)
    }
}

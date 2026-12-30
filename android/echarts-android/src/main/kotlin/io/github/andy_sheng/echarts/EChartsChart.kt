// One chart over the border: options go in as maps or JSON text, frames come back as a bitmap. All calls on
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
    /** A registered name or a map */
    theme: Any? = null,
    /** `"EN"`, `"ZH"` or a name of [registerLocale], or a map with the texts that differ from the English ones */
    locale: Any? = null,
) {
    /** There is a new frame, which [draw] draws and [bitmap] has. */
    var onFrame: (() -> Unit)? = null

    /** The chart starts or stops animating; while true, call [frame] once per display frame. */
    var onWantsFrames: ((Boolean) -> Unit)? = null

    /** A CSS cursor name like `"pointer"`, for hover on mouse devices. */
    var onCursor: ((String) -> Unit)? = null

    /** `[x, y]` of the left upper corner of the chart in its window, in its units. An image of connected charts has them at
     * these places. [EChartsView] knows it. */
    var place: (() -> DoubleArray)? = null

    /** The user wants a file from `saveAsImage` of the toolbox. [EChartsView] puts it into the pictures of the device; set
     * another function to do something else, for example to share it. */
    var onSaveAsImage: ((EChartsImageFile) -> Unit)? = null

    /** The user wants to see the data from `dataView` of the toolbox. [EChartsView] shows a dialog. Set another function,
     * and [onHideDataView] with it, to show something else. */
    var onShowDataView: ((EChartsDataView) -> Unit)? = null

    /** The data view has to go: one of its functions was called, the user has asked for another one, or the chart ends. */
    var onHideDataView: ((EChartsDataView) -> Unit)? = null

    private var dataView: EChartsDataView? = null

    val reader = DrawListReader()

    var wantsFrames = false
        private set

    private var pixels: Bitmap? = null
    private var hasFrame = false
    private var hasNewPixels = false

    /** The pixels of the last frame, or null before the first one. They are drawn when somebody asks for them, and into the
     * same bitmap as those before while the size holds. */
    val bitmap: Bitmap?
        get() {
            if (hasNewPixels) {
                pixels = reader.drawOnto(pixels)
                hasNewPixels = false
            }
            return pixels
        }

    var group: String? = null
        set(value) {
            field = value
            withChart { Native.setGroup(it, value) }
        }

    private var handle = 0L

    private class Listener(val name: String, val ofZRender: Boolean, val handler: (Map<String, Any?>) -> Unit)

    private val listeners = HashMap<Double, Listener>()
    private var lastListenerId = 0.0

    private val host = object : ChartHost {
        override fun present(frame: ByteBuffer) {
            reader.load(words(frame))
            hasFrame = true
            hasNewPixels = true
            onFrame?.invoke()
        }

        override fun wantsFrames(wanted: Boolean) {
            wantsFrames = wanted
            onWantsFrames?.invoke(wanted)
        }

        override fun setCursor(cursor: String) {
            onCursor?.invoke(cursor)
        }

        override fun onEvent(id: Double, name: String, params: ByteArray) {
            @Suppress("UNCHECKED_CAST")
            listeners[id]?.handler?.invoke(ValueReader.decode(params) as? Map<String, Any?> ?: emptyMap())
        }

        override fun place(): DoubleArray = this@EChartsChart.place?.invoke() ?: DoubleArray(2)

        override fun saveAsImage(name: String, type: String, frame: ByteBuffer) {
            val save = onSaveAsImage ?: return
            val fileType = if (type == "jpeg") EChartsImageOptions.FileType.JPEG else EChartsImageOptions.FileType.PNG
            save(EChartsImageFile(name, fileType, drawImage(words(frame))))
        }

        override fun showDataView(id: Double, view: ByteArray) {
            val shown = EChartsDataView(id, ValueReader.decode(view) as? Map<*, *> ?: emptyMap<String, Any?>())
            dataView = shown
            onShowDataView?.invoke(shown)
        }

        override fun hideDataView(id: Double) {
            val hidden = dataView?.takeIf { it.id == id } ?: return
            dataView = null
            onHideDataView?.invoke(hidden)
        }

        private fun words(frame: ByteBuffer): IntArray {
            val ints = frame.order(ByteOrder.nativeOrder()).asIntBuffer()
            return IntArray(ints.remaining()).also(ints::get)
        }
    }

    init {
        installPlatform(context)
        handle = Native.create(
            host, width, height, scale, ValueWriter.encodeOrNull(theme), ValueWriter.encodeOrNull(locale)
        )
    }

    val isDisposed: Boolean get() = handle == 0L

    /** Lets go of the core side. A detached view only pauses; this is the explicit end of the chart. */
    fun dispose() {
        val chart = handle
        if (chart == 0L) return
        handle = 0
        // (The core releases the functions of its options.)
        Native.destroy(chart)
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
        if (isDisposed) return
        set(ValueWriter.encode(option), notMerge, lazyUpdate, silent, replaceMerge)
    }

    /** The option as a JSON text, for options that already are one. */
    fun setOptionJson(
        json: String,
        notMerge: Boolean = false,
        lazyUpdate: Boolean = false,
        silent: Boolean = false,
        replaceMerge: List<String>? = null,
    ) = set(json.toByteArray(), notMerge, lazyUpdate, silent, replaceMerge)

    private fun set(
        option: ByteArray, notMerge: Boolean, lazyUpdate: Boolean, silent: Boolean, replaceMerge: List<String>?,
    ) {
        var flags = 0
        if (notMerge) flags = flags or Native.NOT_MERGE
        if (lazyUpdate) flags = flags or Native.LAZY_UPDATE
        if (silent) flags = flags or Native.SILENT
        withChart { Native.setOption(it, option, flags, replaceMerge?.joinToString(",")) }
    }

    /**
     * More data for a series, while the chart shows or still paints the data before. Only the new data is painted,
     * which ECharts supports for the series with progressive rendering; the extents of the axes stay as they are
     * until the next update. [data] is a list of items, or a map of columns for a dataset of columns.
     */
    fun appendData(seriesIndex: Int, data: Any) {
        withChart { Native.appendData(it, seriesIndex, ValueWriter.encode(data)) }
    }

    /**
     * The same for a typed array: the values of the first item, then the ones of the second and so on, or the flat
     * coordinates of a `lines` series. The data of the series in the option has to be an [EChartsTypedArray] as well,
     * which can be empty, with the `dimensions` of the items next to it.
     */
    fun appendData(seriesIndex: Int, numbers: DoubleArray) {
        withChart { Native.appendNumbers(it, seriesIndex, numbers) }
    }

    /** The present option, which can be set again. A function in it is the one of the app. */
    @Suppress("UNCHECKED_CAST")
    val option: Map<String, Any?>?
        get() = withChart(null) { ValueReader.decode(Native.getOption(it)) as? Map<String, Any?> }

    /** Removes all components and series. */
    fun clear() {
        withChart { Native.clear(it) }
    }

    /** The description of the chart for accessibility that the component `aria` of the option has made. */
    val ariaLabel: String?
        get() = withChart(null) { ValueReader.decode(Native.getAriaLabel(it)) as? String }

    // ------------------------------------------------------------------ Life

    /** The width of the chart in its units */
    val width: Double get() = withChart(0.0) { Native.getWidth(it) }

    /** The height of the chart in its units */
    val height: Double get() = withChart(0.0) { Native.getHeight(it) }

    /** The pixels per unit */
    val devicePixelRatio: Double get() = withChart(0.0) { Native.getDevicePixelRatio(it) }

    /** [animation] has a `duration` and an `easing` like the ones of an option. Without it, the chart changes at once. */
    fun resize(
        width: Double, height: Double, scale: Double, animation: Map<String, Any?>? = null, silent: Boolean? = null,
    ) {
        val options = buildMap {
            animation?.let { put("animation", it) }
            silent?.let { put("silent", it) }
        }
        val opts = if (options.isEmpty()) null else ValueWriter.encode(options)
        withChart { Native.resize(it, width, height, scale, opts) }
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
        withChart { Native.dispatchAction(it, ValueWriter.encode(action), silent, flush) }
    }

    // ------------------------------------------------------------------ Events

    /** Subscribes [handler] to the ECharts event [name], like `"click"`; [query] narrows it like upstream. The result
     * identifies the subscription for [off]. The params of a mouse event have an `event` like those of [zr]. */
    fun on(name: String, query: Any? = null, handler: (Map<String, Any?>) -> Unit): Double {
        val id = listen(name, false, handler)
        withChart { Native.on(it, name, ValueWriter.encodeOrNull(query), id) }
        return id
    }

    /** Takes a subscription off: one by its [id], every handler of [name], or everything. */
    fun off(name: String? = null, id: Double = -1.0) {
        withChart { Native.off(it, name, id) }
        forget(name, id, false)
    }

    private fun listen(name: String, ofZRender: Boolean, handler: (Map<String, Any?>) -> Unit): Double {
        lastListenerId += 1
        listeners[lastListenerId] = Listener(name, ofZRender, handler)
        return lastListenerId
    }

    private fun forget(name: String?, id: Double, ofZRender: Boolean) {
        listeners.entries.removeAll { (key, listener) ->
            listener.ofZRender == ofZRender && (name == null || listener.name == name) && (id < 0 || key == id)
        }
    }

    /** The events of the whole canvas, also where there is no element of a chart, like `getZr()` of ECharts. */
    inner class ZRenderEvents internal constructor() {

        /**
         * Subscribes `"click"`, `"dblclick"`, `"mousedown"`, `"mousemove"`, `"mouseup"`, `"mousewheel"`, `"globalout"`,
         * `"contextmenu"`, `"rendered"` and so on. The event has `offsetX`, `offsetY`, `which`, `wheelDelta`, the
         * function `stop`, `target` and `topTarget` if there is an element at the point, and `event` with `shiftKey`,
         * `ctrlKey` and `altKey`.
         */
        fun on(name: String, handler: (Map<String, Any?>) -> Unit): Double {
            val id = listen(name, true, handler)
            withChart { Native.zrOn(it, name, id) }
            return id
        }

        /** Takes a subscription off: one by its [id], every handler of [name], or everything. */
        fun off(name: String? = null, id: Double = -1.0) {
            withChart { Native.zrOff(it, name, id) }
            forget(name, id, true)
        }
    }

    val zr = ZRenderEvents()

    /** The action that has the same effect as an event of [on], for example to do it in another chart */
    @Suppress("UNCHECKED_CAST")
    fun makeActionFromEvent(event: Map<String, Any?>): Map<String, Any?> = withChart(emptyMap()) {
        ValueReader.decode(Native.makeActionFromEvent(it, ValueWriter.encode(event))) as? Map<String, Any?> ?: emptyMap()
    }

    // ------------------------------------------------------------------ Input
    // Coordinates in chart units (dp), y down. which: 0 none, 1 left, 2 middle, 3 right.
    // modifiers: 1 shift, 2 ctrl, 4 alt.

    /** Whether the pointer takes the nearest element in a square of [pointerSize] where it hits nothing exactly, so that a
     * finger can hit a small symbol. */
    var useCoarsePointer = true
        set(value) {
            field = value
            sizePointer()
        }

    /** See [useCoarsePointer]. In chart units (dp). */
    var pointerSize = 44.0
        set(value) {
            field = value
            sizePointer()
        }

    private fun sizePointer() {
        withChart { Native.setPointerSize(it, if (useCoarsePointer) pointerSize else 0.0) }
    }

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

    /** [scale] is the change since the previous call. Returns whether the chart used the pinch, like [touch]. */
    fun pinch(x: Double, y: Double, scale: Double): Boolean = withChart(false) { Native.pinch(it, x, y, scale) }

    /** Tell the core the view runs its own pinch recognizer, so two-finger touches are not zoomed twice. */
    fun setHostRecognizesPinches(hostDoes: Boolean) {
        withChart { Native.setHostRecognizesPinches(it, hostDoes) }
    }

    /** The changed touches of one gesture phase as `id, x, y` triples ([TouchPhase]). Returns whether the chart uses the
     * gesture: it drags something, like a map, the window of a dataZoom or a brush. It stays true until the last finger is
     * up. A scroll container must leave the gesture alone then, and may take it while this is false. Send all touches in
     * either case: a tooltip follows the finger without using the gesture. */
    fun touch(
        phase: Int, touches: DoubleArray, clickCount: Int = 1, which: Int = 0, modifiers: Int = 0,
    ): Boolean = withChart(false) { Native.touch(it, phase, touches, clickCount, which, modifiers) }

    // ------------------------------------------------------------------ Coordinates

    /** From the coordinates of [finder], like `mapOf("seriesIndex" to 0)`, to points in the chart. [opt] is what the
     * coordinate system takes. */
    fun convertToPixel(finder: Any, value: Any?, opt: Any? = null): Any? =
        convert(finder, value, opt, Native::convertToPixel)

    /** From the coordinates of [finder] to where a component or a series is laid out, like the `rect` and the
     * `contentRect` of a cell of a calendar or a matrix. */
    fun convertToLayout(finder: Any, value: Any?, opt: Any? = null): Any? =
        convert(finder, value, opt, Native::convertToLayout)

    /** From points back into the coordinates of [finder] */
    fun convertFromPixel(finder: Any, value: Any?, opt: Any? = null): Any? =
        convert(finder, value, opt, Native::convertFromPixel)

    private fun convert(
        finder: Any, value: Any?, opt: Any?, which: (Long, ByteArray, ByteArray, ByteArray?) -> ByteArray?,
    ): Any? = withChart(null) { chart ->
        val converted = which(
            chart, ValueWriter.encode(finder), ValueWriter.encode(value), ValueWriter.encodeOrNull(opt)
        )
        ValueReader.decode(converted)
    }

    /** Whether the point lies inside what [finder] names, like `mapOf("gridIndex" to 0)` */
    fun containPixel(finder: Any, x: Double, y: Double): Boolean =
        withChart(false) { Native.containPixel(it, ValueWriter.encode(finder), x, y) }

    /** The `"color"`, `"symbol"` or `"symbolSize"` of a series, or of an item if [finder] has a `dataIndex` */
    fun getVisual(finder: Any, visualType: String): Any? =
        withChart(null) { ValueReader.decode(Native.getVisual(it, ValueWriter.encode(finder), visualType)) }

    // ------------------------------------------------------------------ Looks

    /** Shows the loading effect. [cfg] is like `mapOf("text" to "Wait")`. */
    fun showLoading(cfg: Map<String, Any?>? = null) {
        withChart { Native.showLoading(it, null, ValueWriter.encodeOrNull(cfg)) }
    }

    /** Shows the loading effect [name]. ECharts has one, `"default"`. */
    fun showLoading(name: String, cfg: Map<String, Any?>? = null) {
        withChart { Native.showLoading(it, name, ValueWriter.encodeOrNull(cfg)) }
    }

    fun hideLoading() {
        withChart { Native.hideLoading(it) }
    }

    /** A registered name or a map */
    fun setTheme(theme: Any?, silent: Boolean? = null) {
        val opts = silent?.let { ValueWriter.encode(mapOf("silent" to it)) }
        withChart { Native.setTheme(it, ValueWriter.encodeOrNull(theme), opts) }
    }

    // ------------------------------------------------------------------ Images

    /** An image of the chart as it is now. An animation that has just begun shows its first step: set the option with
     * `"animation" to false`, or wait for the event `"finished"`. */
    fun getImage(options: EChartsImageOptions = EChartsImageOptions()): Bitmap? = image(options, false)

    /** An image of all charts of the group at their places in the window, if [connect] was called for it, else of this
     * chart */
    fun getConnectedImage(options: EChartsImageOptions = EChartsImageOptions()): Bitmap? = image(options, true)

    /** [getImage] as a data URL */
    fun getDataURL(options: EChartsImageOptions = EChartsImageOptions()): String? =
        getImage(options)?.dataURL(options.type)

    /** [getConnectedImage] as a data URL */
    fun getConnectedDataURL(options: EChartsImageOptions = EChartsImageOptions()): String? =
        getConnectedImage(options)?.dataURL(options.type)

    private fun image(options: EChartsImageOptions, connected: Boolean): Bitmap? = withChart(null) { chart ->
        Native.getImage(chart, options.encode(), connected)?.let(::drawImage)
    }

    private fun drawImage(frame: IntArray): Bitmap = DrawListReader().run {
        load(frame)
        drawOnto(null)
    }

    // ------------------------------------------------------------------ Frames

    /** Draws the last frame, if there is one, on a canvas whose units are pixels. It can be the canvas of a window, which
     * the GPU paints. */
    fun draw(canvas: Canvas) {
        if (hasFrame) reader.drawAll(canvas)
    }

    private fun DrawListReader.drawAll(canvas: Canvas) {
        if (background != 0) canvas.drawColor(background)
        draw(canvas)
    }

    /** The last frame with its background, on [target] if it has the size */
    private fun DrawListReader.drawOnto(target: Bitmap?): Bitmap {
        val w = (width * dpr).roundToInt().coerceAtLeast(1)
        val h = (height * dpr).roundToInt().coerceAtLeast(1)
        val bitmap = target?.takeIf { it.width == w && it.height == h }
            ?: Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        bitmap.eraseColor(0)
        drawAll(Canvas(bitmap))
        return bitmap
    }

    companion object {
        /** Installs the [EChartsPlatform] of this thread, once. Creating a chart does it; call it
         * yourself only to install a subclass first. */
        fun installPlatform(context: Context?, platform: EChartsPlatform? = null) {
            val installed = EChartsPlatform.installed.get()
            // (The first one may have come without a context.)
            if (installed != null && platform == null && (installed.context != null || context == null)) return
            val new = platform ?: EChartsPlatform(context)
            Native.setPlatform(new)
            EChartsPlatform.installed.set(new)
        }

        // The functions of `echarts.format` and so on are in EChartsFunctions.kt.

        /** The version of ECharts */
        val version: String
            get() = ValueReader.decode(Native.call("version", ValueWriter.encode(emptyList<Any>()))) as? String ?: ""

        /** Charts of the same connected group share highlights and tooltips. */
        fun connect(group: String) = Native.connect(group)

        fun disconnect(group: String) = Native.disconnect(group)

        fun registerTheme(name: String, theme: Map<String, Any?>) =
            Native.registerTheme(name, ValueWriter.encode(theme))

        /**
         * Registers the texts of a language, to be named as `locale` at creation, where the name is not case-sensitive.
         * `"EN"` and `"ZH"` are always there. The map is the object of a file in `src/i18n` of ECharts, like
         * `{time: {month: […], …}, legend, toolbox, series, aria}`; what it leaves out is English.
         */
        fun registerLocale(name: String, locale: Map<String, Any?>) =
            Native.registerLocale(name, ValueWriter.encode(locale))

        /**
         * Registers a transform for datasets, whose name has a namespace like `"ecStat:regression"`. It gets
         * `{upstream: source, upstreamList: [source, …], config}` and returns `{data, dimensions}` or a list of them.
         *
         * A source has `sourceFormat`, `"arrayRows"` or `"objectRows"`, and functions: `source.call("cloneRawData")`,
         * `source.call("count")`, `source.call("retrieveValue", index, dimensionIndex)`,
         * `source.call("getDimensionInfo", name)`, `source.call("cloneAllDimensionInfo")` and so on.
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
        fun registerMap(name: String, mapJson: String) = Native.registerMap(name, mapJson.toByteArray())

        /** The `geoJSON` and `specialAreas` of a map of [registerMap], or null. The one of an SVG is not there, as in
         * ECharts. */
        @Suppress("UNCHECKED_CAST")
        fun getMap(name: String): Map<String, Any?>? =
            ValueReader.decode(Native.call("getMap", ValueWriter.encode(listOf(name)))) as? Map<String, Any?>

        /** Registers a `renderItem` under a name, to be used as `{type: "custom", renderItem: name}`. */
        fun registerCustomSeries(type: String, renderItem: EChartsFunction) =
            Native.registerCustomSeries(type, CallbackRegistry.register(renderItem))

        /** The same with a GeoJSON or `mapOf("svg" to "<svg …")` as a map */
        fun registerMap(name: String, map: Map<String, Any?>) = Native.registerMap(name, ValueWriter.encode(map))
    }
}

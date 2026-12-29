// The Kotlin face of the C interface. rust/crates/ffi/src/jni.rs is written against these names and
// signatures — keep them in sync. A `ByteArray` is a value: JSON text, or the binary form of ValueCoding.kt.

package io.github.andy_sheng.echarts

import java.nio.ByteBuffer

/** What the core needs from Android, installed once per thread with [Native.setPlatform]. */
interface Platform {
    /** The width of [text] in the CSS [font], in the units of the chart (dp). */
    fun measureText(text: String, font: String): Double

    /** `[width, height]` of the image, or null when the host has to load it first and will call
     * [Native.imageLoaded] once it has it. */
    fun imageSize(src: String): DoubleArray?

    /** A message for the developer, like a wrong option or a caught panic. */
    fun log(message: String)

    /** Opens a link that the user has clicked, in a target like `"_blank"`. */
    fun openLink(link: String, target: String)

    /** Calls [Native.timerFired] with [id] once, after [delay] milliseconds, on this thread. */
    fun scheduleTimer(id: Double, delay: Double)

    /** Takes back a [scheduleTimer] that has not fired. */
    fun cancelTimer(id: Double)

    /** Calls the function of the app that is kept under [id]. [arguments] is a list; null as the result is
     * `undefined`. */
    fun call(id: Double, arguments: ByteArray): ByteArray?

    /** The core has no use for the function [id] any more. */
    fun release(id: Double)
}

/** How one chart reaches its view. Every call arrives on the thread of the chart. */
interface ChartHost {
    /** A finished frame of the draw list: one direct buffer around the words of the core, without a
     * copy. It is valid ONLY during the call — read it or copy it, never keep it. */
    fun present(frame: ByteBuffer)

    /** The chart starts (`true`) or stops (`false`) animating. While it is on, call [Native.frame]
     * once per display frame: `Choreographer`. */
    fun wantsFrames(wanted: Boolean)

    /** Shows a CSS cursor name like `"pointer"`. Only mouse platforms need it. */
    fun setCursor(cursor: String)

    /** An event that [Native.on] or [Native.zrOn] subscribed. */
    fun onEvent(id: Double, name: String, params: ByteArray)

    /** `[x, y]` of the left upper corner of the chart in its window, in its units. An image of connected charts has them
     * at these places. */
    fun place(): DoubleArray

    /** The user wants a file from the toolbox, with a name like `"echarts.png"` and the [type] `"png"` or `"jpeg"`.
     * [frame] is like that of [present], but it has all its resources: read it with a new reader. */
    fun saveAsImage(name: String, type: String, frame: ByteBuffer)

    /** Shows the data of the chart as a text over the chart, until [hideDataView] is called. [EChartsDataView] reads the
     * [view]. */
    fun showDataView(id: Double, view: ByteArray)

    fun hideDataView(id: Double)
}

/** The functions of rust/crates/ffi, one to one. [EChartsChart] and [EChartsView] are the Kotlin API
 * over them; use this directly only for something they do not cover. */
object Native {
    init {
        System.loadLibrary("echarts_ffi")
    }

    const val NOT_MERGE = 1
    const val LAZY_UPDATE = 2
    const val SILENT = 4

    /** Once per thread, before the first chart; null restores the defaults. */
    external fun setPlatform(platform: Platform?)

    /** A chart of `width` × `height` units at `scale` pixels per unit. 0 when creation failed. */
    external fun create(
        host: ChartHost, width: Double, height: Double, scale: Double, theme: ByteArray?, locale: ByteArray?
    ): Long

    external fun destroy(chart: Long)

    /** How large a pointer is that hits nothing exactly. 0 is a point. */
    external fun setPointerSize(chart: Long, size: Double)
    external fun setOption(chart: Long, option: ByteArray?, flags: Int, replaceMerge: String?)
    external fun appendData(chart: Long, seriesIndex: Int, data: ByteArray?)

    /** [numbers] are copied. The data of the series has to be an [EChartsTypedArray]. */
    external fun appendNumbers(chart: Long, seriesIndex: Int, numbers: DoubleArray)
    external fun getOption(chart: Long): ByteArray?
    external fun getAriaLabel(chart: Long): ByteArray?
    external fun clear(chart: Long)
    external fun getWidth(chart: Long): Double
    external fun getHeight(chart: Long): Double
    external fun getDevicePixelRatio(chart: Long): Double

    /** [opts] is a map with `animation` and `silent`, or null. */
    external fun resize(chart: Long, width: Double, height: Double, scale: Double, opts: ByteArray?)

    /** The frame of an image of the chart, or of all charts of its group, with all its resources */
    external fun getImage(chart: Long, opts: ByteArray?, connected: Boolean): IntArray?

    /** The user has pressed the refresh button of a data view, which shows [content] now. */
    external fun refreshDataView(id: Double, content: String)

    /** The user has closed a data view. */
    external fun closeDataView(id: Double)
    external fun frame(chart: Long)
    external fun setVisible(chart: Long, visible: Boolean)
    external fun dispatchAction(chart: Long, payload: ByteArray?, silent: Boolean, flush: Boolean)
    external fun on(chart: Long, name: String, query: ByteArray?, id: Double)
    external fun off(chart: Long, name: String?, id: Double)

    /** The events of the whole canvas */
    external fun zrOn(chart: Long, name: String, id: Double)
    external fun zrOff(chart: Long, name: String?, id: Double)

    // Input. Units of the chart, y down. which: 0 none, 1 left, 2 middle, 3 right.
    // modifiers: 1 shift, 2 ctrl, 4 alt.
    external fun mouseMove(chart: Long, x: Double, y: Double, which: Int, modifiers: Int)
    external fun mouseDown(chart: Long, x: Double, y: Double, which: Int, modifiers: Int): Boolean
    external fun mouseUp(chart: Long, x: Double, y: Double, which: Int, modifiers: Int, clickCount: Int)
    external fun mouseExit(chart: Long, x: Double, y: Double, buttonHeld: Boolean)
    external fun wheel(
        chart: Long, x: Double, y: Double, dx: Double, dy: Double, precise: Boolean, modifiers: Int
    ): Boolean
    external fun pinch(chart: Long, x: Double, y: Double, scale: Double)
    external fun setHostRecognizesPinches(chart: Long, hostDoes: Boolean)

    /** [touches] holds `id, x, y` of each changed touch. phase: 0 began, 1 moved, 2 ended,
     * 3 cancelled. Returns whether the chart used the touch, so a scroll container can take the rest. */
    external fun touch(
        chart: Long, phase: Int, touches: DoubleArray, clickCount: Int, which: Int, modifiers: Int
    ): Boolean

    external fun convertToPixel(chart: Long, finder: ByteArray, value: ByteArray, opt: ByteArray?): ByteArray?
    external fun convertToLayout(chart: Long, finder: ByteArray, value: ByteArray, opt: ByteArray?): ByteArray?
    external fun convertFromPixel(chart: Long, finder: ByteArray, value: ByteArray, opt: ByteArray?): ByteArray?
    external fun getVisual(chart: Long, finder: ByteArray, visualType: String): ByteArray?
    external fun makeActionFromEvent(chart: Long, event: ByteArray): ByteArray?
    external fun containPixel(chart: Long, finder: ByteArray, x: Double, y: Double): Boolean
    external fun showLoading(chart: Long, name: String?, cfg: ByteArray?)
    external fun hideLoading(chart: Long)
    external fun setTheme(chart: Long, theme: ByteArray?, opts: ByteArray?)
    external fun setGroup(chart: Long, group: String?)

    external fun connect(group: String)
    external fun disconnect(group: String)
    external fun registerTheme(name: String, theme: ByteArray)
    external fun registerLocale(name: String, locale: ByteArray)

    /** The transform is the function [id] of the [Platform]. */
    external fun registerTransform(type: String, id: Double)

    /** A GeoJSON, or `{"svg": "<svg …"}`. */
    external fun registerMap(name: String, map: ByteArray)

    /** The `renderItem` is the function [id] of the [Platform]. */
    external fun registerCustomSeries(type: String, id: Double)

    /** The function [id] of the [Platform] returns the path of a shape, see `ech_register_shape`. */
    external fun registerShape(name: String, shape: ByteArray, id: Double)

    /** Calls a global function of ECharts, like `format.addCommas`. */
    external fun call(name: String, arguments: ByteArray): ByteArray?

    /** Calls a function of the core that was in a value, by its [number]. It works until the outermost call of
     * this object that led to the value returns. */
    external fun callFunction(number: Double, arguments: ByteArray): ByteArray?

    /** The delay of a [Platform.scheduleTimer] has passed. */
    external fun timerFired(id: Double)

    /** The size of an image that [Platform.imageSize] could not give is known: the charts that show it
     * lay out and paint again. Put the bitmap into [EChartsImages] first so the player finds it. */
    external fun imageLoaded(src: String): Boolean
}

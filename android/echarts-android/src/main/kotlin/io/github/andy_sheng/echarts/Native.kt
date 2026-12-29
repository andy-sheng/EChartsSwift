// The Kotlin face of the C interface. rust/crates/ffi/src/jni.rs is written against these names and
// signatures — keep them in sync.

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

    /** Calls the option callback kept under [id], with the arguments as a JSON array; the result goes
     * back as JSON, or null for `undefined`. */
    fun call(id: Double, argumentsJson: String): String?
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

    /** An event that [Native.on] subscribed; `paramsJson` is JSON. */
    fun onEvent(id: Double, name: String, paramsJson: String)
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
        host: ChartHost, width: Double, height: Double, scale: Double, theme: String?, locale: String?
    ): Long

    external fun destroy(chart: Long)
    external fun setOption(chart: Long, json: String, flags: Int, replaceMerge: String?)
    external fun appendData(chart: Long, seriesIndex: Int, dataJson: String)

    /** [numbers] are copied and do not go through JSON. The data of the series has to be an [EChartsTypedArray]. */
    external fun appendNumbers(chart: Long, seriesIndex: Int, numbers: DoubleArray)
    external fun getOption(chart: Long): String?
    external fun getAriaLabel(chart: Long): String?
    external fun resize(chart: Long, width: Double, height: Double, scale: Double)
    external fun frame(chart: Long)
    external fun setVisible(chart: Long, visible: Boolean)
    external fun dispatchAction(chart: Long, json: String, silent: Boolean, flush: Boolean)
    external fun on(chart: Long, name: String, queryJson: String?, id: Double)
    external fun off(chart: Long, name: String?, id: Double)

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

    external fun convertToPixel(chart: Long, finderJson: String, valueJson: String): String?
    external fun convertFromPixel(chart: Long, finderJson: String, valueJson: String): String?
    external fun containPixel(chart: Long, finderJson: String, x: Double, y: Double): Boolean
    external fun showLoading(chart: Long, cfgJson: String?)
    external fun hideLoading(chart: Long)
    external fun setTheme(chart: Long, theme: String?)
    external fun setGroup(chart: Long, group: String?)

    external fun connect(group: String)
    external fun disconnect(group: String)
    external fun registerTheme(name: String, themeJson: String)
    external fun registerLocale(name: String, localeJson: String)

    /** The transform is the callback [id] of the [Platform]. */
    external fun registerTransform(type: String, id: Double)

    /** A GeoJSON, or `{"svg": "<svg …"}`. */
    external fun registerMap(name: String, mapJson: String)

    /** The delay of a [Platform.scheduleTimer] has passed. */
    external fun timerFired(id: Double)

    /** The size of an image that [Platform.imageSize] could not give is known: the charts that show it
     * lay out and paint again. Put the bitmap into [EChartsImages] first so the player finds it. */
    external fun imageLoaded(src: String): Boolean
}

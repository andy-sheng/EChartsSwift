// Runs the source of an example against a chart of the Rust core. The twin of
// Sources/GalleryCore/Script/ExampleScript.swift.
//
// The source is the JavaScript of the official editor. QuickJS evaluates it; `myChart` in its scope is an [EChartsChart], so
// the option that it sets, the actions that it dispatches and the timers that it starts drive the native chart. This is what
// makes an example editable in the app: a Kotlin option is compiled, a script is not.

package io.github.andy_sheng.echarts.gallery.script

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Base64
import android.util.Log
import io.github.andy_sheng.echarts.EChartsChart
import io.github.andy_sheng.echarts.EChartsFunction
import io.github.andy_sheng.echarts.EChartsPlatform
import io.github.andy_sheng.echarts.EChartsTypedArray
import io.github.andy_sheng.echarts.EChartsUndefined
import io.github.andy_sheng.echarts.gallery.GalleryFiles

/** A script is made on any thread, and used on the main one. */
class ExampleScript {

    /** [ALERT] is for whoever looks at the chart. */
    enum class LogLevel { LOG, WARN, ERROR, ALERT }

    class Failure(
        message: String,
        /** The line in the source, from 1 */
        val line: Int?,
    ) : Exception(message)

    /** `console.log`, the errors of callbacks and timers, which happen after [run] has returned, and what the chart says */
    var onLog: ((level: LogLevel, message: String, line: Int?) -> Unit)? = null

    /** The source has set its first option. Some do it in a callback, after [run] has returned. */
    var onFirstOption: (() -> Unit)? = null

    private val engine = ScriptEngine()
    private val main: ScriptFunction
    private var run: Run? = null

    /** A callback such as a formatter fails for each of its items, the page shows that once. */
    private val reported = HashSet<String>()

    /** The chart that a source runs against, and what the source has started for it */
    private class Run(val chart: EChartsChart) {
        var isApplied = false
        var isEnded = false
        val timers = HashMap<Int, Runnable>()

        fun end() {
            isEnded = true
            timers.values.forEach(handler::removeCallbacks)
            timers.clear()
        }
    }

    private var lastID = 0

    init {
        engine.load(program.echarts)
        (engine.evaluate(program.prelude, "prelude.js") as ScriptFunction).call(listOf(makeNative()))
        engine.setClasses(function("Image"), function("HTMLCanvasElement"), function("echarts.color.parse"))
        main = function("__run")
        engine.onException = { exception ->
            if (exception.isTimeout) {
                // A timer would do it again.
                run?.end()
                logOnce(LogLevel.ERROR, TIMEOUT, null)
            } else {
                logOnce(LogLevel.ERROR, exception.message ?: "", exception.lineIn(FILE))
            }
        }
    }

    private fun ScriptEngine.evaluate(source: String): Any? = evaluate(source.toByteArray(), "app.js")

    private fun function(expression: String) = engine.evaluate(expression) as ScriptFunction

    /**
     * Runs [source] against [chart], which is new. What the last run has started is stopped if this one succeeds; if it
     * fails with a [Failure], the last one keeps running.
     *
     * [folds] are what the source calls `$data1` and so on, see [ExampleSource]. [overrides] are put over every option that the
     * source sets, such as `aria`. [isStatic] is for a picture: no animation, and the same random numbers each time. [isKnown]
     * says that the source is that of an example, which ends, although some take long. The result is whether the source has set
     * an option. Some do it later, in a callback.
     */
    fun run(
        source: String, folds: List<ExampleSource.Fold> = emptyList(), chart: EChartsChart,
        overrides: Map<String, Any?> = emptyMap(), isStatic: Boolean = false, isKnown: Boolean = false,
    ): Boolean {
        val previous = run
        val current = Run(chart)
        run = current
        reported.clear()
        speaking = this
        engine.timeLimit = if (isKnown) 60.0 else TIME_LIMIT
        try {
            // Each time, because an example may change its data
            for (fold in folds) if (fold.name in source) engine.define(fold.name, fold.bytes)
            // On the first line of the source, so that the line numbers of errors are those of the source
            val program = engine.evaluate(
                "(function (myChart, app) { var option; $source\n; return option; })".toByteArray(), FILE)
            main.call(listOf(program, isStatic, overrides))
        } catch (exception: ScriptException) {
            current.end()
            run = previous
            throw if (exception.isTimeout) Failure(TIMEOUT, null)
            else Failure(exception.message ?: "", exception.lineIn(FILE))
        } finally {
            engine.timeLimit = TIME_LIMIT
        }
        previous?.end()
        return current.isApplied
    }

    /** Stops the timers. Call it before the chart is disposed. */
    fun stop() {
        run?.end()
        run = null
    }

    /** The end of the script */
    fun close() {
        stop()
        if (speaking === this) speaking = null
        engine.close()
    }

    /** Tells the example that the chart has got another size: `window.onresize`. */
    fun chartDidResize() {
        if (run != null) function("__resized")(emptyList())
    }

    private fun logOnce(level: LogLevel, message: String, line: Int?) {
        if (reported.add("${line ?: 0} $message")) onLog?.invoke(level, message, line)
    }

    /** The chart says what is wrong with an option. */
    private fun chartHasSaid(message: String) =
        logOnce(if ("panicked" in message) LogLevel.ERROR else LogLevel.WARN, message, null)

    // ------------------------------------------------------------------ The functions behind the prelude

    private fun makeNative(): Map<String, EChartsFunction> {
        val native = LinkedHashMap<String, EChartsFunction>()

        /** A function of the running example. Each argument may be left out, or be `undefined`. */
        fun method(name: String, body: Run.(arguments: List<Any?>) -> Any?) {
            native[name] = { arguments ->
                val run = run
                if (run == null || run.isEnded) null
                else run.body(List(maxOf(4, arguments.size)) { arguments.getOrNull(it).takeIf { it != EChartsUndefined } })
            }
        }

        /** One that does not need the example */
        fun global(name: String, body: (arguments: List<Any?>) -> Any?) {
            native[name] = { arguments -> body(arguments.map { if (it == EChartsUndefined) null else it } + null) }
        }

        /** A handler of the example for the events of the chart */
        fun Run.handler(function: Any?): ((Map<String, Any?>) -> Unit)? =
            (function as? ScriptFunction)?.let { { event -> if (!isEnded) it(listOf(event)) } }

        method("log") { (level, message) ->
            val known = LogLevel.entries.firstOrNull { it.name.equals(level as? String, ignoreCase = true) }
            onLog?.invoke(known ?: LogLevel.LOG, message as? String ?: "", null)
        }
        global("atob") { (text) ->
            val bytes = try {
                Base64.decode(text as? String ?: "", Base64.DEFAULT)
            } catch (_: IllegalArgumentException) {
                throw ScriptError("atob: 不是合法的 base64")
            }
            String(bytes, Charsets.ISO_8859_1)
        }
        global("measureText") { arguments ->
            EChartsPlatform.measureText(text(arguments[0]), arguments.getOrNull(1) as? String ?: "12px sans-serif")
        }

        // Timers
        method("setTimer") { (function, delay, repeats) ->
            (function as? ScriptFunction)?.let { schedule(it, delay as? Double ?: 0.0, repeats == true, this) }
        }
        method("clearTimer") { (id) ->
            timers.remove(index(id))?.let(handler::removeCallbacks)
        }

        // The chart
        method("isApplied") { isApplied }
        method("getWidth") { chart.width }
        method("getHeight") { chart.height }
        method("getDevicePixelRatio") { chart.devicePixelRatio }
        method("setOption") { (option, opts) ->
            val members = members(option) ?: throw ScriptError("setOption 的参数不是对象")
            val how = members(opts) ?: emptyMap()
            val isFirst = !isApplied
            isApplied = true
            chart.setOption(
                members, notMerge = how["notMerge"] == true, lazyUpdate = how["lazyUpdate"] == true,
                silent = how["silent"] == true,
                replaceMerge = when (val types = how["replaceMerge"]) {
                    is String -> listOf(types)
                    is List<*> -> types.filterIsInstance<String>()
                    else -> null
                },
            )
            if (isFirst) onFirstOption?.invoke()
        }
        method("getOption") { chart.option }
        method("clear") { chart.clear() }
        method("showLoading") { (name, cfg) -> chart.showLoading(text(name), members(cfg)) }
        method("hideLoading") { chart.hideLoading() }
        method("dispatchAction") { (payload) ->
            val action = members(payload)
            if (action?.get("type") !is String) throw ScriptError("dispatchAction 的参数没有 type")
            chart.dispatchAction(action)
        }
        method("on") { (name, query, function) ->
            handler(function)?.let { chart.on(text(name), query, it) }
            null
        }
        method("off") { (name) -> chart.off(name as? String) }
        method("convertToPixel") { (finder, value, opt) -> chart.convertToPixel(finder ?: EChartsUndefined, value, opt) }
        method("convertToLayout") { (finder, value, opt) -> chart.convertToLayout(finder ?: EChartsUndefined, value, opt) }
        method("convertFromPixel") { (finder, value, opt) -> chart.convertFromPixel(finder ?: EChartsUndefined, value, opt) }
        method("containPixel") { (finder, point) ->
            val (x, y) = (point as? DoubleArray)?.takeIf { it.size > 1 } ?: return@method false
            chart.containPixel(finder ?: EChartsUndefined, x, y)
        }
        method("appendData") { (params) ->
            val series = index(members(params)?.get("seriesIndex") ?: 0.0)
            val data = members(params)?.get("data")?.takeIf { it != EChartsUndefined }
            if (data == null || series < 0) throw ScriptError("appendData 需要 { seriesIndex, data }")
            if (data is EChartsTypedArray) chart.appendData(series, data.numbers) else chart.appendData(series, data)
        }

        // zrender
        method("zrOn") { (name, function) ->
            handler(function)?.let { chart.zr.on(text(name), it) }
            null
        }
        method("zrOff") { (name) -> chart.zr.off(name as? String) }

        // echarts.*
        global("registerMap") { arguments ->
            val map = members(arguments.getOrNull(1)) ?: throw ScriptError("registerMap 缺少地图数据")
            EChartsChart.registerMap(text(arguments[0]), map)
        }
        global("registerTheme") { arguments ->
            members(arguments.getOrNull(1))?.let { EChartsChart.registerTheme(text(arguments[0]), it) }
        }
        global("registerTransform") { arguments ->
            val transform = arguments.getOrNull(1) as? ScriptFunction
                ?: throw ScriptError("registerTransform 需要 { type, transform }")
            EChartsChart.registerTransform(text(arguments[0])) { transform(listOf(it)) }
        }
        return native
    }

    @Suppress("UNCHECKED_CAST")
    private fun members(value: Any?): Map<String, Any?>? = value as? Map<String, Any?>

    private fun text(value: Any?): String = value as? String ?: value?.toString() ?: ""

    /** -1 for a number that is no index: a script may pass anything. */
    private fun index(value: Any?): Int = (value as? Double)?.let { if (it == it.toInt().toDouble()) it.toInt() else -1 } ?: -1

    private fun schedule(function: ScriptFunction, milliseconds: Double, repeats: Boolean, run: Run): Int {
        lastID += 1
        val id = lastID
        // A browser also limits how often a timer fires.
        val delay = maxOf(if (milliseconds.isFinite()) milliseconds.toLong() else 0, if (repeats) 4 else 0)
        val work = object : Runnable {
            override fun run() {
                if (!repeats) run.timers.remove(id)
                function(emptyList())
                if (repeats && run.timers[id] === this) handler.postDelayed(this, delay)
            }
        }
        run.timers[id] = work
        handler.postDelayed(work, delay)
        return id
    }

    /** What all scripts read first */
    private class Program(
        val echarts: ByteArray,
        /** A function that wants the object `native` */
        val prelude: ByteArray,
    )

    /** Hands on what the core says. */
    private class Platform(context: Context) : EChartsPlatform(context) {
        override fun log(message: String) {
            super.log(message)
            speaking?.chartHasSaid(message)
        }
    }

    companion object {
        private const val FILE = "example.js"
        private const val TIME_LIMIT = 3.0
        private const val TIMEOUT = "运行超过 3 秒，已停止。是不是有死循环？"
        private val handler = Handler(Looper.getMainLooper())

        /** The script that has run last gets the messages of the chart. */
        private var speaking: ExampleScript? = null

        /** Compiling echarts.js takes 0.2 s, reading what comes out 0.02 s. */
        private val program by lazy {
            val engine = ScriptEngine()
            try {
                val prelude = GalleryFiles.readText("gallery/prelude.js")
                Program(
                    engine.compile(GalleryFiles.read("echarts.js"), "echarts.js"),
                    "(prelude => native => { prelude(globalThis, native); })($prelude)".toByteArray(),
                )
            } finally {
                engine.close()
            }
        }

        /** Call it once on the main thread, before the first chart. */
        fun install(context: Context) = EChartsChart.installPlatform(context, Platform(context))

        /** Each page has a script of its own, so what one example does to the globals does not reach the next. The app makes the
         * one for the next page ahead, on a thread of its own with a stack that is large enough for the compiler. */
        private var spare: ExampleScript? = null
        private var isPreparing = false
        private val waiting = ArrayList<(ExampleScript) -> Unit>()

        /** Makes a script ahead. */
        fun prepare() {
            if (spare != null || isPreparing) return
            isPreparing = true
            Thread(null, {
                val made = ExampleScript()
                handler.post {
                    isPreparing = false
                    if (waiting.isEmpty()) spare = made else waiting.removeAt(0)(made)
                    if (waiting.isNotEmpty()) prepare()
                }
            }, "script", 8L shl 20).start()
        }

        /** Gives [done] a script, at once if there is one. */
        fun take(done: (ExampleScript) -> Unit) {
            val made = spare
            spare = null
            if (made != null) return done(made)
            waiting.add(done)
            prepare()
        }
    }
}

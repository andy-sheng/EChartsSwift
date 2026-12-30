// QuickJS with one global object. script_engine.c is the other side of its `external` functions.

package io.github.andy_sheng.echarts.gallery.script

import io.github.andy_sheng.echarts.EChartsFunction
import java.lang.ref.PhantomReference
import java.lang.ref.ReferenceQueue

/** An error to be thrown into JavaScript by a function of the app */
class ScriptError(message: String) : Exception(message)

/** A function of a script, for an option of a chart. An exception ends up in the log of the page, and the result is null, as
 * with a function that returns nothing. */
internal class ScriptFunction(private val engine: ScriptEngine, val number: Int) : EChartsFunction {

    /** A formatter with an error fails for each of its points, and an exception takes long. So a function that has failed this
     * often is not called again. */
    private var failuresLeft = 20

    override fun invoke(arguments: List<Any?>): Any? {
        if (failuresLeft == 0) return null
        return try {
            call(arguments)
        } catch (exception: ScriptException) {
            failuresLeft -= 1
            engine.onException?.invoke(exception)
            null
        }
    }

    /** The same, but the exception goes to the caller. */
    fun call(arguments: List<Any?>): Any? = engine.call(this, arguments)
}

/** It can be made on one thread and used on another, but only by one at a time. */
internal class ScriptEngine {

    /** Gets the exceptions of the functions that the chart calls, such as a `formatter`. */
    var onException: ((ScriptException) -> Unit)? = null

    private var handle = create()

    // ------------------------------------------------------------------ Scripts

    /** The value of [source], which is UTF-8. Errors name the [file]. */
    fun evaluate(source: ByteArray, file: String): Any? {
        letGo()
        return read(evaluate(handle, source, file))
    }

    /** Makes [value], which is JSON or a literal of JavaScript in UTF-8, a global variable. */
    fun define(name: String, value: ByteArray) {
        read(define(handle, name, value))
    }

    /** In seconds. A script that runs longer without a call of the app is stopped. */
    var timeLimit = Double.MAX_VALUE
        set(value) {
            field = value
            if (handle != 0L) setTimeLimit(handle, value)
        }

    /** [source] in the form that [load] reads */
    fun compile(source: ByteArray, file: String): ByteArray = checkNotNull(compile(handle, source, file)) { file }

    fun load(code: ByteArray) {
        read(load(handle, code))
    }

    /** The classes that stand in for `HTMLImageElement` and `HTMLCanvasElement`, and the parser of the colours for a canvas */
    fun setClasses(image: ScriptFunction, canvas: ScriptFunction, colorParser: ScriptFunction) {
        setClasses(handle, image.number, canvas.number)
        this.colorParser = colorParser
    }

    private var colorParser: ScriptFunction? = null

    /** Red, green and blue up to 255, and alpha up to 1 */
    fun parseColor(css: String): DoubleArray? = (colorParser?.invoke(listOf(css)) as? DoubleArray)?.takeIf { it.size == 4 }

    fun call(function: ScriptFunction, arguments: List<Any?>): Any? {
        if (handle == 0L) return null
        letGo()
        return read(callFunction(handle, function.number, ScriptWriter(this).apply { write(arguments) }.take()))
    }

    private fun read(result: ByteArray?): Any? = result?.let { ScriptReader(this, it).read() }

    /** Nothing is run any more. What the script still has of the app is let go. */
    fun close() {
        if (handle == 0L) return
        val closed = handle
        handle = 0
        destroy(closed)
        functionsOfApp.clear()
        kept.clear()
        colorParser = null
    }

    // ------------------------------------------------------------------ Functions of the script

    private class Reference(function: ScriptFunction, queue: ReferenceQueue<ScriptFunction>) :
        PhantomReference<ScriptFunction>(function, queue) {
        val number = function.number
    }

    private val released = ReferenceQueue<ScriptFunction>()
    private val references = HashSet<Reference>()

    fun function(number: Int): ScriptFunction =
        ScriptFunction(this, number).also { references.add(Reference(it, released)) }

    /** The script may free the functions that nobody has here any more. */
    private fun letGo() {
        while (true) {
            val reference = released.poll() as Reference? ?: return
            references.remove(reference)
            forget(handle, reference.number)
        }
    }

    // ------------------------------------------------------------------ Functions of the app

    private val functionsOfApp = HashMap<Int, EChartsFunction>()
    private var lastNumber = 0

    fun register(function: EChartsFunction): Int {
        lastNumber += 1
        functionsOfApp[lastNumber] = function
        return lastNumber
    }

    fun functionOfApp(number: Int): EChartsFunction? = functionsOfApp[number]

    /** Called by the engine */
    @Suppress("unused")
    private fun call(number: Int, arguments: ByteArray): ByteArray? {
        val writer = ScriptWriter(this)
        try {
            val function = functionsOfApp[number] ?: return null
            val result = function(ScriptReader(this, arguments).read() as List<*>)
            if (result == null || result == Unit) return null
            writer.write(result)
        } catch (error: ScriptError) {
            writer.writeError(error.message ?: "")
        }
        return writer.take()
    }

    /** The garbage collector of the engine has freed the function. */
    @Suppress("unused")
    private fun release(number: Int) {
        functionsOfApp.remove(number)
    }

    // ------------------------------------------------------------------ Objects that come again

    private class Kept(val map: Map<*, *>, val number: Int)

    /** Those of the last rounds of `renderItem`, the present one at the end */
    private val kept = ArrayList<Kept>()

    fun kept(map: Map<*, *>): Int {
        for (index in kept.indices.reversed()) {
            val known = kept[index]
            if (known.map !== map) continue
            if (index < kept.size - 2) {
                kept.removeAt(index)
                kept.add(known)
            }
            return known.number
        }
        return -1
    }

    fun keep(map: Map<*, *>): Int {
        val number = if (kept.size < KEPT) kept.size else kept.removeAt(0).number
        kept.add(Kept(map, number))
        return number
    }

    private external fun create(): Long
    private external fun destroy(engine: Long)
    private external fun evaluate(engine: Long, source: ByteArray, file: String): ByteArray?
    private external fun define(engine: Long, name: String, value: ByteArray): ByteArray?
    private external fun setTimeLimit(engine: Long, seconds: Double)
    private external fun compile(engine: Long, source: ByteArray, file: String): ByteArray?
    private external fun load(engine: Long, code: ByteArray): ByteArray?
    private external fun setClasses(engine: Long, image: Int, canvas: Int)
    private external fun callFunction(engine: Long, number: Int, arguments: ByteArray): ByteArray?
    private external fun forget(engine: Long, number: Int)

    private companion object {
        const val KEPT = 16

        init {
            System.loadLibrary("gallery_script")
        }
    }
}

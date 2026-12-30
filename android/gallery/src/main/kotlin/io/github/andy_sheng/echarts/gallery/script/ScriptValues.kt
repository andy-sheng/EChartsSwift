// Between Kotlin values and the bytes that cross the border to QuickJS. script_engine.c describes the form and is the other
// side. The values are those of an option for EChartsChart: maps, lists, functions and so on.

package io.github.andy_sheng.echarts.gallery.script

import io.github.andy_sheng.echarts.EChartsFunction
import io.github.andy_sheng.echarts.EChartsTypedArray
import io.github.andy_sheng.echarts.EChartsUndefined
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Date

private const val UNDEFINED = 0
private const val NULL = 1
private const val FALSE = 2
private const val TRUE = 3
private const val NUMBER = 4
private const val STRING = 5
private const val ARRAY = 6
private const val OBJECT = 7
private const val NUMBERS = 8
private const val TYPED_ARRAY = 9
private const val DATE = 10
private const val FUNCTION_OF_SCRIPT = 11
private const val FUNCTION_OF_APP = 12
private const val CANVAS = 13
private const val OBJECT_TO_KEEP = 14
private const val OBJECT_AGAIN = 15
private const val ERROR = 16

internal class ScriptWriter(private val engine: ScriptEngine) {

    private var bytes = ByteArray(1024)
    private var buffer = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)

    private fun reserve(count: Int) {
        val at = buffer.position()
        if (at + count <= bytes.size) return
        bytes = bytes.copyOf(maxOf(bytes.size * 2, at + count))
        buffer = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
        buffer.position(at)
    }

    private fun tag(tag: Int) {
        reserve(1)
        buffer.put(tag.toByte())
    }

    private fun int(tag: Int, number: Int) {
        reserve(5)
        buffer.put(tag.toByte())
        buffer.putInt(number)
    }

    private fun number(tag: Int, number: Double) {
        reserve(9)
        buffer.put(tag.toByte())
        buffer.putDouble(number)
    }

    private fun text(text: String) {
        val encoded = text.toByteArray()
        reserve(4 + encoded.size)
        buffer.putInt(encoded.size)
        buffer.put(encoded)
    }

    private fun members(map: Map<*, *>) {
        for ((key, item) in map) {
            text(key as? String ?: key.toString())
            write(item)
        }
    }

    fun write(value: Any?) {
        when (value) {
            null -> tag(NULL)
            is Number -> number(NUMBER, value.toDouble())
            is String -> {
                tag(STRING)
                text(value)
            }
            is Boolean -> tag(if (value) TRUE else FALSE)
            is Map<*, *> -> {
                // The object of a round of `renderItem`: its `api`, which has functions, and its `params.context`, which the
                // chart gives as an empty HashMap and in which the script keeps what it likes.
                if (value.javaClass == HashMap::class.java || value.values.any { it is Function1<*, *> }) {
                    val known = engine.kept(value)
                    if (known >= 0) return int(OBJECT_AGAIN, known)
                    int(OBJECT_TO_KEEP, engine.keep(value))
                    reserve(4)
                    buffer.putInt(value.size)
                } else {
                    int(OBJECT, value.size)
                }
                members(value)
            }
            is List<*> -> {
                int(ARRAY, value.size)
                for (item in value) write(item)
            }
            is DoubleArray -> numbers(value)
            is EChartsTypedArray -> numbers(value.numbers)
            is ScriptFunction -> int(FUNCTION_OF_SCRIPT, value.number)
            is Function1<*, *> -> {
                @Suppress("UNCHECKED_CAST")
                int(FUNCTION_OF_APP, engine.register(value as EChartsFunction))
            }
            is Date -> number(DATE, value.time.toDouble())
            Unit, EChartsUndefined -> tag(UNDEFINED)
            else -> error("The chart gives a ${value.javaClass.name}, which a script cannot get.")
        }
    }

    private fun numbers(numbers: DoubleArray) {
        int(NUMBERS, numbers.size)
        reserve(numbers.size * 8)
        for (number in numbers) buffer.putDouble(number)
    }

    fun writeError(message: String) {
        tag(ERROR)
        tag(0)
        text(message)
    }

    fun take(): ByteArray = bytes.copyOf(buffer.position())
}

internal class ScriptReader(private val engine: ScriptEngine, private val bytes: ByteArray) {

    private val buffer = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)

    private fun string(): String {
        val length = buffer.int
        val at = buffer.position()
        buffer.position(at + length)
        return String(bytes, at, length, Charsets.UTF_8)
    }

    private fun numbers(): DoubleArray {
        val numbers = DoubleArray(buffer.int)
        buffer.asDoubleBuffer().get(numbers)
        buffer.position(buffer.position() + numbers.size * 8)
        return numbers
    }

    private fun list(): List<Any?> {
        val count = buffer.int
        val items = ArrayList<Any?>(count)
        for (i in 0 until count) items.add(value())
        return items
    }

    /** `undefined` is [EChartsUndefined], because a key that is there with it, such as `sort: undefined`, replaces the
     * default. */
    private fun value(): Any? = when (val tag = buffer.get().toInt()) {
        UNDEFINED -> EChartsUndefined
        NULL -> null
        FALSE -> false
        TRUE -> true
        NUMBER -> buffer.double
        STRING -> string()
        ARRAY -> list()
        OBJECT -> {
            val count = buffer.int
            val members = LinkedHashMap<String, Any?>(count * 4 / 3 + 1)
            for (i in 0 until count) {
                val key = string()
                members[key] = value()
            }
            members
        }
        NUMBERS -> numbers()
        // The type matters: ECharts reads the typed array of a series as one row after the other.
        TYPED_ARRAY -> EChartsTypedArray(*numbers())
        DATE -> buffer.double.let { if (it.isNaN()) it else Date(it.toLong()) }
        FUNCTION_OF_SCRIPT -> engine.function(buffer.int)
        FUNCTION_OF_APP -> engine.functionOfApp(buffer.int)
        CANVAS -> {
            val width = buffer.double
            val height = buffer.double
            val ops = value() as? List<*> ?: emptyList<Any?>()
            scriptCanvasDataURL(width, height, ops, engine::parseColor) ?: EChartsUndefined
        }
        else -> error("script_engine.c sends the tag $tag.")
    }

    /** The result of the script, or what it has thrown as a [ScriptException]. Both `undefined` and `null` are null. */
    fun read(): Any? {
        if (bytes[0].toInt() == ERROR) {
            buffer.position(2)
            throw ScriptException(string(), string(), isTimeout = bytes[1].toInt() != 0)
        }
        return value().takeIf { it != EChartsUndefined }
    }
}

/** What a script has thrown */
class ScriptException(message: String, private val stack: String, val isTimeout: Boolean) : Exception(message) {

    /** The line in the file [name], from 1, or null if it happened elsewhere. An error in a helper of echarts.js counts for
     * the line that has called it. */
    fun lineIn(name: String): Int? =
        Regex(Regex.escape(name) + """:(\d+)""").find(stack)?.groupValues?.get(1)?.toIntOrNull()
}

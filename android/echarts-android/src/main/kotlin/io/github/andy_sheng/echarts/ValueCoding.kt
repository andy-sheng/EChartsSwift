// Between Kotlin values and the binary form of the border. rust/crates/ffi/include/echarts.h describes the form at
// `ech_value`, and rust/crates/ffi/src/value.rs is the other side. An option is an ordinary Map. Functions inside it
// ([EChartsFunction]) stay here under a number, dates become milliseconds. The order of the keys counts in some places, like
// the rows of a dataset, and the maps of mapOf and a JSONObject keep it.

package io.github.andy_sheng.echarts

import android.util.Log
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Date
import org.json.JSONArray
import org.json.JSONObject

/**
 * A function between the app and ECharts, in both directions: a `formatter` or a `renderItem` in an option, and what
 * ECharts gives to them, like `api["coord"]`. The arguments and the result are ordinary values: maps, lists, strings,
 * numbers, booleans, null and other functions. Nothing ([Unit]) or null as the result is `undefined`.
 *
 * A function of ECharts works while it makes sense there: until the function of the app that got it returns, or a little
 * longer. After that it returns null and logs a message. The `callback` of the `formatter` of a tooltip works until the
 * `formatter` is called again.
 */
typealias EChartsFunction = (List<Any?>) -> Any?

/**
 * The numbers of a series as the typed array of JavaScript: the values of the first item, then the ones of the second
 * and so on, with the `dimensions` of the items next to `data`. It takes less memory than a list of items.
 */
class EChartsTypedArray(vararg val numbers: Double)

/** The `undefined` of JavaScript inside a value, where it is not the same as `null`: `listOf(1, 2, EChartsUndefined)`. */
object EChartsUndefined

/**
 * Calls a function of an object that ECharts has given to a function of the app:
 * `api.call("coord", listOf(api.call("value", 0), api.call("value", 1)))`.
 */
fun Map<*, *>.call(name: String, vararg arguments: Any?): Any? {
    @Suppress("UNCHECKED_CAST")
    val function = this[name] as? EChartsFunction ?: throw IllegalArgumentException("There is no function $name here.")
    return function(arguments.asList())
}

/** The functions of the app that the core knows, under the ids that went over the border. */
internal object CallbackRegistry {

    private val functions = HashMap<Double, EChartsFunction>()
    private var lastId = 0.0

    val count: Int get() = functions.size

    /** Keeps the function until the core has no use for it, and returns the id to send instead of it. */
    fun register(function: EChartsFunction): Double {
        lastId += 1
        functions[lastId] = function
        return lastId
    }

    fun function(id: Double): EChartsFunction? = functions[id]

    fun remove(id: Double) {
        functions.remove(id)
    }
}

private object Tag {
    const val UNDEFINED = 0x80
    const val NULL = 0x81
    const val FALSE = 0x82
    const val TRUE = 0x83
    const val NUMBER = 0x84
    const val STRING = 0x85
    const val ARRAY = 0x86
    const val OBJECT = 0x87
    const val NUMBERS = 0x88
    const val TYPED_ARRAY = 0x89
    const val FUNCTION_OF_CORE = 0x8a
    const val FUNCTION_OF_HOST = 0x8b
    const val OBJECT_TO_KEEP = 0x8c
    const val OBJECT_AGAIN = 0x8d
    const val STORE = 0x8e
}

/** Writes values for the core. */
internal class ValueWriter private constructor() {

    private var bytes = ByteArray(512)
    private var buffer = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)

    /** Makes room for [count] more bytes. */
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

    private fun count(tag: Int, count: Int) {
        reserve(5)
        buffer.put(tag.toByte())
        buffer.putInt(count)
    }

    private fun number(tag: Int, number: Double) {
        reserve(9)
        buffer.put(tag.toByte())
        buffer.putDouble(number)
    }

    private fun numbers(tag: Int, numbers: DoubleArray) {
        count(tag, numbers.size)
        reserve(numbers.size * 8)
        buffer.asDoubleBuffer().put(numbers)
        buffer.position(buffer.position() + numbers.size * 8)
    }

    /** The count of bytes and the UTF-8 */
    private fun text(text: String) {
        val length = text.length
        reserve(4 + length)
        val start = buffer.position() + 4
        for (i in 0 until length) {
            val char = text[i].code
            if (char >= 0x80) {
                val encoded = text.toByteArray(Charsets.UTF_8)
                reserve(4 + encoded.size)
                buffer.putInt(encoded.size)
                buffer.put(encoded)
                return
            }
            bytes[start + i] = char.toByte()
        }
        buffer.putInt(length)
        buffer.position(start + length)
    }

    fun write(value: Any?) {
        when (value) {
            null -> tag(Tag.NULL)
            is Double -> number(Tag.NUMBER, value)
            is String -> {
                tag(Tag.STRING)
                text(value)
            }
            is Number -> number(Tag.NUMBER, value.toDouble())
            is Boolean -> tag(if (value) Tag.TRUE else Tag.FALSE)
            is Map<*, *> -> {
                count(Tag.OBJECT, value.size)
                for ((key, item) in value) {
                    text(key as? String ?: key.toString())
                    write(item)
                }
            }
            is List<*> -> {
                count(Tag.ARRAY, value.size)
                // (Without an iterator for each list)
                if (value is RandomAccess) for (i in value.indices) write(value[i]) else value.forEach(::write)
            }
            is DoubleArray -> numbers(Tag.NUMBERS, value)
            is EChartsTypedArray -> numbers(Tag.TYPED_ARRAY, value.numbers)
            is IntArray -> numbers(Tag.NUMBERS, DoubleArray(value.size) { value[it].toDouble() })
            is FloatArray -> numbers(Tag.NUMBERS, DoubleArray(value.size) { value[it].toDouble() })
            is LongArray -> numbers(Tag.NUMBERS, DoubleArray(value.size) { value[it].toDouble() })
            is Array<*> -> write(value.asList())
            is Collection<*> -> write(value.toList())
            is Function1<*, *> -> {
                @Suppress("UNCHECKED_CAST")
                number(Tag.FUNCTION_OF_HOST, CallbackRegistry.register(value as EChartsFunction))
            }
            is JSONObject -> {
                count(Tag.OBJECT, value.length())
                for (key in value.keys()) {
                    text(key)
                    write(value.get(key))
                }
            }
            is JSONArray -> {
                count(Tag.ARRAY, value.length())
                for (i in 0 until value.length()) write(value.get(i))
            }
            // A lambda that does not need its arguments
            is Function0<*> -> number(Tag.FUNCTION_OF_HOST, CallbackRegistry.register { value() })
            is Date -> number(Tag.NUMBER, value.time.toDouble())
            is CharSequence -> write(value.toString())
            is Char -> write(value.toString())
            Unit, EChartsUndefined -> tag(Tag.UNDEFINED)
            JSONObject.NULL -> tag(Tag.NULL)
            else -> {
                Log.i("ECharts", "${value.javaClass.name} cannot go into an option; it was left out.")
                tag(Tag.UNDEFINED)
            }
        }
    }

    companion object {
        /** The writers that are not in use. There are more than one, because [Function1] can be called meanwhile. */
        private val free = ArrayList<ValueWriter>()

        /** The bytes of [value] for a function of [Native] */
        fun encode(value: Any?): ByteArray {
            val writer = if (free.isEmpty()) ValueWriter() else free.removeAt(free.size - 1)
            writer.buffer.clear()
            writer.write(value)
            val encoded = writer.bytes.copyOf(writer.buffer.position())
            // (An option with much data must not keep its memory.)
            if (writer.bytes.size <= 1 shl 20) free.add(writer)
            return encoded
        }

        /** The same, or null for nothing */
        fun encodeOrNull(value: Any?): ByteArray? = value?.let(::encode)
    }
}

/** Reads a value of the core. */
internal class ValueReader private constructor(private val bytes: ByteArray) {

    private val buffer = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)

    private fun string(): String {
        val length = buffer.int
        val at = buffer.position()
        buffer.position(at + length)
        return String(bytes, at, length, Charsets.UTF_8)
    }

    private fun members(): Map<String, Any?> {
        val count = buffer.int
        val members = LinkedHashMap<String, Any?>(count * 4 / 3 + 1)
        for (i in 0 until count) {
            val key = string()
            members[key] = value()
        }
        return members
    }

    /** The number of an object of a turn */
    private fun number(): Int {
        val turn = buffer.int
        if (turn != ValueReader.turn) {
            ValueReader.turn = turn
            objects.clear()
            stores.clear()
        }
        return buffer.int
    }

    private fun numbers(): DoubleArray {
        val numbers = DoubleArray(buffer.int)
        buffer.asDoubleBuffer().get(numbers)
        buffer.position(buffer.position() + numbers.size * 8)
        return numbers
    }

    private fun value(): Any? = when (val tag = buffer.get().toInt() and 0xff) {
        Tag.UNDEFINED, Tag.NULL -> null
        Tag.FALSE -> false
        Tag.TRUE -> true
        Tag.NUMBER -> number(buffer.double)
        Tag.STRING -> string()
        Tag.ARRAY -> {
            val count = buffer.int
            val items = ArrayList<Any?>(count)
            for (i in 0 until count) items.add(value())
            items
        }
        Tag.NUMBERS -> {
            val count = buffer.int
            val items = ArrayList<Any?>(count)
            for (i in 0 until count) items.add(number(buffer.double))
            items
        }
        Tag.TYPED_ARRAY -> EChartsTypedArray(*numbers())
        Tag.OBJECT -> members()
        Tag.FUNCTION_OF_CORE -> functionOfCore(buffer.double)
        Tag.FUNCTION_OF_HOST -> CallbackRegistry.function(buffer.double)
        Tag.OBJECT_TO_KEEP -> {
            val number = number()
            members().also { objects[number] = it }
        }
        Tag.OBJECT_AGAIN -> objects[number()]
        Tag.STORE -> stores.getOrPut(number()) { HashMap() }
        else -> error("The core sends the tag $tag. The library and the Kotlin code are not of the same version.")
    }

    companion object {
        /** What the core does not send again during a turn, see `ech_value` */
        private var turn = 0
        private val objects = HashMap<Int, Map<String, Any?>>()
        private val stores = HashMap<Int, MutableMap<String, Any?>>()

        /** The value of the core. Both `undefined` and `null` are null. */
        fun decode(bytes: ByteArray?): Any? = bytes?.let { ValueReader(it).value() }

        /** An integer is an Int or a Long, so that it is written without `.0` into a text. */
        private fun number(number: Double): Any {
            val int = number.toInt()
            if (int.toDouble() == number) return int
            val long = number.toLong()
            return if (long.toDouble() == number && Math.abs(number) < 1e18) long else number
        }

        /** The function of the core with this number */
        private fun functionOfCore(number: Double): EChartsFunction = { arguments ->
            decode(Native.callFunction(number, ValueWriter.encode(arguments)))
        }
    }
}

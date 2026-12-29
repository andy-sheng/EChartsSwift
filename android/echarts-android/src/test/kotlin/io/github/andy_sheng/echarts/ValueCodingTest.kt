// Values between Kotlin and the core, without the core. rust/crates/ffi/src/value.rs tests the other side.

package io.github.andy_sheng.echarts

import java.util.Date
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class ValueCodingTest {

    /** The value as the core would send it back */
    private fun roundTrip(value: Any?): Any? = ValueReader.decode(ValueWriter.encode(value))

    @Test
    fun `the types of Kotlin become values of JavaScript`() {
        val back = roundTrip(
            linkedMapOf(
                "z" to 1, "int" to 3, "long" to 1700000000000L, "double" to 1.5, "whole" to 2.0, "float" to 0.5f,
                "true" to true, "null" to null, "date" to Date(1700000000000), "text" to "ä€😀",
                "numbers" to doubleArrayOf(1.0, Double.NaN, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY),
                "mixed" to listOf("a", 1, null), "ints" to intArrayOf(1, 2), "array" to arrayOf("a", 2),
                "object" to mapOf("a" to emptyMap<String, Any?>()), "set" to linkedSetOf(1, 2), "a" to 1,
            )
        ) as Map<*, *>
        assertEquals(listOf("z", "int", "long"), back.keys.take(3))
        assertEquals("a", back.keys.last())
        assertEquals(3, back["int"])
        assertEquals(1700000000000L, back["long"])
        assertEquals(1.5, back["double"])
        assertEquals("an integer has no .0 in a text", "2", "${back["whole"]}")
        assertEquals(0.5, back["float"])
        assertEquals(true, back["true"])
        assertTrue(back.containsKey("null") && back["null"] == null)
        assertEquals(1700000000000L, back["date"])
        assertEquals("ä€😀", back["text"])
        assertEquals(
            listOf(1, Double.NaN, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY), back["numbers"]
        )
        assertEquals(listOf("a", 1, null), back["mixed"])
        assertEquals(listOf(1, 2), back["ints"])
        assertEquals(listOf("a", 2), back["array"])
        assertEquals(mapOf("a" to emptyMap<String, Any?>()), back["object"])
        assertEquals(listOf(1, 2), back["set"])
    }

    /** The core tells `undefined` from `null`, but the reader of the app does not. So the bytes have to show it. */
    @Test
    fun `undefined is not null`() {
        fun bytes(value: Any?) = ValueWriter.encode(value).map { it.toInt() and 0xff }
        assertEquals(listOf(0x80), bytes(EChartsUndefined))
        assertEquals(listOf(0x86, 2, 0, 0, 0, 0x81, 0x80), bytes(listOf(null, EChartsUndefined)))
        assertEquals(listOf(0x87, 1, 0, 0, 0, 1, 0, 0, 0, 0x61, 0x80), bytes(mapOf("a" to EChartsUndefined)))
    }

    @Test
    fun `a bare value and a typed array`() {
        assertEquals("text", roundTrip("text"))
        assertNull(roundTrip(null))
        assertNull(ValueReader.decode(null))
        val typed = roundTrip(EChartsTypedArray(1.0, Double.NaN)) as EChartsTypedArray
        assertArrayEquals(doubleArrayOf(1.0, Double.NaN), typed.numbers, 0.0)
        assertEquals(List(1000) { it * 0.5 }.map { it.toString().removeSuffix(".0") },
            (roundTrip(List(1000) { it * 0.5 }) as List<*>).map { "$it" })
    }

    @Test
    fun `a function stays until it is released`() {
        val before = CallbackRegistry.count
        val formatter: EChartsFunction = { arguments -> "${arguments[0]}!" }
        val back = roundTrip(mapOf("f" to formatter, "g" to { "nothing" })) as Map<*, *>
        assertEquals("a!", back.call("f", "a"))
        assertEquals("nothing", back.call("g"))
        assertThrows(IllegalArgumentException::class.java) { back.call("missing") }
        assertEquals(before + 2, CallbackRegistry.count)
        for (id in 1..1000) CallbackRegistry.remove(id.toDouble())
        assertEquals(0, CallbackRegistry.count)
    }

    @Test
    fun `a function can write while its caller writes`() {
        val inner: EChartsFunction = { arguments -> roundTrip(arguments) }
        val value = object : AbstractList<Any?>() {
            override val size = 2
            override fun get(index: Int): Any? = inner(listOf(index))
        }
        assertEquals(listOf(listOf(0), listOf(1)), roundTrip(value))
    }
}

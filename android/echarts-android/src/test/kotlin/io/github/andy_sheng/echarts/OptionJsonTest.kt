// OptionJson between Kotlin values and the JSON of the border. Runs on the JVM with the real org.json.

package io.github.andy_sheng.echarts

import java.util.Date
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class OptionJsonTest {

    @Test
    fun `an option round-trips`() {
        val json = OptionJson.encode(
            mapOf(
                "animation" to false,
                "xAxis" to mapOf("data" to listOf("a", "b")),
                "series" to listOf(mapOf("type" to "bar", "data" to listOf(3, 1.5, null))),
            ),
            ArrayList(),
        )
        @Suppress("UNCHECKED_CAST")
        val back = OptionJson.decode(json) as Map<String, Any?>
        assertEquals(false, back["animation"])
        @Suppress("UNCHECKED_CAST")
        val series = (back["series"] as List<Map<String, Any?>>)[0]
        assertEquals("bar", series["type"])
        // The JVM org.json reads 1.5 as BigDecimal, the Android one as Double: compare by value.
        val data = series["data"] as List<Any?>
        assertEquals(3.0, (data[0] as Number).toDouble(), 0.0)
        assertEquals(1.5, (data[1] as Number).toDouble(), 0.0)
        assertNull(data[2])
    }

    @Test
    fun `a function becomes a callback and is called`() {
        val registered = ArrayList<Double>()
        val formatter: EChartsFunction = { arguments -> "${arguments[0]}!" }
        val json = OptionJson.encode(mapOf("formatter" to formatter), registered)
        assertEquals(1, registered.size)
        val id = registered[0]
        assertTrue(json, json.contains("{\"\$callback\":$id}") || json.contains("{\"\$callback\":${id.toInt()}}"))

        assertEquals("\"a!\"", CallbackRegistry.invoke(id, "[\"a\"]"))
        CallbackRegistry.remove(registered)
        assertNull(CallbackRegistry.invoke(id, "[\"a\"]"))
    }

    @Test
    fun `fragments and strays encode`() {
        assertEquals("3.5", OptionJson.encodeFragment(3.5))
        assertEquals("\"a \\\"b\\\"\"", OptionJson.encodeFragment("a \"b\""))
        assertEquals("null", OptionJson.encodeFragment(null))
        assertEquals("[1,2]", OptionJson.encodeFragment(intArrayOf(1, 2)))
        val date = Date(1700000000000)
        assertEquals("1.7E12", OptionJson.encodeFragment(date))
        // What JSON cannot carry turns into null instead of an error.
        assertEquals("null", OptionJson.encodeFragment(Double.NaN))
        assertEquals("null", OptionJson.encodeFragment(Object()))
    }

    @Test
    fun `a typed array is marked`() {
        val json = OptionJson.encodeFragment(mapOf("data" to EChartsTypedArray(1.0, 2.0, Double.NaN)))
        assertEquals(mapOf("data" to mapOf("\$typed" to listOf(1, 2, null))), OptionJson.decode(json))
    }

    @Test
    fun `decode reads every shape`() {
        assertEquals(listOf(1, "a", true, null), OptionJson.decode("[1, \"a\", true, null]"))
        assertEquals(mapOf("a" to 1), OptionJson.decode("{\"a\": 1}"))
        assertEquals("text", OptionJson.decode("\"text\""))
        assertNull(OptionJson.decode("null"))
    }
}

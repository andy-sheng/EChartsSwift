// Between Kotlin values and the JSON of the border. An option is an ordinary Map; functions inside it
// ([EChartsFunction]) are registered and replaced with `{"$callback": id}`, dates become milliseconds.

package io.github.andy_sheng.echarts

import java.util.Date
import org.json.JSONArray
import org.json.JSONObject

/**
 * The numbers of a series as the typed array of JavaScript: the values of the first item, then the ones of the second
 * and so on, with the `dimensions` of the items next to `data`. It takes less memory than a list of items.
 */
class EChartsTypedArray(vararg val numbers: Double)

object OptionJson {

    /** The JSON of a map or a list. [registered] collects the ids of the functions inside. */
    fun encode(value: Any?, registered: MutableList<Double>): String = sanitize(value, registered).toString()

    /** The JSON of any value, also a bare number or string. */
    fun encodeFragment(value: Any?): String {
        val safe = sanitize(value, ArrayList())
        return when (safe) {
            is String -> JSONObject.quote(safe)
            JSONObject.NULL -> "null"
            else -> safe.toString()
        }
    }

    /** The value of a JSON text: maps, lists, strings, numbers, booleans, null. */
    fun decode(json: String): Any? {
        val wrapped = JSONArray("[$json]")
        return plain(wrapped.opt(0))
    }

    private fun plain(value: Any?): Any? = when (value) {
        null, JSONObject.NULL -> null
        is JSONObject -> value.keys().asSequence().associateWith { plain(value.opt(it)) }
        is JSONArray -> (0 until value.length()).map { plain(value.opt(it)) }
        else -> value
    }

    private fun sanitize(value: Any?, registered: MutableList<Double>): Any = when (value) {
        null -> JSONObject.NULL
        is Function1<*, *> -> {
            @Suppress("UNCHECKED_CAST")
            val function = value as EChartsFunction
            val id = CallbackRegistry.register(function)
            registered.add(id)
            JSONObject().put("\$callback", id)
        }
        is Map<*, *> -> {
            val o = JSONObject()
            for ((key, item) in value) {
                if (key is String) o.put(key, sanitize(item, registered))
            }
            o
        }
        is List<*> -> {
            val array = JSONArray()
            for (item in value) array.put(sanitize(item, registered))
            array
        }
        is EChartsTypedArray -> JSONObject().put("\$typed", sanitize(value.numbers, registered))
        is Array<*> -> sanitize(value.toList(), registered)
        is IntArray -> sanitize(value.toList(), registered)
        is DoubleArray -> sanitize(value.toList(), registered)
        is FloatArray -> sanitize(value.toList(), registered)
        is Date -> value.time.toDouble()
        is Double -> if (value.isFinite()) value else JSONObject.NULL
        is Float -> if (value.isFinite()) value.toDouble() else JSONObject.NULL
        is Number, is String, is Boolean -> value
        else -> JSONObject.NULL
    }
}

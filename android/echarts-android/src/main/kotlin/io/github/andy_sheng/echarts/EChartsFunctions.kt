// The global functions of ECharts that a callback needs: `echarts.format.addCommas` is `EChartsFormat.addCommas` here, and
// so on. The core runs them, so a text of the app looks exactly like one of the chart. Call them on the thread of the
// charts. A date in an argument is a Date, the milliseconds since 1970, or a text that ECharts can parse.

package io.github.andy_sheng.echarts

import java.util.Date

private fun call(name: String, vararg arguments: Any?): Any? =
    ValueReader.decode(Native.call(name, ValueWriter.encode(arguments.asList())))

private fun text(value: Any?): String = value as? String ?: ""

private fun number(value: Any?): Double = (value as? Number)?.toDouble() ?: Double.NaN

private fun numbers(value: Any?): List<Double>? = (value as? List<*>)?.map(::number)

private fun members(value: Any?): Map<String, Double>? =
    (value as? Map<*, *>)?.entries?.associate { (key, item) -> key as String to number(item) }

private fun date(value: Any?): Date? = number(value).let { if (it.isNaN()) null else Date(it.toLong()) }

/** `echarts.format` */
object EChartsFormat {

    /** `12345.6` becomes `"12,345.6"`. A text that is not a number stays as it is. */
    fun addCommas(x: Any?): String = text(call("format.addCommas", x))

    fun toCamelCase(str: String, upperCaseFirst: Boolean = false): String =
        text(call("format.toCamelCase", str, upperCaseFirst))

    /** The four values of a `padding` like `5` or `listOf(5, 10)`: top, right, bottom, left */
    fun normalizeCssArray(value: Any): List<Any?> = call("format.normalizeCssArray", value) as? List<Any?> ?: emptyList()

    fun encodeHTML(source: String): String = text(call("format.encodeHTML", source))

    /** Replaces `{a}`, `{b}`, `{c}` … in [tpl], or `{a0}`, `{a1}` … for a list. [params] is the argument of a `formatter`,
     * whose `$vars` names the members. */
    fun formatTpl(tpl: String, params: Any, encode: Boolean = false): String =
        text(call("format.formatTpl", tpl, params, encode))

    /** The point in front of a line of a tooltip, as HTML */
    fun getTooltipMarker(color: String, extraCssText: String? = null): String =
        text(call("format.getTooltipMarker", color, extraCssText))

    /** The same with the options `color`, `extraCssText`, `type`, `renderMode` and `markerId`: a text, or for the
     * `renderMode` `"richText"` a map with `content` and `style`. */
    fun getTooltipMarker(opt: Map<String, Any?>): Any = call("format.getTooltipMarker", opt) ?: ""

    /** Deprecated in ECharts in favour of [EChartsTime.format]: `"yyyy-MM-dd hh:mm:ss"` */
    fun formatTime(tpl: String, value: Any, isUTC: Boolean = false): String =
        text(call("format.formatTime", tpl, value, isUTC))

    fun capitalFirst(str: String): String = text(call("format.capitalFirst", str))

    /** Cuts each line that is wider than [containerWidth] and puts an ellipsis there, `"..."` by default. [options] has
     * `minChar` and `placeholder`. */
    fun truncateText(
        text: String, containerWidth: Double, font: String, ellipsis: String? = null, options: Map<String, Any?>? = null,
    ): String = text(call("format.truncateText", text, containerWidth, font, ellipsis, options))

    /** The `x`, `y`, `width` and `height` of a text at the origin */
    fun getTextRect(
        text: String, font: String? = null, align: String? = null, verticalAlign: String? = null, padding: Any? = null,
        rich: Map<String, Any?>? = null, truncate: Boolean = false, lineHeight: Double? = null,
    ): Map<String, Double> =
        members(call("format.getTextRect", text, font, align, verticalAlign, padding, rich, truncate, lineHeight))
            ?: emptyMap()
}

/** `echarts.time` */
object EChartsTime {

    /** null if [value] is not a date */
    fun parse(value: Any): Date? = date(call("time.parse", value))

    /** [template] is like `"{yyyy}-{MM}-{dd} {HH}:{mm}:{ss}"`. [lang] names a locale, for the names of the months and days;
     * the default is the one of the system. */
    fun format(time: Any, template: String, isUTC: Boolean = false, lang: String? = null): String =
        text(call("time.format", time, template, isUTC, lang))

    /** The beginning of the `"year"`, `"month"`, `"day"`, `"hour"`, `"minute"` or `"second"` */
    fun roundTime(date: Any, timeUnit: String, isUTC: Boolean = false): Date? =
        date(call("time.roundTime", date, timeUnit, isUTC))
}

/** `echarts.number` */
object EChartsNumber {

    /** From [domain] to [range]; with [clamp], not beyond its ends */
    fun linearMap(value: Double, domain: List<Number>, range: List<Number>, clamp: Boolean = false): Double =
        number(call("number.linearMap", value, domain, range, clamp))

    fun round(x: Double, precision: Int = 10): Double = number(call("number.round", x, precision))

    /** The same as a text that keeps the zeros at the end. (`returnStr` in ECharts) */
    fun roundToString(x: Double, precision: Int = 10): String = text(call("number.round", x, precision, true))

    /** In ascending order */
    fun asc(arr: List<Number>): List<Double> = numbers(call("number.asc", arr)) ?: emptyList()

    /** How many digits are after the point */
    fun getPrecision(value: Double): Int = number(call("number.getPrecision", value)).toInt()

    fun getPrecisionSafe(value: Double): Int = number(call("number.getPrecisionSafe", value)).toInt()

    /** How many digits after the point make a difference of less than a pixel */
    fun getPixelPrecision(dataExtent: List<Number>, pixelExtent: List<Number>): Int =
        number(call("number.getPixelPrecision", dataExtent, pixelExtent)).toInt()

    /** The percentage of an item, rounded so that all of them together are 100 */
    fun getPercentWithPrecision(valueList: List<Number>, idx: Int, precision: Int): Double =
        number(call("number.getPercentWithPrecision", valueList, idx, precision))

    /** A number, or a text like `"20%"`, `"center"` or `"left"` */
    fun parsePercent(option: Any, all: Double): Double = number(call("number.parsePercent", option, all))

    /** From 0 to 2π */
    fun remRadian(radian: Double): Double = number(call("number.remRadian", radian))

    fun isRadianAroundZero(value: Double): Boolean = call("number.isRadianAroundZero", value) == true

    /** [EChartsTime.parse] */
    fun parseDate(value: Any): Date? = EChartsTime.parse(value)

    /** 0.1, 1, 10, 100 and so on */
    fun quantity(value: Double): Double = number(call("number.quantity", value))

    fun quantityExponent(value: Double): Int = number(call("number.quantityExponent", value)).toInt()

    /** A "nice" number near [value]: 1, 2, 3, 5 or 10 times a power of ten */
    fun nice(value: Double, round: Boolean = false): Double = number(call("number.nice", value, round))

    /** [ascArr] is in ascending order, and [p] is from 0 to 1. */
    fun quantile(ascArr: List<Number>, p: Double): Double = number(call("number.quantile", ascArr, p))

    /** Whether it is a number or a text that is one */
    fun isNumeric(value: Any?): Boolean = call("number.isNumeric", value) == true

    /** NaN if it is not numeric */
    fun numericToNumber(value: Any?): Double = number(call("number.numericToNumber", value))
}

/** `echarts.color` */
object EChartsColor {

    /** Red, green and blue from 0 to 255 and the alpha from 0 to 1 */
    fun parse(colorStr: String): List<Double>? = numbers(call("color.parse", colorStr))

    /** Lighter: nearer to white by [level] from 0 to 1, or for a negative one by the factor `1 - level` */
    fun lift(color: String, level: Double): String? = call("color.lift", color, level) as? String

    /** Without `#` */
    fun toHex(color: String): String? = call("color.toHex", color) as? String

    /** The color at [normalizedValue] from 0 to 1 between [colors], which are lists like those of [parse] */
    fun fastLerp(normalizedValue: Double, colors: List<List<Number>>): List<Double>? =
        numbers(call("color.fastLerp", normalizedValue, colors))

    /** The color at [normalizedValue] from 0 to 1 between [colors] */
    fun lerp(normalizedValue: Double, colors: List<String>): String? =
        call("color.lerp", normalizedValue, colors) as? String

    /** Changes the hue (0 to 360), the saturation and the lightness (0 to 1). Each is a number, a text like `"50%"` or an
     * [EChartsFunction] of the old value; null changes nothing. */
    fun modifyHSL(color: String, h: Any? = null, s: Any? = null, l: Any? = null): String? =
        call("color.modifyHSL", color, h, s, l) as? String

    fun modifyAlpha(color: String, alpha: Double): String? = call("color.modifyAlpha", color, alpha) as? String

    /** [type] is `"rgba"`, `"rgb"`, `"hsla"` and so on. */
    fun stringify(arrColor: List<Number>, type: String): String = text(call("color.stringify", arrColor, type))

    /** The luminance from 0 to 1 on a background with [backgroundLum] */
    fun lum(color: String, backgroundLum: Double): Double = number(call("color.lum", color, backgroundLum))

    fun random(): String = text(call("color.random"))

    /** Lighter by a tenth: a color or a gradient */
    fun liftColor(color: Any): Any = call("color.liftColor", color) ?: color
}

/** `echarts.graphic`. The elements are not here: a `renderItem` and the component `graphic` describe them as maps. */
object EChartsGraphic {

    /** A color for an option, from the point ([x], [y]) to ([x2], [y2]). They are parts of the shape, from 0 to 1, or units
     * of the chart if [global] is true. [colorStops] are pairs of an offset from 0 to 1 and a color. */
    fun linearGradient(
        x: Double, y: Double, x2: Double, y2: Double, vararg colorStops: Pair<Double, String>, global: Boolean = false,
    ): Map<String, Any?> = mapOf(
        "type" to "linear", "x" to x, "y" to y, "x2" to x2, "y2" to y2, "colorStops" to stops(colorStops), "global" to global
    )

    /** The same from the center ([x], [y]) to the radius [r] */
    fun radialGradient(
        x: Double, y: Double, r: Double, vararg colorStops: Pair<Double, String>, global: Boolean = false,
    ): Map<String, Any?> = mapOf(
        "type" to "radial", "x" to x, "y" to y, "r" to r, "colorStops" to stops(colorStops), "global" to global
    )

    private fun stops(colorStops: Array<out Pair<Double, String>>): List<Map<String, Any?>> =
        colorStops.map { (offset, color) -> mapOf("offset" to offset, "color" to color) }

    /** Moves the points that are outside of [rect], like `params["coordSys"]`, to its edge. */
    fun clipPointsByRect(points: List<List<Number>>, rect: Map<*, *>): List<List<Double>> =
        (call("graphic.clipPointsByRect", points, rect) as? List<*>)?.map { numbers(it) ?: emptyList() } ?: emptyList()

    /** The part of [targetRect] that is in [rect], like `params["coordSys"]`, or null if there is none */
    fun clipRectByRect(targetRect: Map<*, *>, rect: Map<*, *>): Map<String, Double>? =
        members(call("graphic.clipRectByRect", targetRect, rect))

    /**
     * Registers a shape, to be used as `{type: name, shape: {…}}` in a `renderItem` and in the component `graphic`.
     * [shape] has the members with their defaults, and [buildPath] draws the shape with the ones of an element. It must
     * depend on nothing else.
     *
     * (`extendShape` and `registerShape` of ECharts)
     */
    fun registerShape(name: String, shape: Map<String, Any?>, buildPath: (EChartsPath, Map<String, Any?>) -> Unit) {
        val id = CallbackRegistry.register { arguments ->
            val path = EChartsPath()
            @Suppress("UNCHECKED_CAST")
            buildPath(path, arguments.firstOrNull() as? Map<String, Any?> ?: emptyMap())
            path.commands()
        }
        Native.registerShape(name, ValueWriter.encode(shape), id)
    }
}

/** What the `buildPath` of a shape draws into, like the context of a canvas */
class EChartsPath internal constructor() {

    // See `ech_register_shape` of the header.
    private var numbers = DoubleArray(64)
    private var size = 0

    internal fun commands(): DoubleArray = numbers.copyOf(size)

    private fun add(vararg command: Double) {
        if (size + command.size > numbers.size) numbers = numbers.copyOf(numbers.size * 2)
        command.copyInto(numbers, size)
        size += command.size
    }

    fun moveTo(x: Double, y: Double) = add(1.0, x, y)

    fun lineTo(x: Double, y: Double) = add(2.0, x, y)

    fun bezierCurveTo(x1: Double, y1: Double, x2: Double, y2: Double, x: Double, y: Double) =
        add(3.0, x1, y1, x2, y2, x, y)

    fun quadraticCurveTo(x1: Double, y1: Double, x: Double, y: Double) = add(4.0, x1, y1, x, y)

    fun arc(cx: Double, cy: Double, r: Double, startAngle: Double, endAngle: Double, anticlockwise: Boolean = false) =
        add(5.0, cx, cy, r, startAngle, endAngle, if (anticlockwise) 1.0 else 0.0)

    fun closePath() = add(6.0)

    fun rect(x: Double, y: Double, width: Double, height: Double) = add(7.0, x, y, width, height)
}

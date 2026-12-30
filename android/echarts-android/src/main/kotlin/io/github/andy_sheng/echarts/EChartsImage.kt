// Images of a chart, and what the toolbox wants from the app.

package io.github.andy_sheng.echarts

import android.graphics.Bitmap
import android.util.Base64
import java.io.ByteArrayOutputStream

/** What an image of a chart shows, like the options of `getDataURL` of ECharts */
class EChartsImageOptions(
    /** Only for a data URL */
    val type: FileType = FileType.PNG,
    /** How many pixels a dp of the chart has. The one of the chart by default. */
    val pixelRatio: Double? = null,
    /** The one of the option by default. A color, or the map of a gradient or a pattern. */
    val backgroundColor: Any? = null,
    /** Between the charts of a group, for an image of connected charts */
    val connectedBackgroundColor: Any? = null,
    /** The main types of the components that are not in the image, like `listOf("toolbox")`. As in ECharts, an image of
     * connected charts has them all. */
    val excludeComponents: List<String> = emptyList(),
) {
    /** The type of an image file */
    enum class FileType(internal val format: Bitmap.CompressFormat) {
        PNG(Bitmap.CompressFormat.PNG), JPEG(Bitmap.CompressFormat.JPEG);

        /** Like `"image/png"` */
        val mimeType: String get() = "image/${name.lowercase()}"
    }

    internal fun encode(): ByteArray = ValueWriter.encode(
        buildMap {
            pixelRatio?.let { put("pixelRatio", it) }
            backgroundColor?.let { put("backgroundColor", it) }
            connectedBackgroundColor?.let { put("connectedBackgroundColor", it) }
            put("excludeComponents", excludeComponents)
        }
    )
}

/** An image that the user wants as a file, from `saveAsImage` of the toolbox */
class EChartsImageFile internal constructor(
    /** With its extension, like `"echarts.png"` */
    val name: String,
    val type: EChartsImageOptions.FileType,
    val bitmap: Bitmap,
) {
    /** The content of the file. It takes a while, so a thread of its own is better. */
    fun encode(): ByteArray = bitmap.encode(type)
}

internal fun Bitmap.encode(type: EChartsImageOptions.FileType): ByteArray =
    ByteArrayOutputStream().also { compress(type.format, 92, it) }.toByteArray()

internal fun Bitmap.dataURL(type: EChartsImageOptions.FileType): String =
    "data:${type.mimeType};base64,${Base64.encodeToString(encode(type), Base64.NO_WRAP)}"

/** The data of a chart as a text that the user can read and change, from `dataView` of the toolbox */
class EChartsDataView internal constructor(internal val id: Double, private val values: Map<*, *>) {

    private fun string(name: String): String = values[name] as? String ?: ""

    val title: String get() = string("title")

    /** The data. null if the option has an `optionToContent`, see [html]. */
    val text: String? get() = values["text"] as? String

    /** What `optionToContent` of the option has returned */
    val html: String? get() = values["html"] as? String

    /** The user can change nothing, and there is no refresh button. */
    val isReadOnly: Boolean get() = values["readOnly"] as? Boolean ?: false

    /** The texts of the buttons, in the language of the chart */
    val closeText: String get() = string("closeText")
    val refreshText: String get() = string("refreshText")

    /** The colors of the option by the names that they have there: `backgroundColor`, `textColor`, `textareaColor`,
     * `textareaBorderColor`, `buttonColor` and `buttonTextColor` */
    fun color(name: String): Int? {
        val (red, green, blue, alpha) = EChartsColor.parse(string(name))?.takeIf { it.size == 4 } ?: return null
        return android.graphics.Color.argb((alpha * 255).toInt(), red.toInt(), green.toInt(), blue.toInt())
    }

    /** The CSS of a page with the colors of the option */
    internal val style: String
        get() = "body { font: 14px sans-serif; background: ${string("backgroundColor")}; color: ${string("textColor")} }"

    /** Gives the changed text, or the changed HTML, to the chart. [EChartsChart.onHideDataView] is called then. */
    fun refresh(content: String) = Native.refreshDataView(id, content)

    /** The user has closed it. [EChartsChart.onHideDataView] is called then. */
    fun close() = Native.closeDataView(id)
}

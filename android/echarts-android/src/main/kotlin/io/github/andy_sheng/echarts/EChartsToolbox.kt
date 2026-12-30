// What EChartsView does for the toolbox: an image goes to the pictures of the device, and the data are shown in a dialog.
//
// upstream: component/toolbox/feature/SaveAsImage.ts and DataView.ts, with the elements of a page

package io.github.andy_sheng.echarts

import android.app.Dialog
import android.content.ContentValues
import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import android.text.InputType
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.TabStopSpan
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.Window
import android.view.WindowManager
import android.webkit.WebView
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import java.io.File
import org.json.JSONTokener
import kotlin.concurrent.thread

internal object EChartsToolbox {

    /**
     * Writes the image into the pictures of the device and shows where it is.
     *
     * An app needs no permission for its own pictures since Android 10. Before, the image goes into the folder of the app
     * on the shared storage.
     */
    fun save(file: EChartsImageFile, context: Context) {
        // (A title of a chart can have any character.)
        val name = file.name.replace('/', '-')
        val app = context.applicationContext
        thread(name = "echarts-save") {
            val place = try {
                write(name, file, app)
            } catch (e: Exception) {
                EChartsPlatform.log("$name could not be saved: $e")
                return@thread
            }
            Handler(Looper.getMainLooper()).post { Toast.makeText(app, place, Toast.LENGTH_LONG).show() }
        }
    }

    /** Returns where it is. */
    private fun write(name: String, file: EChartsImageFile, context: Context): String {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
            val folder = context.getExternalFilesDir(Environment.DIRECTORY_PICTURES) ?: throw Exception("no storage")
            return File(folder, name).also { it.writeBytes(file.encode()) }.path
        }
        val images = MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        val values = ContentValues()
        values.put(MediaStore.Images.Media.DISPLAY_NAME, name)
        values.put(MediaStore.Images.Media.MIME_TYPE, file.type.mimeType)
        values.put(MediaStore.Images.Media.RELATIVE_PATH, Environment.DIRECTORY_PICTURES)
        // Nobody sees it before it is complete.
        values.put(MediaStore.Images.Media.IS_PENDING, 1)
        val resolver = context.contentResolver
        val uri = resolver.insert(images, values) ?: throw Exception("the pictures take no new one")
        try {
            resolver.openOutputStream(uri)!!.use { it.write(file.encode()) }
            values.clear()
            values.put(MediaStore.Images.Media.IS_PENDING, 0)
            resolver.update(uri, values, null, null)
        } catch (e: Exception) {
            resolver.delete(uri, null, null)
            throw e
        }
        return "${Environment.DIRECTORY_PICTURES}/$name"
    }

    /** Shows the data over the window of [view], or null if there is none. */
    fun show(data: EChartsDataView, view: View): Dialog? {
        val dialog = DataDialog(data, view.context)
        return try {
            dialog.show()
            dialog
        } catch (e: WindowManager.BadTokenException) {
            EChartsPlatform.log("The data view needs the context of an activity: $e")
            null
        }
    }
}

private class DataDialog(private val data: EChartsDataView, context: Context) : Dialog(context) {

    private val density = context.resources.displayMetrics.density
    private fun dp(value: Int) = (value * density).toInt()

    private val textColor = data.color("textColor") ?: Color.BLACK

    init {
        requestWindowFeature(Window.FEATURE_NO_TITLE)
        val title = TextView(context)
        title.text = data.title
        title.textSize = 18f
        title.typeface = Typeface.DEFAULT_BOLD
        title.setTextColor(textColor)

        val html = data.html
        val content = if (html != null) page(html) else text()
        val buttons = LinearLayout(context)
        buttons.gravity = Gravity.END
        buttons.addView(button(data.closeText) { data.close() })
        if (!data.isReadOnly) buttons.addView(button(data.refreshText) { read(content, data::refresh) })

        val layout = LinearLayout(context)
        layout.orientation = LinearLayout.VERTICAL
        layout.setPadding(dp(16), dp(16), dp(16), dp(8))
        layout.addView(title, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        layout.addView(content, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f).apply { setMargins(0, dp(12), 0, dp(8)) })
        layout.addView(buttons, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        setContentView(layout)
        window?.apply {
            setBackgroundDrawable(ColorDrawable(data.color("backgroundColor") ?: Color.WHITE))
            setLayout(MATCH_PARENT, context.resources.displayMetrics.heightPixels * 7 / 10)
            // What is behind it is dark already, and the shadow of such a wide window ends in a line.
            setElevation(0f)
            @Suppress("DEPRECATION") // (The other way is for the insets of a window with edges of its own.)
            setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
        }
        // The back button, or a tap beside it
        setOnCancelListener { data.close() }
    }

    private fun button(title: String, onClick: () -> Unit): Button {
        val button = Button(context)
        button.text = title
        button.isAllCaps = false
        button.setTextColor(data.color("buttonTextColor") ?: Color.WHITE)
        val shape = GradientDrawable()
        shape.cornerRadius = 6 * density
        shape.setColor(data.color("buttonColor") ?: Color.DKGRAY)
        button.background = shape
        // Flat, as in the page
        button.stateListAnimator = null
        button.minHeight = dp(40)
        button.minimumHeight = dp(40)
        button.setPadding(dp(16), 0, dp(16), 0)
        button.layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = dp(8) }
        button.setOnClickListener { onClick() }
        return button
    }

    private fun text(): EditText {
        val edit = EditText(context)
        val text = SpannableStringBuilder(data.text ?: "")
        // The items of a row are separated by tabs. They have to be under each other.
        for (column in 1..20) {
            text.setSpan(TabStopSpan.Standard(dp(80) * column), 0, text.length, Spanned.SPAN_INCLUSIVE_INCLUSIVE)
        }
        edit.setText(text)
        edit.typeface = CssFont.monospace
        edit.textSize = 14f
        edit.gravity = Gravity.TOP or Gravity.START
        edit.setTextColor(textColor)
        // The data are no prose.
        edit.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or
            InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
        edit.setHorizontallyScrolling(true)
        val border = GradientDrawable()
        border.setColor(data.color("textareaColor") ?: Color.TRANSPARENT)
        border.setStroke(dp(1), data.color("textareaBorderColor") ?: Color.GRAY)
        edit.background = border
        edit.setPadding(dp(8), dp(8), dp(8), dp(8))
        if (data.isReadOnly) {
            edit.keyListener = null
            edit.setTextIsSelectable(true)
        }
        return edit
    }

    /** The HTML of `optionToContent`. The user can change what is in form elements, or all of it if there are none. */
    private fun page(html: String): View {
        val page = try {
            WebView(context)
        } catch (e: Exception) {
            // A device can be without one.
            EChartsPlatform.log("The data view shows no HTML without a WebView: $e")
            return TextView(context).apply { text = html }
        }
        page.settings.javaScriptEnabled = true
        val editable = !data.isReadOnly && !Regex("<(textarea|input|select)", RegexOption.IGNORE_CASE).containsMatchIn(html)
        page.loadDataWithBaseURL(
            null,
            """<html><head><meta name="viewport" content="width=device-width, initial-scale=1">
                <style>${data.style}</style></head><body${if (editable) " contenteditable" else ""}>$html</body></html>""",
            "text/html", "utf-8", null
        )
        return page
    }

    /** Hands over what the user has left. */
    private fun read(content: View, body: (String) -> Unit) {
        if (content !is WebView) return body((content as TextView).text.toString())
        // What was typed into a form element is not in the HTML by itself.
        content.evaluateJavascript(
            """document.querySelectorAll('textarea').forEach(function (el) { el.textContent = el.value; });
            document.querySelectorAll('input').forEach(function (el) { el.setAttribute('value', el.value); });
            document.body.innerHTML"""
        ) { json -> body(JSONTokener(json).nextValue() as? String ?: "") }
    }
}

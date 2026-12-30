// A text field for JavaScript: colours, line numbers, indentation. The twin of CodeEditorView.swift of the iOS app.
//
// It is a view, because the text field of Compose lays the whole text out again after each key.

package io.github.andy_sheng.echarts.gallery

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.text.Editable
import android.text.InputFilter
import android.text.InputType
import android.text.Layout
import android.text.Spannable
import android.text.SpannableString
import android.text.Spanned
import android.text.TextWatcher
import android.text.style.ForegroundColorSpan
import android.util.TypedValue
import android.view.Gravity
import android.view.MotionEvent
import android.view.VelocityTracker
import android.view.ViewConfiguration
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.Scroller
import androidx.compose.ui.graphics.toArgb
import io.github.andy_sheng.echarts.gallery.script.ScriptHighlighter
import io.github.andy_sheng.echarts.gallery.script.ScriptToken
import io.github.andy_sheng.echarts.gallery.script.scriptIndentation
import io.github.andy_sheng.echarts.gallery.script.scriptPunctuation
import java.io.File

@SuppressLint("AppCompatCustomView")  // The app has no AppCompat.
class CodeEditorView(context: Context) : EditText(context) {

    /** Not called for `source = …` */
    var onChange: (() -> Unit)? = null

    var source: String
        get() = text.toString()
        set(value) {
            isSetting = true
            highlighter = ScriptHighlighter()
            // With its colours, because each one that is added to a text of a field takes time.
            val coloured = SpannableString(value)
            highlighter.update(value)?.let { colour(it) { span, start, end -> coloured.setSpan(span, start, end, FLAGS) } }
            setText(coloured, BufferType.EDITABLE)
            setSelection(0)
            scrollTo(0, 0)
            isSetting = false
        }

    /** A line, from 1, that is marked because it has an error */
    var errorLine: Int? = null
        set(value) {
            if (field != value) invalidate()
            field = value
        }

    var style = GalleryStyle.light
        set(value) {
            if (field === value) return
            field = value
            setTextColor(value.label.toArgb())
            // All colours again
            source = source
        }

    private var highlighter = ScriptHighlighter()
    private var isSetting = false
    private val density = resources.displayMetrics.density
    private val gutter = 40 * density

    init {
        background = null
        gravity = Gravity.TOP or Gravity.START
        typeface = monospace
        setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
        setTextColor(style.label.toArgb())
        setPadding((gutter + 5 * density).toInt(), (8 * density).toInt(), (8 * density).toInt(), (8 * density).toInt())
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or
            InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        // (Else the field fills the screen of a phone that lies on its side.)
        imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN or EditorInfo.IME_FLAG_NO_EXTRACT_UI
        breakStrategy = Layout.BREAK_STRATEGY_SIMPLE
        hyphenationFrequency = Layout.HYPHENATION_FREQUENCY_NONE
        importantForAutofill = IMPORTANT_FOR_AUTOFILL_NO
        isVerticalScrollBarEnabled = true
        contentDescription = "代码"
        // The state of the app would become too large.
        isSaveEnabled = false
        filters = arrayOf(InputFilter { inserted, start, end, text, at, _ -> replacement(inserted, start, end, text, at) })
        addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(text: CharSequence, start: Int, count: Int, after: Int) {}
            override fun onTextChanged(text: CharSequence, start: Int, before: Int, count: Int) {}
            override fun afterTextChanged(text: Editable) {
                if (isSetting) return
                refresh(text)
                onChange?.invoke()
            }
        })
    }

    // ------------------------------------------------------------------ Text

    /** Types [key] at the cursor. */
    fun insert(key: String) {
        text.replace(minOf(selectionStart, selectionEnd).coerceAtLeast(0), maxOf(selectionStart, selectionEnd, 0), key)
    }

    /** What to insert instead of what was typed, or null */
    private fun replacement(inserted: CharSequence, start: Int, end: Int, text: Spanned, at: Int): CharSequence? {
        // An input method is still composing.
        if (isSetting || end - start != 1 ||
            inserted is Spannable && BaseInputConnection.getComposingSpanStart(inserted) >= 0) return null
        return when (val char = inserted[start]) {
            // The next line starts like this one, a step further in after an open bracket.
            '\n' -> "\n" + scriptIndentation(text.substring(text.lastIndexOf('\n', at - 1) + 1, at))
            '\t' -> "  "
            else -> scriptPunctuation(char, at, text, highlighter.tokens)?.toString()
        }
    }

    /** Colours what has changed, and counts the lines. */
    private fun refresh(text: Editable) {
        val change = highlighter.update(text.toString()) ?: return
        for (span in text.getSpans(change.start, change.end, ForegroundColorSpan::class.java)) {
            // (A neighbour that only touches the part stays.)
            if (text.getSpanEnd(span) > change.start && text.getSpanStart(span) < change.end) text.removeSpan(span)
        }
        colour(change) { span, start, end -> text.setSpan(span, start, end, FLAGS) }
    }

    private inline fun colour(change: ScriptHighlighter.Change, set: (ForegroundColorSpan, Int, Int) -> Unit) {
        for (token in change.tokens) {
            val color = when (token.kind) {
                ScriptToken.Kind.COMMENT -> style.comment
                ScriptToken.Kind.STRING, ScriptToken.Kind.REGEX -> style.string
                ScriptToken.Kind.NUMBER -> style.number
                ScriptToken.Kind.KEYWORD -> style.keyword
                ScriptToken.Kind.WORD, ScriptToken.Kind.PUNCTUATION -> continue
            }
            set(ForegroundColorSpan(color.toArgb()), token.start, token.end)
        }
    }

    // ------------------------------------------------------------------ Scrolling

    // A text field follows the finger, but it stops with it.
    private val scroller = Scroller(context).also(::setScroller)
    private var velocity: VelocityTracker? = null

    @SuppressLint("ClickableViewAccessibility")  // It is a text field still.
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_DOWN) {
            scroller.forceFinished(true)
            velocity = velocity?.apply { clear() } ?: VelocityTracker.obtain()
        }
        velocity?.addMovement(event)
        val before = scrollY
        val result = super.onTouchEvent(event)
        when (event.actionMasked) {
            MotionEvent.ACTION_MOVE -> if (scrollY != before) hasScrolled = true
            MotionEvent.ACTION_UP -> {
                if (hasScrolled) fling()
                endTouch()
            }
            MotionEvent.ACTION_CANCEL -> endTouch()
        }
        return result
    }

    private var hasScrolled = false

    private fun endTouch() {
        hasScrolled = false
        velocity?.recycle()
        velocity = null
    }

    private fun fling() {
        val configuration = ViewConfiguration.get(context)
        val tracker = velocity ?: return
        tracker.computeCurrentVelocity(1000, configuration.scaledMaximumFlingVelocity.toFloat())
        val last = (layout?.height ?: 0) + totalPaddingTop + totalPaddingBottom - height
        if (Math.abs(tracker.yVelocity) < configuration.scaledMinimumFlingVelocity || last <= 0) return
        scroller.fling(scrollX, scrollY, 0, -tracker.yVelocity.toInt(), scrollX, scrollX, 0, last)
        postInvalidateOnAnimation()
    }

    override fun onSizeChanged(width: Int, height: Int, oldWidth: Int, oldHeight: Int) {
        super.onSizeChanged(width, height, oldWidth, oldHeight)
        // The keyboard has come up over the line that is edited.
        if (hasFocus() && height < oldHeight) post { bringPointIntoView(selectionEnd) }
    }

    // ------------------------------------------------------------------ Line numbers

    private val numbers = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textSize = 11 * resources.displayMetrics.density * resources.configuration.fontScale
        textAlign = Paint.Align.RIGHT
        fontFeatureSettings = "tnum"
    }
    private val mark = Paint(Paint.ANTI_ALIAS_FLAG)

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val layout = layout ?: return
        val text = text
        val top = scrollY - totalPaddingTop
        val starts = highlighter.lineStarts
        val x = scrollX.toFloat()
        // The numbers end where the text does.
        canvas.save()
        canvas.clipRect(scrollX, scrollY + if (scrollY == 0) 0 else extendedPaddingTop, scrollX + width, scrollY + height)
        for (index in layout.getLineForVertical(top)..layout.getLineForVertical(top + height)) {
            // A long line goes on without a number.
            val start = layout.getLineStart(index)
            if (start > 0 && text[start - 1] != '\n') continue
            val line = starts.binarySearch(start) + 1
            if (line <= 0) continue
            val hasError = line == errorLine
            val upper = (layout.getLineTop(index) + totalPaddingTop).toFloat()
            val lower = (layout.getLineBottom(index) + totalPaddingTop).toFloat()
            if (hasError) {
                mark.color = style.error.toArgb()
                canvas.drawRoundRect(x + 3 * density, upper, x + gutter - 4 * density, lower, 3 * density, 3 * density, mark)
            }
            numbers.color = if (hasError) -1 else style.tertiaryLabel.toArgb()
            numbers.typeface = if (hasError) Typeface.DEFAULT_BOLD else Typeface.DEFAULT
            canvas.drawText(
                line.toString(), x + gutter - 8 * density, layout.getLineBaseline(index) + totalPaddingTop.toFloat(), numbers)
        }
        canvas.restore()
    }

    private companion object {
        const val FLAGS = Spanned.SPAN_EXCLUSIVE_EXCLUSIVE

        /** On some phones the font that the user has chosen takes the place of this one too, and it has letters of any width. */
        val monospace: Typeface by lazy {
            val paint = Paint().apply { typeface = Typeface.MONOSPACE }
            val file = File("/system/fonts/DroidSansMono.ttf")
            if (paint.measureText("i") == paint.measureText("M") || !file.canRead()) Typeface.MONOSPACE
            else Typeface.createFromFile(file)
        }
    }
}

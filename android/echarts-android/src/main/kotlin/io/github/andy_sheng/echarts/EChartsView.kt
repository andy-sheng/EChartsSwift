// The chart as an android.view.View. Units of the chart are dp (pixels / display density) unless the app sets
// [EChartsView.pixelsPerUnit], so options mean the same thing as on the other platforms. Detaching from the window only
// pauses the chart; call [dispose] when the chart is over.
//
// In a list, a drag scrolls the list unless the chart uses it: for a map that roams, a dataZoom, a brush or another
// element that can be dragged. With `isEnabled = false` the chart does not react and the views behind it get all touches.

package io.github.andy_sheng.echarts

import android.app.Dialog
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.util.AttributeSet
import android.view.Choreographer
import android.view.MotionEvent
import android.view.PointerIcon
import android.view.ScaleGestureDetector
import android.view.View
import android.view.ViewConfiguration

class EChartsView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyleAttr: Int = 0,
    /** A registered name or a map */
    theme: Any? = null,
    /** `"EN"`, `"ZH"` or a name of [EChartsChart.registerLocale], or a map with the texts that differ from the English ones */
    locale: Any? = null,
) : View(context, attrs, defStyleAttr) {

    private var density = resources.displayMetrics.density.toDouble()

    val chart = EChartsChart(context, 0.0, 0.0, density, theme, locale)

    /** The pixels of the view for a unit of the chart. null is the density of the screen, so that a unit is a dp. A chart that
     * is made for a width of 700 units fits into a view of any width with `view.width / 700.0`; its texts and lines get
     * smaller or larger with it. */
    var pixelsPerUnit: Double? = null
        set(value) {
            field = value
            density = value ?: resources.displayMetrics.density.toDouble()
            sizeChart(width, height)
        }

    /** The pixels per unit of the picture. null is [pixelsPerUnit]. A view that is shown scaled can take more, to be
     * sharp, or less, to need less memory. */
    var devicePixelRatio: Double? = null
        set(value) {
            field = value
            setLayerType(if (value == null) LAYER_TYPE_HARDWARE else LAYER_TYPE_NONE, null)
            sizeChart(width, height)
        }

    private val onView = RectF()
    private val smooth = Paint(Paint.FILTER_BITMAP_FLAG)

    private var framesPosted = false
    private val frameCallback = Choreographer.FrameCallback {
        framesPosted = false
        if (chart.wantsFrames && isAttachedToWindow) {
            chart.frame()
            postFrame()
        }
    }

    private var keepsGesture = false
    private var lastTapTime = 0L
    private var lastTapX = 0.0
    private var lastTapY = 0.0
    private var clickCount = 1

    private val scaleDetector = ScaleGestureDetector(
        context,
        object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
            override fun onScale(detector: ScaleGestureDetector): Boolean {
                keepGesture(
                    chart.pinch(detector.focusX / density, detector.focusY / density, detector.scaleFactor.toDouble())
                )
                return true
            }
        }
    )

    init {
        // The GPU keeps the picture of the view, so a list can move a chart without painting it again. And what a chart
        // erases with a blend mode is only its own picture, and not what is behind the view.
        setLayerType(LAYER_TYPE_HARDWARE, null)
        chart.onFrame = { invalidate() }
        chart.onWantsFrames = { if (it) postFrame() }
        chart.onCursor = { cursor ->
            pointerIcon = PointerIcon.getSystemIcon(
                context, if (cursor == "pointer") PointerIcon.TYPE_HAND else PointerIcon.TYPE_ARROW
            )
        }
        chart.setHostRecognizesPinches(true)
        chart.place = {
            val place = IntArray(2)
            getLocationInWindow(place)
            doubleArrayOf(place[0] / density, place[1] / density)
        }
        chart.onSaveAsImage = { EChartsToolbox.save(it, context) }
        var dialog: Dialog? = null
        chart.onShowDataView = { dialog = EChartsToolbox.show(it, this) }
        chart.onHideDataView = {
            dialog?.dismiss()
            dialog = null
        }
    }

    /** The end of the chart. The view draws nothing afterwards. */
    fun dispose() {
        chart.dispose()
    }

    private fun postFrame() {
        if (framesPosted || !isAttachedToWindow || chart.isDisposed) return
        framesPosted = true
        Choreographer.getInstance().postFrameCallback(frameCallback)
    }

    // ------------------------------------------------------------------ View

    override fun onDraw(canvas: Canvas) {
        // On the main thread this only records what the GPU has to paint, which is much faster than to paint a bitmap.
        if (devicePixelRatio == null && canvas.isHardwareAccelerated) return chart.draw(canvas)
        val bitmap = chart.bitmap ?: return
        if (devicePixelRatio == null) {
            canvas.drawBitmap(bitmap, 0f, 0f, null)
        } else {
            onView.set(0f, 0f, width.toFloat(), height.toFloat())
            canvas.drawBitmap(bitmap, null, onView, smooth)
        }
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        sizeChart(w, h)
    }

    private fun sizeChart(w: Int, h: Int) {
        if (w > 0 && h > 0) chart.resize(w / density, h / density, devicePixelRatio ?: density)
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        chart.setVisible(true)
        if (chart.wantsFrames) postFrame()
    }

    override fun onDetachedFromWindow() {
        chart.setVisible(false)
        super.onDetachedFromWindow()
    }

    // ------------------------------------------------------------------ Accessibility

    /** The description that the option asks for with `aria: {enabled: true}`, unless the app has set one of its own. It is
     * made when somebody needs it, because each change of the data changes it. */
    override fun getContentDescription(): CharSequence? = super.getContentDescription() ?: ariaLabel()

    override fun isImportantForAccessibility(): Boolean =
        super.isImportantForAccessibility() ||
            importantForAccessibility == IMPORTANT_FOR_ACCESSIBILITY_AUTO && ariaLabel() != null

    override fun getAccessibilityClassName(): CharSequence = "android.widget.ImageView"

    /** (The constructor of [View] can ask before there is a chart.) */
    private fun ariaLabel(): String? = (chart as EChartsChart?)?.ariaLabel

    // ------------------------------------------------------------------ Touch

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (chart.isDisposed || !isEnabled) return false
        if (event.actionMasked == MotionEvent.ACTION_DOWN) keepsGesture = false
        scaleDetector.onTouchEvent(event)
        val which = if (event.buttonState and MotionEvent.BUTTON_SECONDARY != 0) 3 else 0
        val modifiers = modifiers(event)
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                clickCount = if (
                    event.eventTime - lastTapTime < 300 &&
                    Math.abs(event.x / density - lastTapX) < 24 && Math.abs(event.y / density - lastTapY) < 24
                ) clickCount + 1 else 1
                lastTapTime = event.eventTime
                lastTapX = event.x / density
                lastTapY = event.y / density
                val began = triples(event, event.actionIndex)
                keepGesture(chart.touch(TouchPhase.BEGAN, began, clickCount, which, modifiers))
            }
            MotionEvent.ACTION_POINTER_DOWN -> {
                chart.touch(TouchPhase.BEGAN, triples(event, event.actionIndex), clickCount, which, modifiers)
                // A pinch is recognized only after a distance at which a scroller would have taken the gesture.
                keepGesture(true)
            }
            MotionEvent.ACTION_MOVE ->
                keepGesture(chart.touch(TouchPhase.MOVED, triples(event), clickCount, which, modifiers))
            MotionEvent.ACTION_POINTER_UP, MotionEvent.ACTION_UP ->
                chart.touch(TouchPhase.ENDED, triples(event, event.actionIndex), clickCount, which, modifiers)
            MotionEvent.ACTION_CANCEL ->
                chart.touch(TouchPhase.CANCELLED, triples(event), clickCount, which, modifiers)
            else -> return super.onTouchEvent(event)
        }
        // The view always wants the rest of the gesture, because the tooltip follows the finger. A scroller around it can
        // take the gesture nevertheless, by itself, until the chart uses it.
        return true
    }

    private fun keepGesture(used: Boolean) {
        if (!used || keepsGesture) return
        keepsGesture = true
        parent?.requestDisallowInterceptTouchEvent(true)
    }

    /** `id, x, y` of the changed pointers: one of them, or all for a move. */
    private fun triples(event: MotionEvent, only: Int = -1): DoubleArray {
        val indexes = if (only >= 0) only..only else 0 until event.pointerCount
        val out = DoubleArray((indexes.last - indexes.first + 1) * 3)
        var at = 0
        for (i in indexes) {
            out[at] = event.getPointerId(i).toDouble()
            out[at + 1] = event.getX(i) / density
            out[at + 2] = event.getY(i) / density
            at += 3
        }
        return out
    }

    // ------------------------------------------------------------------ Mouse

    override fun onGenericMotionEvent(event: MotionEvent): Boolean {
        if (chart.isDisposed) return false
        val x = event.x / density
        val y = event.y / density
        when (event.actionMasked) {
            MotionEvent.ACTION_HOVER_MOVE -> {
                chart.mouseMove(x, y, which = 0, modifiers = modifiers(event))
                return true
            }
            MotionEvent.ACTION_HOVER_EXIT -> {
                chart.mouseExit(x, y, buttonHeld = false)
                return true
            }
            MotionEvent.ACTION_SCROLL -> {
                val configuration = ViewConfiguration.get(context)
                // AXIS_VSCROLL is positive when the wheel rolls away, the opposite of a web wheel event.
                // TODO: verify the sign on a device with a wheel; written from the documentation.
                val dx = -event.getAxisValue(MotionEvent.AXIS_HSCROLL) *
                    configuration.scaledHorizontalScrollFactor / density
                val dy = -event.getAxisValue(MotionEvent.AXIS_VSCROLL) *
                    configuration.scaledVerticalScrollFactor / density
                return chart.wheel(x, y, dx, dy, precise = false, modifiers = modifiers(event))
            }
        }
        return super.onGenericMotionEvent(event)
    }

    private fun modifiers(event: MotionEvent): Int {
        var out = 0
        if (event.metaState and android.view.KeyEvent.META_SHIFT_ON != 0) out = out or 1
        if (event.metaState and android.view.KeyEvent.META_CTRL_ON != 0) out = out or 2
        if (event.metaState and android.view.KeyEvent.META_ALT_ON != 0) out = out or 4
        return out
    }
}

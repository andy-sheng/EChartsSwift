// ECharts — the view of a chart of the Rust core, for UIKit and AppKit. Hand-written, not a translation.
//
// The view owns one `EChartsChart`, shows its images as the contents of its layer, drives frames with a
// display link only while the chart animates, and reads the input of its platform for the core
// (the reading mirrors `NativeInputAdapter` of EChartsApple, which does the same for the Swift core).

import Foundation

#if canImport(QuartzCore)
import EChartsApple
import QuartzCore

#if canImport(UIKit)
import UIKit
public typealias EChartsViewBase = UIView
#elseif canImport(AppKit)
import AppKit
public typealias EChartsViewBase = NSView
#endif

/// A chart in a view. Set an option and the chart draws, animates while something changes, and sleeps
/// when nothing does; the chart follows the size of the view. `dispose()` ends it explicitly, else
/// deinit does.
///
/// In a scroll view on iOS, a drag scrolls unless the chart uses it: for a map that roams, a dataZoom, a brush or another
/// element that can be dragged. A scroll view keeps a touch to itself for a moment, so a quick drag scrolls also there. Set
/// `delaysContentTouches = false` on it if the chart is to have every drag that it can use.
public final class EChartsView: EChartsViewBase {

    /// The chart. Its methods — `setOption`, `on`, `dispatchAction`, `convertToPixel`, … — are the API.
    public private(set) var chart: EChartsChart?

    /// The pixels per point of the picture. `nil` is the one of the screen. A view that is shown scaled can take more, to be
    /// sharp, or less, to need less memory.
    public var devicePixelRatio: Double? {
        didSet { sizeChart() }
    }

    private let clock = DisplayClock()

    /// The size and scale the chart was created or resized to.
    private var presented: (size: CGSize, scale: Double) = (.zero, 0)

    /// Small ids for the touches that are down, for the border.
    private var touchIds: [ObjectIdentifier: Double] = [:]
    private var nextTouchId: Double = 1

    /// Whether the chart uses the present gesture, so no scroll view around it may take it.
    private var keepsGesture = false

    public init(frame: CGRect, theme: Any? = nil, locale: Any? = nil) {
        super.init(frame: frame)
        let scale = defaultDPR()
        let chart = EChartsChart(
            width: Double(frame.width), height: Double(frame.height), scale: scale,
            theme: theme, locale: locale
        )
        presented = (frame.size, scale)
        self.chart = chart
        connect()
        setUp()
    }

    public required init?(coder: NSCoder) {
        super.init(coder: coder)
        self.chart = EChartsChart(width: 0, height: 0, scale: defaultDPR())
        connect()
        setUp()
    }

    private func connect() {
        chart?.onImage = { [weak self] image in self?.show(image) }
        chart?.onWantsFrames = { [weak self] wanted in self?.drive(wanted) }
        chart?.place = { [weak self] in self?.placeInWindow() ?? .zero }
        chart?.onSaveAsImage = { [weak self] file in
            guard let self else { return }
            EChartsToolbox.save(file, from: self)
        }
        var hide: (() -> Void)?
        chart?.onShowDataView = { [weak self] data in
            guard let self else { return }
            hide = EChartsToolbox.show(data, over: self)
        }
        chart?.onHideDataView = { _ in
            hide?()
            hide = nil
        }
    }

    deinit {
        clock.stop()
    }

    /// Destroys the chart. The view stays, empty.
    public func dispose() {
        clock.stop()
        chart?.dispose()
        chart = nil
    }

    // MARK: Frames

    private func drive(_ wanted: Bool) {
        if wanted {
            clock.start { [weak self] in self?.chart?.frame() }
        } else {
            clock.stop()
        }
    }

    private func show(_ image: CGImage) {
        #if canImport(UIKit)
        layer.contents = image
        #else
        layer?.contents = image
        #endif
    }

    private func sizeChart() {
        let size = bounds.size
        let scale = devicePixelRatio ?? screenScale()
        guard size.width > 0, size.height > 0, (size, scale) != presented else { return }
        presented = (size, scale)
        chart?.resize(width: Double(size.width), height: Double(size.height), scale: scale)
    }

    private func placeInWindow() -> CGPoint {
        #if canImport(UIKit)
        return convert(CGPoint.zero, to: nil)
        #else
        guard let window else { return .zero }
        // (The coordinates of a window begin at the bottom.)
        let corner = convert(CGPoint.zero, to: nil)
        return CGPoint(x: corner.x, y: window.frame.height - corner.y)
        #endif
    }

    private func screenScale() -> Double {
        #if canImport(UIKit)
        return Double(window?.screen.scale ?? UIScreen.main.scale)
        #else
        return Double(window?.backingScaleFactor ?? NSScreen.main?.backingScaleFactor ?? 2)
        #endif
    }

    // MARK: Accessibility

    // The description that the option asks for with `"aria": ["enabled": true]`, unless the app has set one of its own.
    // It is read when somebody needs it, because each change of the data changes it.

    #if canImport(UIKit)

    public override var accessibilityLabel: String? {
        get { return super.accessibilityLabel ?? chart?.ariaLabel }
        set { super.accessibilityLabel = newValue }
    }

    public override var isAccessibilityElement: Bool {
        get { return super.isAccessibilityElement || accessibilityLabel != nil }
        set { super.isAccessibilityElement = newValue }
    }

    #else

    public override func accessibilityLabel() -> String? {
        return super.accessibilityLabel() ?? chart?.ariaLabel
    }

    public override func isAccessibilityElement() -> Bool {
        return super.isAccessibilityElement() || accessibilityLabel() != nil
    }

    #endif

    // MARK: The view

    #if canImport(UIKit)

    private func setUp() {
        isMultipleTouchEnabled = true
        accessibilityTraits = .image
        layer.contentsGravity = .resize
        addGestureRecognizer(UIPinchGestureRecognizer(target: self, action: #selector(pinchChanged(_:))))
        addGestureRecognizer(UIHoverGestureRecognizer(target: self, action: #selector(hoverChanged(_:))))
        let scroll = UIPanGestureRecognizer(target: self, action: #selector(scrollChanged(_:)))
        scroll.allowedScrollTypesMask = .all
        scroll.delegate = self
        addGestureRecognizer(scroll)
    }

    public override func layoutSubviews() {
        super.layoutSubviews()
        sizeChart()
    }

    public override func didMoveToWindow() {
        super.didMoveToWindow()
        chart?.setVisible(window != nil)
        if window != nil { sizeChart() }
    }

    // MARK: UIKit input — the reading of NativeInputAdapter, pointed at the core

    public override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) { forward(.began, touches, event) }
    public override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) { forward(.moved, touches, event) }
    public override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) { forward(.ended, touches, event) }
    public override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        forward(.cancelled, touches, event)
    }

    private func forward(_ phase: EChartsChart.TouchPhase, _ touches: Set<UITouch>, _ event: UIEvent?) {
        let ending = phase == .ended || phase == .cancelled
        // A Set has no stable order, and the first touch decides where the pointer is.
        let changed = touches
            .map { touch -> (id: Double, x: Double, y: Double) in
                let key = ObjectIdentifier(touch)
                let id = touchIds[key] ?? {
                    let id = nextTouchId
                    nextTouchId += 1
                    touchIds[key] = id
                    return id
                }()
                if ending { touchIds[key] = nil }
                let p = touch.location(in: self)
                return (id: id, x: Double(p.x), y: Double(p.y))
            }
            .sorted { ($0.x, $0.y) < ($1.x, $1.y) }
        let clickCount = touches.map { UInt32($0.tapCount) }.max() ?? 1
        let flags = event?.modifierFlags ?? []
        var modifiers: EChartsChart.Modifiers = []
        if flags.contains(.shift) { modifiers.insert(.shift) }
        if flags.contains(.control) { modifiers.insert(.ctrl) }
        if flags.contains(.alternate) { modifiers.insert(.alt) }
        let secondary = event?.buttonMask.contains(.secondary) ?? false
        let used = chart?.touch(
            phase, touches: changed, clickCount: clickCount, which: secondary ? 3 : 1, modifiers: modifiers
        )
        keepsGesture = used == true && !touchIds.isEmpty
    }

    @objc private func pinchChanged(_ g: UIPinchGestureRecognizer) {
        // `.ended` and `.cancelled` repeat the last state; they are not a further step.
        guard g.state == .began || g.state == .changed else { return }
        let c = g.location(in: self)
        chart?.pinch(x: Double(c.x), y: Double(c.y), scale: Double(g.scale))
        g.scale = 1   // `scale` accumulates until it is reset
    }

    /// The pointer of a trackpad or a mouse, or a hovering Pencil.
    @objc private func hoverChanged(_ g: UIHoverGestureRecognizer) {
        let p = g.location(in: self)
        switch g.state {
        case .began, .changed: chart?.mouseMoved(x: Double(p.x), y: Double(p.y))
        case .ended, .cancelled: chart?.mouseExited(x: Double(p.x), y: Double(p.y))
        default: break
        }
    }

    @objc private func scrollChanged(_ g: UIPanGestureRecognizer) {
        guard g.state == .began || g.state == .changed else { return }
        _ = scroll(g)
    }

    /// Deliver what was scrolled since the last call. Returns whether the chart used it.
    private func scroll(_ g: UIPanGestureRecognizer) -> Bool {
        let distance = g.translation(in: self)
        g.setTranslation(.zero, in: self)   // `translation` accumulates until it is reset
        let p = g.location(in: self)
        return chart?.wheel(
            x: Double(p.x), y: Double(p.y), dx: Double(distance.x), dy: Double(distance.y), precise: true
        ) ?? false
    }

    #elseif canImport(AppKit)

    private func setUp() {
        wantsLayer = true
        setAccessibilityRole(.image)
        layer?.contentsGravity = .resize
        addGestureRecognizer(NSMagnificationGestureRecognizer(target: self, action: #selector(magnify(_:))))
        let tracking = NSTrackingArea(
            rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeInKeyWindow, .inVisibleRect],
            owner: self, userInfo: nil
        )
        addTrackingArea(tracking)
    }

    public override var isFlipped: Bool { true }

    public override func layout() {
        super.layout()
        sizeChart()
    }

    public override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        chart?.setVisible(window != nil)
        if window != nil { sizeChart() }
    }

    /// The window is on another screen.
    public override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        sizeChart()
    }

    // MARK: AppKit input — the reading of NativeInputAdapter, pointed at the core

    public override func mouseMoved(with event: NSEvent) { chart?.mouseMoved(point(event), which: 0, event) }
    public override func mouseExited(with event: NSEvent) {
        let p = point(event)
        chart?.mouseExited(x: p.x, y: p.y, buttonHeld: NSEvent.pressedMouseButtons != 0)
    }

    public override func mouseDown(with event: NSEvent) { chart?.mouseDown(point(event), which: 1, event) }
    public override func mouseDragged(with event: NSEvent) { chart?.mouseMoved(point(event), which: 1, event) }
    public override func mouseUp(with event: NSEvent) { chart?.mouseUp(point(event), which: 1, event) }

    public override func rightMouseDown(with event: NSEvent) {
        // When a listener prevented the default action, no context menu.
        if chart?.mouseDown(point(event), which: 3, event) != true {
            super.rightMouseDown(with: event)
        }
    }
    public override func rightMouseDragged(with event: NSEvent) { chart?.mouseMoved(point(event), which: 3, event) }
    public override func rightMouseUp(with event: NSEvent) { chart?.mouseUp(point(event), which: 3, event) }

    public override func otherMouseDown(with event: NSEvent) {
        chart?.mouseDown(point(event), which: otherButton(event), event)
    }
    public override func otherMouseDragged(with event: NSEvent) {
        chart?.mouseMoved(point(event), which: otherButton(event), event)
    }
    public override func otherMouseUp(with event: NSEvent) {
        chart?.mouseUp(point(event), which: otherButton(event), event)
    }

    /// When the chart does not use the scroll, the enclosing scroll view gets it.
    public override func scrollWheel(with event: NSEvent) {
        let p = point(event)
        let used = chart?.wheel(
            x: p.x, y: p.y, dx: Double(event.scrollingDeltaX), dy: Double(event.scrollingDeltaY),
            precise: event.hasPreciseScrollingDeltas, modifiers: EChartsChart.Modifiers(event)
        )
        if used != true {
            super.scrollWheel(with: event)
        }
    }

    @objc private func magnify(_ g: NSMagnificationGestureRecognizer) {
        guard g.state == .began || g.state == .changed else { return }
        let c = g.location(in: self)
        chart?.pinch(x: Double(c.x), y: Double(c.y), scale: 1 + Double(g.magnification))
        g.magnification = 0   // `magnification` accumulates until it is reset
    }

    /// AppKit numbers the buttons 0 left, 1 right, 2 middle; DOM `which` is 1 left, 2 middle, 3 right.
    private func otherButton(_ event: NSEvent) -> UInt32 {
        return event.buttonNumber == 2 ? 2 : UInt32(max(0, event.buttonNumber + 1))
    }

    private func point(_ event: NSEvent) -> (x: Double, y: Double) {
        let p = convert(event.locationInWindow, from: nil)
        return (Double(p.x), Double(p.y))
    }

    #endif
}

#if canImport(UIKit)

/// The delegate of the scroll recognizer.
extension EChartsView: UIGestureRecognizerDelegate {

    /// Fingers that pan are touches of the chart.
    public func gestureRecognizer(_ g: UIGestureRecognizer, shouldReceive event: UIEvent) -> Bool {
        return event.type == .scroll
    }

    /// UIKit asks this for the recognizers of the views around this one too, like the one of a scroll view.
    public override func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
        guard g.view === self else { return !keepsGesture }
        // A recognizer cannot hand single events on to an enclosing scroll view, as `scrollWheel` can on macOS. So the first
        // step decides who gets the whole scroll.
        guard let g = g as? UIPanGestureRecognizer else { return true }
        return scroll(g)
    }
}

#elseif canImport(AppKit)

private extension EChartsChart {
    func mouseMoved(_ p: (x: Double, y: Double), which: UInt32, _ event: NSEvent) {
        mouseMoved(x: p.x, y: p.y, which: which, modifiers: Modifiers(event))
    }
    @discardableResult
    func mouseDown(_ p: (x: Double, y: Double), which: UInt32, _ event: NSEvent) -> Bool {
        return mouseDown(x: p.x, y: p.y, which: which, modifiers: Modifiers(event))
    }
    func mouseUp(_ p: (x: Double, y: Double), which: UInt32, _ event: NSEvent) {
        // `clickCount` raises an exception for other events.
        let clicks = event.type == .leftMouseUp ? UInt32(max(1, event.clickCount)) : 1
        mouseUp(x: p.x, y: p.y, which: which, modifiers: Modifiers(event), clickCount: clicks)
    }
}

private extension EChartsChart.Modifiers {
    init(_ event: NSEvent) {
        self = []
        if event.modifierFlags.contains(.shift) { insert(.shift) }
        if event.modifierFlags.contains(.control) { insert(.ctrl) }
        if event.modifierFlags.contains(.option) { insert(.alt) }
    }
}

#endif

#endif

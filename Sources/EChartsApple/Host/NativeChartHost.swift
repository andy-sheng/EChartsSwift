// EChartsApple — the Apple container for echarts.init / zrender.init. Hand-written, not a translation.
//
// `NativeChartHost` takes the place of the DOM element: it has the size and the scale of the surface,
// shows the layer of the painter, turns UIKit / AppKit input into zrender events (`NativeInputAdapter`)
// and supplies the frames (`AnimationLoop`). It works with every `LayerHostedPainter`.

import Foundation

#if canImport(QuartzCore)
import RenderCore
import ZRenderKit

public enum NativeChartHostError: Error {
    case requiresLayerHostedPainter
    case alreadyAttached
}

#if canImport(UIKit)
import UIKit
public typealias NativeChartHostView = UIView
#elseif canImport(AppKit)
import AppKit
public typealias NativeChartHostView = NSView
#endif

/// The view a chart is shown in: ``echarts.`init`(host, theme, opts)``.
///
/// As with a DOM container, the chart does not follow the size of the view by itself: call
/// `chart.resize()` after layout. It does follow the scale of the screen the view is on, unless
/// `opts.devicePixelRatio` asked for another one.
///
/// The view takes frames only while something changes, and none while it is out of its window. A hidden view gets
/// them, as in a browser: the app may wait for `finished` to show it. The view does not retain the `ZRender`,
/// which retains it as its `dom`; `dispose()` of the chart releases both.
public class NativeChartHost: NativeChartHostView, ZRenderHost {

    /// The source of the events of the attached `ZRender`.
    public let proxy: HostHandlerProxy

    private weak var attached: ZRender?

    private(set) var input: NativeInputAdapter!

    private(set) var frames: AnimationLoop?

    /// Whether the painter gets the scale of the screen when that changes.
    var followsScreenScale = false

    private var wasInWindow = false

    public var handlerProxy: HandlerProxyInterface? { proxy }
    public var width: Double { Double(bounds.width) }
    public var height: Double { Double(bounds.height) }
    public var devicePixelRatio: Double {
        #if canImport(UIKit)
        return Double(window?.screen.scale ?? UIScreen.main.scale)
        #else
        return Double(window?.backingScaleFactor ?? NSScreen.main?.backingScaleFactor ?? 2)
        #endif
    }

    public override convenience init(frame: CGRect) {
        self.init(frame: frame, proxy: HostHandlerProxy())
    }

    init(frame: CGRect, proxy: HostHandlerProxy) {
        self.proxy = proxy
        super.init(frame: frame)
        // Before a chart is laid out for the first time: the layout measures its texts.
        installNativePlatformAPI()
        #if canImport(AppKit) && !canImport(UIKit)
        wantsLayer = true
        #endif
        #if canImport(AppKit) && !canImport(UIKit)
        proxy.onCursorChange = { NSCursor.show(css: $0) }
        #endif
        input = NativeInputAdapter(view: self, proxy: proxy)
        input.pointer.coalescesMoves = true
        input.pointer.onInput = { [weak self] in self?.attached?.wakeUp() }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("Use init(frame:)") }

    deinit { frames?.stop() }

    // MARK: ZRenderHost

    public func attach(_ zr: ZRender) throws {
        guard attached == nil || attached?.isDisposed == true else { throw NativeChartHostError.alreadyAttached }
        guard let painter = zr.painter as? LayerHostedPainter else {
            throw NativeChartHostError.requiresLayerHostedPainter
        }
        mount(zr, painter)
    }

    func mount(_ zr: ZRender, _ painter: LayerHostedPainter) {
        attached = zr
        painter.rootLayer.anchorPoint = .zero
        painter.rootLayer.frame = CGRect(x: 0, y: 0, width: painter.getWidth(), height: painter.getHeight())
        #if canImport(UIKit)
        layer.addSublayer(painter.rootLayer)
        #else
        layer?.addSublayer(painter.rootLayer)
        #endif
        followsScreenScale = Double(painter.rootLayer.contentsScale) == devicePixelRatio

        frames = AnimationLoop(animation: zr.animation, beforeStep: { [weak self] in
            // Before the animation advances: an animator started by a `mousemove` listener then paints in
            // this frame.
            self?.input.pointer.flushPendingMove()
        })
        updateSuspension()
        frames?.start()
    }

    public func detach(_ zr: ZRender) {
        guard attached === zr else { return }
        frames?.stop()
        frames = nil
        (zr.painter as? LayerHostedPainter)?.rootLayer.removeFromSuperlayer()
        attached = nil
    }

    // MARK: Window and screen

    /// A view that is taken out of its window, for example under a pushed view controller, needs no frames.
    /// One that was never in a window may be used to draw snapshots.
    private func updateSuspension() {
        if window != nil { wasInWindow = true }
        frames?.isSuspended = wasInWindow && window == nil
    }

    /// The geometry of a scene is in points, so another scale only needs another surface.
    private func updateScale() {
        guard followsScreenScale, window != nil, let zr = attached, !zr.isDisposed,
              let painter = zr.painter as? LayerHostedPainter else { return }
        let scale = devicePixelRatio
        if Double(painter.rootLayer.contentsScale) == scale { return }
        var opt = ZRenderResizeOpt()
        opt.width = painter.getWidth()
        opt.height = painter.getHeight()
        opt.devicePixelRatio = scale
        zr.resize(opt)
        zr.refresh()
    }

    #if canImport(UIKit)
    public override func didMoveToWindow() {
        super.didMoveToWindow()
        updateSuspension()
        updateScale()
    }

    public override func traitCollectionDidChange(_ previous: UITraitCollection?) {
        super.traitCollectionDidChange(previous)
        if previous?.displayScale != traitCollection.displayScale { updateScale() }
    }
    #else
    public override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        updateSuspension()
        updateScale()
    }

    public override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        updateScale()
    }
    #endif

    // MARK: Input

    #if canImport(UIKit)
    public override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        input.touchesBegan(touches, with: event)
    }

    public override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        input.touchesMoved(touches, with: event)
    }

    public override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        input.touchesEnded(touches, with: event)
    }

    public override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        input.touchesCancelled(touches, with: event)
    }
    #else
    /// Hover needs a tracking area: without one AppKit only reports movement while a button is held.
    /// `.inVisibleRect` keeps it sized to the view.
    private var hoverArea: NSTrackingArea?

    /// Top-left origin and y down, like zrender and the painter's root layer.
    public override var isFlipped: Bool { true }

    public override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if hoverArea != nil { return }
        let area = NSTrackingArea(
            rect: .zero,
            options: [.activeInActiveApp, .mouseMoved, .mouseEnteredAndExited, .inVisibleRect],
            owner: self, userInfo: nil
        )
        addTrackingArea(area)
        hoverArea = area
    }

    public override func mouseMoved(with event: NSEvent) { input.mouseMoved(with: event) }
    public override func mouseExited(with event: NSEvent) { input.mouseExited(with: event) }

    public override func mouseDown(with event: NSEvent) { input.mouseDown(with: event) }
    public override func mouseDragged(with event: NSEvent) { input.mouseDragged(with: event) }
    public override func mouseUp(with event: NSEvent) { input.mouseUp(with: event) }

    public override func rightMouseDown(with event: NSEvent) {
        let prevented = input.rightMouseDown(with: event)
        // `super` opens the view's `menu`, if it has one.
        if !prevented && menu != nil { super.rightMouseDown(with: event) }
    }
    public override func rightMouseDragged(with event: NSEvent) { input.rightMouseDragged(with: event) }
    public override func rightMouseUp(with event: NSEvent) { input.rightMouseUp(with: event) }

    public override func otherMouseDown(with event: NSEvent) { input.otherMouseDown(with: event) }
    public override func otherMouseDragged(with event: NSEvent) { input.otherMouseDragged(with: event) }
    public override func otherMouseUp(with event: NSEvent) { input.otherMouseUp(with: event) }

    public override func scrollWheel(with event: NSEvent) {
        // An enclosing scroll view scrolls when the chart does not use it.
        if !input.scrollWheel(with: event) { super.scrollWheel(with: event) }
    }
    #endif
}

#if canImport(AppKit) && !canImport(UIKit)
extension NSCursor {
    /// Set the cursor for a CSS cursor name.
    static func show(css style: String) {
        let cursor: NSCursor
        switch style {
        case "pointer": cursor = .pointingHand
        case "crosshair": cursor = .crosshair
        case "text": cursor = .iBeam
        case "move", "grab": cursor = .openHand
        case "grabbing": cursor = .closedHand
        case "ew-resize", "e-resize", "w-resize", "col-resize": cursor = .resizeLeftRight
        case "ns-resize", "n-resize", "s-resize", "row-resize": cursor = .resizeUpDown
        case "not-allowed": cursor = .operationNotAllowed
        default: cursor = .arrow
        }
        cursor.set()
    }
}
#endif

#endif

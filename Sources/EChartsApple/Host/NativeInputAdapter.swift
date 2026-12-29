// EChartsApple — reads UIKit / AppKit events for `PointerInput`. Hand-written, not a translation.

import Foundation

#if canImport(QuartzCore)
import RenderCore
import ZRenderKit

#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

/// Feeds the input of one view to one `HostHandlerProxy`.
///
/// `NativeChartHost` owns one and calls it from its responder methods. A view that cannot be one creates
/// its own and forwards the same methods.
public final class NativeInputAdapter: NSObject {

    /// The events of the view, in the order that zrender expects.
    public let pointer: PointerInput

    /// The view whose bounds are the zrender surface. Weak: the view owns the adapter.
    public private(set) weak var view: NativeChartHostView?

    private init(proxy: HostHandlerProxy, attachedTo view: NativeChartHostView) {
        self.view = view
        pointer = PointerInput(proxy: proxy, surfaceSize: { [weak view] in
            view.map { (Double($0.bounds.width), Double($0.bounds.height)) }
        })
    }

    private typealias Sample = PointerInput.Sample
    private typealias Button = PointerInput.Button
}

#if canImport(UIKit)

// MARK: - UIKit

extension NativeInputAdapter {

    /// Connects `view` to `proxy`: enables multi-touch and installs the recognizers for pinches and, on an
    /// iPad with a trackpad or a mouse, for pointer movement and scrolling. The view has to forward its
    /// `touches...` methods.
    public convenience init(view: UIView, proxy: HostHandlerProxy) {
        self.init(proxy: proxy, attachedTo: view)
        view.isMultipleTouchEnabled = true
        view.addGestureRecognizer(
            UIPinchGestureRecognizer(target: self, action: #selector(pinchChanged(_:)))
        )
        view.addGestureRecognizer(
            UIHoverGestureRecognizer(target: self, action: #selector(hoverChanged(_:)))
        )
        let scroll = UIPanGestureRecognizer(target: self, action: #selector(scrollChanged(_:)))
        scroll.allowedScrollTypesMask = .all
        scroll.delegate = self
        view.addGestureRecognizer(scroll)
    }

    public func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) { forward(.began, touches, event) }
    public func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) { forward(.moved, touches, event) }
    public func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) { forward(.ended, touches, event) }
    public func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        forward(.cancelled, touches, event)
    }

    private func forward(_ phase: PointerInput.TouchPhase, _ touches: Set<UITouch>, _ event: UIEvent?) {
        guard let view = view else { return }
        // A Set has no stable order, and the first touch decides where the pointer is.
        let changed = touches
            .map { touch -> PointerInput.TouchSample in
                let p = touch.location(in: view)
                return PointerInput.TouchSample(id: ObjectIdentifier(touch).hashValue, x: Double(p.x), y: Double(p.y))
            }
            .sorted { ($0.x, $0.y) < ($1.x, $1.y) }
        var s = Sample(x: 0, y: 0)
        s.clickCount = touches.map { $0.tapCount }.max() ?? 1
        let flags = event?.modifierFlags ?? []
        s.shift = flags.contains(.shift)
        s.ctrl = flags.contains(.control)
        s.alt = flags.contains(.alternate)
        let secondary = event?.buttonMask.contains(.secondary) ?? false
        pointer.touches(phase, changed, s, which: secondary ? Button.right : Button.left)
    }

    @objc func pinchChanged(_ g: UIPinchGestureRecognizer) {
        // `.ended` and `.cancelled` repeat the last state; they are not a further step.
        guard g.state == .began || g.state == .changed, let view = view else { return }
        let c = g.location(in: view)
        pointer.pinched(Sample(x: Double(c.x), y: Double(c.y)), scale: Double(g.scale))
        g.scale = 1   // `scale` accumulates until it is reset
    }

    /// The pointer of a trackpad or a mouse, or a hovering Pencil. UIKit pauses this recognizer while a
    /// button is pressed; the press arrives as a touch.
    @objc func hoverChanged(_ g: UIHoverGestureRecognizer) {
        guard let view = view else { return }
        switch g.state {
        case .began, .changed: pointer.moved(sample(g, in: view), which: Button.none)
        case .ended, .cancelled: pointer.exited(sample(g, in: view), buttonHeld: false)
        default: break
        }
    }

    @objc func scrollChanged(_ g: UIPanGestureRecognizer) {
        guard g.state == .began || g.state == .changed else { return }
        _ = scroll(g)
    }

    /// Deliver what was scrolled since the last call. Returns whether the chart used it.
    private func scroll(_ g: UIPanGestureRecognizer) -> Bool {
        guard let view = view else { return false }
        let distance = g.translation(in: view)
        g.setTranslation(.zero, in: view)   // `translation` accumulates until it is reset
        return pointer.wheel(sample(g, in: view), dx: Double(distance.x), dy: Double(distance.y), precise: true)
    }

    private func sample(_ g: UIGestureRecognizer, in view: UIView) -> Sample {
        let p = g.location(in: view)
        var s = Sample(x: Double(p.x), y: Double(p.y))
        s.shift = g.modifierFlags.contains(.shift)
        s.ctrl = g.modifierFlags.contains(.control)
        s.alt = g.modifierFlags.contains(.alternate)
        return s
    }
}

/// The delegate of the scroll recognizer.
extension NativeInputAdapter: UIGestureRecognizerDelegate {

    /// Fingers that pan are touches of the chart.
    public func gestureRecognizer(_ g: UIGestureRecognizer, shouldReceive event: UIEvent) -> Bool {
        return event.type == .scroll
    }

    /// A recognizer cannot hand single events on to an enclosing scroll view, as `scrollWheel` can on
    /// macOS. So the first step decides who gets the whole scroll.
    public func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
        guard let g = g as? UIPanGestureRecognizer else { return true }
        return scroll(g)
    }
}

#elseif canImport(AppKit)

// MARK: - AppKit

extension NativeInputAdapter {

    /// Connects `view` to `proxy` and installs the magnification recognizer. The view has to forward its
    /// mouse and scroll events and own a tracking area with `.mouseMoved` and `.mouseEnteredAndExited`.
    public convenience init(view: NSView, proxy: HostHandlerProxy) {
        self.init(proxy: proxy, attachedTo: view)
        view.addGestureRecognizer(
            NSMagnificationGestureRecognizer(target: self, action: #selector(magnificationChanged(_:)))
        )
    }

    public func mouseMoved(with event: NSEvent) { pointer.moved(sample(event), which: Button.none) }
    public func mouseExited(with event: NSEvent) {
        pointer.exited(sample(event), buttonHeld: NSEvent.pressedMouseButtons != 0)
    }

    public func mouseDown(with event: NSEvent) { pointer.pressed(sample(event), which: Button.left) }
    public func mouseDragged(with event: NSEvent) { pointer.moved(sample(event), which: Button.left) }
    public func mouseUp(with event: NSEvent) { pointer.released(sample(event), which: Button.left) }

    /// Returns whether a `contextmenu` listener prevented the default action, a context menu of the view.
    @discardableResult
    public func rightMouseDown(with event: NSEvent) -> Bool { pointer.pressed(sample(event), which: Button.right) }
    public func rightMouseDragged(with event: NSEvent) { pointer.moved(sample(event), which: Button.right) }
    public func rightMouseUp(with event: NSEvent) { pointer.released(sample(event), which: Button.right) }

    public func otherMouseDown(with event: NSEvent) { pointer.pressed(sample(event), which: otherButton(event)) }
    public func otherMouseDragged(with event: NSEvent) { pointer.moved(sample(event), which: otherButton(event)) }
    public func otherMouseUp(with event: NSEvent) { pointer.released(sample(event), which: otherButton(event)) }

    /// Returns whether the chart used the scroll. When it did not, pass the event to `super` so that an
    /// enclosing scroll view scrolls.
    public func scrollWheel(with event: NSEvent) -> Bool {
        return pointer.wheel(
            sample(event),
            dx: Double(event.scrollingDeltaX), dy: Double(event.scrollingDeltaY),
            precise: event.hasPreciseScrollingDeltas
        )
    }

    @objc func magnificationChanged(_ g: NSMagnificationGestureRecognizer) {
        guard g.state == .began || g.state == .changed, let view = view else { return }
        let c = surfacePoint(g.location(in: view), in: view)
        pointer.pinched(Sample(x: Double(c.x), y: Double(c.y)), scale: 1 + Double(g.magnification))
        g.magnification = 0   // `magnification` accumulates until it is reset
    }

    /// AppKit numbers the buttons 0 left, 1 right, 2 middle; DOM `which` is 1 left, 2 middle, 3 right.
    /// Further buttons (back, forward) have the same `button` in both and `which` one above.
    private func otherButton(_ event: NSEvent) -> Double {
        return event.buttonNumber == 2 ? Button.middle : Double(event.buttonNumber + 1)
    }

    private func sample(_ event: NSEvent) -> Sample {
        var s = Sample(x: 0, y: 0)
        if let view = view {
            let p = surfacePoint(view.convert(event.locationInWindow, from: nil), in: view)
            s.x = Double(p.x)
            s.y = Double(p.y)
        }
        s.shift = event.modifierFlags.contains(.shift)
        s.ctrl = event.modifierFlags.contains(.control)
        s.alt = event.modifierFlags.contains(.option)
        switch event.type {
        // `clickCount` raises an exception for other events.
        case .leftMouseDown, .leftMouseUp: s.clickCount = event.clickCount
        default: break
        }
        return s
    }

    /// A point of the view in the coordinates of the surface, which has its origin at the top left.
    private func surfacePoint(_ p: CGPoint, in view: NSView) -> CGPoint {
        let bounds = view.bounds
        return CGPoint(x: p.x - bounds.minX, y: view.isFlipped ? p.y - bounds.minY : bounds.maxY - p.y)
    }
}

#endif

#endif

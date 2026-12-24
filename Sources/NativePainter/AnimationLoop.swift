// NativePainter — host frame-clock driver. NOT a translation.
//
// zrender's `Animation` expects the *host* to supply the per-frame tick that the browser
// provides via `requestAnimationFrame` (see Animation.swift `_startLoop`). This file is that platform
// glue: a small driver that calls `Animation.step()` on a real frame clock and lets the resulting
// `stage.update` flow drive a `CALayerPainter` refresh (`Animation.step -> stage.update ->
// ZRender._flush -> _refresh -> painter.refresh`).
//
// Like a browser, which only calls back when a frame was requested, the clock runs only while the
// animation asks for frames: a ZRender stops its loop after some frames without a change, and starts it
// again with the next `refresh()` or `wakeUp()`. A chart that shows nothing new costs no CPU time.
//
// Clock source:
//   - iOS / tvOS:  CADisplayLink (vsync-aligned).
//   - macOS:       a main-run-loop Timer fallback (~60 Hz). (A CVDisplayLink could be used
//                  for vsync alignment, but it fires on a background thread and would need a
//                  hop back to the main thread; the Timer keeps this minimal and main-bound.)

import Foundation

#if canImport(QuartzCore)
import QuartzCore   // CACurrentMediaTime / CADisplayLink
#endif

import ZRenderKit

#if (os(iOS) || os(tvOS) || os(macOS)) && canImport(QuartzCore)

public final class AnimationLoop {

    /// Called once per frame on the main thread.
    private let onFrame: () -> Void

    /// The animation that decides whether frames are needed. `nil`: every frame between `start()` and
    /// `stop()`.
    private let animation: Animation?

    private var started = false

    /// Hold the clock while nobody can see the frames. Animations do not wait: like those of a browser
    /// tab in the background, they are where they would have been when the frames continue.
    public var isSuspended = false {
        didSet {
            updateClock()
            if isSuspended && !oldValue { applyPendingChanges() }
        }
    }

    #if os(iOS) || os(tvOS)
    private var displayLink: CADisplayLink?
    #elseif os(macOS)
    private var timer: Timer?
    #endif

    /// Drive an arbitrary per-frame callback.
    public init(_ onFrame: @escaping () -> Void) {
        self.animation = nil
        self.onFrame = onFrame
    }

    /// Drive a zrender `Animation`, only while its loop is running. Uses `animation.onStartLoop`.
    ///
    /// `beforeStep` is called on each frame before the animation advances. An input that waits for it
    /// has to start the loop, see `ZRender.wakeUp()`.
    public init(animation: Animation, beforeStep: (() -> Void)? = nil) {
        self.animation = animation
        self.onFrame = {
            beforeStep?()
            animation.step()
        }
        animation.onStartLoop = { [weak self] in self?.updateClock() }
        animation.isClockAvailable = { [weak self] in self.map { $0.started && !$0.isSuspended } ?? false }
    }

    /// The host monotonic clock, in milliseconds (matches `getTime()`'s unit in Animation.swift).
    public static func getTime() -> Double {
        return CACurrentMediaTime() * 1000
    }

    /// Begin driving frames. Idempotent.
    public func start() {
        started = true
        updateClock()
    }

    /// Stop driving frames and release the clock. Idempotent.
    public func stop() {
        let wasStarted = started
        started = false
        updateClock()
        if wasStarted { applyPendingChanges() }
    }

    /// Something may wait for the next frame, such as the states of a chart that were changed just now. An image
    /// of the scene can be asked for before the clock runs again, if it ever does.
    private func applyPendingChanges() {
        if let animation = animation, animation.isRunning {
            animation.trigger("frame", 0.0)
        }
    }

    /// Whether the clock is ticking.
    public private(set) var isTicking = false

    private func updateClock() {
        let needed = started && !isSuspended && (animation?.isRunning ?? true)
        if needed == isTicking { return }
        isTicking = needed

        #if os(iOS) || os(tvOS)
        displayLink?.invalidate()
        displayLink = nil
        if needed {
            let proxy = _DisplayLinkProxy { [weak self] in self?.tick() }
            let link = CADisplayLink(target: proxy, selector: #selector(_DisplayLinkProxy.onFrame(_:)))
            link.add(to: .main, forMode: .common)
            displayLink = link
        }
        #elseif os(macOS)
        timer?.invalidate()
        timer = nil
        if needed {
            // Timer fallback (~60 Hz) on the main run loop.
            let timer = Timer(timeInterval: 1.0 / 60.0, repeats: true) { [weak self] _ in
                self?.tick()
            }
            RunLoop.main.add(timer, forMode: .common)
            self.timer = timer
        }
        #endif
    }

    private func tick() {
        if !isTicking { return }
        onFrame()
        updateClock()
    }

    deinit {
        started = false
        updateClock()
    }
}

#if os(iOS) || os(tvOS)
/// CADisplayLink retains its target and needs an `@objc` selector; this thin proxy keeps
/// `AnimationLoop` free of `NSObject` and breaks the retain cycle (the proxy weakly calls back).
private final class _DisplayLinkProxy: NSObject {
    private let callback: () -> Void
    init(_ callback: @escaping () -> Void) {
        self.callback = callback
    }
    @objc func onFrame(_ link: CADisplayLink) {
        callback()
    }
}
#endif

#endif

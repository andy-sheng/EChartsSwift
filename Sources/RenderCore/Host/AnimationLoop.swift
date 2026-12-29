// RenderCore — drives the animation of a chart. Hand-written, not a translation.
//
// zrender's `Animation` expects the *host* to supply the per-frame tick that the browser
// provides via `requestAnimationFrame` (see Animation.swift `_startLoop`). This file is that platform
// glue: a small driver that calls `Animation.step()` on a real frame clock and lets the resulting
// `stage.update` flow drive the painter (`Animation.step -> stage.update ->
// ZRender._flush -> _refresh -> painter.refresh`).
//
// Like a browser, which only calls back when a frame was requested, the clock runs only while the
// animation asks for frames: a ZRender stops its loop after some frames without a change, and starts it
// again with the next `refresh()` or `wakeUp()`. A chart that shows nothing new costs no CPU time.

import Foundation
import ZRenderKit

/// The source of the frames of a platform: `CADisplayLink`, `Choreographer`, a timer.
public protocol FrameClock: AnyObject {
    /// Call `onFrame` for each frame, on the thread of the chart, until `stop()`.
    func start(_ onFrame: @escaping () -> Void)
    func stop()
}

public final class AnimationLoop {

    private let clock: FrameClock

    /// Called once per frame on the thread of the chart.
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

    /// Drive an arbitrary per-frame callback.
    public init(clock: FrameClock, _ onFrame: @escaping () -> Void) {
        self.clock = clock
        self.animation = nil
        self.onFrame = onFrame
    }

    /// Drive a zrender `Animation`, only while its loop is running. Uses `animation.onStartLoop`.
    ///
    /// `beforeStep` is called on each frame before the animation advances. An input that waits for it
    /// has to start the loop, see `ZRender.wakeUp()`.
    public init(clock: FrameClock, animation: Animation, beforeStep: (() -> Void)? = nil) {
        self.clock = clock
        self.animation = animation
        self.onFrame = {
            beforeStep?()
            animation.step()
        }
        animation.onStartLoop = { [weak self] in self?.updateClock() }
        animation.isClockAvailable = { [weak self] in self.map { $0.started && !$0.isSuspended } ?? false }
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
        if needed { clock.start { [weak self] in self?.tick() } }
        else { clock.stop() }
    }

    private func tick() {
        if !isTicking { return }
        onFrame()
        updateClock()
    }

    deinit {
        if isTicking { clock.stop() }
    }
}

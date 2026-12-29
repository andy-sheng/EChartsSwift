// EChartsApple — the frames of the screen. Hand-written, not a translation.

import Foundation
#if canImport(QuartzCore)
import QuartzCore
import RenderCore
import ZRenderKit

/// iOS / tvOS: `CADisplayLink`, aligned to the refresh of the screen. macOS: a timer of the main run loop with
/// about 60 Hz, because `CVDisplayLink` fires on a background thread.
public final class DisplayClock: FrameClock {

    #if canImport(UIKit)
    private var displayLink: CADisplayLink?
    #else
    private var timer: Timer?
    #endif

    public init() {}

    public func start(_ onFrame: @escaping () -> Void) {
        stop()
        #if canImport(UIKit)
        let proxy = DisplayLinkProxy(onFrame)
        let link = CADisplayLink(target: proxy, selector: #selector(DisplayLinkProxy.onFrame(_:)))
        link.add(to: .main, forMode: .common)
        displayLink = link
        #else
        let timer = Timer(timeInterval: 1.0 / 60.0, repeats: true) { _ in onFrame() }
        RunLoop.main.add(timer, forMode: .common)
        self.timer = timer
        #endif
    }

    public func stop() {
        #if canImport(UIKit)
        displayLink?.invalidate()
        displayLink = nil
        #else
        timer?.invalidate()
        timer = nil
        #endif
    }

    deinit { stop() }
}

#if canImport(UIKit)
/// `CADisplayLink` retains its target and needs an `@objc` selector.
private final class DisplayLinkProxy: NSObject {
    private let callback: () -> Void
    init(_ callback: @escaping () -> Void) {
        self.callback = callback
    }
    @objc func onFrame(_ link: CADisplayLink) {
        callback()
    }
}
#endif

extension AnimationLoop {

    /// Drive an arbitrary callback with the frames of the screen.
    public convenience init(_ onFrame: @escaping () -> Void) {
        self.init(clock: DisplayClock(), onFrame)
    }

    /// Drive a zrender `Animation` with the frames of the screen.
    public convenience init(animation: Animation, beforeStep: (() -> Void)? = nil) {
        self.init(clock: DisplayClock(), animation: animation, beforeStep: beforeStep)
    }

    /// The host monotonic clock, in milliseconds (matches `getTime()`'s unit in Animation.swift).
    public static func getTime() -> Double {
        return CACurrentMediaTime() * 1000
    }
}

#endif

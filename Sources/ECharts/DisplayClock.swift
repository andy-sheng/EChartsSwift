// ECharts — the frames of the screen. Hand-written, not a translation.

import Foundation
#if canImport(QuartzCore)
import QuartzCore

/// iOS: `CADisplayLink`, aligned to the refresh of the screen. macOS: a timer of the main run loop with
/// about 60 Hz, because `CVDisplayLink` fires on a background thread.
final class DisplayClock {

    #if canImport(UIKit)
    private var displayLink: CADisplayLink?
    #else
    private var timer: Timer?
    #endif

    init() {}

    func start(_ onFrame: @escaping () -> Void) {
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

    func stop() {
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

#endif

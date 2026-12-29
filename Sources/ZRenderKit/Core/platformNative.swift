// The part of the platform that a browser gives to every script and that zrender/src/core/platform.ts therefore
// does not name: timers, and canvases to draw on. Hand-written, not a translation.
//
// ZRenderKit and EChartsKit use no API of an operating system besides Foundation. Whatever they need from it is
// a method of `PlatformAPI`, so that a new platform is a new implementation of that protocol.

import Foundation

// MARK: - Timers

/// The id that `setTimeout` returns in a browser. It keeps itself and the work alive until the work has run or was
/// cancelled, so a platform holds it weakly: nothing of a disposed chart waits for the end of a cancelled timer.
public final class Timeout {
    private var work: (() -> Void)?
    private var pending: Timeout?

    public init(_ work: @escaping () -> Void) {
        self.work = work
        pending = self
    }

    /// upstream: clearTimeout(id)
    public func cancel() {
        work = nil
        pending = nil
    }

    /// Called by the platform when the time is over.
    public func fire() {
        let work = self.work
        cancel()
        work?()
    }
}

/// upstream: setTimeout(work, ms). Runs `work` later on the thread of the chart, also when `ms` is 0.
@discardableResult
public func setTimeout(_ work: @escaping () -> Void, _ ms: Double) -> Timeout {
    let timeout = Timeout(work)
    platformApi.schedule(timeout, ms.isFinite ? max(0, ms) : 0)
    return timeout
}

// MARK: - Images

/// An image made of pixels in memory, which every platform can draw. Upstream fills a canvas with `putImageData`.
public final class RasterImage: ImageNaturalSize {
    public let pixelWidth: Int
    public let pixelHeight: Int
    /// RGBA, 8 bits each, not premultiplied, as `ImageData` has them. Row by row from the top.
    public let pixels: [UInt8]

    /// What a platform made of the pixels, for example a texture, to not make it again for each frame.
    public var platformImage: AnyObject?

    /// `nil` if the pixels are not `pixelWidth` × `pixelHeight` × 4 bytes.
    public init?(pixelWidth: Int, pixelHeight: Int, pixels: [UInt8]) {
        guard pixelWidth > 0, pixelHeight > 0, pixels.count == pixelWidth * pixelHeight * 4 else { return nil }
        self.pixelWidth = pixelWidth
        self.pixelHeight = pixelHeight
        self.pixels = pixels
    }

    public var width: Double { return Double(pixelWidth) }
    public var height: Double { return Double(pixelHeight) }
}

// MARK: - Defaults for a platform that has none of this

extension PlatformAPI {
    public func schedule(_ timeout: Timeout, _ ms: Double) {
        if ms == 0 {
            DispatchQueue.main.async { [weak timeout] in timeout?.fire() }
        }
        else {
            DispatchQueue.main.asyncAfter(deadline: .now() + ms / 1000) { [weak timeout] in timeout?.fire() }
        }
    }

    public func rasterize(_ scene: Group, _ width: Double, _ height: Double, _ dpr: Double) -> ImageLike? {
        return nil
    }

    public func isImageLike(_ value: Any) -> Bool {
        return value is ImageNaturalSize
    }
}

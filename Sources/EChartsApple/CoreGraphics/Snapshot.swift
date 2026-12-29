// EChartsApple — a scene as an image, without a painter or a window. Hand-written, not a translation.

import Foundation
#if canImport(QuartzCore)
import CoreGraphics
import RenderCore
import ZRenderKit

/// Render the scene rooted at `group` into a `CGImage` of `size` points (at `dpr`).
///
/// Pure Core Graphics, so deterministic and usable without a view or layer. A chart lays out its text
/// before it gets here: call `installNativePlatformAPI()` before building one for a snapshot, or it is
/// sized with zrender's approximate text widths. `nil` when no bitmap of that size can be made.
public func renderToImage(group: Element, size: CGSize, dpr: Double? = nil,
                          backgroundColor: CGColor? = nil) -> CGImage? {
    installNativePlatformAPI()
    let scale = dpr ?? defaultDPR()
    guard scale > 0, size.width >= 0, size.height >= 0,
          let renderer = CGRenderer(size: size, dpr: scale, prepare: { ctx, pixels in
              guard let backgroundColor else { return }
              ctx.setFillColor(backgroundColor)
              ctx.fill(pixels)
          }) else { return nil }
    renderScene(group, into: renderer)
    return renderer.ctx.makeImage()
}
#endif

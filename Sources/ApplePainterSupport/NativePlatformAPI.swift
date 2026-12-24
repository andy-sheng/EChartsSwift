// ApplePainterSupport — connects ZRenderKit's platform seams (upstream zrender/src/core/platform.ts) to the
// OS. ZRenderKit has no pixel backend (PORTING.md §6): its `DefaultPlatformAPI` cannot decode images
// and measures text with an approximate width table. `installNativePlatformAPI()` merges the native
// `loadImage` (ImageIO, `loadCGImage` in CGRenderer.swift), `measureText` (NativeTextMeasure.swift)
// and SVG pattern rasterizer (SVGPatternRasterizer.swift) onto the current `platformApi` with
// `setPlatformAPI`, upstream's per-key merge.
//
// TODO: only files and data URIs are loaded, synchronously. Remote URLs and `onload`/`onerror`
// (`globalImageCache`, `createOrUpdateImage`, `isImageReady` in zrender/src/graphic/helper/image.ts)
// are not ported.

import Foundation
#if canImport(CoreGraphics) && canImport(QuartzCore)
import CoreGraphics
import ZRenderKit

// Install once; idempotent. Referenced (not re-run) on every call.
private let _installOnce: Void = {
    setPlatformAPI(PartialPlatformAPI(loadImage: { src, onload, onerror in
        if let cg = loadCGImage(src) {
            // Native realization of upstream's `img.onload = onload; img.src = src` — the decode is
            // synchronous, so signal completion immediately and hand back the CGImage as `ImageLike`.
            onload()
            return cg as ImageLike
        }
        onerror()
        return nil
    }))
}()

/// Connect ZRenderKit to the platform: image decoding (`platform.loadImage`), Core Text metrics
/// (`platform.measureText`) and SVG `<pattern>` rasterizing. Idempotent and cheap to repeat; later
/// overrides made with `setPlatformAPI` are kept.
///
/// `CALayerPainter` and the host views call it when they are created. Call it yourself, once at launch,
/// when text can be laid out before one of them exists — for example `ECharts` + `setOption` +
/// `renderToImage` for a snapshot. Without it such a layout uses zrender's approximate width table
/// and does not match the drawn glyphs.
public func installNativePlatformAPI() {
    _ = _installOnce
    installNativeTextMeasure()
    installSVGPatternRasterizer()
}

#endif

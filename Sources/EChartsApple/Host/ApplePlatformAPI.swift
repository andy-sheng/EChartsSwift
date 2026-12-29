// EChartsApple — what ZRenderKit and EChartsKit need from the OS (upstream zrender/src/core/platform.ts).
// Hand-written, not a translation.
//
// TODO: only files and data URIs are loaded, synchronously. Remote URLs and `onload`/`onerror`
// (`globalImageCache`, `createOrUpdateImage`, `isImageReady` in zrender/src/graphic/helper/image.ts)
// are not ported.

import Foundation
#if canImport(QuartzCore)
import CoreGraphics
import RenderCore
import ZRenderKit

#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

// Install once; idempotent. Referenced (not re-run) on every call.
private let _installOnce: Void = {
    setPlatformAPI(PartialPlatformAPI(
        loadImage: { src, onload, onerror in
            if let cg = loadCGImage(src) {
                // Native realization of upstream's `img.onload = onload; img.src = src` — the decode is
                // synchronous, so signal completion immediately and hand back the CGImage as `ImageLike`.
                onload()
                return cg as ImageLike
            }
            onerror()
            return nil
        },
        rasterize: { scene, width, height, dpr in
            guard let renderer = CGRenderer(size: CGSize(width: width, height: height), dpr: dpr) else { return nil }
            renderScene(scene, into: renderer)
            return renderer.ctx.makeImage()
        },
        isImageLike: { asCGImage($0) != nil }
    ))
}()

private let _installMeasureOnce: Void = {
    setPlatformAPI(PartialPlatformAPI(measureText: { text, font in
        TextMetrics(width: nativeMeasureTextWidth(text, font))
    }))
}()

/// Connect ZRenderKit to the platform: image decoding (`platform.loadImage`), Core Text metrics
/// (`platform.measureText`) and drawing the tiles of patterns (`platform.rasterize`). Idempotent and cheap to
/// repeat; later overrides made with `setPlatformAPI` are kept.
///
/// `CALayerPainter` and the host views call it when they are created. Call it yourself, once at launch,
/// when text can be laid out before one of them exists — for example `ECharts` + `setOption` +
/// `renderToImage` for a snapshot. Without it such a layout uses zrender's approximate width table
/// and does not match the drawn glyphs.
public func installNativePlatformAPI() {
    _ = _installOnce
    installNativeTextMeasure()
}

/// Install the Core Text backing for `platform.measureText`. Idempotent.
///
/// Part of `installNativePlatformAPI()`, which is what an app should call; separate for tools that
/// measure text but must keep their own image loading.
public func installNativeTextMeasure() {
    _ = _installMeasureOnce
}

/// The device pixel ratio of the main screen.
public func defaultDPR() -> Double {
    #if canImport(UIKit)
    return Double(UIScreen.main.scale)
    #elseif canImport(AppKit)
    return Double(NSScreen.main?.backingScaleFactor ?? 2)
    #else
    return 1
    #endif
}

#endif

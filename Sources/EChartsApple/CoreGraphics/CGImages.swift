// EChartsApple — images as `CGImage`. Hand-written, not a translation.

import Foundation
#if canImport(QuartzCore)
import CoreGraphics
import ImageIO
import RenderCore
import ZRenderKit

/// The image of an element or a pattern. `nil` if there is none (yet).
public func resolveCGImage(_ source: ImageSource) -> CGImage? {
    switch source {
    case .url(let src):
        // Fall back to `loadCGImage` for a platform API that has no `loadImage`, so that drawing does not
        // depend on `installNativePlatformAPI`.
        return asCGImage(platformApi.loadImage(src, {}, {})) ?? loadCGImage(src)
    case .image(let like):
        return asCGImage(like)
    }
}

/// `Any?` → `CGImage?`. `ImageLike` is the opaque `Any` seam (PORTING.md §6); a plain
/// `as? CGImage` on `Any` mis-fires for CoreFoundation types, so dispatch on the CFTypeID.
public func asCGImage(_ value: Any?) -> CGImage? {
    guard let value = value else { return nil }
    if let raster = value as? RasterImage { return raster.cgImage }
    let cf = value as CFTypeRef
    if CFGetTypeID(cf) == CGImage.typeID {
        return (cf as! CGImage)
    }
    return nil
}

extension RasterImage {
    /// Made once.
    var cgImage: CGImage? {
        if let made = platformImage { return asCGImage(made) }
        guard let provider = CGDataProvider(data: Data(pixels) as CFData),
              let image = CGImage(
                width: pixelWidth, height: pixelHeight, bitsPerComponent: 8, bitsPerPixel: 32,
                bytesPerRow: pixelWidth * 4, space: CGColorSpaceCreateDeviceRGB(),
                bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue), provider: provider,
                decode: nil, shouldInterpolate: true, intent: .defaultIntent
              ) else { return nil }
        platformImage = image
        return image
    }
}

/// Decode cache for `loadCGImage`, keyed by the source string. A tiled Pattern fill calls
/// `loadCGImage` on every fill, and a repaint re-runs it each frame, so without this the same image
/// (e.g. a 180×180 asset/test.png) would be re-decoded continuously. Browsers cache decoded images
/// by URL; this is the native equivalent. NSCache is thread-safe + memory-pressure aware.
private let _cgImageDecodeCache = NSCache<NSString, CGImage>()

/// Decode a `string` image source (file path or `data:` URI) to a `CGImage` via ImageIO.
/// TODO: a remote (http) URL gives `nil`. An app can load it itself in `platform.loadImage`.
public func loadCGImage(_ src: String) -> CGImage? {
    let cacheKey = src as NSString
    if let cached = _cgImageDecodeCache.object(forKey: cacheKey) { return cached }
    var data: Data?
    if src.hasPrefix("data:") {
        // data:[<mime>][;base64],<payload>
        if let comma = src.firstIndex(of: ","), src.contains(";base64") {
            // RFC 2397 payloads embedded by SVG exporters are commonly line-wrapped. Browsers
            // ignore ASCII whitespace while decoding data URLs, so mirror that behavior instead
            // of rejecting an otherwise valid image (the official Sicily SVG is one such asset).
            data = Data(
                base64Encoded: String(src[src.index(after: comma)...]),
                options: .ignoreUnknownCharacters
            )
        }
        else if let comma = src.firstIndex(of: ",") {
            // Non-base64 (percent-encoded) data URI, e.g. `data:image/svg+xml,<svg .../>`.
            // The payload is URL-encoded text; decode it, falling back to its raw UTF-8 bytes.
            let payload = String(src[src.index(after: comma)...])
            data = (payload.removingPercentEncoding ?? payload).data(using: .utf8)
        }
    }
    else if let url = URL(string: src), url.isFileURL {
        data = try? Data(contentsOf: url)
    }
    else {
        data = try? Data(contentsOf: URL(fileURLWithPath: src))
    }
    guard let data = data,
          let source = CGImageSourceCreateWithData(data as CFData, nil),
          let img = CGImageSourceCreateImageAtIndex(source, 0, nil) else {
        return nil
    }
    _cgImageDecodeCache.setObject(img, forKey: cacheKey)
    return img
}

#endif

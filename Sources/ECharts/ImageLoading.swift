// ECharts — the images that options name by URL. Hand-written, not a translation.
//
// The core asks for the size of an image when it lays out or paints an element that has one. An image that is not here
// yet is loaded, and `ech_image_loaded` tells the core when it arrives: the element is painted then, and the chart is
// laid out again if its layout depends on the size.

import Foundation

#if canImport(QuartzCore)
import CECharts
import CoreGraphics
import ImageIO

#if canImport(UIKit)
import UIKit
#endif

/// The images of all charts, by their source: what an option has as `image`, or after `image://` in a symbol.
///
/// `data:` URLs, files (a path or a `file:` URL) and `http(s):` URLs load by themselves. Set `loader` for anything else,
/// or to use the loader and the cache of your app. Call everything here on the main thread.
public enum EChartsImages {

    /// Loads the image of a source and calls the function once, on any thread, with nil if there is none. It is called on
    /// the main thread and must not block it. `load` is the default.
    ///
    ///     EChartsImages.loader = { source, completion in
    ///         if let image = UIImage(named: source)?.cgImage { completion(image) }
    ///         else { EChartsImages.load(source, completion) }
    ///     }
    public static var loader: (_ source: String, _ completion: @escaping (CGImage?) -> Void) -> Void = load

    /// How many bytes of pixels are kept for charts that will ask again. A chart keeps the images that it shows itself.
    public static var cacheLimit = 64 << 20 { didSet { trim() } }

    /// Gives the image of a source, for example before a chart asks for it. Charts that wait for it are painted again.
    public static func put(_ image: CGImage, for source: String) {
        store(image, for: source)
        ech_image_loaded(source)
    }

    /// Forgets all images, and which ones could not be loaded. Charts keep the ones that they show.
    public static func removeAll() {
        cache.removeAll()
        failures.removeAll()
    }

    /// The default `loader`. A message says why an image could not be loaded.
    public static func load(_ source: String, _ completion: @escaping (CGImage?) -> Void) {
        let finish: (Data?, String?) -> Void = { data, failure in
            // (Decoded here and not when it is drawn, which would be on the main thread.)
            let image = data.flatMap(decodeCGImage)
            if image == nil { fail(source, failure ?? "the format of the image is unknown") }
            completion(image)
        }
        if let url = URL(string: source), let scheme = url.scheme?.lowercased(), ["http", "https"].contains(scheme) {
            URLSession.shared.dataTask(with: url) { data, response, error in
                let status = (response as? HTTPURLResponse)?.statusCode ?? 200
                if let error { finish(nil, error.localizedDescription) }
                else if !(200 ..< 300).contains(status) { finish(nil, "the server answered with the status \(status)") }
                else { finish(data, nil) }
            }.resume()
            return
        }
        DispatchQueue.global(qos: .userInitiated).async {
            if source.hasPrefix("data:") { return finish(imageData(ofDataURL: source), nil) }
            let url = URL(string: source).flatMap { $0.isFileURL ? $0 : nil } ?? URL(fileURLWithPath: source)
            do { finish(try Data(contentsOf: url), nil) }
            catch { finish(nil, error.localizedDescription) }
        }
    }

    // MARK: For the charts

    private struct Entry {
        let image: CGImage
        var used: TimeInterval
    }

    private static var cache: [String: Entry] = [:]
    private static var loading: Set<String> = []
    /// When a source could not be loaded
    private static var failures: [String: TimeInterval] = [:]
    /// The sources whose failure is known to the developer
    private static var logged: Set<String> = []

    /// The time in seconds; a test replaces it.
    static var now: () -> TimeInterval = { ProcessInfo.processInfo.systemUptime }

    /// A chart that needs the image asks again, for example when it is painted. It is loaded again after this time.
    private static let retryAfter: TimeInterval = 30

    /// The image, or nil if it is not here. Then it is loaded, and the core is told when it arrives.
    static func image(_ source: String) -> CGImage? {
        if let entry = cache[source] {
            cache[source]?.used = now()
            return entry.image
        }
        if loading.contains(source) { return nil }
        if let failed = failures[source], now() - failed < retryAfter { return nil }
        if let image = smallImage(source) {
            store(image, for: source)
            return image
        }

        loading.insert(source)
        // A loader that has the image at once calls back before it returns.
        var returned = false
        var image: CGImage?
        loader(source) { loaded in
            onMain {
                guard loading.remove(source) != nil else { return }
                guard let loaded else {
                    failures[source] = now()
                    return
                }
                store(loaded, for: source)
                if returned { ech_image_loaded(source) } else { image = loaded }
            }
        }
        returned = true
        return image
    }

    /// An icon in the option itself is decoded at once, so that the first frame has it.
    private static func smallImage(_ source: String) -> CGImage? {
        guard source.utf8.count <= 64 << 10, source.hasPrefix("data:"), let data = imageData(ofDataURL: source),
              let size = imageSize(of: data), size.width * size.height <= 512 * 512 else { return nil }
        return decodeCGImage(data)
    }

    private static func store(_ image: CGImage, for source: String) {
        _ = memoryWarnings
        loading.remove(source)
        failures[source] = nil
        cache[source] = Entry(image: image, used: now())
        trim()
    }

    /// Removes what was not used for the longest time. An image that has just arrived stays: the core knows its size, and
    /// the next frame needs it.
    private static func trim(to limit: Int = cacheLimit) {
        var bytes = cache.values.reduce(0) { $0 + $1.image.bytesPerRow * $1.image.height }
        guard bytes > limit else { return }
        for (source, entry) in cache.sorted(by: { $0.value.used < $1.value.used }) {
            if bytes <= limit || now() - entry.used < 2 { return }
            cache[source] = nil
            bytes -= entry.image.bytesPerRow * entry.image.height
        }
    }

    private static let memoryWarnings: Void = {
        #if canImport(UIKit)
        _ = NotificationCenter.default.addObserver(
            forName: UIApplication.didReceiveMemoryWarningNotification, object: nil, queue: .main
        ) { _ in trim(to: 0) }
        #endif
    }()

    private static func fail(_ source: String, _ reason: String) {
        onMain {
            guard logged.insert(source).inserted else { return }
            let name = source.count > 100 ? source.prefix(100) + "…" : source
            EChartsPlatform.log("The image \(name) could not be loaded: \(reason)")
        }
    }

    private static func onMain(_ work: @escaping () -> Void) {
        if Thread.isMainThread { work() } else { DispatchQueue.main.async(execute: work) }
    }
}

// MARK: Decoding

/// The bytes in a `data:` URL
func imageData(ofDataURL src: String) -> Data? {
    // data:[<mime>][;base64],<payload>
    guard let comma = src.firstIndex(of: ",") else { return nil }
    let payload = String(src[src.index(after: comma)...])
    if src[..<comma].contains(";base64") {
        // RFC 2397 payloads embedded by SVG exporters are commonly line-wrapped. Browsers
        // ignore ASCII whitespace while decoding data URLs, so mirror that behavior instead
        // of rejecting an otherwise valid image (the official Sicily SVG is one such asset).
        return Data(base64Encoded: payload, options: .ignoreUnknownCharacters)
    }
    // Non-base64 (percent-encoded) data URI, e.g. `data:image/svg+xml,<svg .../>`.
    // The payload is URL-encoded text; decode it, falling back to its raw UTF-8 bytes.
    return (payload.removingPercentEncoding ?? payload).data(using: .utf8)
}

/// The size of an encoded image, from its header
func imageSize(of data: Data) -> CGSize? {
    guard let source = CGImageSourceCreateWithData(data as CFData, nil),
          let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
          let width = properties[kCGImagePropertyPixelWidth] as? Double,
          let height = properties[kCGImagePropertyPixelHeight] as? Double else { return nil }
    return CGSize(width: width, height: height)
}

/// Decodes the pixels on this thread, and not when the image is drawn for the first time.
///
/// TODO: the orientation of a photo (EXIF) is not applied, which browsers do.
func decodeCGImage(_ data: Data) -> CGImage? {
    guard let source = CGImageSourceCreateWithData(data as CFData, nil) else { return nil }
    return CGImageSourceCreateImageAtIndex(source, 0, [kCGImageSourceShouldCacheImmediately: true] as CFDictionary)
}

#endif

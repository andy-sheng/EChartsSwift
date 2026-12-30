// GalleryThumbnail.swift — the pictures of the first page of the gallery apps. Hand-written.

import CoreGraphics
import Foundation
import ImageIO

/// A picture that Tools/GalleryTool has drawn with the Rust core, put into the app by its build script.
public final class GalleryThumbnail {
    public let image: CGImage
    /// The background of the chart, for a card with other proportions.
    public let edge: CGColor

    private init(_ image: CGImage) {
        self.image = image
        self.edge = GalleryThumbnail.corner(of: image)
    }

    /// All pictures would take 250 MB. This is enough for about six screens of an iPad.
    private static let cache: NSCache<NSString, GalleryThumbnail> = {
        let cache = NSCache<NSString, GalleryThumbnail>()
        cache.totalCostLimit = 48 << 20
        return cache
    }()
    private static let queue = DispatchQueue(label: "thumbnails", qos: .userInitiated)

    public static func cached(_ name: String) -> GalleryThumbnail? { cache.object(forKey: name as NSString) }

    /// `done` is not called if there is no picture.
    public static func load(_ name: String, _ done: @escaping @MainActor (GalleryThumbnail) -> Void) {
        queue.async {
            // Decoded here, not when the picture is shown.
            let options = [kCGImageSourceShouldCacheImmediately: true] as CFDictionary
            guard let url = Bundle.main.url(forResource: name, withExtension: "png", subdirectory: "Thumbnails"),
                  let source = CGImageSourceCreateWithURL(url as CFURL, nil),
                  let image = CGImageSourceCreateImageAtIndex(source, 0, options) else { return }
            let picture = GalleryThumbnail(image)
            cache.setObject(picture, forKey: name as NSString, cost: image.bytesPerRow * image.height)
            DispatchQueue.main.async { done(picture) }
        }
    }

    /// The colour of the first pixel but one: the background, if the chart has no other there.
    public static func corner(of image: CGImage) -> CGColor {
        var pixel: [UInt8] = [255, 255, 255, 255]
        if let corner = image.cropping(to: CGRect(x: 1, y: 1, width: 1, height: 1)), let context = CGContext(
            data: &pixel, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) {
            context.draw(corner, in: CGRect(x: 0, y: 0, width: 1, height: 1))
        }
        return CGColor(
            srgbRed: CGFloat(pixel[0]) / 255, green: CGFloat(pixel[1]) / 255, blue: CGFloat(pixel[2]) / 255, alpha: 1)
    }
}

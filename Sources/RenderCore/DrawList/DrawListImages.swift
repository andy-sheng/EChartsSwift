// RenderCore — images for platforms whose pixels are not made in Swift. Hand-written, not a translation.

import Foundation
import ZRenderKit

/// The image that `platformApi.rasterize` returns there: the scene itself. The host draws it once, on a bitmap, when
/// the image is used for the first time.
public final class SceneImage: ImageNaturalSize {
    public let scene: Group
    /// The size in units of the scene.
    public let sceneWidth: Double
    public let sceneHeight: Double
    public let dpr: Double

    public init?(_ scene: Group, _ width: Double, _ height: Double, _ dpr: Double) {
        guard width * dpr >= 1, height * dpr >= 1, (width * height * dpr * dpr).isFinite else { return nil }
        self.scene = scene
        self.sceneWidth = width
        self.sceneHeight = height
        self.dpr = dpr
    }

    // In pixels, like that of every image.
    public var width: Double { return (sceneWidth * dpr).rounded() }
    public var height: Double { return (sceneHeight * dpr).rounded() }
}

/// An image that the host has or loads. `platformApi.loadImage` returns it, so that an element without a size gets
/// that of its image.
public final class HostImage: ImageNaturalSize {
    /// What the app has set as the image.
    public let src: String
    public let width: Double
    public let height: Double

    public init(src: String, width: Double, height: Double) {
        self.src = src
        self.width = width
        self.height = height
    }
}

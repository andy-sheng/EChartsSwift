// RenderCore — the drawing API that a platform implements. Hand-written, not a translation.
//
// It is the part of `CanvasRenderingContext2D` that zrender's canvas painter uses, one level higher: with whole
// paints instead of single properties. `SceneRenderer.swift` decides what is drawn, a canvas only how.
//
// A platform has two ways to provide one:
//   - It implements `SceneCanvas` with its own 2D API, as `CGRenderer` does for Apple platforms.
//   - Its host is written in another language: `DrawListRecorder` is a canvas that writes the calls down, and the
//     host replays them (see DrawList/DrawListFormat.swift).

import Foundation
import ZRenderKit

/// A drawing surface with the origin at the top left and y down, in units of the chart.
public protocol SceneCanvas: AnyObject {

    /// The size of the surface, to skip what is outside.
    var surfaceWidth: Double { get }
    var surfaceHeight: Double { get }

    /// Device pixels per unit.
    var deviceScale: Double { get }

    // MARK: State. `save` and `restore` cover all of it.

    func save()
    func restore()

    /// Concatenate `matrix`.
    func transform(_ matrix: MatrixArray)

    /// The alpha of the following fills, strokes, texts and images.
    func opacity(_ alpha: Double)

    func shadow(_ shadow: ShadowStyle?)

    func blend(_ mode: BlendMode)

    /// Intersect the clip with `path`, whose points are transformed by `matrix` and then by the present
    /// transform. An empty path clips everything away.
    func clip(_ path: PathProxy, _ matrix: MatrixArray?)

    // MARK: Paths

    /// The path of the following fills and strokes. `percent` < 1: only its beginning.
    func setPath(_ path: PathProxy, percent: Double)

    func fill(_ paint: PaintStyle)
    func stroke(_ paint: PaintStyle)

    /// Fill the rects `[x, y, width, height, …]`. `compound`: as one path, so that a translucent color does not
    /// add up where they overlap. `composited`: there is an opacity, a shadow or a blend mode.
    func fillRects(_ rects: [Double], _ paint: PaintStyle, compound: Bool, composited: Bool)

    /// Whether a path of many symbols has to come in parts (`paintChunks`), because one fill of all of them is
    /// too slow on this platform.
    var prefersPathChunks: Bool { get }

    /// Fill and stroke `chunks` so that they look like one path.
    func paintChunks(_ chunks: [PathProxy], _ paint: PaintStyle, composited: Bool)

    // MARK: Text and images

    func drawText(_ text: String, x: Double, y: Double, _ style: TextStyle)

    /// `source`: the part of the image to draw, in its pixels.
    func drawImage(_ image: ImageSource, source: SceneRect?, in rect: SceneRect)

    // MARK: Layers

    /// Run `draw` on an empty canvas of the same size and transform, and put the result on this one.
    func drawLayer(_ draw: (Self) -> Void)
}

extension SceneCanvas {
    public var prefersPathChunks: Bool { return false }
    public func paintChunks(_ chunks: [PathProxy], _ paint: PaintStyle, composited: Bool) {}
}

public struct SceneRect: Equatable {
    public var x: Double
    public var y: Double
    public var width: Double
    public var height: Double

    public init(x: Double, y: Double, width: Double, height: Double) {
        self.x = x
        self.y = y
        self.width = width
        self.height = height
    }
}

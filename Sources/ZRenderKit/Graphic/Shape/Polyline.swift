// Ported from zrender/src/graphic/shape/Polyline.ts — keep in sync with upstream
//
// @module zrender/graphic/shape/Polyline

import Foundation

// upstream:
//   import Path, { PathProps } from '../Path';
//   import * as polyHelper from '../helper/poly';
//   import { VectorArray } from '../../core/vector';

// upstream: export class PolylineShape {
//     points = null
//     percent? = 1   // Percent of displayed polyline. For animating purpose
//     smooth? = 0
//     smoothConstraint? = null
//   }
//   Conforms to `PathShape` (the per-subclass shape marker, see Path.swift GENERICS DECISION) and
//   to `PolyBuildPathShape` (the structural input to poly.buildPath).
public struct PolylineShape: PathShape, PolyBuildPathShape {
    public var points: [VectorArray]? = nil
    // Percent of displayed polyline. For animating purpose
    public var percent: Double? = 1
    public var smooth: Double? = 0
    public var smoothConstraint: [VectorArray]? = nil

    public init() {}

    // Keyed access for animateTo({shape: {...}}). Upstream animates `points` as an array; here the
    //   value-type `[VectorArray]` is exposed as a `[[Double]]` (the shape the Animator's 2D-array
    //   interpolation consumes — see Animator.interpolate2DArray) and accepts `[[Double]]` or
    //   `[VectorArray]` on set. This is the line/area morph case. `percent` (draw-on) and `smooth`
    //   are numeric fields.
    public func animationGet(_ key: String) -> Any? {
        switch key {
        case "points":
            return points?.map { [$0.x, $0.y] }
        case "smoothConstraint":
            return smoothConstraint?.map { [$0.x, $0.y] }
        case "percent": return percent
        case "smooth": return smooth
        default: return nil
        }
    }

    public mutating func animationSet(_ key: String, _ value: Any?) {
        switch key {
        case "points":
            if let pts = polyPointsFromValue(value) { points = pts }
        case "smoothConstraint":
            if let pts = polyPointsFromValue(value) { smoothConstraint = pts }
            else if util.isNull(value) { smoothConstraint = nil }
        case "percent":
            if let v = value as? Double { percent = v }
        case "smooth":
            if let v = value as? Double { smooth = v }
        default: break
        }
    }
}

/// The points of `PolylineShape` and `PolygonShape` given as `VectorArray[]` or `number[][]`.
func polyPointsFromValue(_ value: Any?) -> [VectorArray]? {
    if let arr = value as? [VectorArray] { return arr }
    return (value as? [Any])?.map {
        let p = util.numberArrayValue($0) ?? []
        return VectorArray(p.count > 0 ? p[0] : 0, p.count > 1 ? p[1] : 0)
    }
}

// upstream: export interface PolylineProps extends PathProps { shape?: Partial<PolylineShape> }
// PolylineProps (typed-interface fidelity) collapses onto the dynamic PathProps bag.
public typealias PolylineProps = PathProps

// upstream: class Polyline extends Path<PolylineProps>
public final class Polyline: Path {

    // upstream: shape: PolylineShape — narrows the inherited `shape: PathShape!`.

    // upstream: constructor(opts?: PolylineProps) { super(opts); }
    public override init(_ opts: ElementProps? = nil) {
        super.init(opts)
        // upstream: Polyline.prototype.type = 'polyline';
        self.type = "polyline"
    }

    // upstream: getDefaultStyle() { return { stroke: '#000', fill: null as string }; }
    public override func getDefaultStyle() -> PathStyleProps? {
        var style = PathStyleProps()
        style.stroke = .string("#000")
        style.fill = nil   // upstream: fill: null as string
        return style
    }

    public override func getDefaultShape() -> PathShape {
        return PolylineShape()
    }

    public override func buildPath(_ ctx: PathProxy, _ shape: PathShape, _ inBatch: Bool) {
        let shape = shape as! PolylineShape
        poly.buildPath(ctx, shape, false)
    }

    // Cross-module per-instance `buildPath` override seam. Upstream
    //   `label/labelGuideHelper.setLabelLineStyle` does `labelLine.buildPath = buildLabelLinePath` —
    //   a per-instance method reassignment on the live Polyline. Swift methods aren't reassignable,
    //   so route a custom builder through the existing `__morphBuildPath` build-hook (honored by
    //   `getUpdatedPathProxy` / `getCachedPathProxy` / `getBoundingRect` in place of `buildPath`;
    //   the same seam decal/morphPath use). The builder receives the live `PathProxy` and this
    //   Polyline's current `shape` (mirrors upstream `buildPath(ctx, this.shape)`). Pass `nil` to
    //   restore the default `poly.buildPath`.
    //
    // COLLISION (read before reusing this): `__morphBuildPath` is a SINGLE slot on `Path`, shared with
    //   the morph/clone/decal seams — `morphPath.swift:411` unconditionally nils it on restore, and
    //   `morphPath.swift:464` / `ToolPath.swift:648` / `Path.swift:477` (decal) all assign it. It is
    //   last-writer-wins with no diagnostic, so a label-line Polyline that is morphed (universal
    //   transition), cloned via `clonePath`, or given a decal silently LOSES this override and reverts
    //   to the default `poly.buildPath` (straight segments, no smooth-corner bezier). That is tolerable
    //   only because `labelGuideHelper.setLabelLineStyle` re-installs the override on every update; a
    //   caller that cannot re-install must add a dedicated `__buildPathOverride` slot on `Path`
    //   (consulted before `__morphBuildPath`) rather than share this one.
    // the name has no upstream analogue (upstream just reassigns the method). This wraps
    //   `__morphBuildPath` instead of exposing it raw so the shape cast + weak capture live in one place.
    public func setBuildPathOverride(_ builder: ((PathProxy, PolylineShape) -> Void)?) {
        guard let builder = builder else {
            self.__morphBuildPath = nil
            return
        }
        self.__morphBuildPath = { [weak self] ctx in
            guard let self = self, let shape = self.shape as? PolylineShape else { return }
            builder(ctx, shape)
        }
    }
}

// upstream: export default Polyline;

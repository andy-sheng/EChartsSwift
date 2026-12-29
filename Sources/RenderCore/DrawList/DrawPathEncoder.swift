// RenderCore — the path commands of zrender as segments of a draw list. Hand-written, not a translation.
//
// Arcs and ellipses become cubic curves here, once for all hosts: every platform has another idea of angles,
// directions and the line to the start of an arc.

import Foundation
import ZRenderKit

final class DrawPathEncoder: PathRebuilder {

    private(set) var words: ContiguousArray<UInt32> = []

    /// The present point. `nil`: there is no subpath, and as in canvas the next segment starts one.
    private var point: (x: Double, y: Double)?
    private var start = (x: 0.0, y: 0.0)

    private func put(_ verb: DrawListVerb, _ values: Double...) {
        words.append(verb.rawValue)
        for value in values { words.append(Float(value).bitPattern) }
    }

    // As in canvas, a segment with a value that is not finite is ignored.

    func moveTo(_ x: Double, _ y: Double) {
        guard x.isFinite && y.isFinite else { return }
        put(.move, x, y)
        point = (x, y)
        start = (x, y)
    }

    func lineTo(_ x: Double, _ y: Double) {
        guard x.isFinite && y.isFinite else { return }
        if point == nil { return moveTo(x, y) }
        put(.line, x, y)
        point = (x, y)
    }

    func bezierCurveTo(_ x1: Double, _ y1: Double, _ x2: Double, _ y2: Double, _ x3: Double, _ y3: Double) {
        guard x1.isFinite && y1.isFinite && x2.isFinite && y2.isFinite && x3.isFinite && y3.isFinite else { return }
        if point == nil { moveTo(x1, y1) }
        put(.cubic, x1, y1, x2, y2, x3, y3)
        point = (x3, y3)
    }

    func quadraticCurveTo(_ x1: Double, _ y1: Double, _ x2: Double, _ y2: Double) {
        guard x1.isFinite && y1.isFinite && x2.isFinite && y2.isFinite else { return }
        if point == nil { moveTo(x1, y1) }
        put(.quad, x1, y1, x2, y2)
        point = (x2, y2)
    }

    func arc(_ cx: Double, _ cy: Double, _ r: Double, _ startAngle: Double, _ endAngle: Double, _ anticlockwise: Bool) {
        ellipse(cx, cy, r, r, 0, startAngle, endAngle, anticlockwise)
    }

    func ellipse(_ cx: Double, _ cy: Double, _ rx: Double, _ ry: Double, _ rotation: Double, _ startAngle: Double,
                 _ endAngle: Double, _ anticlockwise: Bool) {
        guard cx.isFinite && cy.isFinite && rx.isFinite && ry.isFinite && rotation.isFinite
                && startAngle.isFinite && endAngle.isFinite else { return }
        let rx = abs(rx), ry = abs(ry)
        let sweep = arcSweep(startAngle, endAngle, anticlockwise)
        let cosR = cos(rotation), sinR = sin(rotation)
        func onEllipse(_ x: Double, _ y: Double) -> (x: Double, y: Double) {
            return (cx + rx * x * cosR - ry * y * sinR, cy + rx * x * sinR + ry * y * cosR)
        }

        let from = onEllipse(cos(startAngle), sin(startAngle))
        // Canvas adds a line to the start of the arc.
        if let point = point {
            if point.x != from.x || point.y != from.y { lineTo(from.x, from.y) }
        }
        else {
            moveTo(from.x, from.y)
        }
        if sweep == 0 { return }

        // At most 45° each: such a curve is off the circle by 4 millionths of its radius.
        let count = Int((abs(sweep) / (Double.pi / 4) - 1e-9).rounded(.up))
        let step = sweep / Double(count)
        let k = 4.0 / 3.0 * tan(step / 4)
        var cos0 = cos(startAngle), sin0 = sin(startAngle)
        for i in 1...count {
            let angle = startAngle + step * Double(i)
            let cos1 = cos(angle), sin1 = sin(angle)
            let c1 = onEllipse(cos0 - k * sin0, sin0 + k * cos0)
            let c2 = onEllipse(cos1 + k * sin1, sin1 - k * cos1)
            let to = onEllipse(cos1, sin1)
            put(.cubic, c1.x, c1.y, c2.x, c2.y, to.x, to.y)
            cos0 = cos1
            sin0 = sin1
        }
        point = onEllipse(cos0, sin0)
    }

    func rect(_ x: Double, _ y: Double, _ width: Double, _ height: Double) {
        guard x.isFinite && y.isFinite && width.isFinite && height.isFinite else { return }
        moveTo(x, y)
        put(.line, x + width, y)
        put(.line, x + width, y + height)
        put(.line, x, y + height)
        closePath()
    }

    func closePath() {
        guard point != nil else { return }
        words.append(DrawListVerb.close.rawValue)
        point = start
    }
}

/// How far a canvas `arc` goes, negative for anticlockwise.
private func arcSweep(_ start: Double, _ end: Double, _ anticlockwise: Bool) -> Double {
    let full = 2 * Double.pi
    let distance = anticlockwise ? start - end : end - start
    if distance >= full { return anticlockwise ? -full : full }
    var sweep = distance.truncatingRemainder(dividingBy: full)
    if sweep < 0 { sweep += full }
    return anticlockwise ? -sweep : sweep
}

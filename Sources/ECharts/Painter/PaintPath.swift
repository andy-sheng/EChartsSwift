// ECharts — the paths of a draw list as `CGPath`. Hand-written, not a translation.

#if canImport(QuartzCore)
import CoreGraphics

/// A path that Core Graphics can fill and stroke, and what makes that fast.
final class CompiledPath {
    let path: CGPath
    /// The path is a line of many curves that runs up and down over and over: a `smooth` line of a large data set.
    /// See `strokeStrips(_:_:)`.
    let isDenseCurve: Bool
    private var isAlongX = true
    private var cachedStrips: (ctm: CGAffineTransform, margin: Double, strips: [Strip])?

    /// `curveCount`: the number of its curves, if it has no other segments
    fileprivate init(_ path: CGPath, curveCount: Int?) {
        self.path = path
        guard let curveCount, curveCount >= 512 else {
            isDenseCurve = false
            return
        }
        var last = CGPoint.zero
        var travelX = 0.0, travelY = 0.0
        path.applyWithBlock { pointer in
            let element = pointer.pointee
            if element.type == .addCurveToPoint {
                let point = element.points[2]
                travelX += abs(Double(point.x - last.x))
                travelY += abs(Double(point.y - last.y))
                last = point
            }
            else if element.type == .moveToPoint {
                last = element.points[0]
            }
        }
        // How often the line crosses a vertical and a horizontal cut through it, on average.
        let box = path.boundingBoxOfPath
        let crossingsX = box.width > 0 ? travelX / Double(box.width) : 0
        let crossingsY = box.height > 0 ? travelY / Double(box.height) : 0
        isDenseCurve = crossingsX + crossingsY >= 12 && (crossingsX + crossingsY).isFinite
        isAlongX = crossingsX <= crossingsY
    }

    struct Strip {
        let clip: CGRect
        let line: CGPath
    }

    /// The line cut into strips of a few pixels, to stroke one after the other, each with its `clip`.
    ///
    /// Core Graphics needs a time for a stroke that grows much faster than the number of the curves: 250 ms for
    /// 9000 of them, seconds for wide lines. A strip has only the segments that reach into it. Its edges lie between
    /// pixels, so every pixel is painted once and translucent colors do not add up.
    ///
    /// The segments are straight and deviate from the curves by at most a tenth of a pixel. The curves of a smooth
    /// line continue in the same direction, so segments with ROUND joins have the outline of the stroked curves.
    /// Returns nil if the element is rotated.
    func strokeStrips(_ ctm: CGAffineTransform, _ lineWidth: Double) -> [Strip]? {
        guard ctm.b == 0, ctm.c == 0, ctm.a != 0, ctm.d != 0 else { return nil }
        let pixel = 1 / Double(Swift.min(abs(ctm.a), abs(ctm.d)))
        // The ends of a line in a strip must not be seen: they are away by the size of a square cap.
        let margin = lineWidth + pixel
        guard pixel.isFinite, margin.isFinite else { return nil }
        if let cached = cachedStrips, cached.ctm == ctm, cached.margin == margin { return cached.strips }

        let stripSize = 16.0
        let isAlongX = self.isAlongX
        let scale = Double(isAlongX ? ctm.a : ctm.d), offset = Double(isAlongX ? ctm.tx : ctm.ty)
        let box = path.boundingBoxOfPath.insetBy(dx: CGFloat(-margin), dy: CGFloat(-margin))
        func strip(_ position: CGFloat) -> Double { return (Double(position) * scale + offset) / stripSize }
        let edges = isAlongX ? [strip(box.minX), strip(box.maxX)] : [strip(box.minY), strip(box.maxY)]
        guard let first = Int(exactly: edges.min()!.rounded(.down)), let last = Int(exactly: edges.max()!.rounded(.down)),
              last - first < 4096 else { return nil }

        var runs = [(end: Int, points: [CGPoint])](repeating: (-1, []), count: last - first + 1)
        let lines = runs.map { _ in CGMutablePath() }
        var segment = 0
        func add(_ from: CGPoint, _ to: CGPoint) {
            let a = strip(isAlongX ? from.x : from.y), b = strip(isAlongX ? to.x : to.y)
            let reach = margin * abs(scale) / stripSize
            let low = Swift.max(Int((Swift.min(a, b) - reach).rounded(.down)) - first, 0)
            let high = Swift.min(Int((Swift.max(a, b) + reach).rounded(.down)) - first, runs.count - 1)
            if low <= high {
                for i in low...high {
                    if runs[i].end != segment {
                        if !runs[i].points.isEmpty { lines[i].addLines(between: runs[i].points) }
                        runs[i].points.removeAll(keepingCapacity: true)
                        runs[i].points.append(from)
                    }
                    runs[i].points.append(to)
                    runs[i].end = segment + 1
                }
            }
            segment += 1
        }

        let tolerance = 0.1 * pixel
        var p0 = CGPoint.zero
        path.applyWithBlock { pointer in
            let element = pointer.pointee
            if element.type == .moveToPoint {
                p0 = element.points[0]
                segment += 1   // Starts a new run.
            }
            else if element.type == .addCurveToPoint {
                let p1 = element.points[0], p2 = element.points[1], p3 = element.points[2]
                // The second differences of the control points bound the distance to the chords.
                let bend = Swift.max(
                    hypot(Double(p0.x - 2 * p1.x + p2.x), Double(p0.y - 2 * p1.y + p2.y)),
                    hypot(Double(p1.x - 2 * p2.x + p3.x), Double(p1.y - 2 * p2.y + p3.y))
                )
                let steps = Int(Swift.min((0.75 * bend / tolerance).squareRoot().rounded(.up), 64))
                var from = p0
                for step in stride(from: 1, to: steps, by: 1) {
                    let t = CGFloat(step) / CGFloat(steps), s = 1 - t
                    let a = s * s * s, b = 3 * s * s * t, c = 3 * s * t * t, d = t * t * t
                    let to = CGPoint(
                        x: a * p0.x + b * p1.x + c * p2.x + d * p3.x, y: a * p0.y + b * p1.y + c * p2.y + d * p3.y
                    )
                    add(from, to)
                    from = to
                }
                add(from, p3)
                p0 = p3
            }
        }

        var strips: [Strip] = []
        for (i, run) in runs.enumerated() {
            if !run.points.isEmpty { lines[i].addLines(between: run.points) }
            if lines[i].isEmpty { continue }
            let from = (Double(first + i) * stripSize - offset) / scale
            let to = (Double(first + i + 1) * stripSize - offset) / scale
            strips.append(Strip(
                clip: isAlongX
                    ? CGRect(x: Swift.min(from, to), y: Double(box.minY), width: abs(to - from), height: Double(box.height))
                    : CGRect(x: Double(box.minX), y: Swift.min(from, to), width: Double(box.width), height: abs(to - from)),
                line: lines[i]
            ))
        }
        cachedStrips = (ctm, margin, strips)
        return strips
    }
}

/// A path of the draw list, until the core deletes it. Compiled when it is painted for the first time.
final class PaintPath {

    /// Each one a `DrawListVerb` and its points
    private let segments: [UInt32]

    /// Throws for segments that make no path.
    init(_ words: ArraySlice<UInt32>) throws {
        var i = words.startIndex
        while i < words.endIndex {
            guard let verb = DrawListVerb(rawValue: words[i]), i > words.startIndex || verb == .move,
                  i + 1 + verb.count <= words.endIndex else { throw DrawListReader.ReadError.malformed(at: i) }
            i += 1 + verb.count
        }
        segments = Array(words)
    }

    private(set) lazy var compiled: CompiledPath = {
        let builder = Builder()
        builder.add(segments[...])
        return CompiledPath(builder.path, curveCount: builder.hasOnlyCurves ? builder.curveCount : nil)
    }()

    /// The parts of a path of many shapes with so many subpaths each, or `nil` if it is small enough.
    ///
    /// The time of one fill grows with the square of the number of shapes that overlap, and with the area around all
    /// of them. So a part has few shapes, and they are close to each other. The order of the shapes makes no difference
    /// for one paint.
    func parts(subpaths: Int) -> [CGPath]? {
        if let made = madeParts { return made }
        let size = 8
        // The shapes: where each one begins in the segments, and its first point.
        var shapes: [(start: Int, end: Int, x: Double, y: Double)] = []
        var minX = Double.infinity, minY = Double.infinity, maxX = -Double.infinity, maxY = -Double.infinity
        var count = subpaths
        var i = 0
        while i < segments.count {
            let verb = DrawListVerb(rawValue: segments[i])!
            if verb == .move {
                if count == subpaths {
                    // (`sorted` needs an order: NaN has none.)
                    let point = segments.point(at: i + 1)
                    let x = point.x.isFinite ? Double(point.x) : 0, y = point.y.isFinite ? Double(point.y) : 0
                    if !shapes.isEmpty { shapes[shapes.count - 1].end = i }
                    shapes.append((i, segments.count, x, y))
                    minX = min(minX, x); minY = min(minY, y); maxX = max(maxX, x); maxY = max(maxY, y)
                    count = 0
                }
                count += 1
            }
            i += 1 + verb.count
        }
        guard shapes.count > size else { return nil }

        // Rows as high as a part is wide, one from left to right and the next one back.
        let area = max(maxX - minX, 1) * max(maxY - minY, 1)
        let height = (area * Double(size) / Double(shapes.count)).squareRoot()
        let order = shapes.indices.map { i -> (row: Double, x: Double, shape: Int) in
            let row = ((shapes[i].y - minY) / height).rounded(.down)
            return (row, row.truncatingRemainder(dividingBy: 2) == 0 ? shapes[i].x : -shapes[i].x, i)
        }.sorted { $0.row != $1.row ? $0.row < $1.row : $0.x < $1.x }

        let parts = stride(from: 0, to: order.count, by: size).map { start -> CGPath in
            let builder = Builder()
            for item in order[start..<min(start + size, order.count)] {
                builder.add(segments[shapes[item.shape].start..<shapes[item.shape].end])
            }
            return builder.path
        }
        madeParts = parts
        return parts
    }

    private var madeParts: [CGPath]?

    /// Makes a `CGPath` of segments.
    private final class Builder {
        let path = CGMutablePath()
        private(set) var curveCount = 0
        private(set) var hasOnlyCurves = true
        private var start = CGPoint.zero
        private var last = CGPoint.zero

        func add(_ words: ArraySlice<UInt32>) {
            var i = words.startIndex
            while i < words.endIndex {
                let verb = DrawListVerb(rawValue: words[i])!
                func point(_ k: Int) -> CGPoint { return words.point(at: i + 1 + 2 * k) }
                switch verb {
                case .move:
                    start = point(0)
                    last = start
                    path.move(to: start)
                case .line:
                    let to = point(0)
                    // A line without a length is none, as in zrender: it would get caps. Neither is one to NaN.
                    if abs(to.x - last.x) > 0 || abs(to.y - last.y) > 0 {
                        path.addLine(to: to)
                        last = to
                        hasOnlyCurves = false
                    }
                case .quad:
                    last = point(1)
                    path.addQuadCurve(to: last, control: point(0))
                    hasOnlyCurves = false
                case .cubic:
                    last = point(2)
                    path.addCurve(to: last, control1: point(0), control2: point(1))
                    curveCount += 1
                case .close:
                    last = start
                    path.closeSubpath()
                    hasOnlyCurves = false
                }
                i += 1 + verb.count
            }
        }
    }
}

extension DrawListVerb {
    /// The number of the words of its points
    var count: Int {
        switch self {
        case .move, .line: return 2
        case .quad: return 4
        case .cubic: return 6
        case .close: return 0
        }
    }
}

private extension RandomAccessCollection where Element == UInt32, Index == Int {
    func point(at i: Int) -> CGPoint {
        return CGPoint(x: Double(Float(bitPattern: self[i])), y: Double(Float(bitPattern: self[i + 1])))
    }
}

#endif

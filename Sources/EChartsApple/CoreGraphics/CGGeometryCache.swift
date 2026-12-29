// EChartsApple — the paths of a scene as `CGPath`, kept between frames. Hand-written, not a translation.
// No CGContext or scene state is retained.

import Foundation
#if canImport(QuartzCore)
import CoreGraphics
import RenderCore
import ZRenderKit

/// The compiled geometry of one `PathProxy`.
final class CGGeometry {
    let path: CGPath
    /// The path is a line of many curves that runs up and down over and over: a `smooth` line of a large data set.
    /// See `strokeStrips(_:_:)`.
    let isDenseCurve: Bool
    private var isAlongX = true
    private var cachedStrips: (ctm: CGAffineTransform, margin: Double, strips: [Strip])?

    init(_ rebuilder: CGPathRebuilder) {
        path = rebuilder.path.copy()!
        guard rebuilder.curveCount >= 512, !rebuilder.hasOtherSegments else {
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

/// Owned by one painter, used on its rendering thread.
public final class CGGeometryCache {

    private let compiled: PathCache<CGGeometry>

    public init(maxEntries: Int = 2048, maxCommands: Int = 1_000_000) {
        compiled = PathCache(maxEntries: maxEntries, maxCommands: maxCommands)
    }

    /// See `PathCache.reserve`.
    public func reserve(_ pathCount: Int) {
        compiled.reserve(pathCount)
    }

    public func path(for proxy: PathProxy, percent: Double = 1) -> CGPath {
        return geometry(for: proxy, percent: percent).path
    }

    func geometry(for proxy: PathProxy, percent: Double) -> CGGeometry {
        return compiled.value(for: proxy, percent: percent) {
            let rebuilder = CGPathRebuilder()
            proxy.rebuildPath(rebuilder, percent)
            return CGGeometry(rebuilder)
        }
    }

    private struct ChunkEntry {
        weak var first: PathProxy?
        let lengths: [Double]
        let commands: [ContiguousArray<Double>]
        let paths: [CGPath]
    }
    private static let maxChunkLists = 32
    private var chunkLists: [ObjectIdentifier: ChunkEntry] = [:]
    private var chunkOrder: [ObjectIdentifier] = []

    /// The compiled chunks of a large-symbol path (`Path.largeSymbolPathChunks`), kept as ONE entry
    /// per chunk list: a series of thousands of chunks must not evict every other path of the scene.
    /// A path hands out new proxies whenever its geometry changes, so a list is matched by its first
    /// proxy and every chunk's command buffer (O(1) per chunk while the buffers are unchanged).
    public func paths(forChunks chunks: [PathProxy]) -> [CGPath] {
        guard let first = chunks.first else { return [] }
        let key = ObjectIdentifier(first)
        if let entry = chunkLists[key], entry.first === first, entry.commands.count == chunks.count,
           chunks.indices.allSatisfy({ entry.lengths[$0] == chunks[$0].len() && entry.commands[$0] == chunks[$0].data }) {
            return entry.paths
        }
        let paths = chunks.map { proxy -> CGPath in
            let rebuilder = CGPathRebuilder()
            proxy.rebuildPath(rebuilder, 1)
            return rebuilder.path.copy()!
        }
        if chunkLists.updateValue(ChunkEntry(first: first, lengths: chunks.map { $0.len() },
                                             commands: chunks.map { $0.data }, paths: paths), forKey: key) == nil {
            chunkOrder.append(key)
        }
        // Drop lists whose path is gone, then the oldest beyond the bound.
        removeDeadChunkLists()
        while chunkOrder.count > Self.maxChunkLists {
            chunkLists.removeValue(forKey: chunkOrder.removeFirst())
        }
        return paths
    }

    /// See `PathCache.removeUnused`.
    public func removeUnused() {
        compiled.removeUnused()
        removeDeadChunkLists()
    }

    private func removeDeadChunkLists() {
        chunkOrder.removeAll { key in
            guard chunkLists[key]?.first == nil else { return false }
            chunkLists.removeValue(forKey: key)
            return true
        }
    }

    /// For tests.
    var count: Int { return compiled.count + chunkLists.count }

    public func removeAll() {
        chunkLists.removeAll()
        chunkOrder.removeAll()
        compiled.removeAll()
    }
}

#endif

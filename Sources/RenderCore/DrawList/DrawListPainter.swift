// RenderCore — the painter of a chart whose host replays draw lists. Hand-written, not a translation.
//
// It has the layers of zrender's canvas painter that keep pixels from frame to frame: a zlevel with motion blur
// (canvas/Layer.ts) and an `IncrementalDisplayable`. They are surfaces of the host.

import Foundation
import ZRenderKit

/// The container of a chart that takes its frames as draw lists. See DrawListFormat.swift.
public protocol DrawListHost: ZRenderHost {
    /// The words are only valid during the call if they are handed on as a pointer.
    func present(_ frame: ContiguousArray<UInt32>)
}

public final class DrawListPainter: PainterBase {

    public private(set) var storage: Storage?
    public var type: String { return "canvas" }
    public private(set) var dpr: Double

    private var width: Double
    private var height: Double
    private var background: RGBAColor?
    private let present: (ContiguousArray<UInt32>) -> Void
    private let recorder: DrawListRecorder
    private var drawnElements = DrawnElements()
    /// Nothing was sent since the last change of the size, the background or a layer.
    private var needsFrame = true

    // MARK: Surfaces

    private var lastSurface = 0
    private var layerConfigs: [Double: LayerConfig] = [:]
    /// The surface of a zlevel with motion blur.
    private var layerSurfaces: [Double: Int] = [:]

    /// What an `IncrementalDisplayable` has painted so far.
    private struct RetainedSurface {
        /// Weak: the surface must not keep the element alive, and an element allocated later at the same address
        /// must not inherit it.
        weak var owner: IncrementalDisplayable?
        var id: Int
        var drawnInThisRefresh: Bool
    }
    private var incrementalSurfaces: [ObjectIdentifier: RetainedSurface] = [:]

    public init(width: Double, height: Double, dpr: Double, present: @escaping (ContiguousArray<UInt32>) -> Void) {
        self.width = width
        self.height = height
        self.dpr = dpr
        self.present = present
        self.recorder = DrawListRecorder(width: width, height: height, dpr: dpr)
    }

    /// The registry's constructor: `new Painter(root, storage, opts, id)` in zrender's `init`. `dom` has to be a
    /// `DrawListHost`.
    public convenience init(_ dom: Any?, _ storage: Storage, _ opts: ZRenderInitOpt?, _ id: Double) {
        let host = dom as? DrawListHost
        self.init(
            width: opts?.width ?? host?.width ?? 0, height: opts?.height ?? host?.height ?? 0,
            dpr: opts?.devicePixelRatio ?? host?.devicePixelRatio ?? 1,
            present: { [weak host] in host?.present($0) }
        )
        self.storage = storage
    }

    /// The host has lost what it got so far. Draw the next frame completely.
    ///
    /// What an `IncrementalDisplayable` has painted is gone, because its elements are not kept.
    public func resetResources() {
        recorder.resetResources()
        layerSurfaces.removeAll()
        incrementalSurfaces.removeAll()
        invalidate()
    }

    private func invalidate() {
        drawnElements.removeAll()
        needsFrame = true
    }

    // MARK: PainterBase

    public func refresh(_ displayList: [Displayable]) {
        let unchanged = drawnElements.unchangedCount(displayList)
        if !needsFrame && layerConfigs.isEmpty && drawnElements.isSame(displayList, unchangedCount: unchanged) { return }

        recorder.reserve(displayList.count)
        let firstIncremental = drawLayers(displayList)
        dropUnusedSurfaces()
        needsFrame = false
        drawnElements.didDraw(displayList, firstIncremental: firstIncremental)
        present(recorder.takeFrame(background: background))
    }

    /// Everything goes into the frame, except for the zlevels with motion blur.
    private func drawLayers(_ list: [Displayable]) -> Int {
        if layerConfigs.isEmpty {
            return drawDisplayList(list, into: recorder, drawIncremental: drawIncremental)
        }
        // The display list is sorted, so the elements of one zlevel are contiguous.
        var present: Set<Double> = []
        var start = 0
        while start < list.count {
            let zlevel = list[start].zlevel
            var end = start + 1
            while end < list.count, list[end].zlevel == zlevel { end += 1 }
            let elements = Array(list[start..<end])
            present.insert(zlevel)
            if let config = layerConfigs[zlevel] {
                let id = layerSurfaces[zlevel] ?? newSurface()
                layerSurfaces[zlevel] = id
                recorder.updateSurface(id, clear: config.lastFrameAlpha <= 0, fade: config.lastFrameAlpha) { layer in
                    drawDisplayList(elements, into: layer, drawIncremental: drawIncremental)
                }
                recorder.drawSurface(id)
            }
            else {
                drawDisplayList(elements, into: recorder, drawIncremental: drawIncremental)
            }
            start = end
        }
        for (zlevel, id) in layerSurfaces where !present.contains(zlevel) {
            layerSurfaces[zlevel] = nil
            recorder.deleteSurface(id)
        }
        return 0
    }

    private func newSurface() -> Int {
        lastSurface += 1
        return lastSurface
    }

    /// Only the elements that the last flush did not have are drawn, on a surface that keeps the others. That is what
    /// lets a series of a million points appear in steps.
    private func drawIncremental(_ inc: IncrementalDisplayable, into canvas: DrawListRecorder) {
        let key = ObjectIdentifier(inc)
        let id: Int
        if let existing = incrementalSurfaces[key], existing.owner === inc {
            id = existing.id
        }
        else {
            if let stale = incrementalSurfaces[key] { recorder.deleteSurface(stale.id) }
            id = newSurface()
        }
        incrementalSurfaces[key] = RetainedSurface(owner: inc, id: id, drawnInThisRefresh: true)

        // clearDisplaybles() → notClear == false
        let clear = inc.notClear == false
        inc.notClear = true
        canvas.updateSurface(id, clear: clear, fade: 1) { drawPendingDisplayables(inc, into: $0) }
        inc.innerAfterBrush()
        inc.clearTemporalDisplayables()
        canvas.drawSurface(id)
    }

    private func dropUnusedSurfaces() {
        // An element that is merely hidden keeps its surface: what it has painted cannot be drawn again.
        for (key, surface) in incrementalSurfaces {
            if surface.drawnInThisRefresh || surface.owner?.__zr != nil {
                incrementalSurfaces[key]!.drawnInThisRefresh = false
            }
            else {
                incrementalSurfaces[key] = nil
                recorder.deleteSurface(surface.id)
            }
        }
    }

    private func dropAllSurfaces() {
        for id in layerSurfaces.values { recorder.deleteSurface(id) }
        for surface in incrementalSurfaces.values { recorder.deleteSurface(surface.id) }
        layerSurfaces.removeAll()
        incrementalSurfaces.removeAll()
    }

    /// upstream painter.configLayer(zLevel, config)
    public func configLayer(_ zLevel: Double, _ config: Any?) {
        guard let config = config as? LayerConfig else { return }
        if config.motionBlur {
            layerConfigs[zLevel] = config
        }
        else {
            layerConfigs[zLevel] = nil
            if let id = layerSurfaces.removeValue(forKey: zLevel) { recorder.deleteSurface(id) }
        }
        invalidate()
    }

    public func resize(_ width: Double?, _ height: Double?, _ dpr: Double?) {
        let size = (width ?? self.width, height ?? self.height, dpr ?? self.dpr)
        if size == (self.width, self.height, self.dpr) { return }
        (self.width, self.height, self.dpr) = size
        recorder.resize(width: size.0, height: size.1, dpr: size.2)
        // They have the pixels of the old size.
        dropAllSurfaces()
        invalidate()
    }

    /// TODO: upstream also accepts a gradient or pattern here (canvas/Layer.ts `clear`). ECharts' scene
    /// background element still draws those.
    public func setBackgroundColor(_ backgroundColor: Any?) {
        switch backgroundColor {
        case let css as String: background = RGBAColor(css: css)
        case let color as ZRColor: background = RGBAColor(color)
        default: background = nil
        }
        invalidate()
    }

    public func clear() {
        dropAllSurfaces()
        invalidate()
        present(recorder.takeFrame(background: background))
    }

    public func getWidth() -> Double { return width }
    public func getHeight() -> Double { return height }
    public func getViewportRoot() -> Any? { return nil }

    public func dispose() {
        dropAllSurfaces()
        layerConfigs.removeAll()
        storage = nil
    }
}

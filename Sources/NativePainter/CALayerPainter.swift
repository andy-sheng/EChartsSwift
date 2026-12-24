// NativePainter — fresh native renderer (Core Graphics / Core Animation).
// This is NOT a translation of zrender's CanvasPainter/Layer. It is a hand-written backend.
//
// CALayerPainter is the painter a live `ZRender` drives: each refresh draws the display list into a
// new bitmap with `CGRenderer` and publishes it as the contents of a `CALayer`. How a display list is
// drawn lives in ApplePainterSupport's CGSceneRenderer.swift; this file owns the surfaces — the frame,
// one sublayer per zlevel when motion blur is configured, and the retained bitmaps of incremental
// elements. `renderToImage(group:size:)` (ApplePainterSupport) draws one frame the same way without a
// layer.

import Foundation
#if canImport(CoreGraphics) && canImport(QuartzCore)
import CoreGraphics
import QuartzCore
import ZRenderKit
import ApplePainterSupport

// MARK: - CALayerPainter

public final class CALayerPainter: Painter {

    /// The element tree of the `ZRender` that created this painter from the registry; `nil` for a
    /// painter handed to `ZRenderKit.init` or driven directly with `refresh(_:)`.
    public private(set) var storage: Storage?

    public var type: String { "canvas" }

    /// The layer that hosts the rendered scene. Add it to a view's layer for on-screen display.
    public let rootLayer: CALayer

    /// Device pixels per point. Change it with `resize`.
    public private(set) var dpr: Double

    /// Logical (point) size of the drawing surface. Change it with `resize`.
    public private(set) var surfaceSize: CGSize

    /// Background fill of the frame (nil = transparent).
    public var backgroundColor: CGColor? {
        didSet { _forgetFrame() }
    }

    /// The Core Graphics paths of the drawn elements, shared by every surface this painter draws into.
    let _geometryCache = CGGeometryCache()
    private var _frameRenderer: CGRenderer?

    // ---- Per-zlevel LAYERS (faithful to zrender's one-canvas-per-zlevel model, canvas/Layer.ts). ----
    // A chart that calls `configLayer(zlevel, {motionBlur})` (only the lines flying-trail effect does)
    // switches `refresh` from the single-buffer fast path to a per-zlevel path: each distinct zlevel is
    // composited into its OWN transparent CALayer sublayer of `rootLayer`, and motion-blur (the previous
    // frame retained at `lastFrameAlpha`) applies ONLY to the configured zlevel's sublayer — so the effect
    // trail fades on its own layer while the axes/grid/other series (a lower zlevel) stay crisp. Charts
    // that never call configLayer keep the single `rootLayer.contents` bitmap.
    private var _layerConfigs: [Double: LayerConfig] = [:]
    private var _zSublayers: [Double: CALayer] = [:]
    private var _zLastFrame: [Double: CGImage] = [:]   // per-zlevel motion-blur retained frame

    /// The pixels an `IncrementalDisplayable` has painted so far. See `drawIncrementalRetained`.
    private struct RetainedBitmap {
        /// Weak: the bitmap must not keep the element alive, and an element allocated later at the
        /// same address must not inherit it.
        weak var owner: IncrementalDisplayable?
        var renderer: CGRenderer
        var drawnInThisRefresh: Bool
    }
    private var _incrementalLayers: [ObjectIdentifier: RetainedBitmap] = [:]

    // ---- What the last frame drew, to not draw it again (see `_singleLayerRefresh`). ----
    /// The elements that the last frame drew before the first incremental one. An incremental element draws
    /// something else each time.
    private var _drawnElements: ContiguousArray<ObjectIdentifier> = []
    /// The last frame drew nothing else.
    private var _drewOnlyThese = false
    private var _keptPixels: KeptPixels?
    /// Keep the pixels of elements that did not change if drawing them took longer than this (in seconds).
    var _keepPixelsThreshold: CFTimeInterval = 0.002

    /// The pixels of a surface when only the first `elementCount` elements were drawn.
    private final class KeptPixels {
        let elementCount: Int
        private let bytes: UnsafeMutableRawPointer
        private let byteCount: Int

        init?(_ ctx: CGContext, elementCount: Int) {
            guard let data = ctx.data else { return nil }
            self.elementCount = elementCount
            self.byteCount = ctx.bytesPerRow * ctx.height
            self.bytes = .allocate(byteCount: byteCount, alignment: 16)
            bytes.copyMemory(from: data, byteCount: byteCount)
        }

        func copy(to ctx: CGContext) -> Bool {
            guard let data = ctx.data, ctx.bytesPerRow * ctx.height == byteCount else { return false }
            data.copyMemory(from: bytes, byteCount: byteCount)
            return true
        }

        deinit { bytes.deallocate() }
    }

    private func _forgetFrame() {
        _drawnElements = []
        _drewOnlyThese = false
        _keptPixels = nil
    }

    public init(size: CGSize, dpr: Double? = nil, backgroundColor: CGColor? = nil) {
        installNativePlatformAPI()
        self.surfaceSize = size
        self.dpr = dpr ?? defaultDPR()
        self.backgroundColor = backgroundColor
        self.rootLayer = CALayer()
        _configure(rootLayer)
    }

    /// The registry's constructor: `new Painter(root, storage, opts, id)` in zrender's `init`.
    public convenience init(_ dom: Any?, _ storage: Storage,
                            _ opts: ZRenderInitOpt?, _ id: Double) {
        let host = dom as? ZRenderHost
        self.init(size: CGSize(width: opts?.width ?? host?.width ?? 0,
                               height: opts?.height ?? host?.height ?? 0),
                  dpr: opts?.devicePixelRatio ?? host?.devicePixelRatio)
        self.storage = storage
    }

    public static func register() {
        ZRenderKit.registerPainter("canvas") { CALayerPainter($0, $1, $2, $3) }
    }

    /// Core Animation raises an exception for a layer geometry that is not finite.
    private var _layerFrame: CGRect {
        guard surfaceSize.width.isFinite && surfaceSize.height.isFinite else { return .zero }
        return CGRect(origin: .zero, size: surfaceSize)
    }

    private func _configure(_ layer: CALayer) {
        layer.frame = _layerFrame
        layer.contentsScale = CGFloat(dpr)
        layer.actions = CALayerPainter.noImplicitActions
        #if canImport(AppKit) && !canImport(UIKit)
        // AppKit CALayers are y-up by default; flip so sublayers and hosted content use zrender's
        // y-down space, matching iOS / canvas.
        layer.isGeometryFlipped = true
        #endif
    }

    // MARK: Surfaces

    /// A new transparent bitmap of the surface size. `prepare` draws below the scene, in raw pixels.
    private func makeSurface(prepare: (CGContext, CGRect) -> Void = { _, _ in }) -> CGRenderer? {
        return CGRenderer(size: surfaceSize, dpr: dpr, geometryCache: _geometryCache, prepare: prepare)
    }

    private func _fillBackground(_ ctx: CGContext, _ rect: CGRect) {
        guard let bg = backgroundColor else { return }
        ctx.setFillColor(bg)
        ctx.fill(rect)
    }

    // MARK: The `Painter` seam: one frame drawn by the caller

    public func beginFrame() -> Renderer {
        if let renderer = makeSurface(prepare: _fillBackground) {
            _frameRenderer = renderer
            return renderer
        }
        // No bitmap can have this size (NaN, or beyond what Core Graphics allocates). The seam has to
        // return a renderer; draw into a pixel that is never published.
        _frameRenderer = nil
        return CGRenderer(size: CGSize(width: 1, height: 1), dpr: 1)!
    }

    public func endFrame() {
        guard let renderer = _frameRenderer else { return }
        _frameRenderer = nil
        if let image = renderer.ctx.makeImage() {
            rootLayer.contents = image
        }
    }

    /// Core Animation's implicit actions, off for every layer this painter owns. `contents` has a
    /// default animation — a ~0.25s cross-fade — so assigning a new frame would dissolve it over the
    /// previous one: a one-off repaint (drag a dataZoom with chart animation off) visibly GHOSTS the
    /// old chart under the new one. Canvas has no such behaviour, and neither does CAMetalLayer.
    static let noImplicitActions: [String: CAAction] = [
        "contents": NSNull(), "bounds": NSNull(), "position": NSNull(),
        "sublayers": NSNull(), "onOrderIn": NSNull(), "onOrderOut": NSNull(), "hidden": NSNull()
    ]
}

// MARK: - PainterBase conformance (the ZRender host-facade seam)

/// `CALayerPainter` is the native implementation of ZRenderKit's `PainterBase` — the painter the
/// `ZRender` host facade drives. ZRenderKit cannot import NativePainter (the dependency runs the
/// other way), so the protocol is declared in ZRenderKit and the conformance lives here.
///
/// `refresh(_:)` receives the already-flattened, z-sorted display list, so it paints in order without
/// re-flattening: from `ZRender._refresh`, or from `refresh()`, which takes it from `storage`.
extension CALayerPainter: LayerHostedPainter {

    public func refresh(_ displayList: [Displayable]) {
        _geometryCache.reserve(displayList.count)
        // No per-zlevel motion-blur config → one bitmap for everything. Every chart except the lines
        // flying-trail effect stays here.
        if _layerConfigs.isEmpty {
            if !_zSublayers.isEmpty { _teardownZLayers() }   // a prior frame used layers; revert cleanly
            _singleLayerRefresh(displayList)
        }
        else {
            _forgetFrame()
            _perZLevelRefresh(displayList)
        }
        _pruneIncrementalLayers()
        _geometryCache.removeUnused()
    }

    /// zrender does not paint a layer in which no element is dirty (`_updateLayerStatus`), and a tooltip or the
    /// hovered elements of a large chart are not in the layer of the series at all. Here everything is in one bitmap
    /// that Core Graphics fills on the calling thread, so a large series would be drawn again each time the pointer
    /// moves. An element that changed marks itself dirty, and what follows the pointer is above the series. So the
    /// display list starts with elements that are the same as in the last frame: if they take long, their pixels are
    /// kept and the next frame only draws the elements after them.
    private func _singleLayerRefresh(_ displayList: [Displayable]) {
        var unchanged = 0
        let limit = min(displayList.count, _drawnElements.count)
        while unchanged < limit, ObjectIdentifier(displayList[unchanged]) == _drawnElements[unchanged],
              !_isDirty(displayList[unchanged]) { unchanged += 1 }
        if _drewOnlyThese && unchanged == displayList.count && unchanged == _drawnElements.count
            && rootLayer.contents != nil { return }

        guard let renderer = beginFrame() as? CGRenderer else { return }
        var start = 0
        if let kept = _keptPixels {
            if kept.elementCount <= unchanged && kept.copy(to: renderer.ctx) { start = kept.elementCount }
            else { _keptPixels = nil }
        }
        let startTime = CACurrentMediaTime()
        let firstIncremental = drawDisplayList(
            displayList, from: start, into: renderer, drawIncremental: drawIncrementalRetained,
            pause: unchanged > start ? unchanged : nil,
            onPause: {
                if CACurrentMediaTime() - startTime >= _keepPixelsThreshold {
                    _keptPixels = KeptPixels(renderer.ctx, elementCount: unchanged)
                }
            }
        )
        guard _frameRenderer != nil else { return _forgetFrame() }   // There is no surface of this size.
        endFrame()
        // An image that a platform API of the app still loads does not make its element dirty when it is there.
        defer { if renderer.missedImage { _forgetFrame() } }

        _drawnElements.removeAll(keepingCapacity: true)
        _drawnElements.reserveCapacity(firstIncremental)
        for i in 0..<displayList.count {
            let el = displayList[i]
            if i < firstIncremental { _drawnElements.append(ObjectIdentifier(el)) }
            // canvas/graphic.ts, "Mark as painted". A shape that was not used is still to be built.
            if el.__dirty != 0 { el.__dirty = Double(Int(el.__dirty) & Int(SHAPE_CHANGED_BIT)) }
        }
        _drewOnlyThese = firstIncremental == displayList.count
    }

    private func _isDirty(_ el: Displayable) -> Bool {
        return el.__dirty != 0 && Int(el.__dirty) & (Int(REDRAW_BIT) | Int(STYLE_CHANGED_BIT)) != 0
    }

    /// Faithful per-zlevel render (zrender canvas/Layer.ts): each distinct zlevel composites into its own
    /// transparent sublayer of `rootLayer`; motion-blur (previous frame retained at `lastFrameAlpha`)
    /// applies ONLY to a zlevel that was `configLayer`-ed, so the lines effect trail fades on its own layer
    /// while a lower-zlevel base (axes/grid/other series) stays crisp.
    private func _perZLevelRefresh(_ displayList: [Displayable]) {
        // The single-buffer path may have published a bitmap to rootLayer.contents on a prior frame; clear
        // it so the per-zlevel sublayers are what shows.
        rootLayer.contents = nil

        // The display list is sorted, so the elements of one zlevel are contiguous and the levels ascend.
        var present: Set<Double> = []
        var start = 0
        while start < displayList.count {
            let z = displayList[start].zlevel
            var end = start + 1
            while end < displayList.count, displayList[end].zlevel == z { end += 1 }
            defer { start = end }

            let config = _layerConfigs[z]
            guard let renderer = makeSurface(prepare: { ctx, rect in
                if start == 0 { _fillBackground(ctx, rect) }
                // Motion blur: composite THIS zlevel's previous frame at its lastFrameAlpha.
                if let config = config, config.motionBlur, config.lastFrameAlpha > 0, let prev = _zLastFrame[z] {
                    ctx.saveGState()
                    ctx.setAlpha(CGFloat(config.lastFrameAlpha))
                    ctx.draw(prev, in: rect)
                    ctx.restoreGState()
                }
            }) else { continue }
            drawDisplayList(
                Array(displayList[start..<end]), into: renderer, drawIncremental: drawIncrementalRetained
            )

            guard let image = renderer.ctx.makeImage() else { continue }
            _zLastFrame[z] = (config?.motionBlur ?? false) ? image : nil

            let sublayer = _ensureSublayer(z)
            sublayer.contents = image
            sublayer.zPosition = CGFloat(present.count)
            present.insert(z)
        }

        // Drop sublayers + retained frames for zlevels no longer present.
        for (z, sublayer) in _zSublayers where !present.contains(z) {
            sublayer.removeFromSuperlayer()
            _zSublayers[z] = nil
            _zLastFrame[z] = nil
        }
    }

    private func _ensureSublayer(_ z: Double) -> CALayer {
        if let s = _zSublayers[z] { return s }
        let s = CALayer()
        _configure(s)
        rootLayer.addSublayer(s)
        _zSublayers[z] = s
        return s
    }

    private func _teardownZLayers() {
        for (_, s) in _zSublayers { s.removeFromSuperlayer() }
        _zSublayers.removeAll()
        _zLastFrame.removeAll()
    }

    /// upstream painter.configLayer(zLevel, config) — per-zlevel motion-blur config. Storing a config with
    /// `motionBlur == true` for any zlevel switches `refresh` to the per-zlevel layer path (see the
    /// `_layerConfigs` note). `motionBlur == false` clears that zlevel's config + retained frame, so a
    /// series that turns its effect OFF (upstream sets `motionBlur:false` on the old zlevel) reverts the
    /// layer to normal clear-each-frame compositing.
    public func configLayer(_ zLevel: Double, _ config: Any?) {
        guard let c = config as? LayerConfig else { return }
        if c.motionBlur {
            _layerConfigs[zLevel] = c
        }
        else {
            _layerConfigs[zLevel] = nil
            _zLastFrame[zLevel] = nil
        }
    }

    /// Test-only: number of live per-zlevel sublayers, and whether a zlevel has a retained motion-blur
    /// frame (proves the trail accumulates on that layer). See LayeredRenderingTests.
    public var _testZSublayerCount: Int { _zSublayers.count }
    public func _testHasRetainedFrame(_ z: Double) -> Bool { _zLastFrame[z] != nil }
    public func _testLayerConfigured(_ z: Double) -> Bool { _layerConfigs[z] != nil }
    public func _testRetainedFrameImage(_ z: Double) -> CGImage? { _zLastFrame[z] }
    public func _testSublayerContents(_ z: Double) -> CGImage? {
        guard let c = _zSublayers[z]?.contents else { return nil }
        return (c as! CGImage)
    }
    var _testIncrementalLayerCount: Int { _incrementalLayers.count }

    /// Render an `IncrementalDisplayable` through a per-element RETAINED device-pixel bitmap: only its
    /// *pending* displayables (the new ones since the last flush, via `eachPendingDisplayable`) are
    /// drawn into the persistent bitmap, then the whole bitmap is composited into the frame in raw pixel
    /// space. So already-drawn dots are never repainted — the per-frame cost stays O(pending), which is
    /// what lets the incremental demo run at the html's real per-frame batch. `clearDisplaybles()`
    /// (notClear == false) wipes the bitmap.
    private func drawIncrementalRetained(_ inc: IncrementalDisplayable, into cg: CGRenderer) {
        let key = ObjectIdentifier(inc)
        let retained: CGRenderer
        if let existing = _incrementalLayers[key], existing.owner === inc {
            retained = existing.renderer
            _incrementalLayers[key]!.drawnInThisRefresh = true
        }
        else {
            guard let fresh = makeSurface() else { return }
            _incrementalLayers[key] = RetainedBitmap(owner: inc, renderer: fresh, drawnInThisRefresh: true)
            retained = fresh
        }
        let ctx = retained.ctx
        let pixels = CGRect(x: 0, y: 0, width: ctx.width, height: ctx.height)

        // clearDisplaybles() → notClear == false: wipe the retained pixels, then consume the signal.
        if inc.notClear == false {
            ctx.saveGState()
            ctx.concatenate(ctx.ctm.inverted())            // raw pixel space
            ctx.clear(pixels)
            ctx.restoreGState()
            inc.notClear = true
        }

        // Draw ONLY the pending displayables into the retained bitmap (blend/transform preserved), then
        // advance the cursor and drop the temp LIST (its pixels remain baked into the bitmap).
        drawPendingDisplayables(inc, into: retained)
        inc.innerAfterBrush()
        inc.clearTemporalDisplayables()

        // Composite the accumulated bitmap into the frame, 1:1 in raw pixel space.
        if let image = ctx.makeImage() {
            cg.ctx.saveGState()
            cg.ctx.concatenate(cg.ctx.ctm.inverted())
            cg.ctx.draw(image, in: pixels)
            cg.ctx.restoreGState()
        }
    }

    /// The window moved to a screen with another scale. The app did not ask for that and will not add the
    /// content again, so keep what has been painted.
    private func _rescaleIncrementalLayers() {
        for (key, entry) in _incrementalLayers {
            guard let image = entry.renderer.ctx.makeImage(), let surface = makeSurface() else {
                _incrementalLayers[key] = nil
                continue
            }
            let ctx = surface.ctx
            ctx.saveGState()
            ctx.concatenate(ctx.ctm.inverted())            // raw pixel space
            ctx.interpolationQuality = .high
            ctx.draw(image, in: CGRect(x: 0, y: 0, width: ctx.width, height: ctx.height))
            ctx.restoreGState()
            _incrementalLayers[key]!.renderer = surface
        }
    }

    /// Each retained bitmap is as large as the surface, so drop those whose element is gone. An element
    /// that is merely hidden keeps its bitmap: what it has painted cannot be drawn again.
    private func _pruneIncrementalLayers() {
        if _incrementalLayers.isEmpty { return }
        _incrementalLayers = _incrementalLayers.filter { _, entry in
            entry.drawnInThisRefresh || entry.owner?.__zr != nil
        }
        for key in _incrementalLayers.keys { _incrementalLayers[key]!.drawnInThisRefresh = false }
    }

    public func resize(_ width: Double?, _ height: Double?, _ dpr: Double?) {
        let size = CGSize(width: width ?? Double(surfaceSize.width), height: height ?? Double(surfaceSize.height))
        let dpr = dpr ?? self.dpr
        // Hosts report their size on every layout pass; the retained pixels must survive those that
        // change nothing.
        if size == surfaceSize && dpr == self.dpr { return }
        let isSameSize = size == surfaceSize
        surfaceSize = size
        self.dpr = dpr
        _forgetFrame()
        rootLayer.bounds = _layerFrame
        rootLayer.contentsScale = CGFloat(dpr)
        for (_, sublayer) in _zSublayers {
            sublayer.frame = _layerFrame
            sublayer.contentsScale = CGFloat(dpr)
        }
        // Retained pixels are sized and laid out for the old surface.
        _zLastFrame.removeAll()
        if isSameSize { _rescaleIncrementalLayers() } else { _incrementalLayers.removeAll() }
    }

    public func setBackgroundColor(_ backgroundColor: Any?) {
        self.backgroundColor = solidBackground(backgroundColor)
        rootLayer.isOpaque = (self.backgroundColor?.alpha ?? 0) >= 1
    }

    public func clear() {
        _geometryCache.removeAll()
        _forgetFrame()
        rootLayer.contents = nil
        _teardownZLayers()
        _incrementalLayers.removeAll()
    }

    public func getWidth() -> Double {
        return Double(surfaceSize.width)
    }

    public func getHeight() -> Double {
        return Double(surfaceSize.height)
    }

    /// The host layer the scene is rendered into — the native equivalent of zrender's DOM
    /// `getViewportRoot()`. `NativeChartHost` adds it as a sublayer of its backing layer.
    public func getViewportRoot() -> Any? {
        return rootLayer
    }

    public func dispose() {
        clear()
        _layerConfigs.removeAll()
        storage = nil
    }
}

#endif

// RenderCore — draws a display list on a canvas. Hand-written, not a translation.
//
// What happens to one element, and which state outlives it, follows zrender/src/canvas/graphic.ts `brush`; the
// order of the layers follows canvas/Painter.ts. Every painter, snapshot and draw list goes through this file.

import Foundation
import ZRenderKit

// MARK: - Display list

/// Flatten a scene-graph root into its display list in paint order, through a `Storage` of its own: the
/// transforms, attached texts, guide lines, decals and clip chains are those a live `ZRender` would use.
public func flattenDisplayList(_ root: Element) -> [Displayable] {
    let storage = Storage()
    storage.addRoot(root)
    return storage.getDisplayList(true)
}

/// Draw the scene rooted at `root`, in display-list order.
public func renderScene<Canvas: SceneCanvas>(_ root: Element, into canvas: Canvas) {
    drawDisplayList(flattenDisplayList(root), into: canvas)
}

/// Draw an already flattened and sorted display list.
public func drawDisplayList<Canvas: SceneCanvas>(_ list: [Displayable], into canvas: Canvas) {
    drawDisplayList(list, into: canvas, drawIncremental: drawPendingDisplayables)
}

/// zrender splits each zlevel containing ordinary `Displayable.incremental != 0` elements into three
/// physical canvases: normal-below, one transparent incremental canvas, and normal-above. This is
/// visually observable with low-opacity additive strokes: drawing every incremental batch directly
/// onto an opaque chart background produces a brighter result. Reconstruct those three layers inside the
/// final surface so both live rendering and deterministic snapshots preserve CanvasPainter's composition
/// semantics.
///
/// `drawIncremental` paints an `IncrementalDisplayable`: all its pending elements for a one-off
/// frame, or through a retained bitmap in a live painter.
///
/// A painter that kept the pixels of the first `start` elements draws the rest only. When the first `pause`
/// elements are drawn and nothing else, `onPause` is called. Neither may be beyond the first incremental element,
/// whose index (or the number of elements) is returned.
@discardableResult
public func drawDisplayList<Canvas: SceneCanvas>(
    _ list: [Displayable],
    from start: Int = 0,
    into canvas: Canvas,
    drawIncremental: @escaping (IncrementalDisplayable, Canvas) -> Void,
    pause: Int? = nil,
    onPause: () -> Void = {}
) -> Int {
    var firstIncrementalOfList = list.count
    func isOrdinaryIncremental(_ element: Displayable) -> Bool {
        element.incremental != 0 && !(element is IncrementalDisplayable)
    }

    var brush = DisplayListBrush(canvas, drawIncremental: drawIncremental)

    var start = start
    while start < list.count {
        let zlevel = list[start].zlevel
        var end = start
        var firstIncremental: Int?
        while end < list.count, list[end].zlevel == zlevel {
            if firstIncremental == nil, isOrdinaryIncremental(list[end]) { firstIncremental = end }
            end += 1
        }

        for i in start..<(firstIncremental ?? end) {
            if i == pause {
                brush.finish()
                onPause()
            }
            brush.draw(list[i])
            if brush.drewIncremental { firstIncrementalOfList = min(firstIncrementalOfList, i) }
        }
        if let firstIncremental = firstIncremental {
            firstIncrementalOfList = min(firstIncrementalOfList, firstIncremental)
            // The layer is composited over the whole surface, outside any element's clip.
            brush.finish()
            canvas.drawLayer { layer in
                var layerBrush = DisplayListBrush(layer, drawIncremental: drawIncremental)
                for i in firstIncremental..<end where isOrdinaryIncremental(list[i]) { layerBrush.draw(list[i]) }
                layerBrush.finish()
            }
            for i in firstIncremental..<end where !isOrdinaryIncremental(list[i]) { brush.draw(list[i]) }
        }
        start = end
    }
    brush.finish()
    return firstIncrementalOfList
}

/// Draw one `Displayable` with its clip. For several elements use `drawDisplayList`, which applies a
/// clip they share only once.
public func drawDisplayable<Canvas: SceneCanvas>(_ el: Displayable, into canvas: Canvas) {
    // `el` need not come from a freshly updated display list.
    _ = el.getComputedTransform()
    if let inc = el as? IncrementalDisplayable { inc.update() }
    var brush = DisplayListBrush(canvas, drawIncremental: drawPendingDisplayables)
    brush.draw(el)
    brush.finish()
}

/// All elements an `IncrementalDisplayable` has not painted yet (upstream `brushIncremental`), which
/// for an offscreen frame is everything it holds.
public func drawPendingDisplayables<Canvas: SceneCanvas>(_ inc: IncrementalDisplayable, into canvas: Canvas) {
    var brush = DisplayListBrush(canvas, drawIncremental: drawPendingDisplayables)
    inc.eachPendingDisplayable { brush.draw($0) }
    brush.finish()
}

// MARK: - Brush

/// Draws elements one after another into one canvas. Keeps the clip of the previous element while the
/// next one has the same clip chain (upstream `BrushScope` / `isClipPathChanged`). A clip that is not a
/// rectangle costs far more than a typical element, so a group clip must not be applied again for each child.
///
/// The elements' transforms have to be up to date. Call `finish()` after the last element.
private struct DisplayListBrush<Canvas: SceneCanvas> {

    private let canvas: Canvas
    private let drawIncremental: (IncrementalDisplayable, Canvas) -> Void
    private let viewWidth: Double
    private let viewHeight: Double

    /// The clip chain in effect. When it is not empty the canvas has one saved state for it.
    private var activeClips: [Path] = []
    /// Nothing can show through the active clip, so the elements are skipped.
    private var allClipped = false
    private(set) var drewIncremental = false

    init(_ canvas: Canvas, drawIncremental: @escaping (IncrementalDisplayable, Canvas) -> Void) {
        self.canvas = canvas
        self.drawIncremental = drawIncremental
        self.viewWidth = canvas.surfaceWidth
        self.viewHeight = canvas.surfaceHeight
    }

    mutating func draw(_ el: Displayable) {
        if !el.shouldBePainted(viewWidth, viewHeight, false, false) { return }

        setClips(clipChain(el))
        if allClipped { return }

        if let p = el as? Path {
            drawPath(p, into: canvas)
        }
        else if let t = el as? TSpan {
            drawTSpan(t, into: canvas)
        }
        else if let img = el as? ZRImage {
            drawZRImage(img, into: canvas)
        }
        else if let inc = el as? IncrementalDisplayable {
            drewIncremental = true
            drawIncremental(inc, canvas)
        }
        // else: unknown Displayable — nothing to paint.
    }

    mutating func finish() {
        if !activeClips.isEmpty { canvas.restore() }
        activeClips = []
        allClipped = false
    }

    private mutating func setClips(_ clips: [Path]) {
        if clips.count == activeClips.count && zip(clips, activeClips).allSatisfy({ $0 === $1 }) { return }
        finish()
        if clips.isEmpty { return }
        // The clips are in global space, so this runs at the base transform, before that of any element.
        canvas.save()
        activeClips = clips
        for clip in clips {
            allClipped = allClipped || clip.isZeroArea()
            canvas.clip(clip.getCachedPathProxy(false), clip.transform)
        }
    }
}

/// The clips that apply to `el`: those of its ancestors and its own, as resolved by `Storage` into
/// `__clipPaths`. An element that never went through a `Storage` (drawn directly, or a child of an
/// `IncrementalDisplayable`) only has its own.
private func clipChain(_ el: Displayable) -> [Path] {
    if let chain = el.__clipPaths { return chain }
    if !el.ignoreClip, let clip = el.getClipPath() {
        _ = clip.getComputedTransform()
        return [clip]
    }
    return []
}

// MARK: - Elements

/// Symbols per chunk for `largeSymbolPathChunks` (step 2b of `drawPath`).
private let largeSymbolChunkSize = 8

private func drawPath<Canvas: SceneCanvas>(_ p: Path, into canvas: Canvas) {
    guard let style = p.pathStyle, let paint = PaintStyle(p) else { return }

    canvas.save()
    defer { canvas.restore() }

    // 1. World transform, global alpha, shadow and blend mode.
    let shadow = ShadowStyle(
        blur: style.shadowBlur, offsetX: style.shadowOffsetX, offsetY: style.shadowOffsetY, color: style.shadowColor
    )
    let blend = BlendMode(style.blend)
    bindState(p, opacity: paint.opacity, shadow: shadow, blend: blend, into: canvas)
    let composited = paint.opacity != 1 || shadow != nil || blend != .sourceOver

    // 2a. Large-symbol boost (zrender LargeSymbolDraw.afterBrush): a tiny-symbol large path fills
    //     each datum as its own rect instead of one giant N-sub-path path — see the base Path's
    //     `largeSymbolBoostRects()` doc. Compound rectangles are composited as one fill; scatter retains
    //     one fill per point to preserve alpha accumulation.
    //     The rects are element-local, so the world transform applied above (step 1) carries them into
    //     surface space exactly as the normal geometry. Fill only (upstream boost issues no stroke).
    if p.largeRectsAreCompound, let outline = p.largeCompoundOutline() {
        canvas.setPath(outline, percent: 1)
        canvas.fill(paint)
        return
    }
    if let boost = p.largeSymbolBoostRects() {
        canvas.fillRects(boost, paint, compound: p.largeRectsAreCompound, composited: composited)
        return
    }

    // 2b. Large-symbol chunks: a large-mode path of symbols too big to boost is filled as bounded
    //     chunks of whole symbols instead of one N-sub-path path — see the base Path's
    //     `largeSymbolPathChunks()` doc. Solid paint only; gradients, patterns and a partial strokePercent
    //     keep the single-path draw below.
    let strokePercent = style.strokePercent ?? 1
    if canvas.prefersPathChunks, strokePercent >= 1,
       paint.fillGradient == nil, paint.fillPattern == nil,
       paint.strokeGradient == nil, paint.strokePattern == nil,
       let chunks = p.largeSymbolPathChunks(largeSymbolChunkSize) {
        canvas.paintChunks(chunks, paint, composited: composited)
        return
    }

    // 2. Geometry: the Path's PathProxy.
    // strokePercent: zrender rebuilds the path to its leading fraction (canvas/graphic.ts:225,
    // `path.rebuildPath(ctx, strokePart ? strokePercent : 1)`); fill and stroke both follow the
    // trimmed geometry ("Not support separate fill and stroke"). Mirror that here.
    let proxy = p.getCachedPathProxy(false)
    // canvas/graphic.ts brushPath, "Update path sx, sy": a line with many points leaves out the segments that are
    // shorter than `segmentIgnoreThreshold`. Upstream sets the dpr after the scale, so its first draw of a path
    // still takes 1 for it; here the first draw is like the following ones.
    if p.segmentIgnoreThreshold > 0 {
        let scale = p.getGlobalScale()
        proxy.setDPR(canvas.deviceScale)
        proxy.setScale(scale[0], scale[1], p.segmentIgnoreThreshold)
    }
    canvas.setPath(proxy, percent: strokePercent < 1 ? strokePercent : 1)

    // 3. Paint, honoring strokeFirst (SVG paint-order).
    if paint.strokeFirst {
        canvas.stroke(paint)
        canvas.fill(paint)
    }
    else {
        canvas.fill(paint)
        canvas.stroke(paint)
    }
}

/// Draw a positioned text run (a `TSpan`). Layout was pre-baked upstream (Contain/text + ZRText).
private func drawTSpan<Canvas: SceneCanvas>(_ t: TSpan, into canvas: Canvas) {
    guard let style = t.tspanStyle, let text = style.text, !text.isEmpty else { return }

    canvas.save()
    defer { canvas.restore() }

    bindState(
        t, opacity: style.opacity ?? 1,
        shadow: ShadowStyle(
            blur: style.shadowBlur, offsetX: style.shadowOffsetX, offsetY: style.shadowOffsetY,
            color: style.shadowColor
        ),
        blend: BlendMode(style.blend), into: canvas
    )
    canvas.drawText(text, x: style.x ?? 0, y: style.y ?? 0, TextStyle(style))
}

/// Set the graphics state every kind of element has. Scoped by the caller's save()/restore().
private func bindState<Canvas: SceneCanvas>(
    _ el: Displayable, opacity: Double, shadow: ShadowStyle?, blend: BlendMode, into canvas: Canvas
) {
    if let world = el.transform { canvas.transform(world) }
    if opacity != 1 { canvas.opacity(opacity) }
    if let shadow = shadow { canvas.shadow(shadow) }
    // Canvas globalCompositeOperation; 'lighter' is the additive blend the incremental demos depend on.
    if blend != .sourceOver { canvas.blend(blend) }
}

/// Draw the image into the dest rect (style.x/y + getWidth/getHeight), honoring the optional source crop.
private func drawZRImage<Canvas: SceneCanvas>(_ img: ZRImage, into canvas: Canvas) {
    guard let style = img.imageStyle else { return }
    // Prefers the decoded `__image`.
    guard let image = img.__image.map({ ImageSource.image($0) }) ?? style.image else { return }

    let dx = style.x ?? 0
    let dy = style.y ?? 0
    let dw = img.getWidth()
    let dh = img.getHeight()
    if dw <= 0 || dh <= 0 { return }

    canvas.save()
    defer { canvas.restore() }

    bindState(
        img, opacity: style.opacity ?? 1,
        shadow: ShadowStyle(
            blur: style.shadowBlur, offsetX: style.shadowOffsetX, offsetY: style.shadowOffsetY,
            color: style.shadowColor
        ),
        blend: BlendMode(style.blend), into: canvas
    )

    // Source crop (sx/sy/sWidth/sHeight) — canvas `drawImage(img, sx, sy, sw, sh, dx, dy, dw, dh)`.
    var source: SceneRect?
    if let sw = style.sWidth, let sh = style.sHeight, sw > 0, sh > 0 {
        source = SceneRect(x: style.sx ?? 0, y: style.sy ?? 0, width: sw, height: sh)
    }
    else if let sx = style.sx, let sy = style.sy, sx != 0, sy != 0, dw > sx, dh > sy {
        // Upstream crops by the drawn size when only the source origin is given.
        source = SceneRect(x: sx, y: sy, width: dw - sx, height: dh - sy)
    }
    canvas.drawImage(image, source: source, in: SceneRect(x: dx, y: dy, width: dw, height: dh))
}

// ApplePainterSupport — shared Core Graphics display-list drawing and host contract.
// Hand-written, not a translation.
//
// Shared by the live painter (CALayerPainter), the snapshot (`renderToImage`) and the Core Graphics
// fallback of the Metal painter. What happens to one element, and which state outlives it, follows
// zrender/src/canvas/graphic.ts `brush`.

import Foundation
#if canImport(CoreGraphics) && canImport(QuartzCore)
import CoreGraphics
import QuartzCore
import ZRenderKit

#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

// MARK: - Display list

/// Flatten a scene-graph root into its display list in paint order, through a `Storage` of its own: the
/// transforms, attached texts, guide lines, decals and clip chains are those a live `ZRender` would use.
public func flattenDisplayList(_ root: Element) -> [Displayable] {
    let storage = Storage()
    storage.addRoot(root)
    return storage.getDisplayList(true)
}

/// Draw the scene rooted at `root` into `renderer`'s context, in display-list order.
public func renderScene(_ root: Element, into renderer: CGRenderer) {
    drawDisplayList(flattenDisplayList(root), into: renderer)
}

/// Draw an already flattened and sorted display list.
public func drawDisplayList(_ list: [Displayable], into renderer: CGRenderer) {
    drawDisplayList(list, into: renderer, drawIncremental: drawPendingDisplayables)
}

/// zrender splits each zlevel containing ordinary `Displayable.incremental != 0` elements into three
/// physical canvases: normal-below, one transparent incremental canvas, and normal-above. This is
/// visually observable with low-opacity additive strokes: drawing every incremental batch directly
/// onto an opaque chart background makes Core Graphics produce a brighter result. Reconstruct those
/// three layers inside the final bitmap so both live rendering and deterministic snapshots preserve
/// CanvasPainter's composition semantics.
///
/// `drawIncremental` paints an `IncrementalDisplayable`: all its pending elements for a one-off
/// frame, or through a retained bitmap in the live painter.
///
/// A painter that kept the pixels of the first `start` elements draws the rest only. When the first `pause`
/// elements are drawn and nothing else, `onPause` is called. Neither may be beyond the first incremental element,
/// whose index (or the number of elements) is returned.
@discardableResult
package func drawDisplayList(
    _ list: [Displayable],
    from start: Int = 0,
    into renderer: CGRenderer,
    drawIncremental: @escaping (IncrementalDisplayable, CGRenderer) -> Void,
    pause: Int? = nil,
    onPause: () -> Void = {}
) -> Int {
    var firstIncrementalOfList = list.count
    func isOrdinaryIncremental(_ element: Displayable) -> Bool {
        element.incremental != 0 && !(element is IncrementalDisplayable)
    }

    var brush = DisplayListBrush(renderer, drawIncremental: drawIncremental)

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
            drawOnTransparentLayer(renderer) { layer in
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

/// Run `draw` on a transparent bitmap with the renderer's size and base transform, then composite it.
private func drawOnTransparentLayer(_ renderer: CGRenderer, _ draw: (CGRenderer) -> Void) {
    let width = renderer.ctx.width
    let height = renderer.ctx.height
    guard width > 0, height > 0,
          let layerContext = CGContext(
            data: nil, width: width, height: height,
            bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
          ) else { return }

    // Match the destination's complete base transform (canvas y-down flip + DPR). Element-local
    // transforms and clips are then applied exactly as on the main context.
    layerContext.concatenate(renderer.ctx.ctm)
    draw(CGRenderer(layerContext, flipped: renderer.flipped, geometryCache: renderer.geometryCache))

    guard let image = layerContext.makeImage() else { return }
    renderer.ctx.saveGState()
    renderer.ctx.concatenate(renderer.ctx.ctm.inverted())
    renderer.ctx.setAlpha(1)
    renderer.ctx.setBlendMode(.normal)
    renderer.ctx.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
    renderer.ctx.restoreGState()
}

/// Draw one `Displayable` with its clip. For several elements use `drawDisplayList`, which applies a
/// clip they share only once.
public func drawDisplayable(_ el: Displayable, into r: CGRenderer) {
    // `el` need not come from a freshly updated display list.
    _ = el.getComputedTransform()
    if let inc = el as? IncrementalDisplayable { inc.update() }
    var brush = DisplayListBrush(r, drawIncremental: drawPendingDisplayables)
    brush.draw(el)
    brush.finish()
}

/// All elements an `IncrementalDisplayable` has not painted yet (upstream `brushIncremental`), which
/// for an offscreen frame is everything it holds.
package func drawPendingDisplayables(_ inc: IncrementalDisplayable, into r: CGRenderer) {
    var brush = DisplayListBrush(r, drawIncremental: drawPendingDisplayables)
    inc.eachPendingDisplayable { brush.draw($0) }
    brush.finish()
}

// MARK: - Brush

/// Draws elements one after another into one renderer. Keeps the clip of the previous element while the
/// next one has the same clip chain (upstream `BrushScope` / `isClipPathChanged`). Core Graphics builds a
/// mask for every clip that is not a rectangle, which costs far more than a typical element, so a group
/// clip must not be applied again for each child.
///
/// The elements' transforms have to be up to date. Call `finish()` after the last element.
private struct DisplayListBrush {

    private let renderer: CGRenderer
    private let drawIncremental: (IncrementalDisplayable, CGRenderer) -> Void
    private let viewWidth: Double
    private let viewHeight: Double

    /// The clip chain in effect. When it is not empty the renderer has one saved state for it.
    private var activeClips: [Path] = []
    /// Nothing can show through the active clip, so the elements are skipped.
    private var allClipped = false
    private(set) var drewIncremental = false

    init(_ renderer: CGRenderer, drawIncremental: @escaping (IncrementalDisplayable, CGRenderer) -> Void) {
        self.renderer = renderer
        self.drawIncremental = drawIncremental
        self.viewWidth = Double(renderer.ctx.width) / renderer.deviceScale
        self.viewHeight = Double(renderer.ctx.height) / renderer.deviceScale
    }

    mutating func draw(_ el: Displayable) {
        if !el.shouldBePainted(viewWidth, viewHeight, false, false) { return }

        setClips(clipChain(el))
        if allClipped { return }

        if let p = el as? Path {
            drawPath(p, into: renderer)
        }
        else if let t = el as? TSpan {
            drawTSpan(t, into: renderer)
        }
        else if let img = el as? ZRImage {
            drawZRImage(img, into: renderer)
        }
        else if let inc = el as? IncrementalDisplayable {
            drewIncremental = true
            drawIncremental(inc, renderer)
        }
        // else: unknown Displayable — nothing to paint.
    }

    mutating func finish() {
        if !activeClips.isEmpty { renderer.restore() }
        activeClips = []
        allClipped = false
    }

    private mutating func setClips(_ clips: [Path]) {
        if clips.count == activeClips.count && zip(clips, activeClips).allSatisfy({ $0 === $1 }) { return }
        finish()
        if clips.isEmpty { return }
        // The clips are in global space, so this runs at the base CTM, before any element transform.
        renderer.save()
        activeClips = clips
        for clip in clips {
            allClipped = allClipped || clip.isZeroArea()
            renderer.setClipPath(worldPath(ofClip: clip, renderer.geometryCache))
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

/// The outline of a clip in zrender's global space, i.e. with its world transform applied.
private func worldPath(ofClip clip: Path, _ geometryCache: CGGeometryCache) -> CGPath {
    let path = geometryCache.path(for: clip.getCachedPathProxy(false))
    if let world = clip.transform {
        var t = AffineTransform(world).cg
        if let baked = path.copy(using: &t) { return baked }
    }
    return path
}

// MARK: - Elements

/// Symbols per chunk for `largeSymbolPathChunks` (step 2b of `drawPath`).
private let largeSymbolChunkSize = 8

private func drawPath(_ p: Path, into r: CGRenderer) {
    guard let style = p.pathStyle, let paint = PaintStyle.from(p) else { return }

    r.save()
    defer { r.restore() }

    // 1. World transform, global alpha, shadow and blend mode.
    let shadow = makeShadow(style.shadowBlur, style.shadowOffsetX, style.shadowOffsetY, style.shadowColor)
    let sourceOver = style.blend == nil || style.blend == "" || style.blend == "source-over"
    bindState(p, opacity: paint.opacity, shadow: shadow, blend: style.blend, into: r)

    // 2a. Large-symbol boost (zrender LargeSymbolDraw.afterBrush): a tiny-symbol large path fills
    //     each datum as its own rect instead of one giant N-sub-path CGPath — see the base Path's
    //     `largeSymbolBoostRects()` doc. Filling one 10⁶-circle path via `CGContext.fillPath` is
    //     super-linear (a 5× point count measured ~32× slower). Compound rectangles are composited
    //     as one fill; scatter retains one fill per point to preserve alpha accumulation.
    //     The rects are element-local, so the world transform applied above (step 1) carries them into
    //     surface space exactly as the normal geometry. Fill only (upstream boost issues no stroke).
    if p.largeRectsAreCompound, let outline = p.largeCompoundOutline() {
        r.preparePath(outline, percent: 1)
        r.fillPath(paint)
        return
    }
    if let boost = p.largeSymbolBoostRects() {
        r.fillBoostRects(
            boost, paint, compound: p.largeRectsAreCompound,
            composited: paint.opacity != 1 || shadow != nil || !sourceOver
        )
        return
    }

    // 2b. Large-symbol chunks: a large-mode path of symbols too big to boost is filled as bounded
    //     chunks of whole symbols instead of one N-sub-path CGPath — see the base Path's
    //     `largeSymbolPathChunks()` doc (20 000 10px circles: minutes as one path). Solid paint only;
    //     gradients, patterns and a partial strokePercent keep the single-path draw below.
    let strokePercent = style.strokePercent ?? 1
    if strokePercent >= 1,
       paint.fillGradient == nil, paint.fillPattern == nil,
       paint.strokeGradient == nil, paint.strokePattern == nil,
       let chunks = p.largeSymbolPathChunks(largeSymbolChunkSize) {
        r.paintChunks(chunks, paint, composited: paint.opacity != 1 || shadow != nil || !sourceOver)
        return
    }

    // 2. Geometry: the Path's PathProxy, compiled to a CGPath.
    // strokePercent: zrender rebuilds the path to its leading fraction (canvas/graphic.ts:225,
    // `path.rebuildPath(ctx, strokePart ? strokePercent : 1)`); fill and stroke both follow the
    // trimmed geometry ("Not support separate fill and stroke"). Mirror that here.
    let proxy = p.getCachedPathProxy(false)
    // canvas/graphic.ts brushPath, "Update path sx, sy": a line with many points leaves out the segments that are
    // shorter than `segmentIgnoreThreshold`. Upstream sets the dpr after the scale, so its first draw of a path
    // still takes 1 for it; here the first draw is like the following ones.
    if p.segmentIgnoreThreshold > 0 {
        let scale = p.getGlobalScale()
        proxy.setDPR(r.deviceScale)
        proxy.setScale(scale[0], scale[1], p.segmentIgnoreThreshold)
    }
    r.preparePath(proxy, percent: strokePercent < 1 ? strokePercent : 1)

    // 3. Paint, honoring strokeFirst (SVG paint-order).
    if paint.strokeFirst {
        r.strokePath(paint)
        r.fillPath(paint)
    }
    else {
        r.fillPath(paint)
        r.strokePath(paint)
    }
}

/// Draw a positioned text run (a `TSpan`) into `r`. The run's anchor (style.x / style.y) and
/// align/baseline drive Core Text placement; the element world transform is concatenated onto the
/// base CTM (matching `drawPath`). Layout was pre-baked upstream (Contain/text + ZRText).
private func drawTSpan(_ t: TSpan, into r: CGRenderer) {
    guard let style = t.tspanStyle, let text = style.text, !text.isEmpty else { return }

    r.save()
    defer { r.restore() }

    bindState(
        t, opacity: style.opacity ?? 1,
        shadow: makeShadow(style.shadowBlur, style.shadowOffsetX, style.shadowOffsetY, style.shadowColor),
        blend: style.blend, into: r
    )
    r.drawText(text, x: style.x ?? 0, y: style.y ?? 0, style: TextStyle.from(style))
}

/// Set the graphics state every kind of element has. Scoped by the caller's save()/restore().
private func bindState(
    _ el: Displayable, opacity: Double, shadow: ShadowStyle?, blend: String?, into r: CGRenderer
) {
    // The world transform is concatenated onto the base (flipped + dpr) CTM.
    if let world = el.transform {
        r.transform(AffineTransform(world))
    }
    if opacity != 1 {
        r.opacity(opacity)
    }
    if let shadow = shadow {
        r.shadow(shadow)
    }
    // Canvas globalCompositeOperation; 'lighter' is the additive blend the incremental demos depend on.
    r.setBlendMode(blend)
}

/// Draw a `ZRImage` into `r`. Resolves the native `CGImage` from the image source (decoded
/// `__image` handle, an `.image(CGImage)` source, or a `.url` string decoded best-effort) and
/// blits it into the dest rect (style.x/y + getWidth/getHeight), honoring the optional source crop.
private func drawZRImage(_ img: ZRImage, into r: CGRenderer) {
    guard let style = img.imageStyle else { return }
    guard let cg = resolveCGImage(img) else {
        // TODO: a remote URL is never loaded (`createOrUpdateImage` of zrender/src/graphic/helper/image.ts
        // is not ported).
        r.missedImage = true
        return
    }

    r.save()
    defer { r.restore() }

    bindState(
        img, opacity: style.opacity ?? 1,
        shadow: makeShadow(style.shadowBlur, style.shadowOffsetX, style.shadowOffsetY, style.shadowColor),
        blend: style.blend, into: r
    )

    let dx = style.x ?? 0
    let dy = style.y ?? 0
    let dw = img.getWidth()
    let dh = img.getHeight()
    if dw <= 0 || dh <= 0 { return }

    // Source crop (sx/sy/sWidth/sHeight) — canvas `drawImage(img, sx, sy, sw, sh, dx, dy, dw, dh)`.
    if let sw = style.sWidth, let sh = style.sHeight, sw > 0, sh > 0 {
        r.drawImage(
            cg,
            sx: style.sx ?? 0, sy: style.sy ?? 0, sw: sw, sh: sh,
            dx: dx, dy: dy, dw: dw, dh: dh
        )
    }
    else if let sx = style.sx, let sy = style.sy, sx != 0, sy != 0, dw > sx, dh > sy {
        // Upstream crops by the drawn size when only the source origin is given.
        r.drawImage(cg, sx: sx, sy: sy, sw: dw - sx, sh: dh - sy, dx: dx, dy: dy, dw: dw, dh: dh)
    }
    else {
        r.drawImage(cg, dx: dx, dy: dy, dw: dw, dh: dh)
    }
}

/// Resolve a `ZRImage`'s native `CGImage`. Prefers the decoded `__image` handle, then an
/// inline `.image(CGImage)` source, then a decode of a `.url` string (file / data URI) via the
/// `platform.loadImage` seam (PORTING.md §6).
private func resolveCGImage(_ img: ZRImage) -> CGImage? {
    if let cg = asCGImage(img.__image) { return cg }
    if case .some(.image(let like)) = img.imageStyle.image, let cg = asCGImage(like) {
        return cg
    }
    if case .some(.url(let s)) = img.imageStyle.image {
        // Route through the platform `loadImage` seam. ApplePainterSupport installs the native backing
        // (`installNativePlatformAPI`), whose `loadImage` synchronously decodes the string source
        // via `loadCGImage` and returns the `CGImage` as the opaque `ImageLike` handle. Fall back to
        // the direct `loadCGImage` decode when the seam is still the nil-returning stub, so the public
        // `renderScene` path does not depend on `installNativePlatformAPI()` having run.
        return asCGImage(platformApi.loadImage(s, {}, {})) ?? loadCGImage(s)
    }
    return nil
}

/// `Any?` → `CGImage?`. `ImageLike` is the opaque `Any` seam (PORTING.md §6); a plain
/// `as? CGImage` on `Any` mis-fires for CoreFoundation types, so dispatch on the CFTypeID.
public func asCGImage(_ value: Any?) -> CGImage? {
    guard let value = value else { return nil }
    let cf = value as CFTypeRef
    if CFGetTypeID(cf) == CGImage.typeID {
        return (cf as! CGImage)
    }
    return nil
}

// MARK: - Shadow

/// `nil` when the style draws no shadow.
private func makeShadow(
    _ blurOpt: Double?, _ oxOpt: Double?, _ oyOpt: Double?, _ colorStr: String?
) -> ShadowStyle? {
    let blur = blurOpt ?? 0
    let ox = oxOpt ?? 0
    let oy = oyOpt ?? 0
    if blur == 0 && ox == 0 && oy == 0 { return nil }
    guard let cs = colorStr, let arr = color.parse(cs), arr[3] > 0 else { return nil }
    let cg = CGColor(
        srgbRed: CGFloat(arr[0] / 255),
        green: CGFloat(arr[1] / 255),
        blue: CGFloat(arr[2] / 255),
        alpha: CGFloat(arr[3])
    )
    return ShadowStyle(blur: blur, color: cg, offsetX: ox, offsetY: oy)
}

// MARK: - Default device pixel ratio

public func defaultDPR() -> Double {
    #if canImport(UIKit)
    return Double(UIScreen.main.scale)
    #elseif canImport(AppKit)
    return Double(NSScreen.main?.backingScaleFactor ?? 2)
    #else
    return 1
    #endif
}

// MARK: - Layer-hosted painter seam

/// A `PainterBase` whose output surface is a `CALayer` that a host view (`NativeChartHost`) can
/// attach and size. `CALayerPainter` (CoreGraphics bitmap) and `RasterizerPainter`
/// (Metal, the independent RasterizerPainter package) both conform, which lets the host swap the
/// rasterization backend without touching the input/animation plumbing.
public protocol LayerHostedPainter: PainterBase {
    var rootLayer: CALayer { get }
}

/// The background a painter fills its frame with, from what `zr.setBackgroundColor` accepts. `nil`
/// (transparent) for no color.
/// TODO: upstream also accepts a gradient or pattern here (canvas/Layer.ts `clear`). ECharts' scene
/// background element still draws those.
package func solidBackground(_ backgroundColor: Any?) -> CGColor? {
    switch backgroundColor {
    case let color as String: return resolveColor(.string(color), multiplyAlpha: 1)
    case let color as ZRColor: return resolveColor(color, multiplyAlpha: 1)
    default: return nil
    }
}

#endif

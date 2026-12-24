// ApplePainterSupport — fresh native renderer (Core Graphics).
// This is NOT a translation of zrender's CanvasPainter. It is a hand-written backend
// that satisfies the renderer seam (`Renderer`) of Renderer.swift.
//
// CGRenderer drives the ~8 paint ops over a single `CGContext`. The path geometry is
// accumulated by its `CGPathRebuilder` (a shape replays its `PathProxy` into it); the
// renderer then fills/strokes that path with a `PaintStyle` flattened from `PathStyleProps`.

import Foundation
#if canImport(CoreGraphics)
import CoreGraphics
import CoreText
#if canImport(ImageIO)
import ImageIO
#endif
import ZRenderKit

public final class CGRenderer: Renderer {

    public let ctx: CGContext

    /// `true` when the context CTM has been flipped to y-down (the canvas convention). Used to
    /// correct the shadow offset, whose sign is taken in device space (see `shadow`).
    public let flipped: Bool

    /// Device pixels per user unit of the context as handed in, i.e. the device pixel ratio. Core
    /// Graphics takes shadow offset and blur in device pixels, unaffected by the CTM.
    public let deviceScale: Double

    /// The parts of the graphics state Core Graphics cannot be asked for, tracked through
    /// `save()` / `restore()`.
    private struct State {
        var alpha: Double = 1
        var hasShadow = false
    }
    private var _state = State()
    private var _savedStates: [State] = []

    private let _pathRebuilder = CGPathRebuilder()
    private var _preparedPath: CGPath?
    private var _preparedCurve: CGGeometry?   // Of `_preparedPath`, if it is a dense curve.
    private var currentPath: CGPath { _preparedPath ?? _pathRebuilder.path }
    public let geometryCache: CGGeometryCache

    /// Something was drawn without its image, because there is none (yet).
    package internal(set) var missedImage = false

    public var pathRebuilder: PathRebuilder { _pathRebuilder }

    /// Concrete accessor (the protocol getter is type-erased).
    public var cgPathRebuilder: CGPathRebuilder { _pathRebuilder }

    public init(_ ctx: CGContext, flipped: Bool, geometryCache: CGGeometryCache = CGGeometryCache()) {
        self.ctx = ctx
        self.flipped = flipped
        self.geometryCache = geometryCache
        let base = ctx.ctm
        self.deviceScale = Double(abs(base.a * base.d - base.b * base.c).squareRoot())
    }

    /// A renderer over a new transparent bitmap of `size` points whose user space is zrender's: points,
    /// y down. `prepare` draws below everything else, in raw device pixels. `nil` for a size no bitmap
    /// can have.
    package convenience init?(
        size: CGSize, dpr: Double, geometryCache: CGGeometryCache = CGGeometryCache(),
        prepare: (CGContext, CGRect) -> Void = { _, _ in }
    ) {
        guard let pxW = Int(exactly: (Double(size.width) * dpr).rounded()),
              let pxH = Int(exactly: (Double(size.height) * dpr).rounded()),
              let ctx = CGContext(
                data: nil, width: Swift.max(pxW, 1), height: Swift.max(pxH, 1),
                bitsPerComponent: 8, bytesPerRow: 0,
                space: CGColorSpaceCreateDeviceRGB(),
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
              ) else { return nil }
        prepare(ctx, CGRect(x: 0, y: 0, width: pxW, height: pxH))
        ctx.translateBy(x: 0, y: CGFloat(pxH))
        ctx.scaleBy(x: CGFloat(dpr), y: -CGFloat(dpr))
        self.init(ctx, flipped: true, geometryCache: geometryCache)
    }

    /// Reset the accumulated path before replaying a shape's commands.
    public func beginPath() {
        _preparedPath = nil
        _preparedCurve = nil
        _pathRebuilder.beginPath()
    }

    /// Use the compiled geometry of `proxy` as the path of the next fills and strokes, instead of
    /// replaying it into `pathRebuilder`.
    public func preparePath(_ proxy: PathProxy, percent: Double) {
        let geometry = geometryCache.geometry(for: proxy, percent: percent)
        _preparedPath = geometry.path
        _preparedCurve = geometry.isDenseCurve ? geometry : nil
    }

    // MARK: - 1 / 2. Fill & stroke

    public func fillPath(_ style: PaintStyle) {
        // Gradient fill: clip to the path and draw the gradient (mirrors canvas `ctx.fillStyle =
        // gradient`). objectBoundingBox vs userSpaceOnUse coords resolved in `drawGradient`.
        if let g = style.fillGradient {
            fillGradientClipped(g, rule: style.fillRule, alpha: style.fillAlpha, rect: style.boundingRect)
            return
        }
        // Pattern fill: tiled image clipped to the path (best-effort).
        if let pat = style.fillPattern, let img = resolvePatternImage(pat) {
            fillPatternClipped(img, pattern: pat, rule: style.fillRule, alpha: style.fillAlpha)
            return
        }
        guard let fill = style.fill else { return }   // no fill / fill == 'none'
        ctx.addPath(currentPath)
        ctx.setFillColor(fill)
        // fillPath(using:) consumes the current path.
        ctx.fillPath(using: style.fillRule)
    }

    /// Large-symbol boost fill (zrender LargeSymbolDraw.afterBrush): fill the packed
    /// `[x, y, w, h, ...]` per-datum squares under the current CTM and color.
    ///
    /// Scatter must preserve independent per-point alpha. The rects of a `compound` path are one path in
    /// upstream, painted with one `fill()`: overlapping rects never add up a translucent color, the element
    /// alpha, a shadow or a blend mode. `composited` = the gstate holds any of the latter three.
    public func fillBoostRects(
        _ packed: [Double], _ style: PaintStyle, compound: Bool = false, composited: Bool = false
    ) {
        guard packed.count >= 4 else { return }
        if style.fillGradient != nil || style.fillPattern != nil {
            fillBoostRectsWithPaint(packed, style)
            return
        }
        guard let fill = style.fill else { return }
        if compound {
            let layered = composited || fill.alpha < 1
            if layered {
                ctx.saveGState()
                ctx.setAlpha(CGFloat(style.opacity) * fill.alpha)
                // Inside the layer: alpha 1, no shadow, normal blend; all three apply when it ends.
                ctx.beginTransparencyLayer(auxiliaryInfo: nil)
            }
            fillCompoundRects(packed, fill.copy(alpha: 1) ?? fill)
            if layered {
                ctx.endTransparencyLayer()
                ctx.restoreGState()
            }
            return
        }
        // Per-datum `ctx.fill(rect)` in a tight loop — exactly zrender's `ctx.fillRect(...)` per point
        // (LargeSymbolDraw.ts:162), each an O(1) primitive fill. NOT `CGContext.fill([CGRect])`: the
        // unbounded array overload merges the rects into one scan-conversion and is super-linear (measured
        // ~37× slower for 4× the rects), i.e. the same pathology the boost exists to avoid.
        ctx.setFillColor(fill)
        var i = 0
        while i + 3 < packed.count {
            ctx.fill(CGRect(x: packed[i], y: packed[i + 1], width: packed[i + 2], height: packed[i + 3]))
            i += 4
        }
    }

    /// A gradient or a pattern is drawn once, over the area that the rects cover. The rects are not a clip,
    /// because a clip of N sub-paths is as slow as a fill of N sub-paths.
    private func fillBoostRectsWithPaint(_ packed: [Double], _ style: PaintStyle) {
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.beginTransparencyLayer(auxiliaryInfo: nil)
        fillCompoundRects(packed, CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 1))
        // Replaces the color and keeps the coverage.
        ctx.setBlendMode(.sourceIn)
        if let g = style.fillGradient, let grad = makeCGGradient(g, alpha: style.fillAlpha) {
            drawGradient(g, grad, rect: style.boundingRect)
        }
        else if let pat = style.fillPattern, let img = resolvePatternImage(pat) {
            // The tiles leave no gap, but a pattern that does not repeat covers only a part of the rects.
            ctx.beginTransparencyLayer(auxiliaryInfo: nil)
            ctx.setAlpha(CGFloat(style.fillAlpha))
            Self.tilePattern(img, pattern: pat, into: ctx)
            ctx.endTransparencyLayer()
        }
        else {
            ctx.clear(ctx.boundingBoxOfClipPath)
        }
        ctx.endTransparencyLayer()
    }

    /// Fill rects with an opaque color. Bounded batches reduce the overdraw without building a super-linear
    /// N-sub-path CGPath.
    private func fillCompoundRects(_ packed: [Double], _ fill: CGColor) {
        ctx.setFillColor(fill)
        var rects: [CGRect] = []
        rects.reserveCapacity(32)
        var i = 0
        while i + 3 < packed.count {
            let x = packed[i], y = packed[i + 1], width = packed[i + 2], height = packed[i + 3]
            i += 4
            // One missing datum must not poison the entire compound batch.
            if !x.isFinite || !y.isFinite || !width.isFinite || !height.isFinite { continue }
            rects.append(CGRect(x: x, y: y, width: width, height: height))
            if rects.count == 32 {
                ctx.fill(rects)
                rects.removeAll(keepingCapacity: true)
            }
        }
        if !rects.isEmpty { ctx.fill(rects) }
    }

    /// Large-symbol chunks (`Path.largeSymbolPathChunks`): fill every chunk, then stroke every
    /// chunk (`strokeFirst` swaps the passes), as the single path would be painted. Canvas paints
    /// that path with one `fill()` / `stroke()`, so overlapping symbols never compound a
    /// translucent color, the element alpha, a shadow or a blend mode. A pass that has any of those
    /// paints its chunks opaque into one transparency layer and composites the layer once with them.
    /// `composited` = the gstate holds element alpha, a shadow or a blend mode.
    public func paintChunks(_ chunks: [PathProxy], _ style: PaintStyle, composited: Bool) {
        let paths = geometryCache.paths(forChunks: chunks)
        _preparedCurve = nil
        for stroking in style.strokeFirst ? [true, false] : [false, true] {
            guard let color = stroking ? style.stroke : style.fill else { continue }
            let layered = composited || color.alpha < 1
            var pass = style
            if layered {
                let opaque = color.copy(alpha: 1) ?? color
                if stroking { pass.stroke = opaque } else { pass.fill = opaque }
                ctx.saveGState()
                ctx.setAlpha(CGFloat(style.opacity) * color.alpha)
                // Inside the layer: alpha 1, no shadow, normal blend; all three apply when it ends.
                ctx.beginTransparencyLayer(auxiliaryInfo: nil)
            }
            for path in paths {
                _preparedPath = path
                if stroking { strokePath(pass) } else { fillPath(pass) }
            }
            if layered {
                ctx.endTransparencyLayer()
                ctx.restoreGState()
            }
        }
        _preparedPath = nil
    }

    public func strokePath(_ style: PaintStyle) {
        // Gradient / pattern stroke: replace the path with its stroked outline, then fill that
        // outline with the gradient/pattern (Core Graphics has no "stroke with gradient").
        if style.strokeGradient != nil || style.strokePattern != nil {
            strokeWithPaint(style)
            return
        }
        guard let stroke = style.stroke, style.lineWidth > 0 else { return }
        if strokeDenseCurve(style, stroke) { return }
        ctx.addPath(currentPath)
        ctx.setStrokeColor(stroke)
        applyStrokeGeometry(style)
        // strokePath() consumes the current path.
        ctx.strokePath()
    }

    /// Stroke the current path in strips, if it is a dense curve. A dash pattern would start again in each strip,
    /// and a miter join is not round.
    private func strokeDenseCurve(_ style: PaintStyle, _ stroke: CGColor) -> Bool {
        guard let curve = _preparedCurve, style.lineDash?.isEmpty ?? true, style.lineJoin != .miter,
              let strips = curve.strokeStrips(ctx.ctm, style.lineWidth) else { return false }
        // The clips would cut off the shadow. The layer has it as a whole.
        if _state.hasShadow { ctx.beginTransparencyLayer(auxiliaryInfo: nil) }
        ctx.setFillColor(stroke)
        applyStrokeGeometry(style)
        ctx.setLineJoin(.round)
        for strip in strips {
            ctx.saveGState()
            ctx.clip(to: strip.clip)
            ctx.addPath(strip.line)
            // Not `strokePath()`: it paints a long line in parts, and a translucent color adds up between them.
            ctx.replacePathWithStrokedPath()
            ctx.fillPath()
            ctx.restoreGState()
        }
        if _state.hasShadow { ctx.endTransparencyLayer() }
        return true
    }

    // MARK: - Gradient & pattern paint (resolution mirrors zrender/src/canvas/helper.ts)

    /// Clip to the accumulated path and draw `g` as a fill. `rect` is the element-local bounding
    /// rect for `objectBoundingBox` (`!global`) resolution.
    private func fillGradientClipped(_ g: Gradient, rule: CGPathFillRule, alpha: Double, rect: CGRect?) {
        guard let grad = makeCGGradient(g, alpha: alpha) else { return }
        paintThroughClip(currentPath, rule: rule) {
            drawGradient(g, grad, rect: rect)
        }
    }

    /// Clip to `path` and run `paint`, for the paints Core Graphics can only draw through a clip.
    ///
    /// Such a paint casts no shadow, because the clip is not a drawing source. When a shadow is set,
    /// the painted area is composited as one transparency layer, which gives it the shadow canvas
    /// `ctx.fillStyle = gradient; ctx.fill()` has. The layer is a bitmap that is allocated, cleared and
    /// composited per call, so it is used only then and bounded to the path.
    private func paintThroughClip(
        _ path: CGPath, rule: CGPathFillRule = .winding, alpha: Double = 1, _ paint: () -> Void
    ) {
        // Clipping to an empty path leaves the clip unchanged, so the paint would flood the surface.
        if path.isEmpty { return }
        ctx.saveGState()
        defer { ctx.restoreGState() }
        if _state.hasShadow {
            ctx.beginTransparencyLayer(in: path.boundingBoxOfPath.insetBy(dx: -1, dy: -1), auxiliaryInfo: nil)
        }
        if alpha != 1 {
            // Inside a layer the global alpha starts at 1; the layer itself is composited with it.
            ctx.setAlpha(CGFloat((_state.hasShadow ? 1 : _state.alpha) * alpha))
        }
        ctx.addPath(path)
        if rule == .evenOdd { ctx.clip(using: .evenOdd) } else { ctx.clip() }
        paint()
        if _state.hasShadow { ctx.endTransparencyLayer() }
    }

    private func strokeWithPaint(_ style: PaintStyle) {
        guard style.lineWidth > 0 else { return }
        ctx.saveGState()
        ctx.addPath(currentPath)
        applyStrokeGeometry(style)
        ctx.replacePathWithStrokedPath()
        let outline = ctx.path
        ctx.beginPath()
        ctx.restoreGState()
        guard let outline = outline else { return }

        if let g = style.strokeGradient, let grad = makeCGGradient(g, alpha: style.strokeAlpha) {
            paintThroughClip(outline) { drawGradient(g, grad, rect: style.boundingRect) }
        }
        else if let pat = style.strokePattern, let img = resolvePatternImage(pat) {
            paintThroughClip(outline, alpha: style.strokeAlpha) { Self.tilePattern(img, pattern: pat, into: ctx) }
        }
    }

    /// Set the line parameters shared by plain and gradient / pattern strokes.
    private func applyStrokeGeometry(_ style: PaintStyle) {
        ctx.setLineWidth(CGFloat(style.lineWidth))
        ctx.setLineCap(style.lineCap)
        ctx.setLineJoin(style.lineJoin)
        ctx.setMiterLimit(CGFloat(style.miterLimit))
        ctx.setLineDash(
            phase: CGFloat(style.lineDashOffset), lengths: (style.lineDash ?? []).map { CGFloat($0) }
        )
    }

    /// Build a `CGGradient` from a `Gradient`'s `colorStops`, multiplying each stop alpha by
    /// `alpha` (the fill/stroke opacity). Uses `Tool/color.parse` for stop color parsing.
    private func makeCGGradient(_ g: Gradient, alpha: Double) -> CGGradient? {
        var colors: [CGColor] = []
        var locations: [CGFloat] = []
        for stop in g.colorStops {
            guard let arr = color.parse(stop.color) else { continue }
            colors.append(CGColor(
                srgbRed: CGFloat(arr[0] / 255),
                green: CGFloat(arr[1] / 255),
                blue: CGFloat(arr[2] / 255),
                alpha: CGFloat(arr[3] * alpha)
            ))
            locations.append(CGFloat(stop.offset))
        }
        guard !colors.isEmpty else { return nil }
        return CGGradient(
            colorsSpace: CGColorSpaceCreateDeviceRGB(),
            colors: colors as CFArray,
            locations: locations
        )
    }

    /// Draw `grad` into the current (clipped) region, positioned per the gradient geometry. The end
    /// stops extend beyond the gradient, as in canvas.
    private func drawGradient(_ g: Gradient, _ grad: CGGradient, rect: CGRect?) {
        let opts: CGGradientDrawingOptions = [.drawsBeforeStartLocation, .drawsAfterEndLocation]
        switch GradientGeometry(g, rect: rect) {
        case .linear(let start, let end):
            ctx.drawLinearGradient(grad, start: start, end: end, options: opts)
        case .radial(let center, let radius):
            ctx.drawRadialGradient(
                grad, startCenter: center, startRadius: 0, endCenter: center, endRadius: radius, options: opts
            )
        case nil:
            break
        }
    }

    private func fillPatternClipped(_ img: CGImage, pattern: Pattern, rule: CGPathFillRule, alpha: Double) {
        paintThroughClip(currentPath, rule: rule, alpha: alpha) {
            Self.tilePattern(img, pattern: pattern, into: ctx)
        }
    }

    /// Tile `img` over the clip region of `ctx`, honoring the pattern's full transform. The current user
    /// space has to be the pattern's, with y down.
    ///
    /// zrender's `createCanvasPattern` (canvas/graphic.ts:81-85) sets the canvas pattern's transform
    /// to `M = translate(x, y) · rotate(rotation) · scale(scaleX, scaleY)`, then tiles the RAW image
    /// (period = image size) in pattern-local space, mapping the whole grid into world space by M. We
    /// reproduce that exactly: concatenate M onto the (world-space) CTM, tile the raw image in local
    /// space, and map the clip's world bounding box back through M⁻¹ to bound the tile indices.
    ///
    /// The canvas `repeat` mode (Pattern.ts: `repeat`/`repeat-x`/`repeat-y`/`no-repeat`) bounds the
    /// per-axis tile range: a non-repeating axis draws a single tile at the pattern origin (local
    /// index 0) instead of tiling across the mapped clip extent.
    private static func tilePattern(_ img: CGImage, pattern: Pattern, into ctx: CGContext) {
        let bb = ctx.boundingBoxOfClipPath   // world-space (current user space) clip bounds
        let imgW = CGFloat(img.width), imgH = CGFloat(img.height)
        let sx = CGFloat(pattern.scaleX), sy = CGFloat(pattern.scaleY)
        guard imgW > 0, imgH > 0, sx != 0, sy != 0, bb.width > 0, bb.height > 0 else { return }

        // M: pattern-local space -> world space. Same compose order as the upstream DOMMatrix:
        // translateSelf → rotateSelf → scaleSelf (each post-multiplies).
        var m = CGAffineTransform(translationX: CGFloat(pattern.x), y: CGFloat(pattern.y))
        m = m.rotated(by: CGFloat(pattern.rotation))
        m = m.scaledBy(x: sx, y: sy)

        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.concatenate(m)

        // Tile extent: the world clip box mapped into pattern-local space (axis-aligned bbox of the
        // four mapped corners). Tiles step by the RAW image size — the scale already lives in the CTM.
        let local = bb.applying(m.inverted())
        // A repeating axis tiles across the mapped clip extent; a non-repeating axis collapses to a
        // single tile at the pattern origin (local 0 → the half-open interval [0, imgW) / [0, imgH)).
        let tileX = pattern.`repeat` == .repeat || pattern.`repeat` == .repeatX
        let tileY = pattern.`repeat` == .repeat || pattern.`repeat` == .repeatY
        // The part to paint, in whole pixels of the image. An axis that does not repeat has one tile, at the
        // pattern origin.
        let minX = tileX ? local.minX.rounded(.down) - 1 : 0, maxX = tileX ? local.maxX.rounded(.up) + 1 : imgW
        let minY = tileY ? local.minY.rounded(.down) - 1 : 0, maxY = tileY ? local.maxY.rounded(.up) + 1 : imgH
        let width = maxX - minX, height = maxY - minY

        // CGContext.draw paints bottom-up, the surrounding CTM is y-down.
        ctx.translateBy(x: minX, y: maxY)
        ctx.scaleBy(x: 1, y: -1)
        let area = CGRect(x: 0, y: 0, width: width, height: height)
        let firstTile = CGRect(x: -minX, y: maxY - imgH, width: imgW, height: imgH)
        if area == firstTile {
            ctx.draw(img, in: area)
            return
        }

        // Do not tile with `byTiling` under a scale: it rounds the tile to whole device pixels, which shifts the
        // pattern and leaves out single pixels.
        //
        // How much of a device pixel one image pixel covers. About 1 for a decal.
        let ctm = ctx.ctm
        let pixelArea = abs(ctm.a * ctm.d - ctm.b * ctm.c)
        if pixelArea >= 0.25, width * height <= maxTiledPixels,
           let tiled = CGContext(
               data: nil, width: Int(width), height: Int(height), bitsPerComponent: 8, bytesPerRow: 0,
               space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
           ) {
            // Put the tiles together pixel by pixel and draw the result once.
            tiled.draw(img, in: firstTile, byTiling: true)
            if let tiledImage = tiled.makeImage() { ctx.draw(tiledImage, in: area) }
            return
        }

        // A tile smaller than one device pixel is a flat color, whatever its exact size.
        if imgW * imgH * pixelArea < 1 {
            ctx.draw(scaledDown(img, width: 1, height: 1), in: area)
            return
        }

        // A picture that is scaled down has many more pixels than the area to paint: draw its tiles one by one.
        // Two tiles share the device pixels at their common edge. Added up, their coverages are 1 again.
        // iOS scales the whole picture again for every tile. Twice the size on the screen keeps it as sharp.
        let small = scaledDown(
            img, width: (imgW * 2 * hypot(ctm.a, ctm.b)).rounded(.up), height: (imgH * 2 * hypot(ctm.c, ctm.d)).rounded(.up)
        )
        ctx.beginTransparencyLayer(auxiliaryInfo: nil)
        ctx.setBlendMode(.plusLighter)
        let columns = Int((-firstTile.minX / imgW).rounded(.down))...Int(((width - firstTile.minX) / imgW).rounded(.up))
        let rows = Int((-firstTile.minY / imgH).rounded(.down))...Int(((height - firstTile.minY) / imgH).rounded(.up))
        for row in rows where tileY || row == 0 {
            for column in columns where tileX || column == 0 {
                let tile = firstTile.offsetBy(dx: CGFloat(column) * imgW, dy: CGFloat(row) * imgH)
                if tile.intersects(area) { ctx.draw(small, in: tile) }
            }
        }
        ctx.endTransparencyLayer()
    }

    /// `img` with at most the given number of pixels in each direction.
    private static func scaledDown(_ img: CGImage, width: CGFloat, height: CGFloat) -> CGImage {
        let width = min(width, CGFloat(img.width)), height = min(height, CGFloat(img.height))
        guard let context = CGContext(
            data: nil, width: Int(width), height: Int(height), bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ) else { return img }
        context.interpolationQuality = .high
        context.draw(img, in: CGRect(x: 0, y: 0, width: width, height: height))
        return context.makeImage() ?? img
    }

    /// 64 MB.
    private static let maxTiledPixels: CGFloat = 4096 * 4096

    /// Resolve a `Pattern`'s image (`ImageSource`: a URL / file path / data-URI string, or an
    /// already-decoded native image) to a `CGImage`.
    /// An SVG pattern (`svgElement`) is not drawn, upstream's canvas painter does not either.
    private func resolvePatternImage(_ pattern: Pattern) -> CGImage? {
        let image: CGImage?
        switch pattern.image {
        case .url(let s):
            // Fall back to `loadCGImage` for a platform API that has no `loadImage`, so pattern fills do not
            // depend on `installNativePlatformAPI`.
            image = asCGImage(platformApi.loadImage(s, {}, {})) ?? loadCGImage(s)
        case .image(let like):
            image = asCGImage(like)
        }
        if image == nil { missedImage = true }
        return image
    }

    // MARK: - 3. Image

    public func drawImage(_ image: CGImage, dx: Double, dy: Double, dw: Double, dh: Double) {
        // The destination rect is in the current (already y-down) user space. CGContext.draw
        // would otherwise paint images bottom-up; flip locally so the image is upright.
        ctx.saveGState()
        // Match canvas imageSmoothingQuality="high" for large downscales. Core Graphics' default
        // interpolation noticeably washes out high-frequency raster detail (for example the relief
        // texture embedded in the Sicily SVG) when a multi-megapixel source is fitted to the chart.
        ctx.interpolationQuality = .high
        ctx.translateBy(x: CGFloat(dx), y: CGFloat(dy + dh))
        ctx.scaleBy(x: 1, y: -1)
        ctx.draw(image, in: CGRect(x: 0, y: 0, width: dw, height: dh))
        ctx.restoreGState()
    }

    /// Draw a source subrect (`sx, sy, sw, sh`, in image pixel space) of `image` into the dest rect.
    /// Mirrors canvas `drawImage(img, sx, sy, sw, sh, dx, dy, dw, dh)`.
    public func drawImage(
        _ image: CGImage,
        sx: Double, sy: Double, sw: Double, sh: Double,
        dx: Double, dy: Double, dw: Double, dh: Double
    ) {
        let crop = CGRect(x: sx, y: sy, width: sw, height: sh)
        let src = image.cropping(to: crop) ?? image
        drawImage(src, dx: dx, dy: dy, dw: dw, dh: dh)
    }

    // MARK: - 4. Text

    public func drawText(_ text: String, x: Double, y: Double, style: TextStyle) {
        // A single positioned run (a TSpan) drawn via Core Text. Layout (line breaking, per-line
        // x/y, rich-text tiling) is already pre-baked upstream (Contain/text + ZRText) into
        // positioned TSpans; here we draw ONE line at its anchor (x, y) honoring textAlign /
        // textBaseline (mirrors canvas `ctx.fillText/strokeText` + `textAlign`/`textBaseline`).
        if text.isEmpty { return }

        let font = style.makeCTFont()
        // `kCTForegroundColorFromContextAttributeName` makes CTLineDraw honor the context's fill/stroke
        //   color (set below via setFillColor/setStrokeColor). Without it, Core Text bakes in its default
        //   BLACK foreground and ignores the context color — every glyph would render black regardless of
        //   `style.fill`.
        let attr = NSAttributedString(string: text, attributes: [
            NSAttributedString.Key(kCTFontAttributeName as String): font,
            NSAttributedString.Key(kCTForegroundColorFromContextAttributeName as String): true
        ])
        let line = CTLineCreateWithAttributedString(attr)

        var ascent: CGFloat = 0, descent: CGFloat = 0, leading: CGFloat = 0
        let width = CTLineGetTypographicBounds(line, &ascent, &descent, &leading)

        // Horizontal anchor (text-anchor: start/middle/end ≡ left/center/right).
        let dx: CGFloat
        switch style.textAlign {
        case "right", "end": dx = -CGFloat(width)
        case "center": dx = -CGFloat(width) / 2
        default: dx = 0   // left / start
        }

        // Vertical baseline. The context is y-down (canvas convention), so a "top" anchor places
        // the baseline `ascent` BELOW y (larger y), etc.
        let by: CGFloat
        switch style.textBaseline {
        case "top", "hanging": by = ascent
        case "middle": by = (ascent - descent) / 2
        case "bottom", "ideographic": by = -descent
        default: by = 0   // alphabetic
        }

        let px = CGFloat(x) + dx
        let py = CGFloat(y) + by

        // Glyphs are authored y-up; flip the text matrix so they render upright in the y-down CTM.
        ctx.saveGState()
        ctx.textMatrix = CGAffineTransform(a: 1, b: 0, c: 0, d: -1, tx: 0, ty: 0)
        ctx.setLineCap(style.lineCap)
        ctx.setLineJoin(style.lineJoin)
        ctx.setMiterLimit(CGFloat(style.miterLimit))

        let drawFill = {
            if let fill = style.fill {
                self.ctx.setTextDrawingMode(.fill)
                self.ctx.setFillColor(fill)
                self.ctx.textPosition = CGPoint(x: px, y: py)
                CTLineDraw(line, self.ctx)
            }
        }
        let drawStroke = {
            if let stroke = style.stroke, style.lineWidth > 0 {
                self.ctx.setTextDrawingMode(.stroke)
                self.ctx.setStrokeColor(stroke)
                self.ctx.setLineWidth(CGFloat(style.lineWidth))
                self.ctx.setLineDash(
                    phase: CGFloat(style.lineDashOffset),
                    lengths: (style.lineDash ?? []).map { CGFloat($0) }
                )
                self.ctx.textPosition = CGPoint(x: px, y: py)
                CTLineDraw(line, self.ctx)
            }
        }

        if style.strokeFirst {
            drawStroke(); drawFill()
        }
        else {
            drawFill(); drawStroke()
        }
        ctx.restoreGState()
    }

    // MARK: - 5. Clip

    /// Intersect the current clip region with `path`. Passing the renderer's own
    /// `pathRebuilder` clips to the accumulated path. The clip is applied at the CURRENT CTM,
    /// so callers that want a clip in a specific space must set the CTM first (or pre-transform
    /// the path — see `CALayerPainter`).
    ///
    /// a `nil` argument cannot un-clip in Core Graphics without a `restoreGState`;
    ///   the painter brackets each element in save/restore, so clip removal is handled there.
    public func setClip(_ path: PathRebuilder?) {
        guard let path = path as? CGPathRebuilder else { return }
        setClipPath(path.path)
    }

    /// Clip to an explicit CGPath at the current CTM (convenience used by the painter).
    public func setClipPath(_ cgPath: CGPath, rule: CGPathFillRule = .winding) {
        if cgPath.isEmpty {
            // Canvas clips everything away; Core Graphics would leave the clip unchanged.
            ctx.clip(to: .zero)
            return
        }
        ctx.addPath(cgPath)
        if rule == .evenOdd {
            ctx.clip(using: .evenOdd)
        }
        else {
            ctx.clip()
        }
    }

    // MARK: - 6. Transform

    /// Concatenate `m` onto the current CTM. zrender treats the matrix as the element's world
    /// transform; the painter brackets each element in save/restore so concatenating onto the
    /// base (flipped + dpr) CTM yields the absolute transform.
    public func transform(_ m: AffineTransform) {
        ctx.concatenate(m.cg)
    }

    // MARK: - 7. Opacity

    public func opacity(_ alpha: Double) {
        _state.alpha = alpha
        ctx.setAlpha(CGFloat(alpha))
    }

    // MARK: - 8. Shadow

    public func shadow(_ shadow: ShadowStyle?) {
        _state.hasShadow = shadow != nil
        guard let shadow = shadow else {
            // Clear shadow.
            ctx.setShadow(offset: .zero, blur: 0, color: nil)
            return
        }
        // Canvas and Core Graphics both take the shadow in device pixels, independent of the current
        // transform, so scale it by the device pixel ratio as upstream does (canvas/graphic.ts
        // `ctx[propName] = ctx.dpr * style[propName]`). Device space is y-up: under a y-down
        // (flipped) CTM a positive canvas `shadowOffsetY`, downward, has to be negated.
        let oy = self.flipped ? -shadow.offsetY : shadow.offsetY
        ctx.setShadow(
            offset: CGSize(width: shadow.offsetX * deviceScale, height: oy * deviceScale),
            blur: CGFloat(shadow.blur * deviceScale),
            color: shadow.color
        )
    }

    // MARK: - 9. Blend mode (canvas `globalCompositeOperation` / zrender `style.blend`)

    /// Map zrender's `style.blend` (a canvas composite-operation string) onto a `CGBlendMode` and set
    /// it on the context. `nil` / "source-over" is the default (`.normal`); the incremental demos rely
    /// on "lighter" → `.plusLighter` (additive) so stacked dark dots accumulate toward a bright glow.
    public func setBlendMode(_ blend: String?) {
        ctx.setBlendMode(Self.cgBlendMode(blend))
    }

    static func cgBlendMode(_ blend: String?) -> CGBlendMode {
        switch blend {
        case nil, "", "source-over", "normal": return .normal
        case "lighter":      return .plusLighter   // additive — the incremental glow
        case "multiply":     return .multiply
        case "screen":       return .screen
        case "overlay":      return .overlay
        case "darken":       return .darken
        case "lighten":      return .lighten
        case "color-dodge":  return .colorDodge
        case "color-burn":   return .colorBurn
        case "hard-light":   return .hardLight
        case "soft-light":   return .softLight
        case "difference":   return .difference
        case "exclusion":    return .exclusion
        case "hue":          return .hue
        case "saturation":   return .saturation
        case "color":        return .color
        case "luminosity":   return .luminosity
        case "destination-out": return .destinationOut
        case "copy":         return .copy
        case "xor":          return .xor
        default:             return .normal
        }
    }

    // MARK: - GState bracketing (used by the painter per element)

    public func save() {
        _savedStates.append(_state)
        ctx.saveGState()
    }

    public func restore() {
        if let saved = _savedStates.popLast() { _state = saved }
        ctx.restoreGState()
    }
}

// MARK: - Gradient geometry

/// Where a gradient runs, in the space of the painted path.
private enum GradientGeometry {
    case linear(start: CGPoint, end: CGPoint)
    case radial(center: CGPoint, radius: CGFloat)

    /// `createLinearGradient` / `createRadialGradient` (canvas/helper.ts). `rect` is the element-local
    /// bounding rect the relative (`!global`) coordinates refer to.
    init?(_ g: Gradient, rect: CGRect?) {
        if let lg = g as? LinearGradient {
            var x = lg.x, y = lg.y, x2 = lg.x2, y2 = lg.y2
            if !lg.global, let r = rect {
                x = x * Double(r.width) + Double(r.minX)
                x2 = x2 * Double(r.width) + Double(r.minX)
                y = y * Double(r.height) + Double(r.minY)
                y2 = y2 * Double(r.height) + Double(r.minY)
            }
            x = isSafeNum(x) ? x : 0
            x2 = isSafeNum(x2) ? x2 : 1
            y = isSafeNum(y) ? y : 0
            y2 = isSafeNum(y2) ? y2 : 0
            self = .linear(start: CGPoint(x: x, y: y), end: CGPoint(x: x2, y: y2))
        }
        else if let rg = g as? RadialGradient {
            var x = rg.x, y = rg.y, r = rg.r
            if !rg.global, let rect = rect {
                let w = Double(rect.width), h = Double(rect.height)
                let mn = Swift.min(w, h)
                x = x * w + Double(rect.minX)
                y = y * h + Double(rect.minY)
                r = r * mn
            }
            x = isSafeNum(x) ? x : 0.5
            y = isSafeNum(y) ? y : 0.5
            r = (r >= 0 && isSafeNum(r)) ? r : 0.5
            self = .radial(center: CGPoint(x: x, y: y), radius: CGFloat(r))
        }
        else {
            return nil
        }
    }
}

// MARK: - Style flattening (PathStyleProps -> PaintStyle)

public extension PaintStyle {

    /// Flatten zrender's `PathStyleProps` into a concrete Core Graphics paint descriptor.
    ///
    /// Resolves the `ZRColor` fill/stroke union (solid `string` colors to a `CGColor`; the gradient &
    /// pattern arms are carried as objects — see `resolvePaintObject` — for clipped drawing), bakes
    /// `fillOpacity`/`strokeOpacity` and the global `opacity` into the color alpha, and maps line
    /// cap/join/dash enums.
    static func from(_ style: PathStyleProps) -> PaintStyle {
        var out = PaintStyle()

        let opacity = style.opacity ?? 1
        let fillOpacity = style.fillOpacity ?? 1
        let strokeOpacity = style.strokeOpacity ?? 1

        out.fill = resolveColor(style.fill, multiplyAlpha: fillOpacity)
        out.stroke = resolveColor(style.stroke, multiplyAlpha: strokeOpacity)

        // Gradient / pattern paint (the non-`string` arms of the `ZRColor` union). `fill`/`stroke`
        // above are `nil` for these; the gradient/pattern object is carried for clipped drawing.
        out.fillAlpha = fillOpacity
        out.strokeAlpha = strokeOpacity
        (out.fillGradient, out.fillPattern) = resolvePaintObject(style.fill)
        (out.strokeGradient, out.strokePattern) = resolvePaintObject(style.stroke)

        out.lineWidth = style.lineWidth ?? 1
        out.lineDashOffset = style.lineDashOffset ?? 0
        out.lineCap = mapLineCap(style.lineCap)
        out.lineJoin = mapLineJoin(style.lineJoin)
        out.miterLimit = style.miterLimit ?? 10
        out.opacity = opacity
        out.strokeFirst = style.strokeFirst ?? false

        // lineDash: the concrete `number[]` form, plus the 'solid'/'dashed'/'dotted' keyword
        // presets resolved to lineWidth-relative arrays exactly as zrender's `normalizeLineDash`
        // (canvas/dashStyle.ts:5-15): 'solid' → no dash, 'dashed' → [4·lw, 2·lw], 'dotted' → [lw];
        // the dashed/dotted presets only apply when lineWidth > 0 (`false`/`solid`/nil → no dash).
        switch style.lineDash {
        case .some(.values(let values)) where !values.isEmpty:
            out.lineDash = values
        case .some(.dashed) where out.lineWidth > 0:
            out.lineDash = [4 * out.lineWidth, 2 * out.lineWidth]
        case .some(.dotted) where out.lineWidth > 0:
            out.lineDash = [out.lineWidth]
        default:
            break
        }

        return out
    }
}

public extension PaintStyle {

    /// The paint of `path` in its own coordinate space: its style plus what only the element knows.
    /// `nil` when the path has no style.
    static func from(_ path: Path) -> PaintStyle? {
        guard let style = path.pathStyle else { return nil }
        var out = from(style)

        // strokeNoScale: the stroke keeps its authored width and dash whatever the element's scale
        // (upstream `bindPathAndTextCommonStyle` and dashStyle.ts `getLineDash`). The element's
        // transform is on the CTM when the path is stroked, so divide by its scale to cancel it —
        // otherwise a symbol built as a 2×2 shape scaled by size/2 would stroke size/2× too thick.
        if style.strokeNoScale == true {
            let lineScale = path.getLineScale()
            if lineScale > 1e-10 && lineScale != 1 {
                out.lineWidth /= lineScale
                out.lineDash = out.lineDash?.map { $0 / lineScale }
                out.lineDashOffset /= lineScale
            }
        }

        // zrender resolves gradient coordinates against the element's LOCAL bounding rect
        // (canvas/graphic.ts `rect = el.getBoundingRect()`), the space of the replayed geometry.
        if out.fillGradient != nil || out.strokeGradient != nil, let br = path.getBoundingRect() {
            out.boundingRect = CGRect(x: br.x, y: br.y, width: br.width, height: br.height)
        }
        return out
    }
}

/// The elements of a series share a few colors, and each one is resolved again on every frame. Like the cache of
/// `color.parse`, it belongs to the thread that draws.
private struct ResolvedColorKey: Hashable {
    let string: String
    let alpha: Double
}
private var resolvedColors: [ResolvedColorKey: CGColor] = [:]

/// Resolve a `ZRColor` to a `CGColor`. Solid string colors only; gradients & patterns return `nil`
/// (see `resolvePaintObject`). The string `'none'` (no paint) also returns `nil`.
func resolveColor(_ c: ZRColor?, multiplyAlpha: Double) -> CGColor? {
    guard let c = c else { return nil }
    switch c {
    case .string(let s):
        if s == "none" { return nil }
        let key = ResolvedColorKey(string: s, alpha: multiplyAlpha)
        if let resolved = resolvedColors[key] { return resolved }
        guard let arr = color.parse(s) else { return nil }
        // color.parse → [r, g, b, a] with r/g/b in 0..255 and a in 0..1.
        let resolved = CGColor(
            srgbRed: CGFloat(arr[0] / 255),
            green: CGFloat(arr[1] / 255),
            blue: CGFloat(arr[2] / 255),
            alpha: CGFloat(arr[3] * multiplyAlpha)
        )
        if resolvedColors.count >= 512 { resolvedColors.removeAll(keepingCapacity: true) }
        resolvedColors[key] = resolved
        return resolved
    case .linearGradient, .radialGradient, .pattern:
        // Gradient / pattern paint is carried as an object (see `resolvePaintObject`) and drawn
        // clipped to the path; it produces no solid CGColor.
        return nil
    }
}

/// Extract the gradient / pattern object from a `ZRColor` union (the non-`string` arms). Returns
/// `(gradient, pattern)` with at most one non-nil.
func resolvePaintObject(_ c: ZRColor?) -> (Gradient?, Pattern?) {
    guard let c = c else { return (nil, nil) }
    switch c {
    case .string:
        return (nil, nil)
    case .linearGradient(let g):
        return (g, nil)
    case .radialGradient(let g):
        return (g, nil)
    case .pattern(let p):
        return (nil, p)
    }
}

/// `isFinite` (canvas/helper.ts `isSafeNum`): rejects NaN / ±Infinity.
func isSafeNum(_ x: Double) -> Bool {
    return x.isFinite
}

#if canImport(ImageIO)
/// Decode cache for `loadCGImage`, keyed by the source string. A tiled Pattern fill calls
/// `loadCGImage` on every fill, and a repaint re-runs it each frame, so without this the same image
/// (e.g. a 180×180 asset/test.png) would be re-decoded continuously. Browsers cache decoded images
/// by URL; this is the native equivalent. NSCache is thread-safe + memory-pressure aware.
private let _cgImageDecodeCache = NSCache<NSString, CGImage>()
#endif

/// Decode a `string` image source (file path or `data:` URI) to a `CGImage` via ImageIO.
/// TODO: a remote (http) URL gives `nil`. An app can load it itself in `platform.loadImage`.
/// (public: shared with RasterizerPainter's image/pattern resolution.)
public func loadCGImage(_ src: String) -> CGImage? {
    #if canImport(ImageIO)
    let cacheKey = src as NSString
    if let cached = _cgImageDecodeCache.object(forKey: cacheKey) { return cached }
    var data: Data?
    if src.hasPrefix("data:") {
        // data:[<mime>][;base64],<payload>
        if let comma = src.firstIndex(of: ","), src.contains(";base64") {
            // RFC 2397 payloads embedded by SVG exporters are commonly line-wrapped. Browsers
            // ignore ASCII whitespace while decoding data URLs, so mirror that behavior instead
            // of rejecting an otherwise valid image (the official Sicily SVG is one such asset).
            data = Data(
                base64Encoded: String(src[src.index(after: comma)...]),
                options: .ignoreUnknownCharacters
            )
        }
        else if let comma = src.firstIndex(of: ",") {
            // Non-base64 (percent-encoded) data URI, e.g. `data:image/svg+xml,<svg .../>`.
            // The payload is URL-encoded text; decode it, falling back to its raw UTF-8 bytes.
            let payload = String(src[src.index(after: comma)...])
            data = (payload.removingPercentEncoding ?? payload).data(using: .utf8)
        }
    }
    else if let url = URL(string: src), url.isFileURL {
        data = try? Data(contentsOf: url)
    }
    else {
        data = try? Data(contentsOf: URL(fileURLWithPath: src))
    }
    guard let data = data,
          let source = CGImageSourceCreateWithData(data as CFData, nil),
          let img = CGImageSourceCreateImageAtIndex(source, 0, nil) else {
        return nil
    }
    _cgImageDecodeCache.setObject(img, forKey: cacheKey)
    return img
    #else
    // note (platform): ImageIO unavailable — pattern/image string decode unsupported on this platform.
    return nil
    #endif
}

// MARK: - Text style flattening (TSpanStyleProps -> TextStyle)

public extension TextStyle {

    /// Flatten a `TSpanStyleProps` into a Core Text paint descriptor. Resolves fill / stroke
    /// (solid colors only) and the font fields.
    static func from(_ s: TSpanStyleProps) -> TextStyle {
        var out = TextStyle()
        out.font = s.font
        out.fontSize = s.fontSize
        out.fontFamily = s.fontFamily
        if let fw = s.fontWeight { out.bold = fontWeightIsBold(fw) }
        if let fst = s.fontStyle { out.italic = (fst == .italic || fst == .oblique) }

        let fillOpacity = s.fillOpacity ?? 1
        let strokeOpacity = s.strokeOpacity ?? 1
        out.fill = resolveColor(s.fill, multiplyAlpha: fillOpacity)
        out.stroke = resolveColor(s.stroke, multiplyAlpha: strokeOpacity)
        // Gradient / pattern text is not painted. Upstream's canvas painter does not support it either:
        // `brushText` never assigns the gradient, so the text takes whatever fillStyle was set before.
        out.lineWidth = s.lineWidth ?? 1
        out.lineCap = mapLineCap(s.lineCap)
        out.lineJoin = mapLineJoin(s.lineJoin)
        out.miterLimit = s.miterLimit ?? 10
        out.lineDashOffset = s.lineDashOffset ?? 0
        switch s.lineDash {
        case .some(.values(let values)) where !values.isEmpty:
            out.lineDash = values
        case .some(.dashed) where out.lineWidth > 0:
            out.lineDash = [4 * out.lineWidth, 2 * out.lineWidth]
        case .some(.dotted) where out.lineWidth > 0:
            out.lineDash = [out.lineWidth]
        default:
            break
        }
        out.textAlign = s.textAlign
        out.textBaseline = s.textBaseline
        out.strokeFirst = s.strokeFirst ?? false
        return out
    }
}

func mapLineCap(_ cap: String?) -> CGLineCap {
    switch cap {
    case "round": return .round
    case "square": return .square
    default: return .butt   // canvas default
    }
}

func mapLineJoin(_ join: String?) -> CGLineJoin {
    switch join {
    case "round": return .round
    case "bevel": return .bevel
    default: return .miter  // canvas default
    }
}

#endif

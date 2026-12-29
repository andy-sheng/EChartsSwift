// EChartsApple — draws on a `CGContext`. Hand-written, not a translation.
//
// `CGRenderer` is the `SceneCanvas` of Apple platforms: RenderCore walks the display list and calls it. The path
// geometry is compiled once per `PathProxy` and kept in a `CGGeometryCache`.

import Foundation
#if canImport(QuartzCore)
import CoreGraphics
import CoreText
import RenderCore
import ZRenderKit

public final class CGRenderer: SceneCanvas {

    public let ctx: CGContext

    /// `true` when the context CTM has been flipped to y-down (the canvas convention). Used to
    /// correct the shadow offset, whose sign is taken in device space (see `shadow`).
    public let flipped: Bool

    /// Device pixels per user unit of the context as handed in, i.e. the device pixel ratio. Core
    /// Graphics takes shadow offset and blur in device pixels, unaffected by the CTM.
    public let deviceScale: Double

    public var surfaceWidth: Double { return Double(ctx.width) / deviceScale }
    public var surfaceHeight: Double { return Double(ctx.height) / deviceScale }

    /// The parts of the graphics state Core Graphics cannot be asked for, tracked through
    /// `save()` / `restore()`.
    private struct State {
        var alpha: Double = 1
        var hasShadow = false
    }
    private var _state = State()
    private var _savedStates: [State] = []

    private var currentPath: CGPath = CGMutablePath()
    private var currentCurve: CGGeometry?   // Of `currentPath`, if it is a dense curve.
    public let geometryCache: CGGeometryCache

    /// Something was drawn without its image, because there is none (yet).
    public private(set) var missedImage = false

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
    public convenience init?(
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

    // MARK: - Paths

    public func setPath(_ path: PathProxy, percent: Double) {
        let geometry = geometryCache.geometry(for: path, percent: percent)
        currentPath = geometry.path
        currentCurve = geometry.isDenseCurve ? geometry : nil
    }

    public func fill(_ style: PaintStyle) {
        // Gradient fill: clip to the path and draw the gradient (mirrors canvas `ctx.fillStyle =
        // gradient`). objectBoundingBox vs userSpaceOnUse coords resolved in `drawGradient`.
        if let g = style.fillGradient {
            fillGradientClipped(g, alpha: style.fillAlpha, rect: style.boundingRect)
            return
        }
        // Pattern fill: tiled image clipped to the path (best-effort).
        if let pat = style.fillPattern, let img = resolvePatternImage(pat) {
            fillPatternClipped(img, pattern: pat, alpha: style.fillAlpha)
            return
        }
        guard let fill = style.fill else { return }   // no fill / fill == 'none'
        ctx.addPath(currentPath)
        ctx.setFillColor(fill.cgColor)
        // fillPath() consumes the current path.
        ctx.fillPath()
    }

    /// Large-symbol boost fill (zrender LargeSymbolDraw.afterBrush): fill the packed
    /// `[x, y, w, h, ...]` per-datum squares under the current CTM and color. Filling one path of a million
    /// circles with `CGContext.fillPath` is super-linear (a 5× point count measured ~32× slower).
    ///
    /// Scatter must preserve independent per-point alpha. The rects of a `compound` path are one path in
    /// upstream, painted with one `fill()`: overlapping rects never add up a translucent color, the element
    /// alpha, a shadow or a blend mode. `composited` = the gstate holds any of the latter three.
    public func fillRects(_ packed: [Double], _ style: PaintStyle, compound: Bool, composited: Bool) {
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
            fillCompoundRects(packed, fill.with(alpha: 1).cgColor)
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
        ctx.setFillColor(fill.cgColor)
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

    /// 20 000 circles of 10 pixels take minutes as one path.
    public var prefersPathChunks: Bool { return true }

    /// Large-symbol chunks (`Path.largeSymbolPathChunks`): fill every chunk, then stroke every
    /// chunk (`strokeFirst` swaps the passes), as the single path would be painted. Canvas paints
    /// that path with one `fill()` / `stroke()`, so overlapping symbols never compound a
    /// translucent color, the element alpha, a shadow or a blend mode. A pass that has any of those
    /// paints its chunks opaque into one transparency layer and composites the layer once with them.
    /// `composited` = the gstate holds element alpha, a shadow or a blend mode.
    public func paintChunks(_ chunks: [PathProxy], _ style: PaintStyle, composited: Bool) {
        let paths = geometryCache.paths(forChunks: chunks)
        currentCurve = nil
        for stroking in style.strokeFirst ? [true, false] : [false, true] {
            guard let color = stroking ? style.stroke : style.fill else { continue }
            let layered = composited || color.alpha < 1
            var pass = style
            if layered {
                let opaque = color.with(alpha: 1)
                if stroking { pass.stroke = opaque } else { pass.fill = opaque }
                ctx.saveGState()
                ctx.setAlpha(CGFloat(style.opacity) * color.alpha)
                // Inside the layer: alpha 1, no shadow, normal blend; all three apply when it ends.
                ctx.beginTransparencyLayer(auxiliaryInfo: nil)
            }
            for path in paths {
                currentPath = path
                if stroking { stroke(pass) } else { fill(pass) }
            }
            if layered {
                ctx.endTransparencyLayer()
                ctx.restoreGState()
            }
        }
    }

    public func stroke(_ style: PaintStyle) {
        // Gradient / pattern stroke: replace the path with its stroked outline, then fill that
        // outline with the gradient/pattern (Core Graphics has no "stroke with gradient").
        if style.strokeGradient != nil || style.strokePattern != nil {
            strokeWithPaint(style)
            return
        }
        guard let stroke = style.stroke, style.lineWidth > 0 else { return }
        if strokeDenseCurve(style, stroke) { return }
        ctx.addPath(currentPath)
        ctx.setStrokeColor(stroke.cgColor)
        applyStrokeGeometry(style)
        // strokePath() consumes the current path.
        ctx.strokePath()
    }

    /// Stroke the current path in strips, if it is a dense curve. A dash pattern would start again in each strip,
    /// and a miter join is not round.
    private func strokeDenseCurve(_ style: PaintStyle, _ stroke: RGBAColor) -> Bool {
        guard let curve = currentCurve, style.lineDash?.isEmpty ?? true, style.lineJoin != .miter,
              let strips = curve.strokeStrips(ctx.ctm, style.lineWidth) else { return false }
        // The clips would cut off the shadow. The layer has it as a whole.
        if _state.hasShadow { ctx.beginTransparencyLayer(auxiliaryInfo: nil) }
        ctx.setFillColor(stroke.cgColor)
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
    private func fillGradientClipped(_ g: Gradient, alpha: Double, rect: BoundingRect?) {
        guard let grad = makeCGGradient(g, alpha: alpha) else { return }
        paintThroughClip(currentPath) {
            drawGradient(g, grad, rect: rect)
        }
    }

    /// Clip to `path` and run `paint`, for the paints Core Graphics can only draw through a clip.
    ///
    /// Such a paint casts no shadow, because the clip is not a drawing source. When a shadow is set,
    /// the painted area is composited as one transparency layer, which gives it the shadow canvas
    /// `ctx.fillStyle = gradient; ctx.fill()` has. The layer is a bitmap that is allocated, cleared and
    /// composited per call, so it is used only then and bounded to the path.
    private func paintThroughClip(_ path: CGPath, alpha: Double = 1, _ paint: () -> Void) {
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
        ctx.clip()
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
        ctx.setLineCap(style.lineCap.cg)
        ctx.setLineJoin(style.lineJoin.cg)
        ctx.setMiterLimit(CGFloat(style.miterLimit))
        ctx.setLineDash(
            phase: CGFloat(style.lineDashOffset), lengths: (style.lineDash ?? []).map { CGFloat($0) }
        )
    }

    /// Build a `CGGradient` from a `Gradient`'s `colorStops`, multiplying each stop alpha by
    /// `alpha` (the fill/stroke opacity).
    private func makeCGGradient(_ g: Gradient, alpha: Double) -> CGGradient? {
        let stops = g.resolvedStops(alpha: alpha)
        guard !stops.isEmpty else { return nil }
        return CGGradient(
            colorsSpace: CGColorSpaceCreateDeviceRGB(),
            colors: stops.map { $0.color.cgColor } as CFArray,
            locations: stops.map { CGFloat($0.offset) }
        )
    }

    /// Draw `grad` into the current (clipped) region, positioned per the gradient geometry. The end
    /// stops extend beyond the gradient, as in canvas.
    private func drawGradient(_ g: Gradient, _ grad: CGGradient, rect: BoundingRect?) {
        let opts: CGGradientDrawingOptions = [.drawsBeforeStartLocation, .drawsAfterEndLocation]
        switch GradientGeometry(g, rect: rect) {
        case .linear(let x, let y, let x2, let y2)?:
            ctx.drawLinearGradient(grad, start: CGPoint(x: x, y: y), end: CGPoint(x: x2, y: y2), options: opts)
        case .radial(let x, let y, let r)?:
            let center = CGPoint(x: x, y: y)
            ctx.drawRadialGradient(
                grad, startCenter: center, startRadius: 0, endCenter: center, endRadius: CGFloat(r), options: opts
            )
        case nil:
            break
        }
    }

    private func fillPatternClipped(_ img: CGImage, pattern: Pattern, alpha: Double) {
        paintThroughClip(currentPath, alpha: alpha) {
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
        // The numbers come from the option: "abc", 1e300.
        guard width.isFinite, height.isFinite, minX.isFinite, maxY.isFinite else { return }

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

        // A tile smaller than one device pixel is a flat color, whatever its exact size. So are more tiles than pixels.
        if imgW * imgH * pixelArea < 1 || (width / imgW) * (height / imgH) > maxTiledPixels {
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

    /// An SVG pattern (`svgElement`) is not drawn, upstream's canvas painter does not either.
    private func resolvePatternImage(_ pattern: Pattern) -> CGImage? {
        return resolve(pattern.image)
    }

    private func resolve(_ source: ImageSource) -> CGImage? {
        let image = resolveCGImage(source)
        // TODO: a remote URL is never loaded (`createOrUpdateImage` of zrender/src/graphic/helper/image.ts
        // is not ported).
        if image == nil { missedImage = true }
        return image
    }

    // MARK: - Images

    /// Mirrors canvas `drawImage(img, sx, sy, sw, sh, dx, dy, dw, dh)`.
    public func drawImage(_ image: ImageSource, source: SceneRect?, in rect: SceneRect) {
        guard var image = resolve(image) else { return }
        if let source = source {
            let crop = CGRect(x: source.x, y: source.y, width: source.width, height: source.height)
            image = image.cropping(to: crop) ?? image
        }
        // The destination rect is in the current (already y-down) user space. CGContext.draw
        // would otherwise paint images bottom-up; flip locally so the image is upright.
        ctx.saveGState()
        // Match canvas imageSmoothingQuality="high" for large downscales. Core Graphics' default
        // interpolation noticeably washes out high-frequency raster detail (for example the relief
        // texture embedded in the Sicily SVG) when a multi-megapixel source is fitted to the chart.
        ctx.interpolationQuality = .high
        ctx.translateBy(x: CGFloat(rect.x), y: CGFloat(rect.y + rect.height))
        ctx.scaleBy(x: 1, y: -1)
        ctx.draw(image, in: CGRect(x: 0, y: 0, width: rect.width, height: rect.height))
        ctx.restoreGState()
    }

    // MARK: - Text

    public func drawText(_ text: String, x: Double, y: Double, _ style: TextStyle) {
        // A single positioned run (a TSpan) drawn via Core Text. Layout (line breaking, per-line
        // x/y, rich-text tiling) is already pre-baked upstream (Contain/text + ZRText) into
        // positioned TSpans; here we draw ONE line at its anchor (x, y) honoring textAlign /
        // textBaseline (mirrors canvas `ctx.fillText/strokeText` + `textAlign`/`textBaseline`).
        if text.isEmpty { return }

        let font = style.font.ctFont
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
        case .right: dx = -CGFloat(width)
        case .center: dx = -CGFloat(width) / 2
        case .left: dx = 0
        }

        // Vertical baseline. The context is y-down (canvas convention), so a "top" anchor places
        // the baseline `ascent` BELOW y (larger y), etc.
        let by: CGFloat
        switch style.textBaseline {
        case .top: by = ascent
        case .middle: by = (ascent - descent) / 2
        case .bottom: by = -descent
        case .alphabetic: by = 0
        }

        let px = CGFloat(x) + dx
        let py = CGFloat(y) + by

        // Glyphs are authored y-up; flip the text matrix so they render upright in the y-down CTM.
        ctx.saveGState()
        ctx.textMatrix = CGAffineTransform(a: 1, b: 0, c: 0, d: -1, tx: 0, ty: 0)
        ctx.setLineCap(style.lineCap.cg)
        ctx.setLineJoin(style.lineJoin.cg)
        ctx.setMiterLimit(CGFloat(style.miterLimit))

        let drawFill = {
            if let fill = style.fill {
                self.ctx.setTextDrawingMode(.fill)
                self.ctx.setFillColor(fill.cgColor)
                self.ctx.textPosition = CGPoint(x: px, y: py)
                CTLineDraw(line, self.ctx)
            }
        }
        let drawStroke = {
            if let stroke = style.stroke, style.lineWidth > 0 {
                self.ctx.setTextDrawingMode(.stroke)
                self.ctx.setStrokeColor(stroke.cgColor)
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

    // MARK: - State

    public func clip(_ path: PathProxy, _ matrix: MatrixArray?) {
        let local = geometryCache.path(for: path)
        var t = matrix.map(CGAffineTransform.init) ?? .identity
        let clip = matrix == nil ? local : local.copy(using: &t) ?? local
        if clip.isEmpty {
            // Canvas clips everything away; Core Graphics would leave the clip unchanged.
            ctx.clip(to: .zero)
            return
        }
        ctx.addPath(clip)
        ctx.clip()
    }

    public func transform(_ matrix: MatrixArray) {
        ctx.concatenate(CGAffineTransform(matrix))
    }

    public func opacity(_ alpha: Double) {
        _state.alpha = alpha
        ctx.setAlpha(CGFloat(alpha))
    }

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
            color: shadow.color.cgColor
        )
    }

    public func blend(_ mode: BlendMode) {
        ctx.setBlendMode(mode.cg)
    }

    public func save() {
        _savedStates.append(_state)
        ctx.saveGState()
    }

    public func restore() {
        if let saved = _savedStates.popLast() { _state = saved }
        ctx.restoreGState()
    }

    // MARK: - Layers

    public func drawLayer(_ draw: (CGRenderer) -> Void) {
        let width = ctx.width, height = ctx.height
        guard width > 0, height > 0,
              let layerContext = CGContext(
                data: nil, width: width, height: height,
                bitsPerComponent: 8, bytesPerRow: 0,
                space: CGColorSpaceCreateDeviceRGB(),
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
              ) else { return }

        // Match the destination's complete base transform (canvas y-down flip + DPR). Element-local
        // transforms and clips are then applied exactly as on the main context.
        layerContext.concatenate(ctx.ctm)
        let layer = CGRenderer(layerContext, flipped: flipped, geometryCache: geometryCache)
        draw(layer)
        if layer.missedImage { missedImage = true }

        guard let image = layerContext.makeImage() else { return }
        ctx.saveGState()
        ctx.concatenate(ctx.ctm.inverted())
        ctx.setAlpha(1)
        ctx.setBlendMode(.normal)
        ctx.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        ctx.restoreGState()
    }
}

// MARK: - Bitmaps

/// Replays the draw lists of RenderCore, to check them against direct drawing.
extension CGRenderer: ReplayCanvas {

    public convenience init?(width: Double, height: Double, dpr: Double) {
        self.init(size: CGSize(width: width, height: height), dpr: dpr)
    }

    /// In raw pixels, whatever the transform is.
    private func withPixels(_ draw: (CGRect) -> Void) {
        ctx.saveGState()
        ctx.concatenate(ctx.ctm.inverted())
        draw(CGRect(x: 0, y: 0, width: ctx.width, height: ctx.height))
        ctx.restoreGState()
    }

    public func fade(_ alpha: Double) {
        withPixels { pixels in
            if alpha <= 0 { return ctx.clear(pixels) }
            ctx.setBlendMode(.destinationIn)
            ctx.setFillColor(CGColor(srgbRed: 0, green: 0, blue: 0, alpha: CGFloat(alpha)))
            ctx.fill(pixels)
        }
    }

    public func drawBitmap(_ bitmap: CGRenderer) {
        guard let image = bitmap.ctx.makeImage() else { return }
        withPixels { ctx.draw(image, in: $0) }
    }

    public func makeImageLike() -> ImageLike? {
        return ctx.makeImage()
    }
}

#endif

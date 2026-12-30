// ECharts — draws on a `CGContext`. Hand-written, not a translation.
//
// It is the part of `CanvasRenderingContext2D` that the canvas painter of zrender uses, one level higher: with whole paints
// instead of single properties. `DrawListReader` calls it. The origin is at the top left and y goes down.

#if canImport(QuartzCore)
import CoreGraphics
import CoreText
import Foundation

final class CGRenderer {

    let ctx: CGContext

    /// `true` when the context CTM has been flipped to y-down (the canvas convention). Used to
    /// correct the shadow offset, whose sign is taken in device space (see `shadow`).
    let flipped: Bool

    /// Device pixels per user unit of the context as handed in, i.e. the device pixel ratio. Core
    /// Graphics takes shadow offset and blur in device pixels, unaffected by the CTM.
    let deviceScale: Double

    /// The parts of the graphics state Core Graphics cannot be asked for, tracked through
    /// `save()` / `restore()`.
    private struct State {
        var alpha: Double = 1
        var hasShadow = false
        var blend = BlendMode.sourceOver

        /// Something applies to the result of each painting.
        var isComposited: Bool { return alpha != 1 || hasShadow || blend != .sourceOver }
    }
    private var _state = State()
    private var _savedStates: [State] = []

    init(_ ctx: CGContext, flipped: Bool) {
        self.ctx = ctx
        self.flipped = flipped
        let base = ctx.ctm
        self.deviceScale = Double(abs(base.a * base.d - base.b * base.c).squareRoot())
    }

    /// A renderer over a new transparent bitmap of `width` × `height` points whose user space is the one of the chart: points,
    /// y down. `prepare` draws below everything else, in raw device pixels. `nil` for a size no bitmap can have.
    convenience init?(
        width: Double, height: Double, dpr: Double, prepare: (CGContext, CGRect) -> Void = { _, _ in }
    ) {
        guard let pxW = Int(exactly: (width * dpr).rounded()),
              let pxH = Int(exactly: (height * dpr).rounded()),
              let ctx = CGContext(
                data: nil, width: Swift.max(pxW, 1), height: Swift.max(pxH, 1),
                bitsPerComponent: 8, bytesPerRow: 0,
                space: CGColorSpaceCreateDeviceRGB(),
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
              ) else { return nil }
        prepare(ctx, CGRect(x: 0, y: 0, width: pxW, height: pxH))
        ctx.translateBy(x: 0, y: CGFloat(pxH))
        ctx.scaleBy(x: CGFloat(dpr), y: -CGFloat(dpr))
        self.init(ctx, flipped: true)
    }

    // MARK: - Paths

    func fill(_ path: CompiledPath, _ paint: Paint) {
        switch paint {
        case .color(let color):
            ctx.addPath(path.path)
            ctx.setFillColor(color.cgColor)
            // fillPath() consumes the current path.
            ctx.fillPath()
        case .gradient(let gradient):
            paintThroughClip(path.path) { drawGradient(gradient) }
        case .pattern(let pattern):
            paintThroughClip(path.path, alpha: pattern.alpha) { Self.tilePattern(pattern, into: ctx) }
        }
    }

    /// Fills the rects or symbols of a large series.
    ///
    /// The rects of a `compound` path are one path in ECharts, painted with one `fill()`: where they overlap, a translucent
    /// color, the opacity, a shadow or a blend mode never adds up. Other rects are painted one after the other, and do add up.
    func fillRects(_ rects: [CGRect], _ paint: Paint, compound: Bool) {
        if rects.isEmpty { return }
        guard case .color(let color) = paint else { return fillRectsWithPaint(rects, paint) }
        if compound {
            composite(color) { fillCompoundRects(rects, $0.cgColor) }
            return
        }
        // Per-datum `ctx.fill(rect)` in a tight loop — exactly zrender's `ctx.fillRect(...)` per point
        // (LargeSymbolDraw.ts:162), each an O(1) primitive fill. NOT `CGContext.fill([CGRect])`: the
        // unbounded array overload merges the rects into one scan-conversion and is super-linear (measured
        // ~37× slower for 4× the rects), i.e. the same pathology the boost exists to avoid.
        ctx.setFillColor(color.cgColor)
        for rect in rects { ctx.fill(rect) }
    }

    /// Runs `draw` with a color so that shapes that overlap look like one path: the alpha of the color and what applies to the
    /// result are applied once, to all of them.
    private func composite(_ color: PaintColor, _ draw: (PaintColor) -> Void) {
        if color.alpha == 1 && !_state.isComposited { return draw(color) }
        ctx.saveGState()
        ctx.setAlpha(CGFloat(_state.alpha * color.alpha))
        // Inside the layer: alpha 1, no shadow, normal blend; all three apply when it ends.
        ctx.beginTransparencyLayer(auxiliaryInfo: nil)
        draw(color.opaque)
        ctx.endTransparencyLayer()
        ctx.restoreGState()
    }

    /// A gradient or a pattern is drawn once, over the area that the rects cover. The rects are not a clip,
    /// because a clip of N sub-paths is as slow as a fill of N sub-paths.
    private func fillRectsWithPaint(_ rects: [CGRect], _ paint: Paint) {
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.beginTransparencyLayer(auxiliaryInfo: nil)
        fillCompoundRects(rects, CGColor(srgbRed: 0, green: 0, blue: 0, alpha: 1))
        // Replaces the color and keeps the coverage.
        ctx.setBlendMode(.sourceIn)
        switch paint {
        case .gradient(let gradient):
            drawGradient(gradient)
        case .pattern(let pattern):
            // The tiles leave no gap, but a pattern that does not repeat covers only a part of the rects.
            ctx.beginTransparencyLayer(auxiliaryInfo: nil)
            ctx.setAlpha(CGFloat(pattern.alpha))
            Self.tilePattern(pattern, into: ctx)
            ctx.endTransparencyLayer()
        case .color:
            break
        }
        ctx.endTransparencyLayer()
    }

    /// Fill rects with an opaque color. Bounded batches reduce the overdraw without building a super-linear
    /// N-sub-path CGPath.
    private func fillCompoundRects(_ rects: [CGRect], _ fill: CGColor) {
        ctx.setFillColor(fill)
        for start in stride(from: 0, to: rects.count, by: 32) {
            ctx.fill(Array(rects[start..<min(start + 32, rects.count)]))
        }
    }

    /// Fills or strokes the parts of one path. 20 000 circles of 10 pixels take minutes as one path.
    func paintParts(_ paths: [CGPath], _ color: PaintColor, stroke line: LineStyle? = nil) {
        if let line, line.width <= 0 { return }
        composite(color) { color in
            if let line {
                applyStrokeGeometry(line)
                ctx.setStrokeColor(color.cgColor)
            }
            else {
                ctx.setFillColor(color.cgColor)
            }
            for path in paths {
                ctx.addPath(path)
                if line != nil { ctx.strokePath() } else { ctx.fillPath() }
            }
        }
    }

    func stroke(_ path: CompiledPath, _ paint: Paint, _ line: LineStyle) {
        guard line.width > 0 else { return }
        switch paint {
        case .color(let color):
            if strokeDenseCurve(path, color, line) { return }
            ctx.addPath(path.path)
            ctx.setStrokeColor(color.cgColor)
            applyStrokeGeometry(line)
            // strokePath() consumes the current path.
            ctx.strokePath()
        case .gradient(let gradient):
            // Core Graphics has no stroke with a gradient or a pattern, so its outline is filled.
            guard let outline = outline(path.path, line) else { return }
            paintThroughClip(outline) { drawGradient(gradient) }
        case .pattern(let pattern):
            guard let outline = outline(path.path, line) else { return }
            paintThroughClip(outline, alpha: pattern.alpha) { Self.tilePattern(pattern, into: ctx) }
        }
    }

    private func outline(_ path: CGPath, _ line: LineStyle) -> CGPath? {
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.addPath(path)
        applyStrokeGeometry(line)
        ctx.replacePathWithStrokedPath()
        let outline = ctx.path
        ctx.beginPath()
        return outline
    }

    /// Stroke a path in strips, if it is a dense curve. A dash pattern would start again in each strip,
    /// and a miter join is not round.
    private func strokeDenseCurve(_ path: CompiledPath, _ color: PaintColor, _ line: LineStyle) -> Bool {
        guard path.isDenseCurve, line.dash.isEmpty, line.join != .miter,
              let strips = path.strokeStrips(ctx.ctm, line.width) else { return false }
        // The clips would cut off the shadow. The layer has it as a whole.
        if _state.hasShadow { ctx.beginTransparencyLayer(auxiliaryInfo: nil) }
        ctx.setFillColor(color.cgColor)
        applyStrokeGeometry(line)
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

    // MARK: - Gradients and patterns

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

    private func applyStrokeGeometry(_ line: LineStyle) {
        ctx.setLineWidth(CGFloat(line.width))
        ctx.setLineCap(line.cap)
        ctx.setLineJoin(line.join)
        ctx.setMiterLimit(CGFloat(line.miterLimit))
        ctx.setLineDash(phase: CGFloat(line.dashOffset), lengths: line.dash)
    }

    /// Draws the gradient into the current clip. The end stops extend beyond it, as in canvas.
    private func drawGradient(_ gradient: Gradient) {
        let options: CGGradientDrawingOptions = [.drawsBeforeStartLocation, .drawsAfterEndLocation]
        switch gradient.geometry {
        case .linear(let start, let end):
            ctx.drawLinearGradient(gradient.colors, start: start, end: end, options: options)
        case .radial(let center, let radius):
            ctx.drawRadialGradient(
                gradient.colors, startCenter: center, startRadius: 0, endCenter: center, endRadius: CGFloat(radius),
                options: options
            )
        }
    }

    /// Tile the image of the pattern over the clip region of `ctx`. The current user space has to be the one of the painted path.
    ///
    /// zrender gives the transform of a pattern to the canvas pattern and tiles the RAW image (period = image size) in
    /// pattern-local space, mapping the whole grid into the space of the path. We do that exactly: concatenate the transform
    /// onto the CTM, tile the raw image in local space, and map the bounding box of the clip back through the inverse to bound
    /// the tile indices. An axis that does not repeat has a single tile, at the pattern origin.
    private static func tilePattern(_ pattern: Pattern, into ctx: CGContext) {
        let img = pattern.image, m = pattern.transform
        let bb = ctx.boundingBoxOfClipPath
        let imgW = CGFloat(img.width), imgH = CGFloat(img.height)
        guard imgW > 0, imgH > 0, m.a * m.d - m.b * m.c != 0, bb.width > 0, bb.height > 0 else { return }

        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.concatenate(m)

        // Tile extent: the world clip box mapped into pattern-local space (axis-aligned bbox of the
        // four mapped corners). Tiles step by the RAW image size — the scale already lives in the CTM.
        let local = bb.applying(m.inverted())
        // A repeating axis tiles across the mapped clip extent; a non-repeating axis collapses to a
        // single tile at the pattern origin (local 0 → the half-open interval [0, imgW) / [0, imgH)).
        let tileX = pattern.repeatsX, tileY = pattern.repeatsY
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

    // MARK: - Images

    /// `drawImage(img, sx, sy, sw, sh, dx, dy, dw, dh)` of canvas. `source`: the part of the image to draw, in its pixels.
    func drawImage(_ image: CGImage, source: CGRect?, in rect: CGRect) {
        let image = source.flatMap(image.cropping) ?? image
        // The destination rect is in the current (already y-down) user space. CGContext.draw
        // would otherwise paint images bottom-up; flip locally so the image is upright.
        ctx.saveGState()
        // Match canvas imageSmoothingQuality="high" for large downscales. Core Graphics' default
        // interpolation noticeably washes out high-frequency raster detail (for example the relief
        // texture embedded in the Sicily SVG) when a multi-megapixel source is fitted to the chart.
        ctx.interpolationQuality = .high
        ctx.translateBy(x: rect.origin.x, y: rect.origin.y + rect.size.height)
        ctx.scaleBy(x: 1, y: -1)
        ctx.draw(image, in: CGRect(origin: .zero, size: rect.size))
        ctx.restoreGState()
    }

    // MARK: - Text

    /// One line of text at its anchor (x, y). The core has broken the lines and placed the parts of a rich text.
    /// `outline`: stroke the glyphs instead of filling them.
    func drawText(_ text: String, x: Double, y: Double, _ style: TextStyle, _ color: PaintColor, stroke outline: LineStyle?) {
        if text.isEmpty { return }
        if let outline, outline.width <= 0 { return }

        let font = style.font.ctFont
        // Without `kCTForegroundColorFromContextAttributeName`, Core Text ignores the color of the context and draws in black.
        let attr = NSAttributedString(string: text, attributes: [
            NSAttributedString.Key(kCTFontAttributeName as String): font,
            NSAttributedString.Key(kCTForegroundColorFromContextAttributeName as String): true
        ])
        let line = CTLineCreateWithAttributedString(attr)

        var ascent: CGFloat = 0, descent: CGFloat = 0, leading: CGFloat = 0
        let width = CTLineGetTypographicBounds(line, &ascent, &descent, &leading)

        // Horizontal anchor (text-anchor: start/middle/end ≡ left/center/right).
        let dx: CGFloat
        switch style.align {
        case .right: dx = -CGFloat(width)
        case .center: dx = -CGFloat(width) / 2
        case .left: dx = 0
        }

        // Vertical baseline. The context is y-down (canvas convention), so a "top" anchor places
        // the baseline `ascent` BELOW y (larger y), etc.
        let by: CGFloat
        switch style.baseline {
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
        if let outline {
            applyStrokeGeometry(outline)
            ctx.setTextDrawingMode(.stroke)
            ctx.setStrokeColor(color.cgColor)
        }
        else {
            ctx.setTextDrawingMode(.fill)
            ctx.setFillColor(color.cgColor)
        }
        ctx.textPosition = CGPoint(x: px, y: py)
        CTLineDraw(line, ctx)
        ctx.restoreGState()
    }

    // MARK: - State

    /// Intersect the clip with `path`, whose points are transformed by `matrix` and then by the present transform. Without a
    /// path, or with an empty one, everything is clipped away.
    func clip(_ path: CGPath?, _ matrix: CGAffineTransform = .identity) {
        guard let path, !path.isEmpty else {
            // Canvas clips everything away; Core Graphics would leave the clip unchanged.
            ctx.clip(to: .zero)
            return
        }
        var matrix = matrix
        ctx.addPath(matrix.isIdentity ? path : path.copy(using: &matrix) ?? path)
        ctx.clip()
    }

    func transform(_ matrix: CGAffineTransform) {
        ctx.concatenate(matrix)
    }

    func opacity(_ alpha: Double) {
        _state.alpha = alpha
        ctx.setAlpha(CGFloat(alpha))
    }

    func shadow(_ shadow: ShadowStyle?) {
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

    func blend(_ mode: BlendMode) {
        _state.blend = mode
        ctx.setBlendMode(mode.cg)
    }

    func save() {
        _savedStates.append(_state)
        ctx.saveGState()
    }

    func restore() {
        // (A damaged frame can have one too many.)
        guard let saved = _savedStates.popLast() else { return }
        _state = saved
        ctx.restoreGState()
    }

    // MARK: - Layers

    /// Run `draw` on an empty canvas of the same size and transform, and put the result on this one.
    func drawLayer(_ draw: (CGRenderer) -> Void) {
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
        let layer = CGRenderer(layerContext, flipped: flipped)
        draw(layer)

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

extension CGRenderer {

    /// In raw pixels, whatever the transform is.
    private func withPixels(_ draw: (CGRect) -> Void) {
        ctx.saveGState()
        ctx.concatenate(ctx.ctm.inverted())
        draw(CGRect(x: 0, y: 0, width: ctx.width, height: ctx.height))
        ctx.restoreGState()
    }

    /// Multiply all pixels by `alpha`. 0 clears them.
    func fade(_ alpha: Double) {
        withPixels { pixels in
            if alpha <= 0 { return ctx.clear(pixels) }
            ctx.setBlendMode(.destinationIn)
            ctx.setFillColor(CGColor(srgbRed: 0, green: 0, blue: 0, alpha: CGFloat(alpha)))
            ctx.fill(pixels)
        }
    }

    /// Put `bitmap` over all of this canvas, whatever the transform is.
    func drawBitmap(_ bitmap: CGRenderer) {
        guard let image = bitmap.ctx.makeImage() else { return }
        withPixels { ctx.draw(image, in: $0) }
    }
}

#endif

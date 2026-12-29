// RenderCore — a `SceneCanvas` that writes a draw list. Hand-written, not a translation.
//
// See DrawListFormat.swift for what it writes. Paths, texts, fonts and images are resources: the host gets them once
// and later frames only name them, so a frame in which little changes is short.

import Foundation
import ZRenderKit

public final class DrawListRecorder: SceneCanvas {

    public private(set) var surfaceWidth: Double
    public private(set) var surfaceHeight: Double
    public private(set) var deviceScale: Double

    private let resources: DrawListResources

    /// Where the drawing instructions go: the frame, or a scene or surface that is recorded for the resource section.
    private var ops: ContiguousArray<UInt32> = []

    /// What the host has as its paint and stroke style, to not send them again for each element.
    private var sentPaint: ContiguousArray<UInt32> = []
    private var sentStroke: ContiguousArray<UInt32> = []
    private var words: ContiguousArray<UInt32> = []

    private var path = 0

    public convenience init(width: Double, height: Double, dpr: Double) {
        self.init(width: width, height: height, dpr: dpr, resources: DrawListResources())
    }

    private init(width: Double, height: Double, dpr: Double, resources: DrawListResources) {
        surfaceWidth = width
        surfaceHeight = height
        deviceScale = dpr
        self.resources = resources
    }

    // MARK: Frames

    /// Change the size of the following frames.
    public func resize(width: Double, height: Double, dpr: Double) {
        surfaceWidth = width
        surfaceHeight = height
        deviceScale = dpr
    }

    /// Make room for the paths of the next frame.
    public func reserve(_ pathCount: Int) {
        resources.reserve(pathCount)
    }

    /// End the frame and return it.
    public func takeFrame(background: RGBAColor?) -> ContiguousArray<UInt32> {
        resources.deleteUnused()
        var frame: ContiguousArray<UInt32> = []
        frame.reserveCapacity(DrawListFormat.headerWords + resources.words.count + ops.count)
        frame.append(DrawListFormat.magic)
        frame.append(DrawListFormat.version)
        frame.append(float(surfaceWidth))
        frame.append(float(surfaceHeight))
        frame.append(float(deviceScale))
        frame.append(background.map(argb) ?? 0)
        frame.append(UInt32(resources.words.count))
        frame.append(UInt32(ops.count))
        frame.append(contentsOf: resources.words)
        frame.append(contentsOf: ops)
        startSection()
        resources.startFrame()
        return frame
    }

    /// The host has lost all resources and surfaces, for example with its window. The next frame has everything again.
    public func resetResources() {
        resources.reset()
        startSection()
    }

    private func startSection() {
        ops.removeAll(keepingCapacity: true)
        saves.removeAll(keepingCapacity: true)
        drawnEnd = 0
        forgetPaint()
    }

    private func forgetPaint() {
        sentPaint.removeAll(keepingCapacity: true)
        sentStroke.removeAll(keepingCapacity: true)
    }

    // MARK: Surfaces

    /// Draw on the surface `id`, whose pixels stay from frame to frame. `draw` gets a canvas for it.
    public func updateSurface(_ id: Int, clear: Bool, fade: Double, _ draw: (DrawListRecorder) -> Void) {
        let recorder = DrawListRecorder(width: surfaceWidth, height: surfaceHeight, dpr: deviceScale, resources: resources)
        draw(recorder)
        if recorder.ops.isEmpty && !clear && fade == 1 && resources.surfaces.contains(id) { return }
        resources.surfaces.insert(id)
        resources.write(.updateSurface, [UInt32(id), clear ? 1 : 0, float(fade)], recorder.ops)
    }

    public func deleteSurface(_ id: Int) {
        if resources.surfaces.remove(id) != nil { resources.write(.deleteSurface, [UInt32(id)]) }
    }

    public func drawSurface(_ id: Int) {
        draw(.drawSurface, UInt32(id))
    }

    // MARK: SceneCanvas

    private func put(_ op: DrawListOp, _ arguments: UInt32...) {
        ops.append(op.rawValue | UInt32(arguments.count) << 8)
        ops.append(contentsOf: arguments)
    }

    private func put(_ op: DrawListOp, _ arguments: ContiguousArray<UInt32>) {
        ops.append(op.rawValue | UInt32(arguments.count) << 8)
        ops.append(contentsOf: arguments)
    }

    public func save() {
        saves.append(ops.count)
        put(.save)
    }

    public func restore() {
        // Many elements have an empty path or no paint. Nothing is left of them.
        if let start = saves.popLast(), drawnEnd <= start { ops.removeLast(ops.count - start) }
        else { put(.restore) }
    }
    private var saves: [Int] = []
    /// Where the last instruction ends that is visible.
    private var drawnEnd = 0

    private func draw(_ op: DrawListOp, _ arguments: UInt32...) {
        ops.append(op.rawValue | UInt32(arguments.count) << 8)
        ops.append(contentsOf: arguments)
        drawnEnd = ops.count
    }

    public func transform(_ m: MatrixArray) {
        put(.transform, float(m[0]), float(m[1]), float(m[2]), float(m[3]), float(m[4]), float(m[5]))
    }

    public func opacity(_ alpha: Double) { put(.opacity, float(alpha)) }

    public func shadow(_ shadow: ShadowStyle?) {
        guard let shadow = shadow else { return put(.shadow, 0, 0, 0, 0) }
        put(.shadow, float(shadow.blur), float(shadow.offsetX), float(shadow.offsetY), argb(shadow.color))
    }

    public func blend(_ mode: BlendMode) { put(.blend, UInt32(mode.rawValue)) }

    public func clip(_ path: PathProxy, _ matrix: MatrixArray?) {
        let id = resources.id(of: path, percent: 1)
        if id == 0 { return put(.clipAll) }
        guard let m = matrix else { return put(.clipPath, UInt32(id)) }
        put(.clipPath, UInt32(id), float(m[0]), float(m[1]), float(m[2]), float(m[3]), float(m[4]), float(m[5]))
    }

    public func setPath(_ path: PathProxy, percent: Double) {
        self.path = resources.id(of: path, percent: percent)
    }

    public func fill(_ style: PaintStyle) {
        guard path != 0, setPaint(style.fill, style.fillGradient, style.fillPattern, style.fillAlpha, style.boundingRect)
            else { return }
        draw(.fillPath, UInt32(path))
    }

    public func stroke(_ style: PaintStyle) {
        guard path != 0, style.lineWidth > 0, style.lineWidth.isFinite,
              setPaint(style.stroke, style.strokeGradient, style.strokePattern, style.strokeAlpha, style.boundingRect)
            else { return }
        setStroke(style.lineWidth, style.lineCap, style.lineJoin, style.miterLimit, style.lineDash, style.lineDashOffset)
        draw(.strokePath, UInt32(path))
    }

    public func fillRects(_ rects: [Double], _ style: PaintStyle, compound: Bool, composited: Bool) {
        guard rects.count >= 4,
              setPaint(style.fill, style.fillGradient, style.fillPattern, style.fillAlpha, style.boundingRect)
            else { return }
        draw(.fillRects, UInt32(resources.id(ofRects: rects)), compound ? 1 : 0)
    }

    public func drawText(_ text: String, x: Double, y: Double, _ style: TextStyle) {
        guard x.isFinite && y.isFinite, style.font.size > 0, !text.isEmpty else { return }
        let placement = UInt32(style.textAlign.rawValue) | UInt32(style.textBaseline.rawValue) << 8
        for stroking in style.strokeFirst ? [true, false] : [false, true] {
            guard let color = stroking ? style.stroke : style.fill else { continue }
            if stroking {
                guard style.lineWidth > 0, style.lineWidth.isFinite else { continue }
                setStroke(style.lineWidth, style.lineCap, style.lineJoin, style.miterLimit, style.lineDash,
                          style.lineDashOffset)
            }
            _ = setPaint(color, nil, nil, 1, nil)
            let textId = resources.id(of: text), fontId = resources.id(of: style.font)
            draw(.drawText, UInt32(textId), UInt32(fontId), float(x), float(y), placement, stroking ? 1 : 0)
        }
    }

    public func drawImage(_ image: ImageSource, source: SceneRect?, in rect: SceneRect) {
        guard let id = imageId(image) else { return }
        draw(.drawImage, id, float(source?.x ?? 0), float(source?.y ?? 0), float(source?.width ?? 0),
            float(source?.height ?? 0), float(rect.x), float(rect.y), float(rect.width), float(rect.height))
    }

    public func drawLayer(_ content: (DrawListRecorder) -> Void) {
        draw(.beginLayer)
        forgetPaint()
        content(self)
        draw(.endLayer)
        forgetPaint()
    }

    // MARK: Paint

    /// Returns false if there is nothing to paint with.
    private func setPaint(
        _ color: RGBAColor?, _ gradient: Gradient?, _ pattern: Pattern?, _ alpha: Double, _ rect: BoundingRect?
    ) -> Bool {
        words.removeAll(keepingCapacity: true)
        let op: DrawListOp
        if let gradient = gradient {
            let stops = gradient.resolvedStops(alpha: alpha)
            if stops.isEmpty { return false }
            switch GradientGeometry(gradient, rect: rect) {
            case .linear(let x, let y, let x2, let y2)?:
                op = .paintLinearGradient
                words.append(contentsOf: [float(x), float(y), float(x2), float(y2)])
            case .radial(let x, let y, let r)?:
                op = .paintRadialGradient
                words.append(contentsOf: [float(x), float(y), float(r)])
            case nil:
                return false
            }
            for stop in stops {
                words.append(float(stop.offset))
                words.append(argb(stop.color))
            }
        }
        else if let pattern = pattern {
            guard let image = imageId(pattern.image) else { return false }
            op = .paintPattern
            words.append(image)
            switch pattern.repeat {
            case .repeat: words.append(3)
            case .repeatX: words.append(1)
            case .repeatY: words.append(2)
            case .noRepeat: words.append(0)
            }
            for value in [alpha, pattern.x, pattern.y, pattern.rotation, pattern.scaleX, pattern.scaleY] {
                words.append(float(value))
            }
        }
        else if let color = color {
            op = .paintColor
            words.append(argb(color))
        }
        else {
            return false
        }
        words.append(op.rawValue)
        if words == sentPaint { return true }
        swap(&sentPaint, &words)
        ops.append(op.rawValue | UInt32(sentPaint.count - 1) << 8)
        ops.append(contentsOf: sentPaint.dropLast())
        return true
    }

    private func setStroke(
        _ width: Double, _ cap: LineCap, _ join: LineJoin, _ miter: Double, _ dash: [Double]?, _ dashOffset: Double
    ) {
        words.removeAll(keepingCapacity: true)
        words.append(float(width))
        words.append(UInt32(cap.rawValue) | UInt32(join.rawValue) << 8)
        words.append(float(miter))
        // As in canvas, a pattern without a length or with a negative one means a solid line, and an odd number of
        // lengths is repeated.
        if let dash = dash, dash.allSatisfy({ $0 >= 0 && $0.isFinite }), dash.contains(where: { $0 > 0 }) {
            words.append(float(dashOffset))
            for _ in 0...(dash.count % 2) { words.append(contentsOf: dash.map(float)) }
        }
        else {
            words.append(0)
        }
        if words == sentStroke { return }
        swap(&sentStroke, &words)
        put(.strokeStyle, sentStroke)
    }

    // MARK: Images

    private func imageId(_ source: ImageSource) -> UInt32? {
        let image: DrawListResources.ImageKey
        switch source {
        case .url(let src):
            image = .url(src)
        case .image(let like):
            if let host = like as? HostImage { image = .url(host.src) }
            else if let raster = like as? RasterImage { image = .object(ObjectIdentifier(raster)) }
            else if let scene = like as? SceneImage { image = .object(ObjectIdentifier(scene)) }
            else { return nil }   // Of another platform.
        }
        if let id = resources.id(ofImage: image) { return UInt32(id) }

        switch source {
        case .image(let like as RasterImage):
            let id = resources.addImage(image, owner: like)
            var pixels = ContiguousArray<UInt32>()
            pixels.reserveCapacity(like.pixelWidth * like.pixelHeight)
            like.pixels.withUnsafeBufferPointer { p in
                for i in stride(from: 0, to: p.count, by: 4) {
                    pixels.append(UInt32(p[i + 3]) << 24 | UInt32(p[i]) << 16 | UInt32(p[i + 1]) << 8 | UInt32(p[i + 2]))
                }
            }
            resources.write(.defineImagePixels, [UInt32(id), UInt32(like.pixelWidth), UInt32(like.pixelHeight)], pixels)
            return UInt32(id)
        case .image(let like as SceneImage):
            let recorder = DrawListRecorder(
                width: like.sceneWidth, height: like.sceneHeight, dpr: like.dpr, resources: resources
            )
            renderScene(like.scene, into: recorder)
            let id = resources.addImage(image, owner: like)
            resources.write(
                .defineImageScene, [UInt32(id), float(like.sceneWidth), float(like.sceneHeight), float(like.dpr)],
                recorder.ops
            )
            return UInt32(id)
        default:
            guard case .url(let src) = image else { return nil }
            let id = resources.addImage(image, owner: nil)
            resources.write(.defineImageURL, [UInt32(id)], encoded(src))
            return UInt32(id)
        }
    }
}

// MARK: - Resources

/// The resources that the host has. Shared by the recorders of one frame.
private final class DrawListResources {

    /// The resource section of the present frame.
    private(set) var words: ContiguousArray<UInt32> = []

    /// Paths that go with the next frame, because the present one may have used them.
    private var deletedPaths: [UInt32] = []

    var surfaces: Set<Int> = []

    func write(_ op: DrawListResource, _ arguments: [UInt32], _ data: ContiguousArray<UInt32> = []) {
        words.append(op.rawValue)
        words.append(UInt32(arguments.count + data.count))
        words.append(contentsOf: arguments)
        words.append(contentsOf: data)
    }

    /// At the end of a frame, whose resource section replaces the one before: the host needs what this frame uses.
    func deleteUnused() {
        // A label that blinks is not sent again each time.
        texts.endFrame(keeping: 32) { write(.deleteText, [UInt32($0)]) }
        fonts.endFrame(keeping: 32) { write(.deleteFont, [UInt32($0)]) }
        // Images and rects are large, and those that change are made again for each frame.
        images.endFrame(keeping: 0) { write(.deleteImage, [UInt32($0)]) }
        for unused in rects where !unused.used { write(.deleteRects, [UInt32(unused.id)]) }
        rects.removeAll { !$0.used }
        for i in rects.indices { rects[i].used = false }
        paths.removeUnused()
    }

    func startFrame() {
        words.removeAll(keepingCapacity: true)
        for id in deletedPaths { write(.deletePath, [id]) }
        deletedPaths.removeAll()
    }

    func reset() {
        paths.onRemove = nil
        paths = makePathCache()
        sharedPaths = [:]
        texts = Named()
        fonts = Named()
        images = Named()
        imageOwners = [:]
        rects = []
        surfaces = []
        words = []
        deletedPaths = []
    }

    // MARK: Paths

    /// Many elements have the same geometry: a symbol is a circle with the radius 1 and a transform.
    private final class SharedPath {
        let id: Int
        let words: ContiguousArray<UInt32>
        var users = 0
        init(id: Int, words: ContiguousArray<UInt32>) {
            self.id = id
            self.words = words
        }
    }
    private var sharedPaths: [ContiguousArray<UInt32>: SharedPath] = [:]
    private var lastPath = 0

    /// `nil` for a path without segments.
    private lazy var paths = makePathCache()

    func reserve(_ pathCount: Int) { paths.reserve(pathCount) }

    private func makePathCache() -> PathCache<SharedPath?> {
        let cache = PathCache<SharedPath?>()
        cache.onRemove = { [unowned self] path in
            guard let path = path else { return }
            path.users -= 1
            if path.users > 0 { return }
            self.sharedPaths[path.words] = nil
            self.deletedPaths.append(UInt32(path.id))
        }
        return cache
    }

    /// 0 for a path without segments.
    func id(of proxy: PathProxy, percent: Double) -> Int {
        let path = paths.value(for: proxy, percent: percent) {
            let encoder = DrawPathEncoder()
            proxy.rebuildPath(encoder, percent)
            if encoder.words.isEmpty { return nil }
            if let shared = sharedPaths[encoder.words] {
                shared.users += 1
                return shared
            }
            lastPath += 1
            let path = SharedPath(id: lastPath, words: encoder.words)
            path.users = 1
            sharedPaths[encoder.words] = path
            write(.definePath, [UInt32(path.id)], path.words)
            return path
        }
        return path?.id ?? 0
    }

    // MARK: Texts, fonts, images

    /// Resources that are found by a value.
    private struct Named<Key: Hashable> {
        private var entries: [Key: (id: Int, lastUse: Int)] = [:]
        private var frame = 0

        mutating func id(_ key: Key) -> Int? {
            guard let id = entries[key]?.id else { return nil }
            entries[key]!.lastUse = frame
            return id
        }

        mutating func add(_ key: Key, _ id: Int) {
            entries[key] = (id, frame)
        }

        /// Forget what the last `frames` + 1 frames did not use. Looks for it once in as many frames.
        mutating func endFrame(keeping frames: Int, _ delete: (Int) -> Void) {
            if frame % (frames + 1) == frames {
                for (key, entry) in entries where entry.lastUse < frame - frames {
                    entries[key] = nil
                    delete(entry.id)
                }
            }
            frame += 1
        }

        func contains(_ key: Key) -> Bool { return entries[key] != nil }
    }

    enum ImageKey: Hashable {
        case url(String)
        case object(ObjectIdentifier)
    }

    private var texts = Named<String>()
    private var fonts = Named<FontDescription>()
    private var images = Named<ImageKey>()
    /// Keeps an image alive while its address is a key.
    private var imageOwners: [ImageKey: AnyObject] = [:]
    private var lastText = 0, lastFont = 0, lastImage = 0, lastRects = 0

    func id(of text: String) -> Int {
        if let id = texts.id(text) { return id }
        lastText += 1
        texts.add(text, lastText)
        write(.defineText, [UInt32(lastText)], encoded(text))
        return lastText
    }

    func id(of font: FontDescription) -> Int {
        if let id = fonts.id(font) { return id }
        lastFont += 1
        fonts.add(font, lastFont)
        let family: UInt32, name: String
        switch font.family {
        case .sansSerif: (family, name) = (0, "")
        case .serif: (family, name) = (1, "")
        case .monospace: (family, name) = (2, "")
        case .named(let value): (family, name) = (3, value)
        }
        write(
            .defineFont, [UInt32(lastFont), float(font.size), (font.bold ? 1 : 0) | (font.italic ? 2 : 0), family],
            encoded(name)
        )
        return lastFont
    }

    func id(ofImage key: ImageKey) -> Int? {
        return images.id(key)
    }

    func addImage(_ key: ImageKey, owner: AnyObject?) -> Int {
        imageOwners = imageOwners.filter { images.contains($0.key) }
        lastImage += 1
        images.add(key, lastImage)
        imageOwners[key] = owner
        return lastImage
    }

    // MARK: Rects

    /// The rects of the large series that are shown. An unchanged series hands out the same buffer again.
    private var rects: [(rects: [Double], id: Int, used: Bool)] = []

    func id(ofRects values: [Double]) -> Int {
        if let i = rects.firstIndex(where: { $0.rects == values }) {
            rects[i].used = true
            return rects[i].id
        }
        lastRects += 1
        rects.append((values, lastRects, true))
        values.withUnsafeBufferPointer { p in
            var words = ContiguousArray<UInt32>()
            words.reserveCapacity(p.count)
            let size = p[2]
            let count = p.count / 4 * 4
            if stride(from: 0, to: count, by: 4).allSatisfy({ p[$0 + 2] == size && p[$0 + 3] == size }) {
                for i in stride(from: 0, to: count, by: 4) where p[i].isFinite && p[i + 1].isFinite {
                    words.append(float(p[i] + size / 2))
                    words.append(float(p[i + 1] + size / 2))
                }
                write(.defineSquares, [UInt32(lastRects), float(size)], words)
            }
            else {
                for i in stride(from: 0, to: count, by: 4)
                    where p[i].isFinite && p[i + 1].isFinite && p[i + 2].isFinite && p[i + 3].isFinite {
                    for k in 0..<4 { words.append(float(p[i + k])) }
                }
                write(.defineRects, [UInt32(lastRects)], words)
            }
        }
        return lastRects
    }
}

// MARK: - Words

@inline(__always)
private func float(_ value: Double) -> UInt32 {
    return Float(value).bitPattern
}

private func argb(_ color: RGBAColor) -> UInt32 {
    func byte(_ value: Double) -> UInt32 { return UInt32((min(max(value, 0), 1) * 255).rounded()) }
    return byte(color.alpha) << 24 | byte(color.red) << 16 | byte(color.green) << 8 | byte(color.blue)
}

private func encoded(_ string: String) -> ContiguousArray<UInt32> {
    let units = ContiguousArray(string.utf16)
    var words = ContiguousArray<UInt32>()
    words.reserveCapacity(1 + (units.count + 1) / 2)
    words.append(UInt32(units.count))
    for i in stride(from: 0, to: units.count, by: 2) {
        words.append(UInt32(units[i]) | (i + 1 < units.count ? UInt32(units[i + 1]) << 16 : 0))
    }
    return words
}

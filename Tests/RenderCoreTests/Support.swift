import ZRenderKit

/// A painter that keeps what it was asked to draw.
final class StubPainter: PainterBase {
    var type: String { return "stub" }
    var ssrOnly: Bool { return false }
    private(set) var dpr: Double = 1
    private var width: Double
    private var height: Double
    private(set) var refreshCount = 0

    init(width: Double, height: Double) {
        self.width = width
        self.height = height
    }

    func refresh(_ displayList: [Displayable]) { refreshCount += 1 }
    func resize(_ width: Double?, _ height: Double?, _ dpr: Double?) {
        self.width = width ?? self.width
        self.height = height ?? self.height
        self.dpr = dpr ?? self.dpr
    }
    func clear() {}
    func getWidth() -> Double { return width }
    func getHeight() -> Double { return height }
    func getViewportRoot() -> Any? { return nil }
    func configLayer(_ zLevel: Double, _ config: Any?) {}
    func setBackgroundColor(_ backgroundColor: Any?) {}
    func dispose() {}
}

func rect(_ x: Double, _ y: Double, _ width: Double, _ height: Double, fill: String) -> Rect {
    var shape = RectShape()
    shape.x = x; shape.y = y; shape.width = width; shape.height = height
    let el = Rect()
    el.setShape(shape)
    var s = PathStyleProps()
    s.fill = .string(fill)
    el.useStyle(s)
    return el
}

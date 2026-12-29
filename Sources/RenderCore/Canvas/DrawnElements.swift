// RenderCore — which elements a frame has in common with the one before. Hand-written, not a translation.

import Foundation
import ZRenderKit

/// zrender does not paint a layer in which no element is dirty (`_updateLayerStatus`), and a tooltip or the
/// hovered elements of a large chart are not in the layer of the series at all. A native painter has everything in
/// one surface, so a large series would be drawn again each time the pointer moves. An element that changed marks
/// itself dirty, and what follows the pointer is above the series. So the display list starts with elements that are
/// the same as in the last frame.
public struct DrawnElements {
    /// The elements that the last frame drew before the first incremental one. An incremental element draws
    /// something else each time.
    private var elements: ContiguousArray<ObjectIdentifier> = []
    /// The last frame drew nothing else.
    private var drewOnlyThese = false

    public init() {}

    /// How many elements at the start of `list` are the same as in the last frame.
    public func unchangedCount(_ list: [Displayable]) -> Int {
        var unchanged = 0
        let limit = min(list.count, elements.count)
        while unchanged < limit, ObjectIdentifier(list[unchanged]) == elements[unchanged],
              !Self.isDirty(list[unchanged]) { unchanged += 1 }
        return unchanged
    }

    /// Whether a frame of `list` would be the last one again.
    public func isSame(_ list: [Displayable], unchangedCount: Int) -> Bool {
        return drewOnlyThese && unchangedCount == list.count && unchangedCount == elements.count
    }

    /// Call it when `list` is drawn. `firstIncremental` is the result of `drawDisplayList`.
    public mutating func didDraw(_ list: [Displayable], firstIncremental: Int) {
        elements.removeAll(keepingCapacity: true)
        elements.reserveCapacity(firstIncremental)
        for i in 0..<list.count {
            let el = list[i]
            if i < firstIncremental { elements.append(ObjectIdentifier(el)) }
            // canvas/graphic.ts, "Mark as painted". A shape that was not used is still to be built.
            if el.__dirty != 0 { el.__dirty = Double(Int(el.__dirty) & Int(SHAPE_CHANGED_BIT)) }
        }
        drewOnlyThese = firstIncremental == list.count
    }

    public mutating func removeAll() {
        self = DrawnElements()
    }

    private static func isDirty(_ el: Displayable) -> Bool {
        return el.__dirty != 0 && Int(el.__dirty) & (Int(REDRAW_BIT) | Int(STYLE_CHANGED_BIT)) != 0
    }
}

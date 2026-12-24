// Ported from zrender/src/graphic/Displayable.ts — keep in sync with upstream
// TODO: the hover layer is not ported.

import Foundation

// upstream imports:
// import Element, {ElementProps, ElementStatePropNames, ElementAnimateConfig, ElementCommonState,
//   IN_HOVER_LAYER_KIND_ONLY_STYLE_CHANGE} from '../Element';
// import BoundingRect from '../core/BoundingRect';
// import { PropType, Dictionary, MapToType, IncrementalIdCompat } from '../core/types';
// import Path from './Path';
// import { keys, extend, createObject } from '../core/util';   → util.*
// import Animator from '../animation/Animator';
// import { REDRAW_BIT, STYLE_CHANGED_BIT } from './constants';

// upstream `STYLE_MAGIC_KEY = '__zr_style_' + Math.round(Math.random() * 10)` is a
//   dynamic property key stamped onto created style objects to detect "is this a valid style
//   object". Swift structs have no dynamic keys, so we model the flag as the `zrStyleMagic`
//   field of `CommonStyleProps` (see below). The const is kept for provenance.
fileprivate let STYLE_MAGIC_KEY = "__zr_style_" + String(Int((Double.random(in: 0...1) * 10).rounded()))

public struct CommonStyleProps {
    public var shadowBlur: Double?
    public var shadowOffsetX: Double?
    public var shadowOffsetY: Double?
    public var shadowColor: String?

    public var opacity: Double?
    /// https://developer.mozilla.org/en-US/docs/Web/API/CanvasRenderingContext2D/globalCompositeOperation
    public var blend: String?

    // replaces upstream's dynamic STYLE_MAGIC_KEY stamp. `true` iff this style object
    //   was produced by `createStyle` (i.e. has the default values baked in). See `useStyle`.
    public var zrStyleMagic: Bool = false

    // subclass styles (PathStyleProps / TextStyleProps / ImageStyleProps) `extend`
    //   CommonStyleProps in upstream and `Displayable<Props>` is generic over `Props['style']`.
    //   Swift structs can't be subclassed and the stored `style` property can't be re-typed by
    //   a subclass, so the generic is collapsed to CommonStyleProps here; Path/Text model their
    //   richer style bags in their own files.

    public init() {}

    // Keyed access for animateTo({style: {...}}) — exposes the fields by name (mirrors the
    //   shape side; see StyleAnimationAccessor below). The numeric fields tween directly; the
    //   color field `shadowColor` flows as a color string through the Animator's color-tween path
    //   (color.parse → interpolate → rgba2String), consistent with DEFAULT_COMMON_ANIMATION_PROPS.
    public func animationGet(_ key: String) -> Any? {
        return commonStyleGet(key)
    }

    public mutating func animationSet(_ key: String, _ value: Any?) {
        commonStyleSet(key, value)
    }
}

// upstream `PathStyleProps`, `ImageStyleProps`, … extend `CommonStyleProps`. Swift structs
//   cannot inherit, so each of them repeats these fields; this protocol is the shared base type.
protocol CommonStylePropsLike {
    var shadowBlur: Double? { get set }
    var shadowOffsetX: Double? { get set }
    var shadowOffsetY: Double? { get set }
    var shadowColor: String? { get set }
    var opacity: Double? { get set }
    var blend: String? { get set }
    var zrStyleMagic: Bool { get set }

    func animationGet(_ key: String) -> Any?
    mutating func animationSet(_ key: String, _ value: Any?)
}

extension CommonStyleProps: CommonStylePropsLike {}

extension CommonStylePropsLike {
    /// The CommonStyleProps part of a richer style.
    var commonStyle: CommonStyleProps {
        get {
            var c = CommonStyleProps()
            c.shadowBlur = shadowBlur
            c.shadowOffsetX = shadowOffsetX
            c.shadowOffsetY = shadowOffsetY
            c.shadowColor = shadowColor
            c.opacity = opacity
            c.blend = blend
            c.zrStyleMagic = zrStyleMagic
            return c
        }
        set {
            shadowBlur = newValue.shadowBlur
            shadowOffsetX = newValue.shadowOffsetX
            shadowOffsetY = newValue.shadowOffsetY
            shadowColor = newValue.shadowColor
            opacity = newValue.opacity
            blend = newValue.blend
            zrStyleMagic = newValue.zrStyleMagic
        }
    }

    func commonStyleGet(_ key: String) -> Any? {
        switch key {
        case "opacity": return opacity
        case "shadowBlur": return shadowBlur
        case "shadowOffsetX": return shadowOffsetX
        case "shadowOffsetY": return shadowOffsetY
        case "shadowColor": return shadowColor
        case "blend": return blend
        default: return nil
        }
    }

    mutating func commonStyleSet(_ key: String, _ value: Any?) {
        switch key {
        case "opacity": setStyleField(&opacity, value, util.numberValue)
        case "shadowBlur": setStyleField(&shadowBlur, value, util.numberValue)
        case "shadowOffsetX": setStyleField(&shadowOffsetX, value, util.numberValue)
        case "shadowOffsetY": setStyleField(&shadowOffsetY, value, util.numberValue)
        case "shadowColor": setStyleField(&shadowColor, value, styleString)
        case "blend": setStyleField(&blend, value, styleString)
        default: break
        }
    }
}

/// upstream: `style[key] = value`. `null` clears the field. A value of the wrong type is ignored: the
/// typed field cannot hold it, and keeping the old value is closer to upstream than clearing it.
func setStyleField<T>(_ field: inout T?, _ value: Any?, _ parse: (Any?) -> T?) {
    if let parsed = parse(value) {
        field = parsed
    }
    else if util.isNull(value) {
        field = nil
    }
}

func styleString(_ value: Any?) -> String? { value as? String }
func styleBool(_ value: Any?) -> Bool? { value as? Bool }

// Reference bridge between the by-reference animation machinery and the by-value style struct of a
// displayable — mirrors `ShapeAnimationAccessor` (Path.swift) for the style bag.
// Upstream animates `style` (a plain object) in place; in Swift `style` is a value type, so
// `Displayable.animationGet("style")` hands the Animator this accessor, whose keyed set writes back
// into the live style and marks the style dirty (instead of dirtyShape).
// It stands for one style object: `useStyle` puts another object in its place, and an animator that runs
// then goes on with the previous one, until it is pointed at the new one (`Animator.changeTarget`).
final class StyleAnimationAccessor: AnimationTarget {
    // Weak: an animator that is kept by its caller may run after the displayable is gone.
    // It is nil too if the style object has been replaced.
    weak var displayable: Displayable?
    init(_ displayable: Displayable) { self.displayable = displayable }
    func animationGet(_ key: String) -> Any? {
        return displayable?._getStyleKV(key)
    }
    func animationSet(_ key: String, _ value: Any?) {
        displayable?._setStyleKV(key, value)
        displayable?.dirtyStyle()
    }
    func animationNormalize(_ key: String, _ value: Any?) -> Any? {
        // ElementState style bags may use the native enums, while upstream state bags contain
        // plain color strings/gradient objects. Normalize the target before Track type inference so
        // hover emphasis is a color tween rather than a discrete immediate assignment.
        return styleValueToAnimValue(value)
    }
}

public let DEFAULT_COMMON_STYLE: CommonStyleProps = {
    var s = CommonStyleProps()
    s.shadowBlur = 0
    s.shadowOffsetX = 0
    s.shadowOffsetY = 0
    s.shadowColor = "#000"
    s.opacity = 1
    s.blend = "source-over"
    // (DEFAULT_COMMON_STYLE as any)[STYLE_MAGIC_KEY] = true;
    s.zrStyleMagic = true
    return s
}()

// upstream `MapToType<DisplayableProps, boolean>`; collapsed to a loose bag. Only read
//   by `getAnimationStyleProps`.
public let DEFAULT_COMMON_ANIMATION_PROPS: [String: Any] = [
    "style": [
        "shadowBlur": true,
        "shadowOffsetX": true,
        "shadowOffsetY": true,
        "shadowColor": true,
        "opacity": true
    ]
]

// interface DisplayableProps extends ElementProps. The `attr`/`attrKV` setter machinery
//   uses the dynamic `[String: Any]` prop bag (ElementProps); the typed-interface fidelity is
//   dropped. Added optional keys (for provenance):
//     style?, zlevel?, z?, z2?, culling?, cursor?, rectHover?, progressive?, incremental?,
//     ignoreCoarsePointer?, batch?, invisible?
public typealias DisplayableProps = ElementProps

// DisplayableStatePropNames / DisplayableState — `Pick<DisplayableProps, ...>` utility
//   types for the states machinery. Collapsed onto Element's ElementState.
public typealias DisplayableState = ElementState

fileprivate let PRIMARY_STATES_KEYS: [String] = ["z", "z2", "invisible"]
fileprivate let PRIMARY_STATES_KEYS_IN_HOVER_LAYER: [String] = ["invisible"]

public struct BeforeBrushParam {
    // [EXPERIMENTAL]
    // true means the layer is not cleared before this run of brush().
    public var contentRetained: Bool?
    public init() {}
}

// upstream: interface Displayable<Props> { animate / getState / ensureState / states / stateProxy }
//   — declaration-merging of the animation + states surface. Element already provides getState /
//   ensureState / states / stateProxy (with ElementState); not redeclared.

open class Displayable: Element {

    /// Whether the displayable object is visible. when it is true, the displayable object
    /// is not drawn, but the mouse event can still trigger the object.
    public var invisible: Bool = false

    public var z: Double = 0

    public var z2: Double = 0

    /// The z level determines the displayable object can be drawn in which layer canvas.
    public var zlevel: Double = 0

    /// If enable culling
    public var culling: Bool = false

    /// Mouse cursor when hovered
    public var cursor: String = "pointer"

    /// If hover area is bounding rect
    public var rectHover: Bool = false

    public var incremental: Double = 0  // upstream: IncrementalIdCompat (widened to Double)

    /// For an incremental element. `true` can prevent its incremental layer from clearing even
    /// when `REDRAW_BIT` is set. See the long upstream comment on incremental drawing.
    public var notClear: Bool?
    /// See `notClear`
    public var __layerCleared: Bool?

    /// Never increase to target size
    public var ignoreCoarsePointer: Bool?

    // FIXME: do not use TS any.
    // upstream `style: Dictionary<any>` (dynamic bag). Modeled as the CommonStyleProps
    //   struct (CONVENTIONS §4). Implicitly-unwrapped to faithfully mirror upstream, where `style`
    //   is `undefined` until `useStyle` runs (see `_init` / `attrKV`'s `if (!this.style)` guards).
    // upstream has one `this.style` per element. A subclass with a richer style struct keeps
    //   that one (`pathStyle`, `textStyle`, …) and overrides `style` as a view of its common part, so
    //   there is never a second copy that can go stale.
    @RarelySet public var style: CommonStyleProps!

    // `this.style.opacity` without a copy of the style. Read for every element on every paint.
    internal var _styleOpacity: Double? {
        return self.style?.opacity
    }

    // `this.style.blend` without a copy of the style. Setting it does not mark the element dirty.
    public var styleBlend: String? {
        get { return self.style?.blend }
        set { self.style?.blend = newValue }
    }

    // `this.style` as a whole, whatever its type is. Overridden together with `style`.
    internal var _styleObject: CommonStylePropsLike? {
        get { return self.style }
        set {
            if let newValue = newValue as? CommonStyleProps { self.style = newValue }
        }
    }

    // upstream: `this.style[key]`. Overridden together with `style`, so that `attr`, `setStyle(key, …)`,
    //   animations and states all reach every field of the one style.
    internal func _getStyleKV(_ key: String) -> Any? {
        return self.style?.animationGet(key)
    }

    // upstream: `this.style[key] = value` (the caller marks the style dirty).
    internal func _setStyleKV(_ key: String, _ value: Any?) {
        self.style?.animationSet(key, value)
    }

    // upstream re-declares `protected _normalState: DisplayableState` to narrow the type.
    //   Swift can't redeclare an inherited stored property; we reuse Element's `_normalState`
    //   (typed ElementState; DisplayableState is a typealias to it).

    internal var _rect: BoundingRect?       // upstream: protected
    internal var _paintRect: BoundingRect?  // upstream: protected
    internal var _prevPaintRect: BoundingRect?  // upstream: protected

    public var dirtyRectTolerance: Double = 0

    /************* Properties will be injected in other modules. *******************/

    // @deprecated.
    public var useHoverLayer: Bool?

    @RarelySet public var __hoverStyle: CommonStyleProps?

    // Shapes for cascade clipping.
    // upstream `__clipPaths?: Path[]` — inherited from Element (`__clipPaths`).

    // note (unportable): the HTMLCanvas/SVG painter caches — __canvasFillGradient /
    //   __canvasStrokeGradient / __canvasFillPattern / __canvasStrokePattern (Canvas) and __svgEl
    //   (SVG) — are browser-renderer seams (CONVENTIONS §9). The native CALayer painter has no
    //   equivalent; intentionally not modeled.

    public override init(_ props: ElementProps? = nil) {
        super.init(props)
        // upstream: protected static initDefaultProps (prototype defaults), applied per-instance:
        self.type = "displayable"
        // dispProto.__dirty = REDRAW_BIT | STYLE_CHANGED_BIT
        self.__dirty = Double(Int(REDRAW_BIT) | Int(STYLE_CHANGED_BIT))
    }

    internal override func _init(_ props: ElementProps? = nil) {  // upstream: protected
        // Init default properties
        let keysArr = util.keys(props ?? [:])
        for i in 0..<keysArr.count {
            let key = keysArr[i]
            if key == "style" {
                if let s = props?[key] as? CommonStyleProps {
                    self.useStyle(s)
                }
                else {
                    self.useStyle(CommonStyleProps())
                    self._setStyleObj(props?[key])
                }
            }
            else {
                super.attrKV(key, props?[key])
            }
        }
        // Give a empty style
        if self.style == nil {
            self.useStyle(CommonStyleProps())
        }
    }

    // Hook provided to developers.
    public func beforeBrush(_ param: BeforeBrushParam) {}
    public func afterBrush() {}

    // Hook provided to inherited classes.
    // Executed between beforeBrush / afterBrush
    public func innerBeforeBrush() {}
    public func innerAfterBrush() {}

    public func shouldBePainted(
        _ viewWidth: Double,
        _ viewHeight: Double,
        _ considerClipPath: Bool,
        _ considerAncestors: Bool
    ) -> Bool {
        let m = self.transform
        if
            self.ignore
            // Ignore invisible element
            || self.invisible
            // Ignore transparent element
            || self._styleOpacity == 0
            // Ignore culled element
            || (self.culling
                && isDisplayableCulled(self, viewWidth, viewHeight)
            )
            // Ignore scale 0 element, in some environment like node-canvas
            // Draw a scale 0 element can cause all following draw wrong
            // And setTransform with scale 0 will cause set back transform failed.
            // upstream `!m[0] && !m[3]` is JS falsy, which is also true for NaN (not just 0).
            // Match that: a degenerate/NaN scale on both axes triggers the cull.
            || (m != nil
                && (m![0] == 0 || m![0].isNaN)
                && (m![3] == 0 || m![3].isNaN))
        {
            return false
        }

        if considerClipPath, let clipPaths = self.__clipPaths, clipPaths.count > 0 {
            for i in 0..<clipPaths.count {
                // upstream: `if (this.__clipPaths[i].isZeroArea()) return false` — ignore zero area shape.
                if clipPaths[i].isZeroArea() { return false }
            }
        }

        if considerAncestors, self.parent != nil {
            var parent: Transformable? = self.parent
            while let p = parent {
                if let el = p as? Element, el.ignore {
                    return false
                }
                parent = p.parent
            }
        }

        return true
    }

    /// If displayable element contain coord x, y
    public func contain(_ x: Double, _ y: Double) -> Bool {
        return self.rectContain(x, y)
    }

    public override func traverse(_ cb: (_ el: Element) -> Void, _ context: Any? = nil) {
        cb(self)
    }

    /// If bounding rect of element contain coord x, y
    public func rectContain(_ x: Double, _ y: Double) -> Bool {
        let coord = self.transformCoordToLocal(x, y)
        // upstream assumes getBoundingRect() is non-null (provided by Path/Group).
        guard let rect = self.getBoundingRect() else { return false }
        return rect.contain(coord[0], coord[1])
    }

    public override func getPaintRect() -> BoundingRect? {
        var rect = self._paintRect
        if self._paintRect == nil || self.__dirty != 0 {
            let transform = self.transform
            let elRect = self.getBoundingRect()

            let style = self.style
            // upstream `style.shadowBlur || 0` — JS falsy coerces undefined/0/NaN → 0. `jsFalsyOr0`
            //   reproduces the NaN→0 leg that a bare `?? 0` (nil-only) would miss.
            let shadowSize = jsFalsyOr0(style?.shadowBlur)
            let shadowOffsetX = jsFalsyOr0(style?.shadowOffsetX)
            let shadowOffsetY = jsFalsyOr0(style?.shadowOffsetY)

            if self._paintRect == nil {
                self._paintRect = BoundingRect(0, 0, 0, 0)
            }
            rect = self._paintRect
            let r = rect!
            if let transform = transform {
                // upstream assumes elRect non-null.
                if let elRect = elRect {
                    BoundingRect.applyTransform(r, elRect, transform)
                }
            }
            else {
                if let elRect = elRect {
                    r.copy(elRect)
                }
            }

            if shadowSize != 0 || shadowOffsetX != 0 || shadowOffsetY != 0 {
                r.width += shadowSize * 2 + Swift.abs(shadowOffsetX)
                r.height += shadowSize * 2 + Swift.abs(shadowOffsetY)
                r.x = Swift.min(r.x, r.x + shadowOffsetX - shadowSize)
                r.y = Swift.min(r.y, r.y + shadowOffsetY - shadowSize)
            }

            // For the accuracy tolerance of text height or line joint point
            let tolerance = self.dirtyRectTolerance
            if !r.isZero() {
                r.x = floor(r.x - tolerance)
                r.y = floor(r.y - tolerance)
                r.width = ceil(r.width + 1 + tolerance * 2)
                r.height = ceil(r.height + 1 + tolerance * 2)
            }
        }
        return rect
    }

    public func setPrevPaintRect(_ paintRect: BoundingRect?) {
        if let paintRect = paintRect {
            if self._prevPaintRect == nil {
                self._prevPaintRect = BoundingRect(0, 0, 0, 0)
            }
            self._prevPaintRect!.copy(paintRect)
        }
        else {
            self._prevPaintRect = nil
        }
    }

    public func getPrevPaintRect() -> BoundingRect? {
        return self._prevPaintRect
    }

    /// Alias for animate('style')
    @discardableResult
    public func animateStyle(_ loop: Bool) -> Animator<Any> {
        // upstream returns Animator<this['style']>; collapsed to Animator<Any>.
        return self.animate("style", loop)
    }

    // Override updateDuringAnimation
    public override func updateDuringAnimation(_ targetKey: String) {
        if targetKey == "style" {
            self.dirtyStyle()
        }
        else {
            self.markRedraw()
        }
    }

    // One accessor per style object (holds a weak back-ref — no retain cycle).
    private var _styleAnimationAccessor: StyleAnimationAccessor?

    // To be called when `this.style` becomes another object.
    internal func _detachStyleAnimators() {
        self._styleAnimationAccessor?.displayable = nil
        self._styleAnimationAccessor = nil
    }

    // Expose the `style` sub-bag to the animation machinery — mirrors Path's `shape` exposure.
    // `animationGet("style")` returns the reference accessor so animateToShallow can recurse into
    // the style's keys (e.g. {style: {opacity: 0.5}}). Other keys fall through to Element.
    public override func animationGet(_ key: String) -> Any? {
        if key == "style" {
            if self._styleAnimationAccessor == nil {
                self._styleAnimationAccessor = StyleAnimationAccessor(self)
            }
            return self._styleAnimationAccessor
        }
        // Displayable owns these properties (Element's keyed accessor cannot see them). State entry
        // snapshots a property's current value through animationGet before animationSet applies the
        // state target. Keep both sides symmetric so emphasis/select can restore z/z2/invisible and
        // other Displayable fields when the state is cleared.
        switch key {
        case "zlevel": return self.zlevel
        case "z": return self.z
        case "z2": return self.z2
        case "culling": return self.culling
        case "cursor": return self.cursor
        case "rectHover": return self.rectHover
        case "invisible": return self.invisible
        case "incremental": return self.incremental
        case "ignoreCoarsePointer": return self.ignoreCoarsePointer
        default: break
        }
        return super.animationGet(key)
    }

    public override func animationSet(_ key: String, _ value: Any?) {
        if key == "style" {
            // Whole-style direct assign (the non-animated branch of animateToShallow).
            if let s = value as? CommonStyleProps {
                self.style = s
                self.dirtyStyle()
            }
            else {
                self._setStyleObj(value)
            }
            return
        }
        // Displayable's own props (z2/z/zlevel/culling/...) are handled by `attrKV`, NOT by Element's
        //   `_setKnownKV` (which only knows the base Element props).
        self.attrKV(key, value)
    }

    internal override func attrKV(_ key: String, _ value: Any?) {  // upstream: protected
        if key != "style" {
            // upstream delegates to `super.attrKV(key, value)`, which sets the property
            //   dynamically via `(this as any)[key] = value`. Swift has no dynamic assignment, so
            //   Displayable's own props are switched here before falling back to Element's setter.
            switch key {
            case "zlevel": if let v = util.numberValue(value) { self.zlevel = v }
            case "z": if let v = util.numberValue(value) { self.z = v }
            case "z2": if let v = util.numberValue(value) { self.z2 = v }
            case "culling": if let v = value as? Bool { self.culling = v }
            case "cursor": if let v = value as? String { self.cursor = v }
            case "rectHover": if let v = value as? Bool { self.rectHover = v }
            case "invisible": if let v = value as? Bool { self.invisible = v }
            case "incremental": if let v = util.numberValue(value) { self.incremental = v }
            case "ignoreCoarsePointer": if let v = value as? Bool { self.ignoreCoarsePointer = v }
            default: super.attrKV(key, value)
            }
        }
        else {
            if self.style == nil {
                self.useStyle((value as? CommonStyleProps) ?? CommonStyleProps())
            }
            self._setStyleObj(value)
        }
    }

    // `setStyle(obj)` for an untyped style object: a `[String: Any]` bag sets the keys it has, a style
    //   struct sets its non-nil fields. Overridden by the classes with their own style struct.
    internal func _setStyleObj(_ value: Any?) {
        if let bag = value as? [String: Any] {
            for (key, val) in bag {
                self._setStyleKV(key, val)
            }
            self.dirtyStyle()
        }
        else if let s = value as? CommonStyleProps {
            self.setStyle(s)
        }
    }

    // upstream overloads: setStyle(obj) / setStyle(key, value)
    @discardableResult
    public func setStyle(_ obj: CommonStyleProps) -> Self {
        var s = self.style!
        extendCommonStyle(&s, obj)
        self.style = s
        self.dirtyStyle()
        return self
    }

    @discardableResult
    public func setStyle(_ key: String, _ value: Any?) -> Self {
        // upstream: this.style[key] = value
        self._setStyleKV(key, value)
        self.dirtyStyle()
        return self
    }

    public func dirtyStyle(_ notRedraw: Bool? = nil) {
        if !(notRedraw ?? false) {
            self.markRedraw()
        }
        self.__dirty = Double(Int(self.__dirty) | Int(STYLE_CHANGED_BIT))
        // Clear bounding rect.
        if self._rect != nil {
            self._rect = nil
        }
    }

    public override func dirty() {
        self.dirtyStyle()
    }

    /// Is style changed. Used with dirtyStyle.
    public func styleChanged() -> Bool {
        return (Int(self.__dirty) & Int(STYLE_CHANGED_BIT)) != 0
    }

    /// Mark style updated. Only useful when style is used for caching. Like in the text.
    public func styleUpdated() {
        self.__dirty = Double(Int(self.__dirty) & ~Int(STYLE_CHANGED_BIT))
    }

    /// Create a style object with default values in it's prototype.
    public func createStyle(_ obj: CommonStyleProps? = nil) -> CommonStyleProps {
        // upstream: createObject(DEFAULT_COMMON_STYLE, obj)
        var style = DEFAULT_COMMON_STYLE
        if let obj = obj {
            extendCommonStyle(&style, obj)
        }
        return style
    }

    /// Replace style property.
    /// It will create a new style if given obj is not a valid style object.
    // PENDING should not createStyle if it's an style object.
    public func useStyle(_ obj: CommonStyleProps) {
        var obj = obj
        if !obj.zrStyleMagic {
            obj = self.createStyle(obj)
        }
        // See the comment `HOVER_LAYER_CONSTRAINTS` for `hoverStyle` case.
        self._detachStyleAnimators()
        self.style = obj
        self.dirtyStyle()
    }

    internal func _useHoverStyle(_ obj: CommonStyleProps) {  // upstream: protected
        self.__hoverStyle = obj
        // this.dirtyStyle();  (see upstream comment — intentionally not called)
    }

    /// Determine if an object is a valid style object (created by `createStyle`).
    public func isStyleObject(_ obj: CommonStyleProps) -> Bool {
        return obj.zrStyleMagic
    }

    internal override func _innerSaveToNormal(_ toState: ElementState) {  // upstream: protected
        super._innerSaveToNormal(toState)

        let normalState = self._normalState!
        if self._hasStyle(toState) && normalState.normalStyle == nil {
            // Clone style object.
            // TODO: Only save changed style.
            normalState.normalStyle = self._styleObject
        }

        self._savePrimaryToNormal(toState, normalState, PRIMARY_STATES_KEYS)
    }

    internal override func _applyStateObj(  // upstream: protected
        _ stateName: String,
        _ state: ElementState?,
        _ normalState: ElementState,
        _ keepCurrentStates: Bool,
        _ transition: Bool,
        _ animationCfg: ElementAnimateConfig?
    ) {
        super._applyStateObj(stateName, state, normalState, keepCurrentStates, transition, animationCfg)

        let needsRestoreToNormal = !(state != nil && keepCurrentStates)

        // The styles here are complete: they also have the default values, which upstream has in the
        //   prototype. So a field that only the previous state has set gets its default value again.
        var targetStyle: CommonStylePropsLike?
        if let state = state, self._hasStyle(state) {
            // Only animate changed properties.
            if transition && keepCurrentStates {
                // upstream: targetStyle = state.style
                self._transitionState(
                    stateName,
                    ["style": self._getStatePart(state, "style") ?? [:]],
                    animationCfg,
                    self.getAnimationStyleProps()
                )
            }
            else {
                targetStyle = keepCurrentStates ? self._styleObject : normalState.normalStyle
                if targetStyle != nil {
                    self._mergeStateStyle(&targetStyle!, state)
                }
            }
        }
        else if needsRestoreToNormal {
            targetStyle = normalState.normalStyle
        }

        if let targetStyle = targetStyle {
            if transition {
                self._transitionStyle(stateName, targetStyle, animationCfg)
            }
            else {
                self._detachStyleAnimators()
                self._styleObject = targetStyle
                self.dirtyStyle()
            }
        }

        for i in 0..<PRIMARY_STATES_KEYS.count {
            let key = PRIMARY_STATES_KEYS[i]
            if let value = state?.props[key], !util.isNull(value) {
                // Replace if it exist in target state
                self.animationSet(key, value)
            }
            else if needsRestoreToNormal {
                // Restore to normal state
                if let value = normalState.props[key] {
                    self.animationSet(key, value)
                }
            }
        }
    }

    // The part of upstream's `_applyStateObj` that goes to a style with a transition. The new style object
    //   has the target values, except for the properties that are animated: these start with the current
    //   value.
    private func _transitionStyle(
        _ stateName: String, _ targetStyle: CommonStylePropsLike, _ animationCfg: ElementAnimateConfig?
    ) {
        // Clone a new style. Not affect the original one.
        guard let sourceStyle = self._styleObject else { return }
        let animationProps = self.getAnimationStyleProps()

        var style = targetStyle
        var target: [String: Any] = [:]
        for key in util.keys(animationProps["style"] as? [String: Any] ?? [:]) {
            let sourceValue = sourceStyle.animationGet(key)
            let targetValue = targetStyle.animationGet(key)
            if sourceValue != nil && targetValue != nil && !isValueSame(targetValue, sourceValue) {
                style.animationSet(key, sourceValue)
                target[key] = targetValue
            }
        }
        // The transition also takes over the properties that are being animated.
        for animator in self.animators where animator.targetName == "style" {
            for track in animator.getTracks() where !track.isFinished() && target[track.propName] == nil {
                let key = track.propName
                style.animationSet(key, sourceStyle.animationGet(key) ?? NSNull())
                target[key] = targetStyle.animationGet(key) ?? NSNull()
            }
        }

        self._detachStyleAnimators()
        self._styleObject = style
        self.dirtyStyle()

        // `animateTo` would only call `done`.
        if target.isEmpty && !(animationCfg?.force ?? false) {
            animationCfg?.done?()
            return
        }
        self._transitionState(stateName, ["style": target], animationCfg, animationProps)
    }

    // upstream: `!!state.style`. The style of a text can also be typed.
    internal func _hasStyle(_ state: ElementState) -> Bool {
        return !util.isNull(state.props["style"])
    }

    // upstream: `this._mergeStyle(targetStyle, state.style)`
    internal func _mergeStateStyle(_ targetStyle: inout CommonStylePropsLike, _ state: ElementState) {
        for (key, value) in state.style ?? [:] {
            targetStyle.animationSet(key, value)
        }
    }

    internal override func _mergeStates(_ states: [ElementState]) -> ElementState {  // upstream: protected
        let mergedState = super._mergeStates(states)
        var mergedStyle: [String: Any]?
        for i in 0..<states.count {
            let state = states[i]
            if let style = state.style {
                mergedStyle = mergedStyle?.merging(style) { $1 } ?? style
            }
        }
        if mergedStyle != nil {
            mergedState.style = mergedStyle
        }
        return mergedState
    }

    @discardableResult
    internal func _mergeStyle(  // upstream: protected
        _ targetStyle: inout CommonStyleProps,
        _ sourceStyle: CommonStyleProps
    ) -> CommonStyleProps {
        extendCommonStyle(&targetStyle, sourceStyle)
        return targetStyle
    }

    public func getAnimationStyleProps() -> [String: Any] {
        return DEFAULT_COMMON_ANIMATION_PROPS
    }

    /// The string value of `textPosition` needs to be calculated to a real position.
    /// See `contain/text.js#calculateTextPosition`. Custom shapes (e.g. "pin", "flag") override
    /// `calculateTextPosition` (set externally) to customize the calculation.
    // calculateTextPosition hook is inherited from Element (depends on contain/text.ts).
}

// upstream `protected static initDefaultProps` (prototype seeding) is replaced by the
//   stored-property initializers above + the `init` override (type='displayable',
//   __dirty = REDRAW_BIT | STYLE_CHANGED_BIT).

// upstream `x || 0`: undefined/nil, 0, and NaN all collapse to 0 (JS falsy). A bare `?? 0` only
//   covers nil, so NaN would survive; this reproduces the NaN leg too.
private func jsFalsyOr0(_ v: Double?) -> Double {
    guard let v = v, !v.isNaN else { return 0 }
    return v
}

private let tmpRect = BoundingRect(0, 0, 0, 0)
private let viewRect = BoundingRect(0, 0, 0, 0)
private func isDisplayableCulled(_ el: Displayable, _ width: Double, _ height: Double) -> Bool {
    // upstream assumes getBoundingRect() non-null.
    guard let r = el.getBoundingRect() else { return true }
    tmpRect.copy(r)
    if let m = el.transform {
        tmpRect.applyTransform(m)
    }
    viewRect.width = width
    viewRect.height = height
    return !tmpRect.intersect(viewRect)
}

// extend(target, source) over CommonStyleProps' known fields (value-copy of non-nil fields).
// upstream `extend` copies all own enumerable keys (dynamic bag); here we copy the
//   known CommonStyleProps fields only (subclass style fields handled in Path/Text).
private func extendCommonStyle(_ target: inout CommonStyleProps, _ source: CommonStyleProps) {
    if source.shadowBlur != nil { target.shadowBlur = source.shadowBlur }
    if source.shadowOffsetX != nil { target.shadowOffsetX = source.shadowOffsetX }
    if source.shadowOffsetY != nil { target.shadowOffsetY = source.shadowOffsetY }
    if source.shadowColor != nil { target.shadowColor = source.shadowColor }
    if source.opacity != nil { target.opacity = source.opacity }
    if source.blend != nil { target.blend = source.blend }
}

// upstream: export default Displayable;

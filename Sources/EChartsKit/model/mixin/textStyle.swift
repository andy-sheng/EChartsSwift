// Ported from echarts/src/model/mixin/textStyle.ts — keep in sync with upstream

import Foundation
import ZRenderKit
// import * as graphicUtil from '../../util/graphic';                   -> graphicUtil.BoundingRect == ZRenderKit.BoundingRect
// import {getFont} from '../../label/labelStyle';                      -> `labelStyle.getFont` (label/labelStyle.swift)
// import Model from '../Model';                                        -> Model            (sibling model/Model.swift: ref type with `getShallow`/`get`/`getModel`/`ecModel`)
// import { LabelOption, ColorString } from '../../util/types';         -> LabelOption / ColorString (EChartsKit util/types.swift)
// import ZRText, {TextStyleProps} from 'zrender/src/graphic/Text';     -> ZRenderKit.ZRText / TextStyleProps

// const PATH_COLOR = ['textStyle', 'color'] as const;
private let PATH_COLOR: [String] = ["textStyle", "color"]

// export type LabelFontOption = Pick<LabelOption, 'fontStyle' | 'fontWeight' | 'fontSize' | 'fontFamily'>;
// type LabelRectRelatedOption = Pick<LabelOption,
//     'align' | 'verticalAlign' | 'padding' | 'lineHeight' | 'baseline' | 'rich'
//     | 'width' | 'height' | 'overflow'
// > & LabelFontOption;
// these TS `Pick<...>` types only narrow the generic `Model<Opt>` type parameter, which
//   we drop (the Swift `Model` is non-generic). They have no faithful Swift analogue; the per-key set
//   they describe is the `textStyleParams` list below and the explicit getShallow reads in getFont().

// const textStyleParams = [
//     'fontStyle', 'fontWeight', 'fontSize', 'fontFamily', 'padding',
//     'lineHeight', 'rich', 'width', 'height', 'overflow'
// ] as const;
private let textStyleParams: [String] = [
    "fontStyle", "fontWeight", "fontSize", "fontFamily", "padding",
    "lineHeight", "rich", "width", "height", "overflow"
]

// TODO Performance improvement?
// const tmpText = new ZRText();
//   Module-level shared, mutable ZRText scratch instance (final class — reference semantics, faithful).
private let tmpText = ZRText()

// upstream: `class TextStyleMixin { ... getTextColor/getFont/getTextRect(this: Model, ...) }`, mixed
//   into Model via `mixin(Model, TextStyleMixin)`. Per CONVENTIONS §2, ported as a protocol that
//   preserves the upstream class name + a constrained extension; Model conforms to `TextStyleMixin`,
//   and each method sees `self` typed as Model via the `where Self: Model` constraint (mirroring the
//   upstream `this: Model` binding). Matches the sibling itemStyle.swift convention.
public protocol TextStyleMixin {}

extension TextStyleMixin where Self: Model {

    /**
     * Get color property or get color from option.textStyle.color
     */
    // TODO Callback
    public func getTextColor(_ isEmphasis: Bool? = nil) -> ColorString? {
        let ecModel = self.ecModel
        // upstream: return this.getShallow('color')
        //     || ((!isEmphasis && ecModel) ? ecModel.get(PATH_COLOR) : null);
        //   `||` returns the first truthy operand; an empty string is falsy in JS, so we reproduce that.
        if let color = self.getShallow("color") as? ColorString, !color.isEmpty {
            return color
        }
        if !(isEmphasis ?? false), let ecModel = ecModel {
            // GlobalModel.get(path) conventional signature — PATH_COLOR is the ['textStyle','color'] path.
            return ecModel.get(PATH_COLOR) as? ColorString
        }
        return nil
    }

    /**
     * Create font string from fontStyle, fontWeight, fontSize, fontFamily
     * @return {string}
     */
    public func getFont() -> String {
        return labelStyle.getFont(labelStyle.GetFontOpt(
            fontStyle: self.getShallow("fontStyle"),
            fontWeight: self.getShallow("fontWeight"),
            fontSize: self.getShallow("fontSize"),
            fontFamily: self.getShallow("fontFamily")
        ), self.ecModel)
    }

    public func getTextRect(_ text: String) -> BoundingRect {
        // const style: TextStyleProps = {
        //     text: text,
        //     verticalAlign: this.getShallow('verticalAlign') || this.getShallow('baseline')
        // };
        var style = TextStyleProps()
        style.text = text
        style.verticalAlign = _coerceVerticalAlign(self.getShallow("verticalAlign"))
            ?? _coerceVerticalAlign(self.getShallow("baseline"))
        // upstream:
        //   for (let i = 0; i < textStyleParams.length; i++) {
        //       (style as any)[textStyleParams[i]] = this.getShallow(textStyleParams[i]);
        //   }
        // upstream sets the style fields by dynamic string key (`(style as any)[k] = ...`).
        //   `TextStyleProps` is a fixed-field Swift struct, so the per-key loop is unrolled below into
        //   explicit, type-coerced assignments (the dynamic option bag stores raw String/Double/[Double];
        //   each is coerced into the typed field). Order matches `textStyleParams`.
        _ = textStyleParams
        style.fontStyle = _coerceFontStyle(self.getShallow("fontStyle"))
        style.fontWeight = _coerceFontWeight(self.getShallow("fontWeight"))
        style.fontSize = _coerceNumberOrString(self.getShallow("fontSize"))
        style.fontFamily = self.getShallow("fontFamily") as? String
        style.padding = _coerceNumberOrNumberArray(self.getShallow("padding"))
        style.lineHeight = self.getShallow("lineHeight") as? Double
        // `rich` is a nested option object (`{ [name]: TextStylePropsPart }`); animationSet converts it.
        style.animationSet("rich", self.getShallow("rich"))
        style.width = self.getShallow("width") as? Double
        style.height = self.getShallow("height") as? Double
        style.overflow = self.getShallow("overflow") as? String
        tmpText.useStyle(style)
        tmpText.update()
        return tmpText.getBoundingRect() ?? BoundingRect(0, 0, 0, 0)
    }
}

// export default TextStyleMixin;

// ============================================================================
// dynamic-option (`getShallow` -> Any?) → typed-TextStyleProps-field coercions.
//   The option tree stores raw primitives (String/Double/[Double]); ZRText.useStyle needs the typed
//   `TextStyleProps`. Upstream copies values untyped via the string-key loop. Each coercion accepts an
//   already-typed value first, then falls back to coercing the raw primitive. Best-effort.
// ============================================================================
private func _coerceFontStyle(_ v: Any?) -> FontStyle? {
    if let f = v as? FontStyle { return f }
    if let s = v as? String { return FontStyle(rawValue: s) }
    return nil
}

private func _coerceFontWeight(_ v: Any?) -> FontWeight? {
    if let f = v as? FontWeight { return f }
    if let n = v as? Double { return .number(n) }
    if let s = v as? String {
        switch s {
        case "normal": return .normal
        case "bold": return .bold
        case "bolder": return .bolder
        case "lighter": return .lighter
        default: return nil
        }
    }
    return nil
}

private func _coerceNumberOrString(_ v: Any?) -> NumberOrString? {
    if let x = v as? NumberOrString { return x }
    if let n = v as? Double { return .number(n) }
    if let s = v as? String { return .string(s) }
    return nil
}

private func _coerceNumberOrNumberArray(_ v: Any?) -> NumberOrNumberArray? {
    if let x = v as? NumberOrNumberArray { return x }
    if let n = v as? Double { return .number(n) }
    if let a = v as? [Double] { return .array(a) }
    return nil
}

private func _coerceVerticalAlign(_ v: Any?) -> TextVerticalAlign? {
    if let x = v as? TextVerticalAlign { return x }
    if let s = v as? String { return TextVerticalAlign(rawValue: s) }
    return nil
}

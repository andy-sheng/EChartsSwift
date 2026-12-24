// Ported from echarts/src/util/styleCompat.ts — keep in sync with upstream
//
// A style is the option bag of upstream (`[String: Any]`). A key with the value NSNull is `null` and is an
// own key; `undefined` is a missing key.

import Foundation
import ZRenderKit

// import { Dictionary, ZRStyleProps } from './types';                                -> [String: Any]
// import { ElementTextConfig } from 'zrender/src/Element';                           -> ZRenderKit
// import { TextStyleProps, TextStylePropsPart, TextProps } from 'zrender/src/graphic/Text';
// import { each, hasOwn } from 'zrender/src/core/util';
// import { ItemStyleProps } from '../model/mixin/itemStyle';
// import tokens from '../visual/tokens';

// export interface LegacyStyleProps { legacy?: boolean }

private var deprecatedLogs: [String: Bool] = [:]

/**
 * Whether need to call `convertEC4CompatibleStyle`.
 */
func isEC4CompatibleStyle(
    _ style: [String: Any]?,
    _ elType: String?,
    _ hasOwnTextContentOption: Bool,
    _ hasOwnTextConfig: Bool
) -> Bool {
    // Since echarts5, `RectText` is separated from its host element and style.text
    // does not exist any more. The compat work brings some extra burden on performance.
    // So we provide:
    // `legacy: true` force make compat.
    // `legacy: false`, force do not compat.
    // `legacy` not set: auto detect whether legacy.
    //     But in this case we do not compat (difficult to detect and rare case):
    //     Because custom series and graphic component support "merge", users may firstly
    //     only set `textStrokeWidth` style or secondly only set `text`.
    guard let style = style else { return false }
    return number.jsTruthy(style["legacy"])
        || (
            (style["legacy"] as? Bool) != false
            && !hasOwnTextContentOption
            && !hasOwnTextConfig
            && elType != "tspan"
            // Difficult to detect whether legacy for a "text" el.
            && (elType == "text" || style["text"] != nil)
        )
}

/**
 * `EC4CompatibleStyle` is style that might be in echarts4 format or echarts5 format.
 * @param hostStyle The properties might be modified.
 * @return If be text el, `textContentStyle` and `textConfig` will not be returned.
 *         Otherwise a `textContentStyle` and `textConfig` will be created, whose props area
 *         retried from the `hostStyle`.
 */
func convertFromEC4CompatibleStyle(
    _ hostStyle: inout [String: Any], _ elType: String?, _ isNormal: Bool
) -> (textContent: [String: Any]?, textConfig: [String: Any]?) {
    var textConfig: [String: Any]?
    var textContent: [String: Any]?

    var textContentStyle: [String: Any]
    if elType == "text" {
        textContentStyle = hostStyle
    }
    else {
        let srcStyle = hostStyle
        textContentStyle = [:]
        copyOwn(srcStyle, "text", &textContentStyle, "text")
        copyOwn(srcStyle, "rich", &textContentStyle, "rich")
        copyOwn(srcStyle, "textFill", &textContentStyle, "fill")
        copyOwn(srcStyle, "textStroke", &textContentStyle, "stroke")
        copyOwn(srcStyle, "fontFamily", &textContentStyle, "fontFamily")
        copyOwn(srcStyle, "fontSize", &textContentStyle, "fontSize")
        copyOwn(srcStyle, "fontStyle", &textContentStyle, "fontStyle")
        copyOwn(srcStyle, "fontWeight", &textContentStyle, "fontWeight")

        textContent = [
            "type": "text",
            // "style" is set below.
            // ec4 does not support rectText trigger.
            // And when text position is different in normal and emphasis
            // => hover text trigger emphasis;
            // => text position changed, leave mouse pointer immediately;
            // That might cause incorrect state.
            "silent": true
        ]
        var config: [String: Any] = [:]
        if isNormal {
            config["position"] = srcStyle["textPosition"] ?? "inside"
        }
        copyOwn(srcStyle, "textPosition", &config, "position")
        copyOwn(srcStyle, "textOffset", &config, "offset")
        copyOwn(srcStyle, "textRotation", &config, "rotation")
        copyOwn(srcStyle, "textDistance", &config, "distance")
        textConfig = config
    }

    convertEC4CompatibleRichItem(&textContentStyle, &hostStyle, elType == "text")

    if let rich = textContentStyle["rich"] as? [String: Any] {
        textContentStyle["rich"] = rich.mapValues { value -> Any in
            guard var richItem = value as? [String: Any] else { return value }
            var out = richItem
            convertEC4CompatibleRichItem(&out, &richItem, true)
            return out
        }
    }

    if elType == "text" {
        hostStyle = textContentStyle
    }
    else {
        textContent?["style"] = textContentStyle
    }

    return (textContent: textContent, textConfig: textConfig)
}

/**
 * The result will be set to `out`.
 */
// `isSame`: upstream passes the same object as `out` and `richItem`.
private func convertEC4CompatibleRichItem(
    _ out: inout [String: Any], _ richItem: inout [String: Any], _ isSame: Bool
) {
    // (1) For simplicity, make textXXX properties (deprecated since ec5) has
    // higher priority. For example, consider in ec4 `borderColor: 5, textBorderColor: 10`
    // on a rect means `borderColor: 4` on the rect and `borderColor: 10` on an attached
    // richText in ec5.
    // (2) `out === richItem` if and only if `out` is text el or rich item.
    // So we can overwrite existing props in `out` since textXXX has higher priority.
    // Note that upstream sets the font on `richItem`: a font does not get from a host element to its text.
    // A font that is not set is written too, so that the merge into an existing element clears the old one.
    let font = (number.jsTruthy(richItem["textFont"]) ? richItem["textFont"] : richItem["font"]) ?? NSNull()
    richItem["font"] = font
    if isSame {
        out["font"] = font
    }
    copyOwn(richItem, "textStrokeWidth", &out, "lineWidth")
    copyOwn(richItem, "textAlign", &out, "align")
    copyOwn(richItem, "textVerticalAlign", &out, "verticalAlign")
    copyOwn(richItem, "textLineHeight", &out, "lineHeight")
    copyOwn(richItem, "textWidth", &out, "width")
    copyOwn(richItem, "textHeight", &out, "height")
    copyOwn(richItem, "textBackgroundColor", &out, "backgroundColor")
    copyOwn(richItem, "textPadding", &out, "padding")
    copyOwn(richItem, "textBorderColor", &out, "borderColor")
    copyOwn(richItem, "textBorderWidth", &out, "borderWidth")
    copyOwn(richItem, "textBorderRadius", &out, "borderRadius")
    copyOwn(richItem, "textBoxShadowColor", &out, "shadowColor")
    copyOwn(richItem, "textBoxShadowBlur", &out, "shadowBlur")
    copyOwn(richItem, "textBoxShadowOffsetX", &out, "shadowOffsetX")
    copyOwn(richItem, "textBoxShadowOffsetY", &out, "shadowOffsetY")
}

/**
 * Convert to pure echarts4 format style.
 * `itemStyle` will be modified, added with ec4 style properties from
 * `textStyle` and `textConfig`.
 *
 * [Caveat]: For simplicity, `insideRollback` in ec4 does not compat, where
 * `styleEmphasis: {textFill: 'red'}` will remove the normal auto added stroke.
 */
func convertToEC4StyleForCustomSerise(
    _ itemStl: ItemStyleProps,
    _ txStl: TextStyleProps,
    _ txCfg: ElementTextConfig
) -> [String: Any] {

    var out: [String: Any] = itemStl

    // See `custom.ts`, a trick to set extra `textPosition` firstly.
    if !number.jsTruthy(out["textPosition"]) {
        out["textPosition"] = number.jsTruthy(txCfg.position) ? txCfg.position : "inside"
    }
    if let offset = txCfg.offset { out["textOffset"] = offset }
    if let rotation = txCfg.rotation { out["textRotation"] = rotation }
    if let distance = txCfg.distance { out["textDistance"] = distance }

    let isInside = (out["textPosition"] as? String)?.contains("inside") ?? false
    let hostFill: Any = number.jsTruthy(itemStl["fill"]) ? itemStl["fill"]! : tokens.color.neutral99

    convertToEC4RichItem(&out, txStl.animationGet)

    let textFillNotSet = util.isNull(out["textFill"])
    if isInside {
        if textFillNotSet {
            out["textFill"] = txCfg.insideFill ?? tokens.color.neutral00
            if !number.jsTruthy(out["textStroke"]), let insideStroke = txCfg.insideStroke {
                out["textStroke"] = insideStroke
            }
            if !number.jsTruthy(out["textStroke"]) { out["textStroke"] = hostFill }
            if util.isNull(out["textStrokeWidth"]) { out["textStrokeWidth"] = 2.0 }
        }
    }
    else {
        if textFillNotSet {
            out["textFill"] = number.jsTruthy(itemStl["fill"])
                ? itemStl["fill"]! : (txCfg.outsideFill ?? tokens.color.neutral00)
        }
        if !number.jsTruthy(out["textStroke"]), let outsideStroke = txCfg.outsideStroke {
            out["textStroke"] = outsideStroke
        }
    }

    out["text"] = txStl.text ?? NSNull()
    if let rich = txStl.animationGet("rich") as? [String: [String: Any]] {
        out["rich"] = rich.mapValues { richItem -> [String: Any] in
            var item = richItem
            convertToEC4RichItem(&item) { richItem[$0] }
            return item
        }
    }

    return out
}

private func convertToEC4RichItem(_ out: inout [String: Any], _ richItem: (String) -> Any?) {
    func copy(_ key: String, _ outKey: String) {
        if let value = richItem(key) { out[outKey] = value }
    }

    copy("fill", "textFill")
    // The stroke gets the fill, as upstream.
    if richItem("stroke") != nil { out["textStroke"] = richItem("fill") }

    copy("lineWidth", "textStrokeWidth")
    copy("font", "font")
    copy("fontStyle", "fontStyle")
    copy("fontWeight", "fontWeight")
    copy("fontSize", "fontSize")
    copy("fontFamily", "fontFamily")

    copy("align", "textAlign")
    copy("verticalAlign", "textVerticalAlign")
    copy("lineHeight", "textLineHeight")
    copy("width", "textWidth")
    copy("height", "textHeight")

    copy("backgroundColor", "textBackgroundColor")
    copy("padding", "textPadding")
    copy("borderColor", "textBorderColor")
    copy("borderWidth", "textBorderWidth")
    copy("borderRadius", "textBorderRadius")

    copy("shadowColor", "textBoxShadowColor")
    copy("shadowBlur", "textBoxShadowBlur")
    copy("shadowOffsetX", "textBoxShadowOffsetX")
    copy("shadowOffsetY", "textBoxShadowOffsetY")

    copy("textShadowColor", "textShadowColor")
    copy("textShadowBlur", "textShadowBlur")
    copy("textShadowOffsetX", "textShadowOffsetX")
    copy("textShadowOffsetY", "textShadowOffsetY")
}

func warnDeprecated(_ deprecated: String, _ insteadApproach: String) {
    if __DEV__ {
        let key = deprecated + "^_^" + insteadApproach
        if deprecatedLogs[key] != true {
            log.warn("DEPRECATED: \"\(deprecated)\" has been deprecated. \(insteadApproach)")
            deprecatedLogs[key] = true
        }
    }
}

// upstream: hasOwn(source, key) && (target[targetKey] = source[key])
private func copyOwn(
    _ source: [String: Any], _ key: String, _ target: inout [String: Any], _ targetKey: String
) {
    if let value = source[key] { target[targetKey] = value }
}

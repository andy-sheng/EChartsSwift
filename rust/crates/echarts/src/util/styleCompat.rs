// Ported from echarts/src/util/styleCompat.ts — keep in sync with upstream
//!
//! (Upstream also has `warnDeprecated`, which only logs.)

use jsvalue::{Object, Str, Value};

use crate::visual::tokens;

/// Whether need to call `convertEC4CompatibleStyle`.
pub fn isEC4CompatibleStyle(
    style: &Object, elType: &Value, hasOwnTextContentOption: bool, hasOwnTextConfig: bool,
) -> bool {
    // Since echarts5, `RectText` is separated from its host element and style.text
    // does not exist any more. The compat work brings some extra burden on performance.
    // So we provide:
    // `legacy: true` force make compat.
    // `legacy: false`, force do not compat.
    // `legacy` not set: auto detect whether legacy.
    //     But in this case we do not compat (difficult to detect and rare case):
    //     Because custom series and graphic component support "merge", users may firstly
    //     only set `textStrokeWidth` style or secondly only set `text`.
    let legacy = style.at("legacy");
    legacy.truthy()
        || legacy.as_bool() != Some(false)
            && !hasOwnTextContentOption
            && !hasOwnTextConfig
            && !elType.is("tspan")
            // Difficult to detect whether legacy for a "text" el.
            && (elType.is("text") || style.contains_key("text"))
}

/// Copies the members that `source` has, under another name.
fn copyOwn(out: &mut Object, source: &Object, names: &[(&'static str, &'static str)]) {
    for (to, from) in names {
        if let Some(value) = source.get(from) {
            out.set(*to, value.clone());
        }
    }
}

/// The items of `rich` in place
fn eachRichItem(rich: Option<&mut Value>, convert: fn(&mut Object)) {
    if let Some(rich) = rich.and_then(Value::object_mut) {
        rich.values_mut().filter_map(Value::object_mut).for_each(convert);
    }
}

#[derive(Default)]
pub struct EC4ConvertResult {
    pub textContent: Option<Object>,
    pub textConfig: Option<Object>,
}

/// `EC4CompatibleStyle` is style that might be in echarts4 format or echarts5 format.
/// @param hostStyle The properties might be modified.
/// @return If be text el, `textContentStyle` and `textConfig` will not be returned.
///         Otherwise a `textContentStyle` and `textConfig` will be created, whose props area
///         retried from the `hostStyle`.
pub fn convertFromEC4CompatibleStyle(hostStyle: &mut Object, elType: &Value, isNormal: bool) -> EC4ConvertResult {
    if elType.is("text") {
        // Here `textContentStyle` is `hostStyle`.
        convertEC4CompatibleRichItem(None, hostStyle);
        eachRichItem(hostStyle.get_mut("rich"), |richItem| convertEC4CompatibleRichItem(None, richItem));
        return EC4ConvertResult::default();
    }

    let srcStyle = hostStyle;
    // It is the same object in both styles.
    eachRichItem(srcStyle.get_mut("rich"), |richItem| convertEC4CompatibleRichItem(None, richItem));

    let mut textContentStyle = Object::new();
    copyOwn(
        &mut textContentStyle,
        srcStyle,
        &[
            ("text", "text"),
            ("rich", "rich"),
            ("fill", "textFill"),
            ("stroke", "textStroke"),
            ("fontFamily", "fontFamily"),
            ("fontSize", "fontSize"),
            ("fontStyle", "fontStyle"),
            ("fontWeight", "fontWeight"),
        ],
    );

    let mut textConfig = Object::new();
    if isNormal && !srcStyle.contains_key("textPosition") {
        textConfig.set("position", "inside");
    }
    copyOwn(
        &mut textConfig,
        srcStyle,
        &[
            ("position", "textPosition"),
            ("offset", "textOffset"),
            ("rotation", "textRotation"),
            ("distance", "textDistance"),
        ],
    );

    convertEC4CompatibleRichItem(Some(&mut textContentStyle), srcStyle);

    let mut textContent = Object::new();
    textContent.set("type", "text");
    textContent.set("style", textContentStyle);
    // ec4 does not support rectText trigger.
    // And when text position is different in normal and emphasis
    // => hover text trigger emphasis;
    // => text position changed, leave mouse pointer immediately;
    // That might cause incorrect state.
    textContent.set("silent", true);

    EC4ConvertResult { textContent: Some(textContent), textConfig: Some(textConfig) }
}

/// The result will be set to `out`, or to `richItem` itself without `out`.
fn convertEC4CompatibleRichItem(out: Option<&mut Object>, richItem: &mut Object) {
    // (1) For simplicity, make textXXX properties (deprecated since ec5) has
    // higher priority. For example, consider in ec4 `borderColor: 5, textBorderColor: 10`
    // on a rect means `borderColor: 4` on the rect and `borderColor: 10` on an attached
    // richText in ec5.
    // (2) `out === richItem` if and only if `out` is text el or rich item.
    // So we can overwrite existing props in `out` since textXXX has higher priority.
    let font = richItem.at("textFont").clone().or_falsy(richItem.at("font").clone());
    richItem.set("font", font);
    let mut converted = Object::new();
    copyOwn(
        &mut converted,
        richItem,
        &[
            ("lineWidth", "textStrokeWidth"),
            ("align", "textAlign"),
            ("verticalAlign", "textVerticalAlign"),
            ("lineHeight", "textLineHeight"),
            ("width", "textWidth"),
            ("height", "textHeight"),
            ("backgroundColor", "textBackgroundColor"),
            ("padding", "textPadding"),
            ("borderColor", "textBorderColor"),
            ("borderWidth", "textBorderWidth"),
            ("borderRadius", "textBorderRadius"),
            ("shadowColor", "textBoxShadowColor"),
            ("shadowBlur", "textBoxShadowBlur"),
            ("shadowOffsetX", "textBoxShadowOffsetX"),
            ("shadowOffsetY", "textBoxShadowOffsetY"),
        ],
    );
    out.unwrap_or(richItem).extend(&converted);
}

/// Convert to pure echarts4 format style.
/// `itemStyle` will be modified, added with ec4 style properties from
/// `textStyle` and `textConfig`.
///
/// [Caveat]: For simplicity, `insideRollback` in ec4 does not compat, where
/// `styleEmphasis: {textFill: 'red'}` will remove the normal auto added stroke.
pub fn convertToEC4StyleForCustomSerise(itemStl: Object, txStl: &Object, txCfg: &Object) -> Object {
    let mut out = itemStl;

    // See `custom.ts`, a trick to set extra `textPosition` firstly.
    let textPosition = out.at("textPosition").clone().or_falsy(txCfg.at("position").clone()).or_falsy("inside");
    out.set("textPosition", textPosition.clone());
    for (to, from) in [("textOffset", "offset"), ("textRotation", "rotation"), ("textDistance", "distance")] {
        if !txCfg.at(from).is_nullish() {
            out.set(to, txCfg.at(from).clone());
        }
    }

    // (`indexOf` of an array only finds a whole item.)
    let isInside = match &textPosition {
        Value::Array(position) => position.iter().any(|item| item.is("inside")),
        textPosition => textPosition.as_str().is_some_and(|position| position.contains("inside")),
    };
    let itemFill = out.at("fill").clone();
    let hostFill = itemFill.clone().or_falsy(tokens::color::neutral99);

    convertToEC4RichItem(&mut out, txStl);

    let textFillNotSet = out.at("textFill").is_nullish();
    let setStroke = |out: &mut Object, stroke: &Value| {
        if !out.at("textStroke").truthy() && stroke.truthy() {
            out.set("textStroke", stroke.clone());
        }
    };
    if isInside {
        if textFillNotSet {
            out.set("textFill", txCfg.at("insideFill").clone().or_falsy(tokens::color::neutral00));
            setStroke(&mut out, txCfg.at("insideStroke"));
            setStroke(&mut out, &hostFill);
            if out.at("textStrokeWidth").is_nullish() {
                out.set("textStrokeWidth", 2.0);
            }
        }
    } else {
        if textFillNotSet {
            let textFill = itemFill.or_falsy(txCfg.at("outsideFill").clone()).or_falsy(tokens::color::neutral00);
            out.set("textFill", textFill);
        }
        setStroke(&mut out, txCfg.at("outsideStroke"));
    }

    out.set("text", txStl.at("text").clone());
    out.set("rich", txStl.at("rich").clone());

    eachRichItem(out.get_mut("rich"), |richItem| {
        let source = richItem.clone();
        convertToEC4RichItem(richItem, &source);
    });

    out
}

fn convertToEC4RichItem(out: &mut Object, richItem: &Object) {
    copyOwn(
        out,
        richItem,
        &[
            ("textFill", "fill"),
            ("textStrokeWidth", "lineWidth"),
            ("font", "font"),
            ("fontStyle", "fontStyle"),
            ("fontWeight", "fontWeight"),
            ("fontSize", "fontSize"),
            ("fontFamily", "fontFamily"),
            ("textAlign", "align"),
            ("textVerticalAlign", "verticalAlign"),
            ("textLineHeight", "lineHeight"),
            ("textWidth", "width"),
            ("textHeight", "height"),
            ("textBackgroundColor", "backgroundColor"),
            ("textPadding", "padding"),
            ("textBorderColor", "borderColor"),
            ("textBorderWidth", "borderWidth"),
            ("textBorderRadius", "borderRadius"),
            ("textBoxShadowColor", "shadowColor"),
            ("textBoxShadowBlur", "shadowBlur"),
            ("textBoxShadowOffsetX", "shadowOffsetX"),
            ("textBoxShadowOffsetY", "shadowOffsetY"),
            ("textShadowColor", "textShadowColor"),
            ("textShadowBlur", "textShadowBlur"),
            ("textShadowOffsetX", "textShadowOffsetX"),
            ("textShadowOffsetY", "textShadowOffsetY"),
        ],
    );
    // (Upstream takes the fill here as well.)
    if richItem.contains_key("stroke") {
        out.set(Str::new("textStroke"), richItem.at("fill").clone());
    }
}

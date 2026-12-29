//! What an element is painted with, in the values of the format.
//!
//! The unions and defaults of zrender's styles are resolved here, once for all platforms: colors to numbers, dash names to
//! lengths, `strokeNoScale`, the box of a gradient.

use crate::format::{float, op};
use crate::recorder::Recorder;
use jsvalue::{Object, Value};
use zrender::core::BoundingRect;
use zrender::tool::color;
use zrender::Element;

/// The style with which an element is drawn: its own one or that of the hover layer.
#[derive(Clone, Copy)]
pub struct Style<'a> {
    pub el: &'a Element,
    pub values: &'a Object,
}

impl Style<'_> {
    pub fn get(&self, key: &str) -> Value {
        self.el.valueOfStyle(self.values, key)
    }

    /// The number, or `default` if there is none
    pub fn number(&self, key: &str, default: f64) -> f64 {
        let value = self.get(key);
        if value.is_nullish() { default } else { value.to_number() }
    }
}

/// A CSS color with its alpha multiplied by `alpha`. None for `none` and for what is not a color.
pub fn argb(css: &str, alpha: f64) -> Option<u32> {
    if css == "none" {
        return None;
    }
    let [r, g, b, a] = color::parse(css)?;
    let byte = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u32;
    Some(byte(a * alpha) << 24 | byte(r / 255.0) << 16 | byte(g / 255.0) << 8 | byte(b / 255.0))
}

/// The instruction that sets the paint for `fill` or `stroke`. None if there is nothing to paint with.
pub fn paint(recorder: &mut Recorder, style: Style, key: &str, opacity_key: &str) -> Option<Vec<u32>> {
    let value = style.get(key);
    let alpha = style.number(opacity_key, 1.0);
    match &value {
        Value::Str(css) => Some(vec![op::PAINT_COLOR, argb(css, alpha)?]),
        Value::Object(object) if object.at("colorStops").is_array() => {
            // What the coordinates refer to
            let rect = (!object.at("global").truthy()).then(|| style.el.getBoundingRect());
            gradient(rect, object, alpha)
        }
        Value::Object(object) => pattern(recorder, object, alpha, Some(style.el)),
        _ => None,
    }
}

/// The paint of a background that is not one color. Its gradient refers to the whole frame (canvas/Layer.ts `clear`).
pub fn background(recorder: &mut Recorder, value: &Value) -> Option<Vec<u32>> {
    let object = value.as_object()?;
    if object.at("colorStops").is_array() {
        gradient(Some(BoundingRect::new(0.0, 0.0, recorder.width, recorder.height)), object, 1.0)
    } else {
        pattern(recorder, object, 1.0, None)
    }
}

/// `createLinearGradient` and `createRadialGradient` in canvas/helper.ts. `rect` is what relative coordinates refer to.
fn gradient(rect: Option<BoundingRect>, object: &Object, alpha: f64) -> Option<Vec<u32>> {
    let number = |key: &str| object.at(key).to_number();
    let radial = object.at("type").is("radial");
    let x = |v: f64| rect.map_or(v, |r| v * r.width + r.x);
    let y = |v: f64| rect.map_or(v, |r| v * r.height + r.y);
    let or = |v: f64, default: f64| if v.is_finite() { v } else { default };

    let mut words = if radial {
        let r = number("r") * rect.map_or(1.0, |r| r.width.min(r.height));
        let r = if r >= 0.0 { or(r, 0.5) } else { 0.5 };
        vec![op::PAINT_RADIAL_GRADIENT, float(or(x(number("x")), 0.5)), float(or(y(number("y")), 0.5)), float(r)]
    } else {
        // A missing member is the default of `LinearGradient`.
        let member = |key: &str, default: f64| object.at(key).clone().or(default).to_number();
        vec![
            op::PAINT_LINEAR_GRADIENT,
            float(or(x(member("x", 0.0)), 0.0)),
            float(or(y(member("y", 0.0)), 0.0)),
            float(or(x(member("x2", 1.0)), 1.0)),
            float(or(y(member("y2", 0.0)), 0.0)),
        ]
    };
    let geometry = words.len();
    for stop in object.at("colorStops").as_array().unwrap_or(&[]) {
        if let Some(color) = stop.get("color").as_str().and_then(|css| argb(css, alpha)) {
            words.push(float(stop.get("offset").to_number()));
            words.push(color);
        }
    }
    (words.len() > geometry).then_some(words)
}

/// `createCanvasPattern` in canvas/graphic.ts
fn pattern(recorder: &mut Recorder, object: &Object, alpha: f64, el: Option<&Element>) -> Option<Vec<u32>> {
    let image = recorder.image(object.at("image"), el)?;
    let repeat = match object.at("repeat").as_str() {
        None | Some("repeat") => 3,
        Some("repeat-x") => 1,
        Some("repeat-y") => 2,
        _ => 0,
    };
    let number = |key: &str, default: f64| float(object.at(key).clone().or_falsy(default).to_number());
    Some(vec![
        op::PAINT_PATTERN,
        image,
        repeat,
        float(alpha),
        number("x", 0.0),
        number("y", 0.0),
        number("rotation", 0.0),
        number("scaleX", 1.0),
        number("scaleY", 1.0),
    ])
}

/// The instruction that sets the stroke style. None if there is no line.
pub fn stroke(style: Style) -> Option<Vec<u32>> {
    let width = style.get("lineWidth").to_number();
    if !(width > 0.0 && width.is_finite()) {
        return None;
    }
    // The stroke keeps its width and dash whatever the scale of the element is. The transform is applied when the path
    // is stroked, so its scale is divided out.
    let scale = if style.get("strokeNoScale").truthy() { style.el.tf().getLineScale() } else { 1.0 };
    let scale = if scale > 1e-10 { scale } else { 1.0 };

    let cap = match style.get("lineCap").as_str() {
        Some("round") => 1,
        Some("square") => 2,
        _ => 0,
    };
    let join = match style.get("lineJoin").as_str() {
        Some("round") => 1,
        Some("bevel") => 2,
        _ => 0,
    };
    let miter = style.number("miterLimit", 10.0);
    let mut words = vec![op::STROKE_STYLE, float(width / scale), cap | join << 8, float(miter)];

    // As in canvas, a pattern without a length or with a negative one means a solid line, and an odd number of lengths
    // is repeated.
    let dash = line_dash(&style.get("lineDash"), width);
    if dash.iter().all(|v| *v >= 0.0 && v.is_finite()) && dash.iter().any(|v| *v > 0.0) {
        words.push(float(style.number("lineDashOffset", 0.0) / scale));
        for _ in 0..=dash.len() % 2 {
            words.extend(dash.iter().map(|v| float(v / scale)));
        }
    } else {
        words.push(0);
    }
    Some(words)
}

/// `normalizeLineDash` in canvas/dashStyle.ts. Empty for a solid line.
fn line_dash(dash: &Value, width: f64) -> Vec<f64> {
    match dash {
        Value::Str(name) if **name == *"dashed" => vec![4.0 * width, 2.0 * width],
        Value::Str(name) if **name == *"dotted" => vec![width],
        Value::Num(length) => vec![*length],
        Value::Array(lengths) => lengths.iter().map(Value::to_number).collect(),
        _ => Vec::new(),
    }
}

/// The instruction that sets the shadow. None if the style draws none.
pub fn shadow(style: Style) -> Option<[u32; 4]> {
    let [blur, x, y] = ["shadowBlur", "shadowOffsetX", "shadowOffsetY"].map(|key| style.number(key, 0.0));
    if blur == 0.0 && x == 0.0 && y == 0.0 {
        return None;
    }
    let color = argb(style.get("shadowColor").as_str()?, 1.0)?;
    (color >> 24 > 0).then_some([float(blur), float(x), float(y), color])
}

/// The number of a `globalCompositeOperation`. An unknown name is ignored, as in canvas.
pub fn blend(style: Style) -> u32 {
    const MODES: [&str; 20] = [
        "source-over", "lighter", "multiply", "screen", "overlay", "darken", "lighten", "color-dodge", "color-burn",
        "hard-light", "soft-light", "difference", "exclusion", "hue", "saturation", "color", "luminosity",
        "destination-out", "copy", "xor",
    ];
    let blend = style.get("blend");
    MODES.iter().position(|mode| blend.is(mode)).unwrap_or(0) as u32
}

/// align | baseline << 8
pub fn text_placement(style: Style) -> u32 {
    let align = match style.get("textAlign").as_str() {
        Some("center") => 1,
        Some("right" | "end") => 2,
        _ => 0,
    };
    let baseline = match style.get("textBaseline").as_str() {
        Some("top" | "hanging") => 1,
        Some("middle") => 2,
        Some("bottom" | "ideographic") => 3,
        _ => 0,
    };
    align | baseline << 8
}

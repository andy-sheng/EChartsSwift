// Ported from zrender/src/tool/color.ts — keep in sync with upstream
//! A color is `[r, g, b, a]`: 0 to 255, and 0 to 1 for the alpha.
//!
//! upstream keeps the last parsed colors in caches (`LRU`), which are not needed here.

use crate::core::jsMath::{max as mathMax, min as mathMin, round};
use crate::core::platform;
use jsvalue::{num_to_string, Object, Value};

pub type Rgba = [f64; 4];

/// Sorted by name.
const kCSSColorTable: &[(&str, [u8; 4])] = &[
    ("aliceblue", [240, 248, 255, 1]),
    ("antiquewhite", [250, 235, 215, 1]),
    ("aqua", [0, 255, 255, 1]),
    ("aquamarine", [127, 255, 212, 1]),
    ("azure", [240, 255, 255, 1]),
    ("beige", [245, 245, 220, 1]),
    ("bisque", [255, 228, 196, 1]),
    ("black", [0, 0, 0, 1]),
    ("blanchedalmond", [255, 235, 205, 1]),
    ("blue", [0, 0, 255, 1]),
    ("blueviolet", [138, 43, 226, 1]),
    ("brown", [165, 42, 42, 1]),
    ("burlywood", [222, 184, 135, 1]),
    ("cadetblue", [95, 158, 160, 1]),
    ("chartreuse", [127, 255, 0, 1]),
    ("chocolate", [210, 105, 30, 1]),
    ("coral", [255, 127, 80, 1]),
    ("cornflowerblue", [100, 149, 237, 1]),
    ("cornsilk", [255, 248, 220, 1]),
    ("crimson", [220, 20, 60, 1]),
    ("cyan", [0, 255, 255, 1]),
    ("darkblue", [0, 0, 139, 1]),
    ("darkcyan", [0, 139, 139, 1]),
    ("darkgoldenrod", [184, 134, 11, 1]),
    ("darkgray", [169, 169, 169, 1]),
    ("darkgreen", [0, 100, 0, 1]),
    ("darkgrey", [169, 169, 169, 1]),
    ("darkkhaki", [189, 183, 107, 1]),
    ("darkmagenta", [139, 0, 139, 1]),
    ("darkolivegreen", [85, 107, 47, 1]),
    ("darkorange", [255, 140, 0, 1]),
    ("darkorchid", [153, 50, 204, 1]),
    ("darkred", [139, 0, 0, 1]),
    ("darksalmon", [233, 150, 122, 1]),
    ("darkseagreen", [143, 188, 143, 1]),
    ("darkslateblue", [72, 61, 139, 1]),
    ("darkslategray", [47, 79, 79, 1]),
    ("darkslategrey", [47, 79, 79, 1]),
    ("darkturquoise", [0, 206, 209, 1]),
    ("darkviolet", [148, 0, 211, 1]),
    ("deeppink", [255, 20, 147, 1]),
    ("deepskyblue", [0, 191, 255, 1]),
    ("dimgray", [105, 105, 105, 1]),
    ("dimgrey", [105, 105, 105, 1]),
    ("dodgerblue", [30, 144, 255, 1]),
    ("firebrick", [178, 34, 34, 1]),
    ("floralwhite", [255, 250, 240, 1]),
    ("forestgreen", [34, 139, 34, 1]),
    ("fuchsia", [255, 0, 255, 1]),
    ("gainsboro", [220, 220, 220, 1]),
    ("ghostwhite", [248, 248, 255, 1]),
    ("gold", [255, 215, 0, 1]),
    ("goldenrod", [218, 165, 32, 1]),
    ("gray", [128, 128, 128, 1]),
    ("green", [0, 128, 0, 1]),
    ("greenyellow", [173, 255, 47, 1]),
    ("grey", [128, 128, 128, 1]),
    ("honeydew", [240, 255, 240, 1]),
    ("hotpink", [255, 105, 180, 1]),
    ("indianred", [205, 92, 92, 1]),
    ("indigo", [75, 0, 130, 1]),
    ("ivory", [255, 255, 240, 1]),
    ("khaki", [240, 230, 140, 1]),
    ("lavender", [230, 230, 250, 1]),
    ("lavenderblush", [255, 240, 245, 1]),
    ("lawngreen", [124, 252, 0, 1]),
    ("lemonchiffon", [255, 250, 205, 1]),
    ("lightblue", [173, 216, 230, 1]),
    ("lightcoral", [240, 128, 128, 1]),
    ("lightcyan", [224, 255, 255, 1]),
    ("lightgoldenrodyellow", [250, 250, 210, 1]),
    ("lightgray", [211, 211, 211, 1]),
    ("lightgreen", [144, 238, 144, 1]),
    ("lightgrey", [211, 211, 211, 1]),
    ("lightpink", [255, 182, 193, 1]),
    ("lightsalmon", [255, 160, 122, 1]),
    ("lightseagreen", [32, 178, 170, 1]),
    ("lightskyblue", [135, 206, 250, 1]),
    ("lightslategray", [119, 136, 153, 1]),
    ("lightslategrey", [119, 136, 153, 1]),
    ("lightsteelblue", [176, 196, 222, 1]),
    ("lightyellow", [255, 255, 224, 1]),
    ("lime", [0, 255, 0, 1]),
    ("limegreen", [50, 205, 50, 1]),
    ("linen", [250, 240, 230, 1]),
    ("magenta", [255, 0, 255, 1]),
    ("maroon", [128, 0, 0, 1]),
    ("mediumaquamarine", [102, 205, 170, 1]),
    ("mediumblue", [0, 0, 205, 1]),
    ("mediumorchid", [186, 85, 211, 1]),
    ("mediumpurple", [147, 112, 219, 1]),
    ("mediumseagreen", [60, 179, 113, 1]),
    ("mediumslateblue", [123, 104, 238, 1]),
    ("mediumspringgreen", [0, 250, 154, 1]),
    ("mediumturquoise", [72, 209, 204, 1]),
    ("mediumvioletred", [199, 21, 133, 1]),
    ("midnightblue", [25, 25, 112, 1]),
    ("mintcream", [245, 255, 250, 1]),
    ("mistyrose", [255, 228, 225, 1]),
    ("moccasin", [255, 228, 181, 1]),
    ("navajowhite", [255, 222, 173, 1]),
    ("navy", [0, 0, 128, 1]),
    ("oldlace", [253, 245, 230, 1]),
    ("olive", [128, 128, 0, 1]),
    ("olivedrab", [107, 142, 35, 1]),
    ("orange", [255, 165, 0, 1]),
    ("orangered", [255, 69, 0, 1]),
    ("orchid", [218, 112, 214, 1]),
    ("palegoldenrod", [238, 232, 170, 1]),
    ("palegreen", [152, 251, 152, 1]),
    ("paleturquoise", [175, 238, 238, 1]),
    ("palevioletred", [219, 112, 147, 1]),
    ("papayawhip", [255, 239, 213, 1]),
    ("peachpuff", [255, 218, 185, 1]),
    ("peru", [205, 133, 63, 1]),
    ("pink", [255, 192, 203, 1]),
    ("plum", [221, 160, 221, 1]),
    ("powderblue", [176, 224, 230, 1]),
    ("purple", [128, 0, 128, 1]),
    ("red", [255, 0, 0, 1]),
    ("rosybrown", [188, 143, 143, 1]),
    ("royalblue", [65, 105, 225, 1]),
    ("saddlebrown", [139, 69, 19, 1]),
    ("salmon", [250, 128, 114, 1]),
    ("sandybrown", [244, 164, 96, 1]),
    ("seagreen", [46, 139, 87, 1]),
    ("seashell", [255, 245, 238, 1]),
    ("sienna", [160, 82, 45, 1]),
    ("silver", [192, 192, 192, 1]),
    ("skyblue", [135, 206, 235, 1]),
    ("slateblue", [106, 90, 205, 1]),
    ("slategray", [112, 128, 144, 1]),
    ("slategrey", [112, 128, 144, 1]),
    ("snow", [255, 250, 250, 1]),
    ("springgreen", [0, 255, 127, 1]),
    ("steelblue", [70, 130, 180, 1]),
    ("tan", [210, 180, 140, 1]),
    ("teal", [0, 128, 128, 1]),
    ("thistle", [216, 191, 216, 1]),
    ("tomato", [255, 99, 71, 1]),
    ("transparent", [0, 0, 0, 0]),
    ("turquoise", [64, 224, 208, 1]),
    ("violet", [238, 130, 238, 1]),
    ("wheat", [245, 222, 179, 1]),
    ("white", [255, 255, 255, 1]),
    ("whitesmoke", [245, 245, 245, 1]),
    ("yellow", [255, 255, 0, 1]),
    ("yellowgreen", [154, 205, 50, 1]),
];

fn clampCssByte(i: f64) -> f64 {
    // Clamp to integer 0 .. 255.
    let i = round(i); // Seems to be what Chrome does (vs truncation).
    if i < 0.0 { 0.0 } else if i > 255.0 { 255.0 } else { i }
}

fn clampCssAngle(i: f64) -> f64 {
    // Clamp to integer 0 .. 360.
    let i = round(i); // Seems to be what Chrome does (vs truncation).
    if i < 0.0 { 0.0 } else if i > 360.0 { 360.0 } else { i }
}

fn clampCssFloat(f: f64) -> f64 {
    // Clamp to float 0.0 .. 1.0.
    if f < 0.0 { 0.0 } else if f > 1.0 { 1.0 } else { f }
}

/// `parseFloat(str)`: the number at the beginning, NaN if there is none.
pub fn parseFloat(str: &str) -> f64 {
    let str = str.trim_start();
    let b = str.as_bytes();
    let digits = |mut i: usize| {
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        i
    };
    let start = matches!(b.first(), Some(b'+' | b'-')) as usize;
    if str[start..].starts_with("Infinity") {
        return if b[0] == b'-' { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    let mut end = digits(start);
    let mut count = end - start;
    if b.get(end) == Some(&b'.') {
        let after = digits(end + 1);
        count += after - end - 1;
        end = after;
    }
    if count == 0 {
        return f64::NAN;
    }
    if matches!(b.get(end), Some(b'e' | b'E')) {
        let sign = matches!(b.get(end + 1), Some(b'+' | b'-')) as usize;
        let after = digits(end + 1 + sign);
        if after > end + 1 + sign {
            end = after;
        }
    }
    str[..end].parse().unwrap_or(f64::NAN)
}

/// `parseInt(str, 16)` for a string without a sign.
fn parseHex(str: &str) -> f64 {
    let end = str.bytes().take_while(u8::is_ascii_hexdigit).count();
    u32::from_str_radix(&str[..end], 16).map_or(f64::NAN, f64::from)
}

pub fn parseCssInt(str: &str) -> f64 {
    // int or percentage.
    if str.ends_with('%') {
        return clampCssByte(parseFloat(str) / 100.0 * 255.0);
    }
    // parseInt stops at the exponent, too.
    clampCssByte(parseFloat(str.split(['e', 'E']).next().unwrap_or("")).trunc())
}

pub fn parseCssFloat(str: &str) -> f64 {
    // float or percentage.
    if str.ends_with('%') {
        return clampCssFloat(parseFloat(str) / 100.0);
    }
    clampCssFloat(parseFloat(str))
}

fn cssHueToRgb(m1: f64, m2: f64, mut h: f64) -> f64 {
    if h < 0.0 {
        h += 1.0;
    } else if h > 1.0 {
        h -= 1.0;
    }

    if h * 6.0 < 1.0 {
        return m1 + (m2 - m1) * h * 6.0;
    }
    if h * 2.0 < 1.0 {
        return m2;
    }
    if h * 3.0 < 2.0 {
        return m1 + (m2 - m1) * (2.0 / 3.0 - h) * 6.0;
    }
    m1
}

fn lerpNumber(a: f64, b: f64, p: f64) -> f64 {
    a + (b - a) * p
}

pub fn parse(colorStr: &str) -> Option<Rgba> {
    // Remove all whitespace, not compliant, but should just be more accepting.
    let str = colorStr.replace(' ', "").to_ascii_lowercase();
    // Nothing below matches other characters, and this makes all slices valid.
    if str.is_empty() || !str.is_ascii() {
        return None;
    }

    // Color keywords (and transparent) lookup.
    if let Ok(i) = kCSSColorTable.binary_search_by(|(name, _)| (*name).cmp(&str)) {
        return Some(kCSSColorTable[i].1.map(f64::from));
    }

    // supports the forms #rgb, #rrggbb, #rgba, #rrggbbaa
    // #rrggbbaa(use the last pair of digits as alpha)
    // see https://drafts.csswg.org/css-color/#hex-notation
    let strLen = str.len();
    if str.starts_with('#') {
        if strLen == 4 || strLen == 5 {
            let iv = parseHex(&str[1..4]); // TODO(deanm): Stricter parsing.
            if iv.is_nan() {
                return None;
            }
            let iv = iv as u32;
            // interpret values of the form #rgb as #rrggbb and #rgba as #rrggbbaa
            return Some([
                (((iv & 0xf00) >> 4) | ((iv & 0xf00) >> 8)) as f64,
                ((iv & 0xf0) | ((iv & 0xf0) >> 4)) as f64,
                ((iv & 0xf) | ((iv & 0xf) << 4)) as f64,
                if strLen == 5 { parseHex(&str[4..]) / 15.0 } else { 1.0 },
            ]);
        } else if strLen == 7 || strLen == 9 {
            let iv = parseHex(&str[1..7]); // TODO(deanm): Stricter parsing.
            if iv.is_nan() {
                return None;
            }
            let iv = iv as u32;
            return Some([
                ((iv & 0xff0000) >> 16) as f64,
                ((iv & 0xff00) >> 8) as f64,
                (iv & 0xff) as f64,
                if strLen == 9 { parseHex(&str[7..]) / 255.0 } else { 1.0 },
            ]);
        }
        return None;
    }

    let (op, ep) = (str.find('(')?, str.find(')')?);
    if ep + 1 != strLen || op > ep {
        return None;
    }
    let params: Vec<&str> = str[op + 1..ep].split(',').collect();
    match (&str[..op], params.as_slice()) {
        // to be compatible with rgb
        ("rgba", [r, g, b]) => Some([number(r), number(g), number(b), 1.0]),
        ("rgba", [r, g, b, a]) => Some([parseCssInt(r), parseCssInt(g), parseCssInt(b), parseCssFloat(a)]),
        ("rgba", _) => Some([0.0, 0.0, 0.0, 1.0]),
        ("rgb", [r, g, b]) => Some([parseCssInt(r), parseCssInt(g), parseCssInt(b), 1.0]),
        ("rgb", [r, g, b, a, ..]) => Some([parseCssInt(r), parseCssInt(g), parseCssInt(b), parseCssFloat(a)]),
        ("hsla", [h, s, l, a]) => {
            Some(hsla2rgba([parseFloat(h), parseCssFloat(s), parseCssFloat(l), parseCssFloat(a)]))
        }
        ("hsl", [h, s, l]) => Some(hsla2rgba([parseFloat(h), parseCssFloat(s), parseCssFloat(l), 1.0])),
        _ => None,
    }
}

/// `+str`
fn number(str: &str) -> f64 {
    jsvalue::str_to_number(str)
}

fn hsla2rgba(hsla: Rgba) -> Rgba {
    let h = (((hsla[0] % 360.0) + 360.0) % 360.0) / 360.0; // 0 .. 1
    // NOTE(deanm): According to the CSS spec s/l should only be
    // percentages, but we don't bother and let float or percentage.
    let s = clampCssFloat(hsla[1]);
    let l = clampCssFloat(hsla[2]);
    let m2 = if l <= 0.5 { l * (s + 1.0) } else { l + s - l * s };
    let m1 = l * 2.0 - m2;
    [
        clampCssByte(cssHueToRgb(m1, m2, h + 1.0 / 3.0) * 255.0),
        clampCssByte(cssHueToRgb(m1, m2, h) * 255.0),
        clampCssByte(cssHueToRgb(m1, m2, h - 1.0 / 3.0) * 255.0),
        hsla[3],
    ]
}

fn rgba2hsla(rgba: Rgba) -> Rgba {
    // RGB from 0 to 255
    let R = rgba[0] / 255.0;
    let G = rgba[1] / 255.0;
    let B = rgba[2] / 255.0;

    let vMin = mathMin(mathMin(R, G), B); // Min. value of RGB
    let vMax = mathMax(mathMax(R, G), B); // Max. value of RGB
    let delta = vMax - vMin; // Delta RGB value

    let L = (vMax + vMin) / 2.0;
    let mut H = 0.0;
    let mut S = 0.0;
    // HSL results from 0 to 1
    if delta != 0.0 {
        S = if L < 0.5 { delta / (vMax + vMin) } else { delta / (2.0 - vMax - vMin) };

        let deltaR = (((vMax - R) / 6.0) + (delta / 2.0)) / delta;
        let deltaG = (((vMax - G) / 6.0) + (delta / 2.0)) / delta;
        let deltaB = (((vMax - B) / 6.0) + (delta / 2.0)) / delta;

        if R == vMax {
            H = deltaB - deltaG;
        } else if G == vMax {
            H = (1.0 / 3.0) + deltaR - deltaB;
        } else if B == vMax {
            H = (2.0 / 3.0) + deltaG - deltaR;
        }

        if H < 0.0 {
            H += 1.0;
        }
        if H > 1.0 {
            H -= 1.0;
        }
    }
    [H * 360.0, S, L, rgba[3]]
}

pub fn lift(color: &str, level: f64) -> Option<String> {
    let mut colorArr = parse(color)?;
    for c in &mut colorArr[..3] {
        // (`as` of a NaN is 0, like the `| 0` of upstream)
        *c = f64::from(if level < 0.0 { *c * (1.0 - level) } else { (255.0 - *c) * level + *c }.clamp(0.0, 255.0) as u8);
    }
    Some(stringify(&colorArr, "rgba"))
}

/// The fraction of a component is ignored. upstream appends that of blue, which is not a color anymore.
pub fn toHex(color: &str) -> Option<String> {
    let [r, g, b, _] = parse(color)?;
    Some(format!("{:02x}{:02x}{:02x}", r as u8, g as u8, b as u8))
}

/// Map value to color. Faster than lerp methods because color is represented by rgba array.
///
/// `normalizedValue`: A float between 0 and 1.
pub fn fastLerp(normalizedValue: f64, colors: &[Rgba]) -> Option<Rgba> {
    if colors.is_empty() || !(0.0..=1.0).contains(&normalizedValue) {
        return None;
    }
    let value = normalizedValue * (colors.len() - 1) as f64;
    let leftColor = colors[value.floor() as usize];
    let rightColor = colors[value.ceil() as usize];
    let dv = value - value.floor();
    Some([
        clampCssByte(lerpNumber(leftColor[0], rightColor[0], dv)),
        clampCssByte(lerpNumber(leftColor[1], rightColor[1], dv)),
        clampCssByte(lerpNumber(leftColor[2], rightColor[2], dv)),
        clampCssFloat(lerpNumber(leftColor[3], rightColor[3], dv)),
    ])
}

/// `normalizedValue`: A float between 0 and 1.
// TODO: `fullOutput`, which also returns the indices.
pub fn lerp(normalizedValue: f64, colors: &[&str]) -> Option<String> {
    let colors: Option<Vec<Rgba>> = colors.iter().map(|c| parse(c)).collect();
    Some(stringify(&fastLerp(normalizedValue, &colors?)?, "rgba"))
}

/// A new hue, saturation or lightness.
pub enum HSLValue<'a> {
    Num(f64),
    /// For example `50%`.
    Str(&'a str),
    Func(&'a dyn Fn(f64) -> f64),
}

impl HSLValue<'_> {
    fn apply(&self, old: f64) -> f64 {
        match self {
            HSLValue::Num(n) => *n,
            HSLValue::Str(s) => parseCssFloat(s),
            HSLValue::Func(f) => f(old),
        }
    }
}

/// `h`: 0 ~ 360, ignore when None. `s`: 0 ~ 1, ignore when None. `l`: 0 ~ 1, ignore when None.
pub fn modifyHSL(color: &str, h: Option<HSLValue>, s: Option<HSLValue>, l: Option<HSLValue>) -> Option<String> {
    let mut colorArr = rgba2hsla(parse(color)?);
    if let Some(h) = h {
        colorArr[0] = clampCssAngle(h.apply(colorArr[0]));
    }
    if let Some(s) = s {
        colorArr[1] = clampCssFloat(s.apply(colorArr[1]));
    }
    if let Some(l) = l {
        colorArr[2] = clampCssFloat(l.apply(colorArr[2]));
    }
    Some(stringify(&hsla2rgba(colorArr), "rgba"))
}

/// `alpha`: 0 ~ 1
pub fn modifyAlpha(color: &str, alpha: f64) -> Option<String> {
    let mut colorArr = parse(color)?;
    colorArr[3] = clampCssFloat(alpha);
    Some(stringify(&colorArr, "rgba"))
}

/// `type_`: `rgba`, `hsva`, `hsla`, or one of them without the `a`.
pub fn stringify(arrColor: &Rgba, type_: &str) -> String {
    let count = if type_.ends_with('a') { 4 } else { 3 };
    let parts: Vec<String> = arrColor[..count].iter().map(|n| num_to_string(*n)).collect();
    format!("{type_}({})", parts.join(","))
}

/// Calculate luminance. It will include alpha.
pub fn lum(color: &str, backgroundLum: f64) -> f64 {
    parse(color).map_or(0.0, |arr| {
        (0.299 * arr[0] + 0.587 * arr[1] + 0.114 * arr[2]) * arr[3] / 255.0
            + (1.0 - arr[3]) * backgroundLum // Blending with assumed white background.
    })
}

pub fn random() -> String {
    let byte = || round(platform::random() * 255.0);
    stringify(&[byte(), byte(), byte(), 1.0], "rgb")
}

/// Takes a color string or a gradient object. Other values do not change.
pub fn liftColor(color: &Value) -> Value {
    if let Some(color) = color.as_str() {
        return lift(color, -0.1).into();
    }
    let (Some(gradient), Some(stops)) = (color.as_object(), color.get("colorStops").as_array()) else {
        return color.clone();
    };
    let stops: Vec<Value> = stops
        .iter()
        .map(|stop| {
            let color = stop.get("color").as_str().and_then(|c| lift(c, -0.1));
            Object::from_iter([("offset", stop.get("offset").clone()), ("color", color.into())]).into()
        })
        .collect();
    let mut ret = gradient.clone();
    ret.set("colorStops", stops);
    ret.into()
}

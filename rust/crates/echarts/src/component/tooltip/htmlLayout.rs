//! Places the HTML of a tooltip.
//!
//! There is no source upstream for this file: `TooltipHTMLContent` gives the HTML and the CSS to the browser. A native host
//! has none, but the options of the apps, and those in all examples, have formatters that return HTML. So this does what a
//! browser does with the part of HTML and CSS that tooltips use: blocks with collapsing margins, floats, lines of texts and
//! inline boxes, tables, and rows of `display: flex`. `Oracle/dump-tooltip-html.js` records the places in a real browser.
//!
//! What it does not know is left out: a property, or an element like `<svg>` or `<video>`. A tag never becomes a text, and a
//! text that only looks like a tag, `<5` or `<unknown>`, stays a text.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{Str, Value};
use zrender::contain::text::{ensureFontMeasureInfo, measureWidth};
use zrender::core::platform;
use zrender::tool::color;

/// How far a text goes above and below its baseline, as a part of the font size. (Both are nearly the same for the usual
/// fonts, and a platform only measures widths.)
const ASCENT: f64 = 0.928;
const DESCENT: f64 = 0.236;
/// The middle of a small letter above the baseline
const X_MIDDLE: f64 = 0.27;

/// Deeper elements belong to the last level. No tooltip has so many, but a broken one can.
const MAX_DEPTH: usize = 32;

/// Of the top, the right, the bottom and the left side
type Sides = [f64; 4];

// ------------------------------------------------------------------ HTML

enum Node {
    Text(String),
    Element(Element),
}

struct Element {
    tag: &'static str,
    attributes: Vec<(String, String)>,
    children: Vec<Node>,
}

const BLOCKS: &[&str] = &[
    "address", "article", "aside", "blockquote", "center", "dd", "details", "div", "dl", "dt", "fieldset", "figcaption", "figure",
    "footer", "form", "h1", "h2", "h3", "h4", "h5", "h6", "header", "hr", "li", "main", "nav", "ol", "p", "pre", "section",
    "summary", "table", "ul",
];
const TABLE_PARTS: &[&str] = &["thead", "tbody", "tfoot", "tr", "td", "th", "caption"];
const INLINES: &[&str] = &[
    "a", "abbr", "b", "bdi", "bdo", "big", "br", "cite", "code", "data", "del", "dfn", "em", "font", "i", "img", "ins", "kbd",
    "label", "mark", "nobr", "output", "q", "s", "samp", "small", "span", "strike", "strong", "sub", "sup", "time", "tt", "u",
    "var", "wbr",
];
/// Without a counterpart here, also what is in them
const HIDDEN: &[&str] = &[
    "audio", "base", "button", "canvas", "colgroup", "col", "embed", "head", "iframe", "input", "link", "meta", "meter",
    "noscript", "object", "progress", "script", "select", "style", "svg", "template", "textarea", "title", "video",
];
const WRAPPERS: &[&str] = &["html", "body"];
const VOIDS: &[&str] = &["base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "wbr"];

fn knownTag(name: &str) -> Option<&'static str> {
    let name = name.to_ascii_lowercase();
    [BLOCKS, TABLE_PARTS, INLINES, HIDDEN, WRAPPERS].iter().find_map(|tags| tags.iter().find(|tag| **tag == name).copied())
}

/// A tag at the beginning of `text`, which starts with `<`
struct Tag {
    name: &'static str,
    closes: bool,
    attributes: Vec<(String, String)>,
    /// Of the source
    length: usize,
}

fn parseTag(text: &str) -> Option<Tag> {
    let inner = &text[1..];
    let closes = inner.starts_with('/');
    let start = 1 + closes as usize;
    let nameLength = text[start..].bytes().take_while(u8::is_ascii_alphanumeric).count();
    let name = knownTag(&text[start..start + nameLength])?;
    let mut rest = &text[start + nameLength..];
    if !rest.starts_with(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/') {
        return None;
    }
    let mut attributes = Vec::new();
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
        if let Some(after) = rest.strip_prefix('>') {
            return Some(Tag { name, closes, attributes, length: text.len() - after.len() });
        }
        let end = rest.find(|c: char| c.is_ascii_whitespace() || matches!(c, '=' | '>' | '/'))?;
        let attribute = rest[..end].to_ascii_lowercase();
        rest = rest[end..].trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            rest = after.trim_start();
            let end;
            if let Some(quote) = rest.chars().next().filter(|c| matches!(c, '"' | '\'')) {
                rest = &rest[1..];
                end = rest.find(quote)?;
                value = &rest[..end];
                rest = &rest[end + 1..];
            } else {
                end = rest.find(|c: char| c.is_ascii_whitespace() || c == '>')?;
                value = &rest[..end];
                rest = &rest[end..];
            }
        } else if end == 0 {
            // A sign that cannot begin an attribute
            rest = &rest[rest.chars().next()?.len_utf8()..];
            continue;
        }
        attributes.push((attribute, decodeEntities(value)));
    }
}

/// Whether there is a tag in a content, so that its line breaks and spaces are those of HTML.
fn hasTags(html: &str) -> bool {
    html.match_indices('<').any(|(at, _)| parseTag(&html[at..]).is_some() || html[at..].starts_with("<!--"))
}

fn parseHTML(html: &str) -> Vec<Node> {
    // The open elements. The first one is for the nodes at the top.
    let mut open = vec![Element { tag: "body", attributes: Vec::new(), children: Vec::new() }];
    let close = |open: &mut Vec<Element>| {
        if let Some(element) = open.pop() {
            open.last_mut().expect("the first one stays").children.push(Node::Element(element));
        }
    };
    let mut rest = html;
    let mut textStart = html;
    // The text from `textStart` until `rest`
    let addText = |open: &mut Vec<Element>, textStart: &str, rest: &str| {
        let text = &textStart[..textStart.len() - rest.len()];
        if !text.is_empty() {
            open.last_mut().expect("the first one stays").children.push(Node::Text(decodeEntities(text)));
        }
    };
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        if rest.starts_with("<!--") {
            addText(&mut open, textStart, rest);
            rest = rest[4..].find("-->").map_or("", |end| &rest[4 + end + 3..]);
            textStart = rest;
            continue;
        }
        let Some(tag) = parseTag(rest) else {
            rest = &rest[1..];
            continue;
        };
        addText(&mut open, textStart, rest);
        rest = &rest[tag.length..];
        if tag.closes {
            if tag.name == "br" {
                let element = Element { tag: "br", attributes: Vec::new(), children: Vec::new() };
                open.last_mut().expect("the first one stays").children.push(Node::Element(element));
            } else if let Some(position) = open.iter().skip(1).rposition(|element| element.tag == tag.name) {
                while open.len() > position + 1 {
                    close(&mut open);
                }
            }
        } else {
            // The end tags of these can be left out.
            let closedBy: &[&str] = match tag.name {
                "li" => &["li"],
                "dt" | "dd" => &["dt", "dd"],
                "td" | "th" => &["td", "th"],
                "tr" => &["td", "th", "tr"],
                "tbody" | "tfoot" => &["td", "th", "tr", "thead", "tbody"],
                name if BLOCKS.contains(&name) => &["p"],
                _ => &[],
            };
            while open.len() > 1 && closedBy.contains(&open[open.len() - 1].tag) {
                close(&mut open);
            }
            if HIDDEN.contains(&tag.name) && !VOIDS.contains(&tag.name) {
                let end = format!("</{}", tag.name);
                let lower = rest.to_ascii_lowercase();
                rest = lower.find(&end).and_then(|at| Some(&rest[at + rest[at..].find('>')? + 1..])).unwrap_or("");
            } else if !HIDDEN.contains(&tag.name) && !WRAPPERS.contains(&tag.name) {
                open.push(Element { tag: tag.name, attributes: tag.attributes, children: Vec::new() });
                if VOIDS.contains(&tag.name) || open.len() > MAX_DEPTH {
                    close(&mut open);
                }
            }
        }
        textStart = rest;
    }
    addText(&mut open, textStart, "");
    while open.len() > 1 {
        close(&mut open);
    }
    open.pop().expect("the first one stays").children
}

const ENTITIES: &[(&str, &str)] = &[
    ("amp", "&"), ("lt", "<"), ("gt", ">"), ("quot", "\""), ("apos", "'"), ("nbsp", "\u{a0}"), ("ensp", "\u{2002}"),
    ("emsp", "\u{2003}"), ("thinsp", "\u{2009}"), ("copy", "©"), ("reg", "®"), ("trade", "™"), ("deg", "°"), ("plusmn", "±"),
    ("times", "×"), ("divide", "÷"), ("minus", "−"), ("micro", "µ"), ("middot", "·"), ("bull", "•"), ("hellip", "…"),
    ("ndash", "–"), ("mdash", "—"), ("lsquo", "‘"), ("rsquo", "’"), ("ldquo", "“"), ("rdquo", "”"), ("laquo", "«"),
    ("raquo", "»"), ("larr", "←"), ("uarr", "↑"), ("rarr", "→"), ("darr", "↓"), ("harr", "↔"), ("le", "≤"), ("ge", "≥"),
    ("ne", "≠"), ("asymp", "≈"), ("infin", "∞"), ("sum", "∑"), ("euro", "€"), ("pound", "£"), ("yen", "¥"), ("cent", "¢"),
    ("sect", "§"), ("permil", "‰"), ("sup2", "²"), ("sup3", "³"), ("frac12", "½"), ("Delta", "Δ"), ("Omega", "Ω"),
];

fn decodeEntities(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        result.push_str(&rest[..at]);
        rest = &rest[at..];
        let decoded = rest[1..].find(';').filter(|end| *end <= 10).and_then(|end| {
            let name = &rest[1..1 + end];
            let character = |code: u32| char::from_u32(code).filter(|c| *c != '\0').map(String::from);
            let text = match name.strip_prefix('#') {
                Some(code) => match code.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok().and_then(character),
                    None => code.parse().ok().and_then(character),
                },
                None => ENTITIES.iter().find(|(entity, _)| *entity == name).map(|(_, text)| text.to_string()),
            };
            text.map(|text| (text, end + 2))
        });
        match decoded {
            Some((text, length)) => {
                result.push_str(&text);
                rest = &rest[length..];
            }
            None => {
                result.push('&');
                rest = &rest[1..];
            }
        }
    }
    result.push_str(rest);
    result
}

// ------------------------------------------------------------------ CSS

#[derive(Clone, Copy, PartialEq)]
enum LineHeight {
    Normal,
    Factor(f64),
    Px(f64),
}

#[derive(Clone, Copy, PartialEq)]
enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, PartialEq)]
pub struct Shadow {
    pub offsetX: f64,
    pub offsetY: f64,
    pub blur: f64,
    pub color: Str,
}

/// A link of an `<a>`: its `href` and its `target`
#[derive(PartialEq)]
pub struct Link {
    pub href: String,
    pub target: String,
}

/// What an element gets from its parent
#[derive(Clone, PartialEq)]
pub struct TextStyle {
    pub color: Str,
    fontStyle: Str,
    fontWeight: Str,
    pub fontSize: f64,
    fontFamily: Str,
    lineHeight: LineHeight,
    textAlign: TextAlign,
    pub shadow: Option<Shadow>,
    /// Several spaces are one, as in all HTML that does not say something else.
    collapses: bool,
    /// A line break of the source is one of the text.
    keepsBreaks: bool,
    wraps: bool,
    breaksWords: bool,
    breaksAll: bool,
    pub underline: bool,
    pub lineThrough: bool,
    /// How far the baseline is above the one of the line, for `<sup>` and `<sub>`
    raise: f64,
    bullets: bool,
    pub link: Option<Rc<Link>>,
}

impl TextStyle {
    fn new() -> TextStyle {
        TextStyle {
            color: "#000".into(),
            fontStyle: Str::default(),
            fontWeight: Str::default(),
            fontSize: 16.0,
            fontFamily: "sans-serif".into(),
            lineHeight: LineHeight::Normal,
            textAlign: TextAlign::Left,
            shadow: None,
            collapses: true,
            keepsBreaks: false,
            wraps: true,
            breaksWords: false,
            breaksAll: false,
            underline: false,
            lineThrough: false,
            raise: 0.0,
            bullets: true,
            link: None,
        }
    }

    pub fn font(&self) -> Str {
        let font = format!("{} {} {}px {}", self.fontStyle, self.fontWeight, jsvalue::num_to_string(self.fontSize), self.fontFamily);
        Str::new(font.trim())
    }

    /// How far the text goes above and below its baseline. A browser has whole pixels here.
    fn ascentAndDescent(&self) -> [f64; 2] {
        [(ASCENT * self.fontSize).round(), (DESCENT * self.fontSize).round()]
    }

    /// The middle of the text above the baseline of the line
    fn middle(&self) -> f64 {
        let [ascent, descent] = self.ascentAndDescent();
        self.raise + (ascent - descent) / 2.0
    }

    /// How far a line with this text goes above and below its baseline
    fn extent(&self) -> [f64; 2] {
        let [ascent, descent] = self.ascentAndDescent();
        let height = match self.lineHeight {
            LineHeight::Normal => ascent + descent,
            LineHeight::Factor(factor) => factor * self.fontSize,
            LineHeight::Px(height) => height,
        };
        let above = ascent + ((height - ascent - descent) / 2.0).floor();
        [above + self.raise, height - above - self.raise]
    }

    fn measure(&self, text: &str) -> f64 {
        // A browser has whole 64ths of a pixel, and no text gets less space than it needs.
        (measureWidth(&ensureFontMeasureInfo(&self.font()), text) * 64.0).ceil() / 64.0
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Display {
    None,
    Inline,
    InlineBlock,
    Block,
    Table,
    Flex,
}

#[derive(Clone, Copy, PartialEq)]
enum Length {
    Auto,
    Px(f64),
    /// From 0 to 1
    Part(f64),
}

impl Length {
    fn of(self, base: f64) -> Option<f64> {
        match self {
            Length::Px(px) => Some(px),
            Length::Part(part) if base.is_finite() => Some(part * base),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum VerticalAlign {
    Baseline,
    Middle,
    Top,
    Bottom,
}

#[derive(Clone, Copy, PartialEq)]
enum Justify {
    Start,
    Center,
    End,
    Between,
    Around,
}

#[derive(Clone)]
struct BoxStyle {
    display: Display,
    isInlineLevel: bool,
    floatsRight: Option<bool>,
    clears: bool,
    verticalAlign: VerticalAlign,
    margin: Sides,
    /// `margin-left: auto`, which is for the items of a flex box here
    autoMarginLeft: bool,
    padding: Sides,
    borderWidth: Sides,
    borderVisible: [bool; 4],
    borderColor: [Option<Str>; 4],
    radius: Sides,
    background: Option<Str>,
    shadow: Option<Shadow>,
    opacity: f64,
    width: Length,
    height: Length,
    minWidth: Length,
    maxWidth: Length,
    borderBox: bool,
    // Of a flex box and of its items
    isColumn: bool,
    justify: Justify,
    /// `None` is `stretch`.
    alignItems: Option<VerticalAlign>,
    gap: f64,
    grow: f64,
    // Of a table
    borderSpacing: f64,
}

impl BoxStyle {
    fn new(display: Display) -> BoxStyle {
        BoxStyle {
            display,
            isInlineLevel: matches!(display, Display::Inline | Display::InlineBlock),
            floatsRight: None,
            clears: false,
            verticalAlign: VerticalAlign::Baseline,
            margin: [0.0; 4],
            autoMarginLeft: false,
            padding: [0.0; 4],
            borderWidth: [3.0; 4],
            borderVisible: [false; 4],
            borderColor: Default::default(),
            radius: [0.0; 4],
            background: None,
            shadow: None,
            opacity: 1.0,
            width: Length::Auto,
            height: Length::Auto,
            minWidth: Length::Auto,
            maxWidth: Length::Auto,
            borderBox: false,
            isColumn: false,
            justify: Justify::Start,
            alignItems: None,
            gap: 0.0,
            grow: 0.0,
            borderSpacing: 2.0,
        }
    }

    fn border(&self) -> Sides {
        std::array::from_fn(|side| if self.borderVisible[side] { self.borderWidth[side] } else { 0.0 })
    }

    /// The padding and the border
    fn insets(&self) -> Sides {
        let border = self.border();
        std::array::from_fn(|side| self.padding[side] + border[side])
    }

    /// Of the left and the right one
    fn sides(&self) -> f64 {
        let insets = self.insets();
        insets[1] + insets[3]
    }

    fn isPainted(&self) -> bool {
        self.background.is_some() || self.border() != [0.0; 4]
    }
}

/// The parts of a value, without splitting `rgba(0, 0, 0)`
fn splitOutside(value: &str, isSeparator: impl Fn(char) -> bool) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut quote, mut start) = (0, None, 0);
    for (at, c) in value.char_indices() {
        match c {
            '"' | '\'' if quote == Some(c) => quote = None,
            '"' | '\'' if quote.is_none() => quote = Some(c),
            _ if quote.is_some() => {}
            '(' => depth += 1,
            ')' => depth -= 1,
            _ if depth <= 0 && isSeparator(c) => {
                parts.push(value[start..at].trim());
                start = at + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(value[start..].trim());
    parts.retain(|part| !part.is_empty());
    parts
}

fn words(value: &str) -> Vec<&str> {
    splitOutside(value, char::is_whitespace)
}

/// `[name, value]` in lower case, except for the case of the value
fn parseDeclarations(cssText: &str) -> Vec<(String, &str)> {
    let declaration = |declaration: &'_ str| -> Option<(String, usize)> {
        let colon = declaration.find(':')?;
        Some((declaration[..colon].trim().to_ascii_lowercase(), colon + 1))
    };
    splitOutside(cssText, |c| c == ';')
        .into_iter()
        .filter_map(|text| {
            let (name, start) = declaration(text)?;
            let value = text[start..].trim();
            let value = value.strip_suffix("!important").unwrap_or(value).trim();
            (!value.is_empty()).then_some((name, value))
        })
        .collect()
}

fn parseLength(value: &str, fontSize: f64) -> Option<Length> {
    if value.eq_ignore_ascii_case("auto") {
        return Some(Length::Auto);
    }
    let number = color::parseFloat(value);
    if !number.is_finite() {
        return None;
    }
    let unit = value.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | '-' | '+'));
    let factor = match &*unit.to_ascii_lowercase() {
        "px" | "" => 1.0,
        "em" => fontSize,
        "rem" => 16.0,
        "pt" => 4.0 / 3.0,
        "%" => return Some(Length::Part(number / 100.0)),
        _ => return None,
    };
    Some(Length::Px(number * factor))
}

fn parsePx(value: &str, fontSize: f64) -> Option<f64> {
    match parseLength(value, fontSize)? {
        Length::Px(px) => Some(px),
        _ => None,
    }
}

fn parseColor(value: &str) -> Option<Str> {
    color::parse(value).map(|_| Str::new(value))
}

/// One to four values, as for `margin`
fn parseSides(value: &str, parse: impl Fn(&str) -> Option<f64>) -> Option<Sides> {
    let values = words(value).into_iter().map(parse).collect::<Option<Vec<f64>>>()?;
    let top = *values.first()?;
    let right = values.get(1).copied().unwrap_or(top);
    let bottom = values.get(2).copied().unwrap_or(top);
    Some([top, right, bottom, values.get(3).copied().unwrap_or(right)])
}

fn parseShadow(value: &str) -> Option<Shadow> {
    let value = splitOutside(value, |c| c == ',').into_iter().next()?;
    let (lengths, colors): (Vec<&str>, Vec<&str>) = words(value).into_iter().partition(|part| parsePx(part, 0.0).is_some());
    let length = |at: usize| lengths.get(at).and_then(|value| parsePx(value, 0.0)).unwrap_or(0.0);
    let color = parseColor(&colors.join(" ")).unwrap_or_else(|| "#000".into());
    (lengths.len() >= 2).then(|| Shadow { offsetX: length(0), offsetY: length(1), blur: length(2), color })
}

const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

/// The styles of an element: what it has itself, and what its content gets
struct Styles {
    text: TextStyle,
    own: BoxStyle,
}

impl Styles {
    fn applyAll(&mut self, cssText: &str) {
        let declarations = parseDeclarations(cssText);
        // The other ones can have the unit `em`.
        for isFont in [true, false] {
            for (name, value) in &declarations {
                if matches!(&**name, "font" | "font-size") == isFont {
                    self.apply(name, value);
                }
            }
        }
    }

    fn applyFontSize(&mut self, value: &str) -> Option<()> {
        let parentSize = self.text.fontSize;
        self.text.fontSize = match &*value.to_ascii_lowercase() {
            "smaller" | "small" => parentSize / 1.2,
            "larger" | "large" => parentSize * 1.2,
            _ => match parseLength(value, parentSize)? {
                Length::Px(size) => size.max(0.0),
                Length::Part(part) => part * parentSize,
                Length::Auto => return None,
            },
        };
        Some(())
    }

    fn applyBorder(&mut self, sides: std::ops::Range<usize>, value: &str) {
        for side in sides {
            self.own.borderVisible[side] = false;
            self.own.borderWidth[side] = 3.0;
            self.own.borderColor[side] = None;
            for part in words(value) {
                self.applyBorderPart(side, part);
            }
        }
    }

    fn applyBorderPart(&mut self, side: usize, part: &str) {
        match &*part.to_ascii_lowercase() {
            "none" | "hidden" => self.own.borderVisible[side] = false,
            // (All of them are painted as solid lines.)
            "solid" | "dashed" | "dotted" | "double" | "groove" | "ridge" | "inset" | "outset" => {
                self.own.borderVisible[side] = true;
            }
            "thin" => self.own.borderWidth[side] = 1.0,
            "medium" => self.own.borderWidth[side] = 3.0,
            _ => {
                if let Some(width) = parsePx(part, self.text.fontSize) {
                    self.own.borderWidth[side] = width.max(0.0);
                } else if let Some(color) = parseColor(part) {
                    self.own.borderColor[side] = Some(color);
                }
            }
        }
    }

    /// Returns `None` for a value that has no meaning here, which changes nothing.
    fn apply(&mut self, name: &str, value: &str) -> Option<()> {
        let fontSize = self.text.fontSize;
        let px = |value: &str| parsePx(value, fontSize);
        let lower = value.to_ascii_lowercase();
        if let Some((property, side)) = name.split_once('-').and_then(|(property, rest)| {
            let (side, detail) = rest.split_once('-').unwrap_or((rest, ""));
            Some(((property, detail), SIDES.iter().position(|name| *name == side)?))
        }) {
            match property {
                ("margin", "") => {
                    self.own.margin[side] = if lower == "auto" { 0.0 } else { px(value)? };
                    if side == 3 {
                        self.own.autoMarginLeft = lower == "auto";
                    }
                }
                ("padding", "") => self.own.padding[side] = px(value)?.max(0.0),
                ("border", "") => self.applyBorder(side..side + 1, value),
                ("border", "width" | "style" | "color") => self.applyBorderPart(side, value),
                _ => return None,
            }
            return Some(());
        }
        match name {
            "color" => self.text.color = parseColor(value)?,
            "font-size" => self.applyFontSize(value)?,
            "font-weight" => self.text.fontWeight = Str::new(&lower),
            "font-style" => self.text.fontStyle = Str::new(&lower),
            "font-family" => self.text.fontFamily = Str::new(value),
            "font" => {
                // `italic bold 12px/20px Arial`
                let parts = words(value);
                let size = parts.iter().position(|part| {
                    part.starts_with(|c: char| c.is_ascii_digit() || c == '.') && !part.bytes().all(|c| c.is_ascii_digit())
                })?;
                self.text.fontStyle = Str::default();
                self.text.fontWeight = Str::default();
                for part in &parts[..size] {
                    match *part {
                        "italic" | "oblique" => self.text.fontStyle = Str::new(part),
                        "normal" => {}
                        _ => self.text.fontWeight = Str::new(part),
                    }
                }
                let (fontSize, lineHeight) = parts[size].split_once('/').unwrap_or((parts[size], ""));
                self.applyFontSize(fontSize);
                self.apply("line-height", lineHeight);
                self.text.fontFamily = Str::from(parts[size + 1..].join(" "));
            }
            "line-height" => {
                self.text.lineHeight = match lower.parse::<f64>() {
                    Ok(factor) => LineHeight::Factor(factor),
                    Err(_) if lower == "normal" => LineHeight::Normal,
                    Err(_) => LineHeight::Px(parseLength(value, fontSize)?.of(fontSize)?),
                };
            }
            "text-align" => {
                self.text.textAlign = match &*lower {
                    "center" => TextAlign::Center,
                    "right" | "end" => TextAlign::Right,
                    _ => TextAlign::Left,
                };
            }
            "text-decoration" | "text-decoration-line" => {
                self.text.underline = lower.contains("underline");
                self.text.lineThrough = lower.contains("line-through");
            }
            "text-shadow" => self.text.shadow = parseShadow(value),
            "white-space" => {
                self.text.wraps = !matches!(&*lower, "nowrap" | "pre");
                self.text.collapses = !matches!(&*lower, "pre" | "pre-wrap" | "break-spaces");
                self.text.keepsBreaks = !matches!(&*lower, "nowrap" | "normal");
            }
            "word-break" => {
                self.text.breaksAll = lower == "break-all";
                self.text.breaksWords |= lower == "break-word";
            }
            "word-wrap" | "overflow-wrap" => self.text.breaksWords = lower != "normal",
            "list-style" | "list-style-type" => self.text.bullets = !lower.contains("none"),
            "display" => {
                self.own.isInlineLevel = lower.starts_with("inline");
                self.own.display = match &*lower {
                    "none" => Display::None,
                    "inline" => Display::Inline,
                    "inline-block" => Display::InlineBlock,
                    "flex" | "inline-flex" => Display::Flex,
                    "table" | "inline-table" => Display::Table,
                    _ => Display::Block,
                };
            }
            "float" => {
                self.own.floatsRight = match &*lower {
                    "left" => Some(false),
                    "right" => Some(true),
                    _ => None,
                };
            }
            // (A tooltip that clears only one side is not worth the code.)
            "clear" => self.own.clears = lower != "none",
            "vertical-align" => match &*lower {
                "middle" => self.own.verticalAlign = VerticalAlign::Middle,
                "top" | "text-top" => self.own.verticalAlign = VerticalAlign::Top,
                "bottom" | "text-bottom" => self.own.verticalAlign = VerticalAlign::Bottom,
                "sub" => self.text.raise -= fontSize / 5.0 + 1.0,
                "super" => self.text.raise += fontSize / 3.0 + 1.0,
                _ => self.own.verticalAlign = VerticalAlign::Baseline,
            },
            "margin" => {
                self.own.margin = parseSides(value, |value| if value == "auto" { Some(0.0) } else { px(value) })?;
                let values = words(value);
                self.own.autoMarginLeft = values.get(3).or(values.get(1)).or(values.first()) == Some(&"auto");
            }
            "padding" => self.own.padding = parseSides(value, |value| px(value).map(|padding| padding.max(0.0)))?,
            "border" => self.applyBorder(0..4, value),
            "border-width" => self.own.borderWidth = parseSides(value, px)?,
            "border-style" => (0..4).for_each(|side| self.applyBorderPart(side, words(value)[0])),
            "border-color" => self.own.borderColor = std::array::from_fn(|_| parseColor(value)),
            "border-radius" => {
                self.own.radius = parseSides(value.split('/').next()?, |value| {
                    // (Half of the size is a circle, which is what a part is used for.)
                    parseLength(value, fontSize).map(|length| length.of(1e4).unwrap_or(0.0))
                })?;
            }
            "background" | "background-color" => {
                let found = parseColor(value).or_else(|| words(value).into_iter().find_map(parseColor));
                self.own.background = found.filter(|found| &**found != "transparent");
            }
            "box-shadow" => self.own.shadow = parseShadow(value),
            "opacity" => self.own.opacity = lower.parse::<f64>().ok()?.clamp(0.0, 1.0),
            "width" => self.own.width = parseLength(value, fontSize)?,
            "height" => self.own.height = parseLength(value, fontSize)?,
            "min-width" => self.own.minWidth = parseLength(value, fontSize)?,
            "max-width" => self.own.maxWidth = if lower == "none" { Length::Auto } else { parseLength(value, fontSize)? },
            "box-sizing" => self.own.borderBox = lower == "border-box",
            "flex-direction" | "flex-flow" => self.own.isColumn = lower.starts_with("column"),
            "justify-content" => {
                self.own.justify = match &*lower {
                    "center" => Justify::Center,
                    "flex-end" | "end" | "right" => Justify::End,
                    "space-between" => Justify::Between,
                    "space-around" | "space-evenly" => Justify::Around,
                    _ => Justify::Start,
                };
            }
            "align-items" => {
                self.own.alignItems = match &*lower {
                    "center" => Some(VerticalAlign::Middle),
                    "flex-start" | "start" | "baseline" => Some(VerticalAlign::Top),
                    "flex-end" | "end" => Some(VerticalAlign::Bottom),
                    _ => None,
                };
            }
            "gap" | "column-gap" => self.own.gap = px(words(value).last()?)?,
            "flex" | "flex-grow" => self.own.grow = lower.split(' ').next()?.parse().unwrap_or((lower == "auto") as u8 as f64),
            "border-spacing" => self.own.borderSpacing = px(words(value).first()?)?,
            "border-collapse" => {
                if lower == "collapse" {
                    self.own.borderSpacing = 0.0;
                }
            }
            _ => return None,
        }
        Some(())
    }

    /// What the browser and the attributes say, and then the `style`
    fn of(element: &Element, parent: &TextStyle) -> Styles {
        let tag = element.tag;
        let display = match tag {
            "table" => Display::Table,
            "img" => Display::InlineBlock,
            _ if BLOCKS.contains(&tag) || TABLE_PARTS.contains(&tag) => Display::Block,
            _ => Display::Inline,
        };
        let mut styles = Styles { text: parent.clone(), own: BoxStyle::new(display) };
        let defaults = match tag {
            "b" | "strong" | "dt" => "font-weight:bold",
            "th" => "font-weight:bold;text-align:center;padding:1px;vertical-align:middle",
            "td" => "padding:1px;vertical-align:middle",
            "i" | "em" | "cite" | "dfn" | "var" | "address" => "font-style:italic",
            "u" | "ins" => "text-decoration:underline",
            "s" | "strike" | "del" => "text-decoration:line-through",
            "small" => "font-size:smaller",
            "big" => "font-size:larger",
            "sub" => "font-size:smaller;vertical-align:sub",
            "sup" => "font-size:smaller;vertical-align:super",
            "code" | "kbd" | "samp" | "tt" => "font-family:monospace",
            "pre" => "font-family:monospace;white-space:pre;margin:1em 0",
            "mark" => "background:#ff0;color:#000",
            "h1" => "font-size:2em;font-weight:bold;margin:.67em 0",
            "h2" => "font-size:1.5em;font-weight:bold;margin:.83em 0",
            "h3" => "font-size:1.17em;font-weight:bold;margin:1em 0",
            "h4" => "font-weight:bold;margin:1.33em 0",
            "h5" => "font-size:.83em;font-weight:bold;margin:1.67em 0",
            "h6" => "font-size:.67em;font-weight:bold;margin:2.33em 0",
            "p" | "dl" => "margin:1em 0",
            "ul" | "ol" => "margin:1em 0;padding-left:40px",
            "dd" => "margin-left:40px",
            "blockquote" | "figure" => "margin:1em 40px",
            "center" | "caption" => "text-align:center",
            "hr" => "margin:.5em 0;border:1px solid #808080",
            _ => "",
        };
        styles.applyAll(defaults);
        let mut cssText = "";
        for (name, value) in &element.attributes {
            match &**name {
                "style" => cssText = value,
                "width" | "height" if matches!(tag, "img" | "table" | "td" | "th" | "hr") => {
                    styles.apply(name, value);
                }
                "align" => {
                    styles.apply("text-align", value);
                }
                "bgcolor" => {
                    styles.apply("background-color", value);
                }
                "cellspacing" => {
                    styles.apply("border-spacing", value);
                }
                "color" if tag == "font" => {
                    styles.apply(name, value);
                }
                "face" if tag == "font" => {
                    styles.apply("font-family", value);
                }
                "size" if tag == "font" => {
                    // From 1 to 7, or relative to 3
                    let size = value.trim().parse::<f64>().unwrap_or(3.0);
                    let size = if value.trim().starts_with(['+', '-']) { 3.0 + size } else { size };
                    styles.text.fontSize = [10.0, 13.0, 16.0, 18.0, 24.0, 32.0, 48.0][size.clamp(1.0, 7.0) as usize - 1];
                }
                "hidden" => styles.own.display = Display::None,
                "href" if tag == "a" => {
                    let target = element.attribute("target").unwrap_or("_self").to_string();
                    styles.text.link = Some(Rc::new(Link { href: value.clone(), target }));
                    styles.applyAll("color:#0000ee;text-decoration:underline");
                }
                _ => {}
            }
        }
        styles.applyAll(cssText);
        styles
    }
}

impl Element {
    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|(attribute, _)| attribute == name).map(|(_, value)| &**value)
    }
}

// ------------------------------------------------------------------ Layout

/// Something to paint
#[derive(Clone)]
pub enum Part {
    Rect { rect: [f64; 4], radius: Sides, color: Str },
    /// `rect` is the outer side of the border, which has the same width everywhere.
    Border { rect: [f64; 4], radius: Sides, color: Str, width: f64 },
    /// `y` is the middle of the text.
    Text { x: f64, y: f64, width: f64, text: String, style: Rc<TextStyle> },
    Image { rect: [f64; 4], src: String },
}

impl Part {
    fn moveBy(mut self, dx: f64, dy: f64) -> Part {
        match &mut self {
            Part::Rect { rect, .. } | Part::Border { rect, .. } | Part::Image { rect, .. } => {
                rect[0] += dx;
                rect[1] += dy;
            }
            Part::Text { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
        }
        self
    }
}

/// A placed content. The parts are relative to its left upper corner.
#[derive(Clone, Default)]
struct Placed {
    width: f64,
    height: f64,
    /// Of the last line, from the top. `None` without a line.
    baseline: Option<f64>,
    parts: Vec<Part>,
}

/// The place of the tooltip, and what is in it
pub struct Layout {
    pub width: f64,
    pub height: f64,
    pub borderWidth: f64,
    pub borderColor: Option<Str>,
    pub radius: f64,
    pub background: Option<Str>,
    pub shadow: Option<Shadow>,
    pub opacity: f64,
    /// Without the background and the border of the tooltip itself
    pub parts: Vec<Part>,
}

/// @param cssText The style of the element of the tooltip
/// @param html Its content
/// @param containerWidth The width of the chart, which a tooltip never exceeds
/// @param rich Styles for `{name|text}`, as in all other rich texts, see `TooltipHTMLContent`
pub fn layoutHTML(cssText: &str, html: &str, containerWidth: f64, rich: &Value) -> Layout {
    let mut styles = Styles { text: TextStyle::new(), own: BoxStyle::new(Display::Block) };
    styles.applyAll(cssText);
    if !hasTags(html) && !html.trim().is_empty() {
        // An app that knows nothing of HTML has written a text with line breaks. (A browser makes spaces of them.)
        styles.text.collapses = false;
        styles.text.keepsBreaks = true;
    }
    let nodes = parseHTML(html);
    let own = &styles.own;
    let layouter = Layouter { rich, measured: &Measured::default() };
    let placed = layouter.placeUnpainted(&nodes, &Rc::new(styles.text), own, containerWidth, None);
    Layout {
        // `offsetWidth` and `offsetHeight`
        width: placed.width.round(),
        height: placed.height.round(),
        borderWidth: own.border()[0],
        borderColor: own.borderColor[0].clone(),
        radius: own.radius[0],
        background: own.background.clone(),
        shadow: own.shadow.clone(),
        opacity: own.opacity,
        parts: placed.parts,
    }
}

/// Widths that only measure a content: without any line break of its own, and with all that are possible
const WIDEST: f64 = f64::INFINITY;
const NARROWEST: f64 = f64::NEG_INFINITY;

/// What still counts as the same place
const TOLERANCE: f64 = 0.02;

struct FlexItem<'a> {
    nodes: &'a [Node],
    text: Rc<TextStyle>,
    own: BoxStyle,
    /// Without the margins
    width: f64,
}

#[derive(Clone, Copy)]
struct Layouter<'a> {
    rich: &'a Value,
    /// Without it, every level of boxes that are as wide as their content would double the work.
    measured: &'a Measured,
}

/// The sizes of contents for `WIDEST` and `NARROWEST`, by the nodes. (A single node can also be an item of a row.)
type Measured = RefCell<HashMap<(*const Node, usize, bool, bool), Placed>>;

impl Layouter<'_> {
    /// How wide the content of the box is.
    ///
    /// @param containerWidth What there is for the box with its margins, or `WIDEST` or `NARROWEST`
    /// @param stretched The width that the box has to have
    fn contentWidth(
        &self, nodes: &[Node], text: &Rc<TextStyle>, own: &BoxStyle, containerWidth: f64, stretched: Option<f64>,
    ) -> f64 {
        let sides = own.sides();
        let content = |length: Length| own.contentWidth(length, containerWidth);
        let width = stretched.map(|width| width - sides).or_else(|| content(own.width)).unwrap_or_else(|| {
            let available = containerWidth - own.margin[1] - own.margin[3] - sides;
            let measure = |width| self.placeContent(nodes, text, own, width).width;
            if available == NARROWEST {
                return measure(NARROWEST);
            }
            let widest = measure(WIDEST);
            // What has no line break goes on outside of the container.
            if widest <= available { widest } else { measure(NARROWEST).max(available) }
        });
        let width = content(own.maxWidth).map_or(width, |max| width.min(max));
        content(own.minWidth).map_or(width, |min| width.max(min)).max(0.0)
    }

    /// The box of `nodes` with its padding and its border, but without its margins. See `contentWidth`.
    fn placeUnpainted(
        &self, nodes: &[Node], text: &Rc<TextStyle>, own: &BoxStyle, containerWidth: f64, stretched: Option<f64>,
    ) -> Placed {
        let [top, _, bottom, left] = own.insets();
        let width = self.contentWidth(nodes, text, own, containerWidth, stretched);
        let placed = self.placeContent(nodes, text, own, width);
        let height = match own.height {
            Length::Px(height) if own.borderBox => (height - top - bottom).max(0.0),
            Length::Px(height) => height,
            _ => placed.height,
        };
        Placed {
            width: width + own.sides(),
            height: height + top + bottom,
            baseline: placed.baseline.map(|baseline| baseline + top),
            parts: placed.parts.into_iter().map(|part| part.moveBy(left, top)).collect(),
        }
    }

    /// The same with its background and its border. The height is that of a row if it is higher.
    fn placeBox(
        &self, nodes: &[Node], text: &Rc<TextStyle>, own: &BoxStyle, containerWidth: f64, stretched: Option<f64>,
    ) -> Placed {
        let mut placed = self.placeUnpainted(nodes, text, own, containerWidth, stretched);
        let mut parts = paintBox(own, text, [0.0, 0.0, placed.width, placed.height]);
        parts.append(&mut placed.parts);
        Placed { parts, ..placed }
    }

    fn placeContent(&self, nodes: &[Node], text: &Rc<TextStyle>, own: &BoxStyle, width: f64) -> Placed {
        if width.is_finite() || nodes.is_empty() {
            return self.placeContentNow(nodes, text, own, width);
        }
        let key = (nodes.as_ptr(), nodes.len(), own.display == Display::Flex, width == WIDEST);
        if let Some(known) = self.measured.borrow().get(&key) {
            return known.clone();
        }
        let placed = Placed { parts: Vec::new(), ..self.placeContentNow(nodes, text, own, width) };
        self.measured.borrow_mut().insert(key, placed.clone());
        placed
    }

    fn placeContentNow(&self, nodes: &[Node], text: &Rc<TextStyle>, own: &BoxStyle, width: f64) -> Placed {
        match own.display {
            Display::Table => self.placeTable(nodes, text, own, width),
            Display::Flex if !own.isColumn => self.placeFlex(nodes, text, own, width),
            _ => {
                let mut flow = Flow::new(*self, text, width);
                flow.nodes(nodes, text);
                flow.finish()
            }
        }
    }

    fn placeTable(&self, nodes: &[Node], text: &Rc<TextStyle>, own: &BoxStyle, width: f64) -> Placed {
        struct Cell<'a> {
            nodes: &'a [Node],
            text: Rc<TextStyle>,
            own: BoxStyle,
            columns: std::ops::Range<usize>,
        }
        fn collect<'a>(nodes: &'a [Node], text: &TextStyle, rows: &mut Vec<Vec<Cell<'a>>>) {
            for node in nodes {
                let Node::Element(element) = node else { continue };
                let Styles { text, own } = Styles::of(element, text);
                match element.tag {
                    _ if own.display == Display::None => {}
                    "td" | "th" | "caption" => {
                        if rows.is_empty() || element.tag == "caption" {
                            rows.push(Vec::new());
                        }
                        let row = rows.last_mut().expect("there is one");
                        let column = row.last().map_or(0, |cell| cell.columns.end);
                        let span = element.attribute("colspan").and_then(|span| span.parse().ok()).unwrap_or(1);
                        let columns = column..column + usize::clamp(span, 1, 100);
                        row.push(Cell { nodes: &element.children, text: Rc::new(text), own, columns });
                    }
                    _ => {
                        if element.tag == "tr" {
                            rows.push(Vec::new());
                        }
                        collect(&element.children, &text, rows);
                    }
                }
            }
        }
        let mut rows = Vec::new();
        collect(nodes, text, &mut rows);
        rows.retain(|row| !row.is_empty());
        let columnCount = rows.iter().flatten().map(|cell| cell.columns.end).max().unwrap_or(0);
        let spacing = own.borderSpacing;
        // The width of a cell of several columns has the spaces between them.
        let across = |columns: &[f64]| columns.iter().sum::<f64>() + spacing * (columns.len() - 1) as f64;
        let measure = |width: f64| {
            let mut columns = vec![0.0_f64; columnCount];
            // Those of several columns at the end, when it is known what the columns have already
            for isSpan in [false, true] {
                for cell in rows.iter().flatten().filter(|cell| (cell.columns.len() > 1) == isSpan) {
                    let needed = self.contentWidth(cell.nodes, &cell.text, &cell.own, width, None) + cell.own.sides();
                    let columns = &mut columns[cell.columns.clone()];
                    let missing = needed - across(columns);
                    if missing > 0.0 {
                        columns[cell.columns.len() - 1] += missing;
                    }
                }
            }
            columns
        };
        let mut columns = measure(if width == NARROWEST { NARROWEST } else { WIDEST });
        let needed: f64 = columns.iter().sum();
        let gaps = spacing * (columnCount + 1) as f64;
        let free = width - gaps - needed;
        if width.is_finite() && needed > 0.0 {
            if free >= 0.0 {
                // It belongs to the columns in the proportion of their contents.
                columns.iter_mut().for_each(|column| *column *= 1.0 + free / needed);
            } else {
                let narrowest = measure(NARROWEST);
                let most = needed - narrowest.iter().sum::<f64>();
                let part = if most > 0.0 { (-free / most).min(1.0) } else { 0.0 };
                columns.iter_mut().zip(narrowest).for_each(|(column, least)| *column -= (*column - least) * part);
            }
        }
        let mut result = Placed { width: columns.iter().sum::<f64>() + gaps, height: spacing, ..Default::default() };
        for row in &rows {
            let width = |cell: &Cell| Some(across(&columns[cell.columns.clone()]));
            let place = |cell: &Cell| self.placeUnpainted(cell.nodes, &cell.text, &cell.own, WIDEST, width(cell));
            let cells: Vec<Placed> = row.iter().map(place).collect();
            let height = cells.iter().map(|cell| cell.height).fold(0.0, f64::max);
            for (cell, placed) in row.iter().zip(cells) {
                let x = columns[..cell.columns.start].iter().sum::<f64>() + spacing * (cell.columns.start + 1) as f64;
                result.addStretched(&cell.own, &cell.text, placed, [x, result.height], height, Some(cell.own.verticalAlign));
            }
            result.height += height + spacing;
        }
        result
    }

    /// Every item gets the same part of its width, but none less than its content needs.
    fn shrink(&self, items: &mut [FlexItem], width: f64) {
        let narrowest = |item: &FlexItem| {
            let own = BoxStyle { width: Length::Auto, ..item.own.clone() };
            (self.contentWidth(item.nodes, &item.text, &own, NARROWEST, None) + own.sides()).min(item.width)
        };
        let least: Vec<f64> = items.iter().map(narrowest).collect();
        let mut isFixed = vec![false; items.len()];
        loop {
            let sum = |fixed: bool| items.iter().zip(&isFixed).filter(|(_, own)| **own == fixed).map(|(item, _)| item.width).sum::<f64>();
            let part = ((width - sum(true)) / sum(false)).clamp(0.0, 1.0);
            let tooNarrow = |i: &usize| !isFixed[*i] && items[*i].width * part < least[*i];
            let found: Vec<usize> = (0..items.len()).filter(tooNarrow).collect();
            if found.is_empty() {
                items.iter_mut().zip(isFixed).filter(|(_, isFixed)| !isFixed).for_each(|(item, _)| item.width *= part);
                return;
            }
            for i in found {
                items[i].width = least[i];
                isFixed[i] = true;
            }
        }
    }

    /// A row of `display: flex`
    fn placeFlex(&self, nodes: &[Node], text: &Rc<TextStyle>, own: &BoxStyle, width: f64) -> Placed {
        let mut items: Vec<FlexItem> = Vec::new();
        for node in nodes {
            let (nodes, text, own) = match node {
                Node::Text(content) if content.trim().is_empty() => continue,
                Node::Text(_) => (std::slice::from_ref(node), text.clone(), BoxStyle::new(Display::Block)),
                Node::Element(element) => {
                    let Styles { text, own } = Styles::of(element, text);
                    if own.display == Display::None {
                        continue;
                    }
                    (&*element.children, Rc::new(text), own)
                }
            };
            let container = if width == NARROWEST { NARROWEST } else { WIDEST };
            let width = self.contentWidth(nodes, &text, &own, container, None) + own.sides();
            items.push(FlexItem { nodes, text, own, width });
        }
        let gaps = own.gap * items.len().saturating_sub(1) as f64;
        let margins: f64 = items.iter().map(|item| item.own.margin[1] + item.own.margin[3]).sum();
        let needed = items.iter().map(|item| item.width).sum::<f64>() + margins + gaps;
        let mut free = if width.is_finite() { width - needed } else { 0.0 };
        let growing: f64 = items.iter().map(|item| item.own.grow).sum();
        if free < 0.0 {
            self.shrink(&mut items, width - margins - gaps);
        } else if growing > 0.0 {
            items.iter_mut().for_each(|item| item.width += free * item.own.grow / growing);
        }
        if free < 0.0 || growing > 0.0 {
            free = 0.0;
        }
        let count = items.len() as f64;
        let mut x = 0.0;
        let mut between = own.gap;
        if let Some(pushed) = items.iter_mut().find(|item| item.own.autoMarginLeft) {
            pushed.own.margin[3] += free;
        } else {
            match own.justify {
                Justify::Start => {}
                Justify::Center => x = free / 2.0,
                Justify::End => x = free,
                Justify::Between if count > 1.0 => between += free / (count - 1.0),
                Justify::Between => {}
                Justify::Around => {
                    x = free / count / 2.0;
                    between += free / count;
                }
            }
        }
        let place = |item: &FlexItem| self.placeUnpainted(item.nodes, &item.text, &item.own, WIDEST, Some(item.width));
        let placed: Vec<Placed> = items.iter().map(place).collect();
        let heights = items.iter().zip(&placed).map(|(item, placed)| placed.height + item.own.margin[0] + item.own.margin[2]);
        let height = heights.fold(0.0, f64::max);
        let baseline = placed.first().and_then(|placed| placed.baseline);
        let mut result = Placed { width: if width.is_finite() { width } else { needed }, height, baseline, parts: Vec::new() };
        for (item, placed) in items.iter().zip(placed) {
            let [top, right, bottom, left] = item.own.margin;
            x += left;
            let width = placed.width;
            result.addStretched(&item.own, &item.text, placed, [x, top], height - top - bottom, own.alignItems);
            x += width + right + between;
        }
        result
    }
}

impl Placed {
    /// Adds a box to a row of this height, which it fills, or in which its content is aligned.
    fn addStretched(
        &mut self, own: &BoxStyle, text: &TextStyle, placed: Placed, [x, y]: [f64; 2], height: f64, align: Option<VerticalAlign>,
    ) {
        let isCell = own.display == Display::Block && own.verticalAlign != VerticalAlign::Baseline;
        let free = height - placed.height;
        let dy = match align {
            Some(VerticalAlign::Middle) => free / 2.0,
            Some(VerticalAlign::Bottom) => free,
            _ => 0.0,
        };
        // A cell always fills its row, only its content moves.
        let isStretched = (isCell || align.is_none()) && own.height == Length::Auto;
        let [boxTop, boxHeight] = if isStretched { [0.0, height] } else { [dy, placed.height] };
        self.parts.extend(paintBox(own, text, [x, y + boxTop, placed.width, boxHeight]));
        self.parts.extend(placed.parts.into_iter().map(|part| part.moveBy(x, y + dy)));
    }

    /// With the margins around it
    fn withMargins(self, [top, right, bottom, left]: Sides) -> Placed {
        Placed {
            width: self.width + left + right,
            height: self.height + top + bottom,
            // Without a line, the lower side with the margin is on the baseline.
            baseline: self.baseline.map(|baseline| baseline + top),
            parts: self.parts.into_iter().map(|part| part.moveBy(left, top)).collect(),
        }
    }
}

impl BoxStyle {
    /// The width without the padding and the border
    fn contentWidth(&self, length: Length, containerWidth: f64) -> Option<f64> {
        let insets = self.insets();
        length.of(containerWidth).map(|width| if self.borderBox { (width - insets[1] - insets[3]).max(0.0) } else { width })
    }
}

fn paintBox(own: &BoxStyle, text: &TextStyle, rect: [f64; 4]) -> Vec<Part> {
    let mut parts = Vec::new();
    let [x, y, width, height] = rect;
    if width <= 0.0 || height <= 0.0 {
        return parts;
    }
    if let Some(color) = &own.background {
        parts.push(Part::Rect { rect, radius: own.radius, color: color.clone() });
    }
    let border = own.border();
    let color = |side: usize| own.borderColor[side].clone().unwrap_or_else(|| text.color.clone());
    if border[0] > 0.0 && (1..4).all(|side| border[side] == border[0] && own.borderColor[side] == own.borderColor[0]) {
        parts.push(Part::Border { rect, radius: own.radius, color: color(0), width: border[0] });
    } else {
        let [top, right, bottom, left] = border;
        let rects = [
            [x, y, width, top],
            [x + width - right, y, right, height],
            [x, y + height - bottom, width, bottom],
            [x, y, left, height],
        ];
        for side in (0..4).filter(|side| border[*side] > 0.0) {
            parts.push(Part::Rect { rect: rects[side], radius: [0.0; 4], color: color(side) });
        }
    }
    parts
}

enum Kind {
    Text(String),
    /// With its margins
    Box(Placed, VerticalAlign),
    /// The beginning and the end of an inline element with a margin, a padding, a border or a background
    Open(Rc<BoxStyle>),
    Close,
}

/// A part of a line
struct Item {
    kind: Kind,
    style: Rc<TextStyle>,
    width: f64,
    /// Of the space at its end, which a line does not have at its end
    space: f64,
}

impl Item {
    fn isContent(&self) -> bool {
        matches!(self.kind, Kind::Text(_) | Kind::Box(..))
    }
}

struct FloatArea {
    isRight: bool,
    /// Its inner side, as the distance from the side of the container
    edge: f64,
    bottom: f64,
}

/// An inline element with a box that has begun, but has not ended yet
struct OpenBox {
    own: Rc<BoxStyle>,
    style: Rc<TextStyle>,
    /// In the current line
    start: f64,
    /// Where its background belongs in the parts
    index: usize,
}

/// Blocks and lines below each other
struct Flow<'a> {
    layouter: Layouter<'a>,
    /// Infinite if it is measured how much is needed
    width: f64,
    /// The insets of the current block
    left: f64,
    right: f64,
    /// The bottom of what is placed
    y: f64,
    /// The largest and the smallest one of the margins that touch each other below it
    margin: [f64; 2],
    needed: f64,
    baseline: Option<f64>,
    parts: Vec<Part>,
    /// The style of the current block
    block: Rc<TextStyle>,
    /// The tops of the open blocks, once there is something in them
    tops: Vec<Option<f64>>,
    line: Vec<Item>,
    lineWidth: f64,
    /// The last place in the line where it can be broken
    breakAt: Option<usize>,
    openBoxes: Vec<OpenBox>,
    floats: Vec<FloatArea>,
    /// Floats for which the current line has no space
    waiting: Vec<(bool, Placed)>,
}

impl<'a> Flow<'a> {
    fn new(layouter: Layouter<'a>, text: &Rc<TextStyle>, width: f64) -> Flow<'a> {
        Flow {
            layouter,
            width,
            left: 0.0,
            right: 0.0,
            y: 0.0,
            margin: [0.0; 2],
            needed: 0.0,
            baseline: None,
            parts: Vec::new(),
            block: text.clone(),
            tops: Vec::new(),
            line: Vec::new(),
            lineWidth: 0.0,
            breakAt: None,
            openBoxes: Vec::new(),
            floats: Vec::new(),
            waiting: Vec::new(),
        }
    }

    fn finish(mut self) -> Placed {
        self.finishLine(false);
        self.settle();
        let height = self.floats.iter().map(|float| float.bottom).fold(self.y, f64::max);
        let width = if self.width.is_finite() { self.width } else { self.needed };
        Placed { width, height, baseline: self.baseline, parts: self.parts }
    }

    fn nodes(&mut self, nodes: &[Node], parent: &Rc<TextStyle>) {
        for node in nodes {
            let element = match node {
                Node::Text(text) => {
                    self.text(text, parent);
                    continue;
                }
                Node::Element(Element { tag: "br", .. }) => {
                    self.finishLine(true);
                    continue;
                }
                Node::Element(element) => element,
            };
            let Styles { text, own } = Styles::of(element, parent);
            let text = if text == **parent { parent.clone() } else { Rc::new(text) };
            let isAtom = own.isInlineLevel && own.display != Display::Inline || own.floatsRight.is_some();
            if own.display == Display::None {
                continue;
            }
            if element.tag == "img" || isAtom {
                let container = self.width - self.left - self.right;
                let placed = if element.tag == "img" {
                    placeImage(element, &own, container)
                } else {
                    self.layouter.placeBox(&element.children, &text, &own, container, None)
                };
                let placed = placed.withMargins(own.margin);
                match own.floatsRight {
                    Some(isRight) => self.addFloat(isRight, placed),
                    None => {
                        let width = placed.width;
                        self.addItem(Item { kind: Kind::Box(placed, own.verticalAlign), style: text, width, space: 0.0 }, true);
                    }
                }
            } else if own.display == Display::Inline {
                self.inline(&element.children, &text, own);
            } else {
                self.block(element, &text, &own);
            }
        }
    }

    fn inline(&mut self, nodes: &[Node], text: &Rc<TextStyle>, own: BoxStyle) {
        let insets = own.insets();
        let [before, after] = [own.margin[3] + insets[3], insets[1] + own.margin[1]];
        let hasBox = own.isPainted() || before != 0.0 || after != 0.0;
        if hasBox {
            self.addItem(Item { kind: Kind::Open(Rc::new(own)), style: text.clone(), width: before, space: 0.0 }, false);
        }
        self.nodes(nodes, text);
        if hasBox {
            self.addItem(Item { kind: Kind::Close, style: text.clone(), width: after, space: 0.0 }, false);
        }
    }

    fn block(&mut self, element: &Element, text: &Rc<TextStyle>, own: &BoxStyle) {
        self.finishLine(false);
        if own.clears {
            let bottom = self.floats.iter().map(|float| float.bottom).fold(0.0, f64::max);
            if bottom > self.y + self.margin[0] + self.margin[1] {
                self.settle();
                self.y = bottom;
            }
        }
        let [marginTop, marginRight, marginBottom, marginLeft] = own.margin;
        self.addMargin(marginTop);
        let outer = [self.left, self.right];
        let container = self.width - outer[0] - outer[1];
        if own.display == Display::Table || own.display == Display::Flex && !own.isColumn {
            let fills = own.display == Display::Flex && own.width == Length::Auto && container.is_finite();
            let stretched = fills.then_some(container - marginLeft - marginRight);
            let placed = self.layouter.placeBox(&element.children, text, own, container, stretched);
            self.settle();
            self.needed = self.needed.max(outer[0] + marginLeft + placed.width + marginRight + outer[1]);
            self.add(placed.parts, outer[0] + marginLeft, self.y);
            self.y += placed.height;
            self.addMargin(marginBottom);
            return;
        }

        let outerBlock = std::mem::replace(&mut self.block, text.clone());
        let outerNeeded = self.needed;
        let index = self.parts.len();
        let insets = own.insets();
        let boxLeft = outer[0] + marginLeft;
        self.left = boxLeft + insets[3];
        let ownRight = insets[1] + marginRight + outer[1];
        self.right = ownRight;
        let width = own.contentWidth(own.width, container);
        let limit = own.contentWidth(own.maxWidth, container).filter(|max| width.unwrap_or(self.width - self.left - self.right) > *max);
        let width = limit.or(width);
        if let Some(width) = width.filter(|_| self.width.is_finite()) {
            self.right = self.width - self.left - width;
        }
        if insets[0] > 0.0 || own.height != Length::Auto {
            self.settle();
            self.tops.push(Some(self.y));
        } else {
            self.tops.push(None);
        }
        self.y += insets[0];
        let contentTop = self.y;

        if element.tag == "li" && text.bullets {
            // It is outside of the content.
            let bullet = "•  ";
            let [above, _] = text.extent();
            let y = self.y + self.margin[0] + self.margin[1] + above + text.raise - text.middle();
            let width = text.measure(bullet);
            let part = Part::Text { x: self.left - width, y, width, text: bullet.trim().into(), style: text.clone() };
            self.add(vec![part], 0.0, 0.0);
        }
        self.nodes(&element.children, text);
        self.finishLine(false);

        if insets[2] > 0.0 || own.height != Length::Auto {
            self.settle();
        }
        if let Length::Px(height) = own.height {
            self.y = contentTop + if own.borderBox { (height - insets[0] - insets[2]).max(0.0) } else { height };
        }
        self.y += insets[2];
        let top = self.tops.pop().flatten();
        if let (Some(top), true) = (top, self.width.is_finite()) {
            let boxWidth = match width {
                Some(width) => insets[3] + width + insets[1],
                None => container - marginLeft - marginRight,
            };
            let painted = paintBox(own, text, [boxLeft, top, boxWidth, self.y - top]);
            self.parts.splice(index..index, painted);
        }
        if let Some(width) = width {
            self.needed = outerNeeded.max(self.left + width + ownRight);
        }
        [self.left, self.right] = outer;
        self.block = outerBlock;
        self.addMargin(marginBottom);
    }

    fn addMargin(&mut self, margin: f64) {
        self.margin = [self.margin[0].max(margin), self.margin[1].min(margin)];
    }

    /// Something follows that margins do not go through.
    fn settle(&mut self) {
        self.y += self.margin[0] + self.margin[1];
        self.margin = [0.0; 2];
        for top in &mut self.tops {
            top.get_or_insert(self.y);
        }
    }

    fn add(&mut self, parts: Vec<Part>, dx: f64, dy: f64) {
        if self.width.is_finite() {
            self.parts.extend(parts.into_iter().map(|part| part.moveBy(dx, dy)));
        }
    }

    /// The insets on the left and on the right side with the floats that are there
    fn edges(&self, y: f64) -> [f64; 2] {
        let mut edges = [self.left, self.right];
        if self.width == NARROWEST {
            return edges;
        }
        for float in self.floats.iter().filter(|float| float.bottom > y + TOLERANCE) {
            let edge = &mut edges[float.isRight as usize];
            *edge = edge.max(float.edge);
        }
        edges
    }

    fn hasContent(&self) -> bool {
        self.line.iter().any(|item| item.isContent() || item.width != 0.0)
    }

    fn addFloat(&mut self, isRight: bool, placed: Placed) {
        if self.hasContent() {
            let [left, right] = self.edges(self.y + self.margin[0] + self.margin[1]);
            if left + self.lineWidth - self.trailingSpace() + placed.width + right > self.width + TOLERANCE {
                self.waiting.push((isRight, placed));
                return;
            }
        }
        self.putFloat(isRight, placed);
    }

    fn putFloat(&mut self, isRight: bool, placed: Placed) {
        self.settle();
        let mut top = self.y;
        let edges = loop {
            let edges = self.edges(top);
            let next = self.floats.iter().map(|float| float.bottom).filter(|bottom| *bottom > top + TOLERANCE).reduce(f64::min);
            match next {
                Some(next) if edges[0] + placed.width + edges[1] > self.width + TOLERANCE => top = next,
                _ => break edges,
            }
        };
        let edge = edges[isRight as usize] + placed.width;
        self.needed = self.needed.max(edge + edges[!isRight as usize]);
        self.floats.push(FloatArea { isRight, edge, bottom: top + placed.height });
        let x = if isRight { self.width - edge } else { edge - placed.width };
        self.add(placed.parts, x, top);
    }

    fn text(&mut self, text: &str, style: &Rc<TextStyle>) {
        let mut rest = text;
        while let Some((before, name, content, after)) = self.richText(rest) {
            self.plainText(before, style);
            self.styledText(content, style, self.layouter.rich.get(name));
            rest = after;
        }
        self.plainText(rest, style);
    }

    /// The first `{name|text}` with a name that the option has a style for
    fn richText<'b>(&self, text: &'b str) -> Option<(&'b str, &'b str, &'b str, &'b str)> {
        let rich = self.layouter.rich.as_object()?;
        text.match_indices('{').find_map(|(at, _)| {
            let (name, rest) = text[at + 1..].split_once('|')?;
            let (content, after) = rest.split_once('}')?;
            rich.get(name).is_some().then_some((&text[..at], name, content, after))
        })
    }

    fn styledText(&mut self, content: &str, parent: &TextStyle, rich: &Value) {
        let mut cssText = String::from("white-space:pre-wrap;");
        for (key, value) in rich.as_object().into_iter().flat_map(|rich| rich.iter()) {
            let (name, unit) = match &**key {
                "color" | "fill" => ("color", ""),
                "fontWeight" => ("font-weight", ""),
                "fontStyle" => ("font-style", ""),
                "fontFamily" => ("font-family", ""),
                "backgroundColor" => ("background-color", ""),
                "borderColor" => ("border-style:solid;border-color", ""),
                "fontSize" => ("font-size", "px"),
                "lineHeight" => ("line-height", "px"),
                "borderWidth" => ("border-width", "px"),
                "borderRadius" => ("border-radius", "px"),
                "padding" => ("padding", "px"),
                "width" => ("width", "px"),
                "height" => ("height", "px"),
                "align" => ("text-align", ""),
                "verticalAlign" => ("vertical-align", ""),
                _ => continue,
            };
            let values = value.as_array().unwrap_or(std::slice::from_ref(value));
            let values: Vec<String> = values.iter().map(|value| value.to_js_string() + unit).collect();
            cssText += &format!("{name}:{};", values.join(" "));
            if name == "text-align" && value.is("right") {
                cssText += "float:right;";
            }
        }
        let mut styles = Styles { text: parent.clone(), own: BoxStyle::new(Display::InlineBlock) };
        styles.applyAll(&cssText);
        let text = Rc::new(styles.text);
        let layouter = Layouter { rich: &Value::Undefined, measured: &Measured::default() };
        let nodes = [Node::Text(content.into())];
        let placed = layouter.placeBox(&nodes, &text, &styles.own, self.width - self.left - self.right, None);
        if styles.own.floatsRight.is_some() {
            return self.addFloat(true, placed);
        }
        let width = placed.width;
        self.addItem(Item { kind: Kind::Box(placed, styles.own.verticalAlign), style: text, width, space: 0.0 }, true);
    }

    fn plainText(&mut self, text: &str, style: &Rc<TextStyle>) {
        if !style.keepsBreaks {
            return self.lineText(text, style);
        }
        for (i, line) in text.split('\n').enumerate() {
            if i > 0 {
                self.finishLine(true);
            }
            self.lineText(line.trim_end_matches('\r'), style);
        }
    }

    fn lineText(&mut self, text: &str, style: &Rc<TextStyle>) {
        let last = self.line.iter().rev().find(|item| item.isContent());
        let mut collapsed = String::new();
        let mut text = text;
        if style.collapses {
            // Not at the beginning of a line, and not after another space
            let mut isSpace = last.is_none_or(|item| item.space > 0.0);
            for c in text.chars() {
                let wasSpace = std::mem::replace(&mut isSpace, isCollapsible(c));
                if !isSpace {
                    collapsed.push(c);
                } else if !wasSpace {
                    collapsed.push(' ');
                }
            }
            text = &collapsed;
        }
        let Some(first) = text.chars().next() else { return };
        let mut canBreak = match last.map(|item| &item.kind) {
            Some(Kind::Text(text)) => canBreakBetween(text.chars().next_back().unwrap_or(' '), first, style),
            Some(_) => true,
            None => false,
        };
        let mut start = 0;
        let mut previous = None;
        for (at, c) in text.char_indices() {
            if style.wraps && previous.is_some_and(|previous| canBreakBetween(previous, c, style)) {
                self.addText(&text[start..at], style, canBreak);
                canBreak = true;
                start = at;
            }
            previous = Some(c);
        }
        self.addText(&text[start..], style, canBreak && style.wraps);
    }

    fn addText(&mut self, text: &str, style: &Rc<TextStyle>, canBreak: bool) {
        let width = style.measure(text);
        let space = if style.collapses && text.ends_with(' ') { width - style.measure(text.trim_end_matches(' ')) } else { 0.0 };
        if self.width.is_finite() && style.wraps && style.breaksWords && !style.breaksAll && text.chars().nth(1).is_some() {
            let [left, right] = self.edges(self.y);
            if width - space > self.width - left - right + TOLERANCE {
                // The word alone is too long.
                let broken = Rc::new(TextStyle { breaksAll: true, ..(**style).clone() });
                let mut canBreak = canBreak;
                for c in text.chars() {
                    self.addText(c.encode_utf8(&mut [0; 4]), &broken, canBreak);
                    canBreak = true;
                }
                return;
            }
        }
        self.addItem(Item { kind: Kind::Text(text.into()), style: style.clone(), width, space }, canBreak);
    }

    fn trailingSpace(&self) -> f64 {
        self.line.iter().rev().find(|item| item.isContent()).map_or(0.0, |item| item.space)
    }

    fn addItem(&mut self, item: Item, canBreak: bool) {
        if canBreak {
            // An element that begins here goes to the next line, too.
            let opened = self.line.iter().rev().take_while(|item| matches!(item.kind, Kind::Open(_))).count();
            self.breakAt = Some(self.line.len() - opened).filter(|at| *at > 0);
        }
        let wraps = item.isContent() && self.block.wraps;
        self.lineWidth += item.width;
        self.line.push(item);
        if wraps {
            let [left, right] = self.edges(self.y + self.margin[0] + self.margin[1]);
            if left + self.lineWidth - self.trailingSpace() + right > self.width + TOLERANCE {
                if let Some(at) = self.breakAt.take() {
                    let next = self.line.split_off(at);
                    let nextWidth: f64 = next.iter().map(|item| item.width).sum();
                    self.lineWidth -= nextWidth;
                    self.finishLine(false);
                    self.lineWidth = nextWidth;
                    self.line = next;
                }
            }
        }
    }

    /// @param isForced Whether an empty line has a height
    fn finishLine(&mut self, isForced: bool) {
        let hasContent = self.hasContent();
        if hasContent || isForced {
            self.settle();
        }
        // A line has no space at its end.
        if let Some(Item { kind: Kind::Text(text), width, space, .. }) = self.line.iter_mut().rev().find(|item| item.isContent()) {
            if *space > 0.0 {
                text.truncate(text.trim_end_matches(' ').len());
                *width -= *space;
                self.lineWidth -= *space;
            }
        }

        let [mut above, mut below] = self.block.extent();
        let mut highest = [0.0_f64; 2];
        for item in &self.line {
            let extent = match &item.kind {
                Kind::Text(_) => item.style.extent(),
                Kind::Box(placed, VerticalAlign::Baseline) => {
                    let baseline = placed.baseline.unwrap_or(placed.height);
                    [baseline + item.style.raise, placed.height - baseline - item.style.raise]
                }
                Kind::Box(placed, VerticalAlign::Middle) => {
                    // The middle of a small letter
                    let middle = X_MIDDLE * self.block.fontSize;
                    [placed.height / 2.0 + middle, placed.height / 2.0 - middle]
                }
                Kind::Box(placed, align) => {
                    let highest = &mut highest[(*align == VerticalAlign::Bottom) as usize];
                    *highest = highest.max(placed.height);
                    continue;
                }
                _ => continue,
            };
            above = above.max(extent[0]);
            below = below.max(extent[1]);
        }
        below = below.max(highest[0] - above);
        above = above.max(highest[1] - below);

        let [left, right] = self.edges(self.y);
        self.needed = self.needed.max(left + self.lineWidth + right);
        let free = if self.width.is_finite() { (self.width - left - right - self.lineWidth).max(0.0) } else { 0.0 };
        let lineLeft = left + match self.block.textAlign {
            TextAlign::Left => 0.0,
            TextAlign::Center => free / 2.0,
            TextAlign::Right => free,
        };
        let baseline = self.y + above;
        let firstPart = self.parts.len();
        for open in &mut self.openBoxes {
            open.start = lineLeft;
            open.index = firstPart;
        }
        let mut x = lineLeft;
        for Item { kind, style, width, .. } in std::mem::take(&mut self.line) {
            let right = x + width;
            match kind {
                Kind::Text(text) => {
                    let y = baseline - style.middle();
                    let isFirst = self.parts.len() == firstPart;
                    match self.parts.last_mut() {
                        // (Not one of a box, which can be narrower.)
                        Some(Part::Text { x: xBefore, width: widthBefore, text: before, style: styleBefore, .. })
                            if !isFirst && Rc::ptr_eq(styleBefore, &style) && (*xBefore + *widthBefore - x).abs() < TOLERANCE =>
                        {
                            before.push_str(&text);
                            *widthBefore += width;
                        }
                        _ => self.add(vec![Part::Text { x, y, width, text, style }], 0.0, 0.0),
                    }
                }
                Kind::Box(placed, align) => {
                    let top = match align {
                        VerticalAlign::Baseline => baseline - style.raise - placed.baseline.unwrap_or(placed.height),
                        VerticalAlign::Middle => baseline - X_MIDDLE * self.block.fontSize - placed.height / 2.0,
                        VerticalAlign::Top => self.y,
                        VerticalAlign::Bottom => self.y + above + below - placed.height,
                    };
                    self.add(placed.parts, x, top);
                }
                Kind::Open(own) => {
                    let start = x + own.margin[3];
                    self.openBoxes.push(OpenBox { own, style, start, index: self.parts.len() });
                }
                Kind::Close => {
                    if let Some(open) = self.openBoxes.pop() {
                        self.paintInline(&open, right - open.own.margin[1], baseline);
                    }
                }
            }
            x = right;
        }
        // Boxes that go on in the next line
        for open in std::mem::take(&mut self.openBoxes) {
            self.paintInline(&open, x, baseline);
            self.openBoxes.push(open);
        }
        if hasContent || isForced {
            self.baseline = Some(baseline);
            self.y += above + below;
        }
        self.lineWidth = 0.0;
        self.breakAt = None;
        for (isRight, placed) in std::mem::take(&mut self.waiting) {
            self.putFloat(isRight, placed);
        }
    }

    fn paintInline(&mut self, open: &OpenBox, right: f64, baseline: f64) {
        if !self.width.is_finite() || right <= open.start {
            return;
        }
        let insets = open.own.insets();
        let [ascent, descent] = open.style.ascentAndDescent();
        let height = ascent + descent;
        let top = baseline - open.style.raise - ascent - insets[0];
        let painted = paintBox(&open.own, &open.style, [open.start, top, right - open.start, height + insets[0] + insets[2]]);
        self.parts.splice(open.index..open.index, painted);
    }
}

fn placeImage(element: &Element, own: &BoxStyle, containerWidth: f64) -> Placed {
    let src = element.attribute("src").unwrap_or("").to_string();
    let natural = || platform::imageSize(&src).unwrap_or([0.0, 0.0]);
    let given = [own.contentWidth(own.width, containerWidth), own.height.of(f64::INFINITY)];
    let [width, height] = match given {
        [Some(width), Some(height)] => [width, height],
        // The other side in the same proportion
        [Some(width), None] => [width, Some(natural()).filter(|size| size[0] > 0.0).map_or(0.0, |size| width * size[1] / size[0])],
        [None, Some(height)] => [Some(natural()).filter(|size| size[1] > 0.0).map_or(0.0, |size| height * size[0] / size[1]), height],
        [None, None] => natural(),
    };
    let parts = vec![Part::Image { rect: [0.0, 0.0, width, height], src }];
    Placed { width, height, baseline: None, parts }
}

/// Not a no-break space, and not one with another width
fn isCollapsible(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c')
}

fn canBreakBetween(before: char, after: char, style: &TextStyle) -> bool {
    if after == ' ' {
        return false;
    }
    // Chinese, Japanese and Korean have no spaces, but no line begins with a comma.
    let isWide = |c: char| matches!(c, '\u{2e80}'..='\u{a4cf}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}');
    let isClosing = |c: char| "，。、；：！？）」』】》〉”’…％".contains(c);
    let isOpening = |c: char| "（「『【《〈“‘".contains(c);
    before == ' '
        || style.breaksAll
        || before == '-' && after.is_alphabetic()
        || (isWide(before) || isWide(after)) && !isClosing(after) && !isOpening(before) && before != '\u{a0}' && after != '\u{a0}'
}

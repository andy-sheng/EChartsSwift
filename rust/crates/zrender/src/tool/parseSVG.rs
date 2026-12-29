// Ported from zrender/src/tool/parseSVG.ts — keep in sync with upstream

use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{obj, parse_float as parseFloat, str_to_number, Object, Str, Value};

use super::color as colorTool;
use super::path::{createFromString, numbers};
use crate::core::jsMath::{max as mathMax, min as mathMin};
use crate::core::matrix::{self, MatrixArray};
use crate::core::vector::VectorArray;
use crate::core::BoundingRect;
use crate::graphic::shape::{CircleShape, EllipseShape, LineShape, Points, PolygonShape, PolylineShape, RectShape};
use crate::graphic::{Group, Path, SceneImage, TSpan, ZRImage};
use crate::{El, Element};

// Also export parseXML to avoid breaking change.
pub use super::parse_xml::{parseXML, XMLElement, XMLNode};

#[derive(Debug, Clone, Copy, Default)]
pub struct SVGParserOption {
    // Default width if svg width not specified or is a percent value.
    pub width: Option<f64>,
    // Default height if svg height not specified or is a percent value.
    pub height: Option<f64>,
    pub ignoreViewBox: bool,
    pub ignoreRootClip: bool,
}

pub struct SVGParserResult {
    // Group, The root of the the result tree of zrender shapes
    pub root: El,
    // number, the viewport width of the SVG
    pub width: Option<f64>,
    // number, the viewport height of the SVG
    pub height: Option<f64>,
    //  {x, y, width, height}, the declared viewBox rect of the SVG, if exists
    pub viewBoxRect: Option<BoundingRect>,
    // the {scale, position} calculated by viewBox and viewport, is exists
    pub viewBoxTransform: Option<ViewBoxTransform>,
    pub named: Vec<Rc<SVGParserResultNamedItem>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewBoxTransform {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

pub struct SVGParserResultNamedItem {
    pub name: Str,
    // If a tag has no name attribute but its ancester <g> is named,
    // `namedFrom` is set to the named item of the ancester <g>.
    // Otherwise null/undefined
    pub namedFrom: Option<Rc<SVGParserResultNamedItem>>,
    pub svgNodeTagLower: SVGNodeTagLower,
    pub el: El,
}

/// 'g' | 'rect' | 'circle' | 'line' | 'ellipse' | 'polygon'
/// | 'polyline' | 'image' | 'text' | 'tspan' | 'path' | 'defs' | 'switch'
pub type SVGNodeTagLower = &'static str;

/// The keys of `nodeParsers` and `paintServerParsers`, and the tags that have a meaning without a parser
const TAGS: [SVGNodeTagLower; 16] = [
    "g", "rect", "circle", "line", "ellipse", "polygon", "polyline", "image", "text", "tspan", "path", "defs", "switch",
    "lineargradient", "radialgradient", "pattern",
];

/// upstream: `[Displayable, 'fill' | 'stroke', DefsId][]`
type DefsUsePending = Vec<(El, &'static str, String)>;

/// What upstream hangs on an element while it parses
#[derive(Clone, Default)]
struct ElementStyle {
    __inheritedStyle: Object,
    __selfStyle: Option<Object>,
}

const INHERITABLE_STYLE_ATTRIBUTES_MAP: [(&str, &str); 18] = [
    ("fill", "fill"),
    ("stroke", "stroke"),
    ("stroke-width", "lineWidth"),
    ("opacity", "opacity"),
    ("fill-opacity", "fillOpacity"),
    ("stroke-opacity", "strokeOpacity"),
    ("stroke-dasharray", "lineDash"),
    ("stroke-dashoffset", "lineDashOffset"),
    ("stroke-linecap", "lineCap"),
    ("stroke-linejoin", "lineJoin"),
    ("stroke-miterlimit", "miterLimit"),
    ("font-family", "fontFamily"),
    ("font-size", "fontSize"),
    ("font-style", "fontStyle"),
    ("font-weight", "fontWeight"),
    ("text-anchor", "textAlign"),
    ("visibility", "visibility"),
    ("display", "display"),
];

const SELF_STYLE_ATTRIBUTES_MAP: [(&str, &str); 2] =
    [("alignment-baseline", "textBaseline"), ("stop-color", "stopColor")];

/// `parseFloat(xmlNode.getAttribute(name) || '0')`
fn numberAttribute(xmlNode: &XMLElement, name: &str) -> f64 {
    parseFloat(attribute(xmlNode, name).unwrap_or("0"))
}

/// `xmlNode.getAttribute(name)`, but None as well if it is empty
fn attribute<'a>(xmlNode: &'a XMLElement, name: &str) -> Option<&'a str> {
    xmlNode.getAttribute(name).filter(|value| !value.is_empty())
}

struct SVGParser<'a> {
    _defs: HashMap<String, Value>,
    /// What a `<pattern>` paints depends on the element that uses it, so it is made in `applyDefs`.
    _patterns: HashMap<&'a str, &'a XMLElement<'a>>,
    // The use of <defs> can be in front of <defs> declared.
    // So save them temporarily in `_defsUsePending`.
    _defsUsePending: DefsUsePending,

    _textX: f64,
    _textY: f64,
}

impl<'a> SVGParser<'a> {
    fn parse(&mut self, svg: &'a XMLElement<'a>, opt: &SVGParserOption) -> SVGParserResult {
        let mut root = Group::new();
        let mut named = Vec::new();
        // parse view port
        let viewBox = svg.getAttribute("viewBox").unwrap_or("");

        // If width/height not specified, means "100%" of `opt.width/height`.
        // TODO: Other percent value not supported yet.
        let size = |name: &str, default: Option<f64>| attribute(svg, name).map_or(default, |size| Some(parseFloat(size)));
        // If width/height not specified, set as null for output.
        let width = size("width", opt.width).filter(|width| !width.is_nan());
        let height = size("height", opt.height).filter(|height| !height.is_nan());

        // Apply inline style on svg element.
        let mut style = ElementStyle::default();
        self.parseAttributes(Some(svg), &root, &mut style, true, false);

        for child in &svg.childNodes {
            // (Upstream also passes text, whose name has no parser.)
            if let XMLNode::Element(child) = child {
                self._parseNode(child, (&root, &style), &mut named, None, false, false);
            }
        }

        self.applyDefs(&mut PatternUse::default());

        let mut viewBoxTransform = None;

        let viewBoxArr = splitNumberSequence(viewBox);
        // Some invalid case like viewBox: 'none'.
        let viewBoxRect = match viewBoxArr[..] {
            [x, y, width, height, ..] => Some(BoundingRect { x, y, width, height }),
            _ => None,
        };

        if let (Some(viewBoxRect), Some(width), Some(height)) = (&viewBoxRect, width, height) {
            let transform = makeViewBoxTransform(viewBoxRect, &BoundingRect { x: 0.0, y: 0.0, width, height });
            viewBoxTransform = Some(transform);

            if !opt.ignoreViewBox {
                // If set transform on the output group, it probably bring trouble when
                // some users only intend to show the clipped content inside the viewBox,
                // but not intend to transform the output group. So we keep the output
                // group no transform. If the user intend to use the viewBox as a
                // camera, just set `opt.ignoreViewBox` as `true` and set transfrom
                // manually according to the viewBox info in the output of this method.
                let elRoot = root;
                root = Group::new();
                root.add(&elRoot);
                let mut tf = elRoot.tfMut();
                (tf.scaleX, tf.scaleY) = (transform.scale, transform.scale);
                (tf.x, tf.y) = (transform.x, transform.y);
            }
        }

        // Some shapes might be overflow the viewport, which should be
        // clipped despite whether the viewBox is used, as the SVG does.
        if let (false, Some(width), Some(height)) = (opt.ignoreRootClip, width, height) {
            root.setClipPath(&Path::new(RectShape { x: 0.0, y: 0.0, width, height, ..Default::default() }));
        }

        // Set width/height on group just for output the viewport size.
        SVGParserResult { root, width, height, viewBoxRect, viewBoxTransform, named }
    }

    fn _parseNode(
        &mut self, xmlNode: &'a XMLElement<'a>, (parentGroup, parentStyle): (&El, &ElementStyle),
        named: &mut Vec<Rc<SVGParserResultNamedItem>>, namedFrom: Option<&Rc<SVGParserResultNamedItem>>,
        mut isInDefs: bool, mut isInText: bool,
    ) {
        let nodeName = TAGS.iter().find(|tag| xmlNode.nodeName.eq_ignore_ascii_case(tag)).copied().unwrap_or("");

        // TODO:
        // support <style>...</style> in svg, where nodeName is 'style',
        // CSS classes is defined globally wherever the style tags are declared.

        let mut el = None;
        let mut namedFromForSub = namedFrom.cloned();

        if nodeName == "defs" {
            isInDefs = true;
        }
        if nodeName == "text" {
            isInText = true;
        }

        if nodeName == "defs" || nodeName == "switch" {
            // Just make <switch> displayable. Do not support
            // the full feature of it.
            el = Some((parentGroup.clone(), parentStyle.clone()));
        } else {
            // In <defs>, elments will not be rendered.
            // TODO:
            // do not support elements in <defs> yet, until requirement come.
            // other graphic elements can also be in <defs> and referenced by
            // <use x="5" y="5" xlink:href="#myCircle" />
            // multiple times
            if !isInDefs {
                el = self.nodeParser(nodeName, xmlNode, parentStyle);
                if let Some((el, _)) = &el {
                    // Do not support empty string;
                    let nameAttr = attribute(xmlNode, "name");
                    if let Some(nameAttr) = nameAttr {
                        let newNamed = Rc::new(SVGParserResultNamedItem {
                            name: Str::new(nameAttr),
                            namedFrom: None,
                            svgNodeTagLower: nodeName,
                            el: el.clone(),
                        });
                        named.push(newNamed.clone());
                        if nodeName == "g" {
                            namedFromForSub = Some(newNamed);
                        }
                    } else if let Some(namedFrom) = namedFrom {
                        named.push(Rc::new(SVGParserResultNamedItem {
                            name: namedFrom.name.clone(),
                            namedFrom: Some(namedFrom.clone()),
                            svgNodeTagLower: nodeName,
                            el: el.clone(),
                        }));
                    }

                    parentGroup.add(el);
                }
            }

            // Whether gradients/patterns are declared in <defs> or not,
            // they all work.
            if let Some(def) = paintServerParser(nodeName, xmlNode) {
                if let Some(id) = attribute(xmlNode, "id") {
                    self._defs.insert(id.to_string(), def);
                }
            }
            if let ("pattern", Some(id)) = (nodeName, attribute(xmlNode, "id")) {
                self._patterns.insert(id, xmlNode);
            }
        }

        // If xmlNode is <g>, <text>, <tspan>, <defs>, <switch>,
        // el will be a group, and traverse the children.
        if let Some((el, style)) = el.filter(|(el, _)| el.isGroup()) {
            for child in &xmlNode.childNodes {
                match child {
                    XMLNode::Element(child) => {
                        self._parseNode(child, (&el, &style), named, namedFromForSub.as_ref(), isInDefs, isInText);
                    }
                    // Is plain text rather than a tagged node.
                    XMLNode::Text(text) if isInText => self._parseText(text, &el, &style),
                    _ => {}
                }
            }
        }
    }

    fn _parseText(&mut self, textContent: &str, parentGroup: &El, parentStyle: &ElementStyle) {
        let text = TSpan::new(obj! { text: Value::str(textContent) });
        text.silent.set(true);
        // `this._textX || 0`
        let orZero = |value: f64| if value.is_nan() { 0.0 } else { value };
        text.setPosition(orZero(self._textX), orZero(self._textY));

        let mut style = inheritStyle(parentStyle);

        self.parseAttributes(None, &text, &mut style, false, false);

        applyTextAlignment(&text, parentStyle);

        let textStyle = |key: &str| text.style.borrow().at(key).clone();
        let fontSize = textStyle("fontSize").to_number();
        if fontSize != 0.0 && fontSize < 9.0 {
            // PENDING
            text.style.borrow_mut().set("fontSize", 9);
            let mut tf = text.tfMut();
            tf.scaleX *= fontSize / 9.0;
            tf.scaleY *= fontSize / 9.0;
        }

        let hasFont = textStyle("fontSize").truthy() || textStyle("fontFamily").truthy();
        let orEmpty = |key: &str| textStyle(key).or("").to_js_string();
        let font = hasFont.then(|| {
            [
                orEmpty("fontStyle"),
                orEmpty("fontWeight"),
                textStyle("fontSize").or_falsy(12).to_js_string() + "px",
                // If font properties are defined, `fontFamily` should not be ignored.
                textStyle("fontFamily").or_falsy("sans-serif").to_js_string(),
            ]
            .join(" ")
        });
        // Make font
        text.style.borrow_mut().set("font", font.map_or(Value::Undefined, Value::from));

        let rect = text.getBoundingRect();
        self._textX += rect.width;

        parentGroup.add(&text);
    }

    /// upstream: `nodeParsers[nodeName]`
    fn nodeParser(
        &mut self, nodeName: SVGNodeTagLower, xmlNode: &XMLElement, parentStyle: &ElementStyle,
    ) -> Option<(El, ElementStyle)> {
        let number = |name: &str| numberAttribute(xmlNode, name);
        let isTextGroup = matches!(nodeName, "text" | "tspan");
        let el = match nodeName {
            "g" => Group::new(),
            "rect" => Path::new(RectShape {
                x: number("x"),
                y: number("y"),
                width: number("width"),
                height: number("height"),
                ..Default::default()
            }),
            "circle" => Path::new(CircleShape { cx: number("cx"), cy: number("cy"), r: number("r") }),
            "line" => Path::new(LineShape {
                x1: number("x1"),
                y1: number("y1"),
                x2: number("x2"),
                y2: number("y2"),
                ..Default::default()
            }),
            "ellipse" => Path::new(EllipseShape {
                cx: number("cx"),
                cy: number("cy"),
                rx: number("rx"),
                ry: number("ry"),
            }),
            "polygon" => {
                let points = Some(parsePoints(xmlNode.getAttribute("points").unwrap_or("")));
                Path::new(PolygonShape { points, ..Default::default() })
            }
            "polyline" => {
                let points = Some(parsePoints(xmlNode.getAttribute("points").unwrap_or("")));
                Path::new(PolylineShape { points, ..Default::default() })
            }
            "image" => ZRImage::new(Object::new()),
            "text" => {
                self._textX = number("x") + number("dx");
                self._textY = number("y") + number("dy");
                Group::new()
            }
            "tspan" => {
                if let Some(x) = xmlNode.getAttribute("x") {
                    // new offset x
                    self._textX = parseFloat(x);
                }
                if let Some(y) = xmlNode.getAttribute("y") {
                    // new offset y
                    self._textY = parseFloat(y);
                }
                self._textX += number("dx");
                self._textY += number("dy");
                Group::new()
            }
            // TODO svg fill rule
            // https://developer.mozilla.org/en-US/docs/Web/SVG/Attribute/fill-rule
            // path.style.globalCompositeOperation = 'xor';
            //
            // Performance sensitive.
            "path" => createFromString(xmlNode.getAttribute("d").unwrap_or("")),
            _ => return None,
        };

        let mut style = inheritStyle(parentStyle);
        self.parseAttributes(Some(xmlNode), &el, &mut style, false, isTextGroup);

        if nodeName == "image" {
            let image = attribute(xmlNode, "xlink:href").or(xmlNode.getAttribute("href"));
            let number = |name: &str| str_to_number(xmlNode.getAttribute(name).unwrap_or(""));
            el.setStyle(&obj! {
                image: image.map_or(Value::Null, Value::str),
                x: number("x"),
                y: number("y"),
                width: number("width"),
                height: number("height")
            });
        }
        if !el.isGroup() {
            el.silent.set(true);
        }
        Some((el, style))
    }

    /// `xmlNode`: None for a text
    fn parseAttributes(
        &mut self, xmlNode: Option<&XMLElement>, el: &El, elementStyle: &mut ElementStyle, onlyInlineStyle: bool,
        isTextGroup: bool,
    ) {
        let inheritedStyle = &mut elementStyle.__inheritedStyle;
        let mut selfStyle = Object::new();

        // TODO Shadow
        if let Some(xmlNode) = xmlNode {
            parseTransformAttribute(xmlNode, el);

            parseInlineStyle(xmlNode, inheritedStyle, &mut selfStyle);

            if !onlyInlineStyle {
                parseAttributeStyle(xmlNode, inheritedStyle, &mut selfStyle);
            }
        }

        let mut style = el.style.borrow_mut();

        for method in ["fill", "stroke"] {
            if let Some(str) = inheritedStyle.at(method).as_str() {
                style.set(method, getFillStrokeStyle(el, method, str, &mut self._defsUsePending));
            }
        }

        for propName in ["lineWidth", "opacity", "fillOpacity", "strokeOpacity", "miterLimit", "fontSize"] {
            if let Some(value) = inheritedStyle.at(propName).as_str() {
                style.set(propName, parseFloat(value));
            }
        }

        for propName in ["lineDashOffset", "lineCap", "lineJoin", "fontWeight", "fontFamily", "fontStyle", "textAlign"] {
            if let Some(value) = inheritedStyle.get(propName) {
                style.set(propName, value.clone());
            }
        }

        if let Some(lineDash) = inheritedStyle.at("lineDash").as_str().filter(|lineDash| !lineDash.is_empty()) {
            style.set("lineDash", splitNumberSequence(lineDash));
        }

        if inheritedStyle.at("visibility").is("hidden") || inheritedStyle.at("visibility").is("collapse") {
            el.invisible.set(true);
        }

        if inheritedStyle.at("display").is("none") {
            el.ignore.set(true);
        }

        // Because selfStyle only support textBaseline, so only text group need it.
        // in other cases selfStyle can be released.
        if isTextGroup {
            elementStyle.__selfStyle = Some(selfStyle);
        }
    }

    fn applyDefs(&mut self, patternUse: &mut PatternUse) {
        for (el, method, id) in std::mem::take(&mut self._defsUsePending) {
            let def = self._defs.get(&id).cloned().or_else(|| self._parsePattern(&id, &el, patternUse));
            el.style.borrow_mut().set(method, def.unwrap_or_default());
        }
    }

    /// The pattern `id` as it paints `el`. None if there is no such pattern, or if it paints nothing.
    ///
    /// Not in upstream, where `patternParser` is a TODO: a shape with such a fill is not painted. Maps that hatch their
    /// areas lose them. Here the host draws one tile, like that of a decal, and repeats it.
    ///
    // TODO: a skew in `patternTransform`, lengths in percent with `userSpaceOnUse`, `preserveAspectRatio`, `overflow`, and
    // an `<image>` in a pattern that the host does not have yet when it draws the tile.
    fn _parsePattern(&mut self, id: &str, el: &El, patternUse: &mut PatternUse) -> Option<Value> {
        // A pattern can not be a part of itself. The limit is for patterns in patterns in …, whose number can explode.
        if el.isGroup() || patternUse.ids.len() >= MAX_PATTERN_DEPTH || patternUse.ids.iter().any(|used| used == id) {
            return None;
        }

        // What a pattern does not have comes from the pattern that it refers to.
        let mut chain: Vec<&'a XMLElement<'a>> = vec![*self._patterns.get(id)?];
        while let Some(xmlNode) = attribute(chain[chain.len() - 1], "href")
            .or(attribute(chain[chain.len() - 1], "xlink:href"))
            .and_then(|href| self._patterns.get(href.trim().strip_prefix('#')?))
            .filter(|xmlNode| !chain.iter().any(|known| std::ptr::eq(*known, **xmlNode)))
        {
            chain.push(xmlNode);
        }
        let get = |name: &str| chain.iter().find_map(|xmlNode| attribute(xmlNode, name));
        let hasElement = |xmlNode: &&&XMLElement| xmlNode.childNodes.iter().any(|node| matches!(node, XMLNode::Element(_)));
        let contents = *chain.iter().find(hasElement)?;

        // The box of the shape without its line
        let box_ = match el.asPath() {
            Some(_) => el.getUpdatedPathProxy().getBoundingRect(),
            None => el.getBoundingRect(),
        };
        let isInBox = get("patternUnits") != Some("userSpaceOnUse");
        let length = |name: &str, origin: f64, size: f64| {
            let text = get(name).unwrap_or("0");
            let value = parseFloat(text) / if text.trim_end().ends_with('%') { 100.0 } else { 1.0 };
            if isInBox { origin + value * size } else { value }
        };
        let (x, y) = (length("x", box_.x, box_.width), length("y", box_.y, box_.height));
        let (width, height) = (length("width", 0.0, box_.width), length("height", 0.0, box_.height));
        let isLength = |length: f64| length > 0.0 && length.is_finite();
        if !(isLength(width) && isLength(height) && x.is_finite() && y.is_finite()) {
            return None;
        }

        // From the contents to the tile, whose corner is their origin
        let transform = match get("viewBox").map(splitNumberSequence).as_deref() {
            Some(&[x, y, viewWidth, viewHeight, ..]) => {
                if !(isLength(viewWidth) && isLength(viewHeight)) {
                    return None;
                }
                let viewBoxRect = BoundingRect { x, y, width: viewWidth, height: viewHeight };
                let tile = BoundingRect { x: 0.0, y: 0.0, width, height };
                let ViewBoxTransform { x, y, scale } = makeViewBoxTransform(&viewBoxRect, &tile);
                [scale, 0.0, 0.0, scale, x, y]
            }
            _ if get("patternContentUnits") == Some("objectBoundingBox") => [box_.width, 0.0, 0.0, box_.height, 0.0, 0.0],
            _ => matrix::create(),
        };

        let key = (id.to_string(), [width, height, transform[0], transform[3]].map(f64::to_bits));
        let scene = match patternUse.scenes.get(&key) {
            Some(scene) => scene.clone(),
            None => {
                let content = Group::new();
                let mut style = ElementStyle::default();
                self.parseAttributes(Some(contents), &content, &mut style, false, false);
                content.tfMut().setLocalTransform(&transform);
                for child in &contents.childNodes {
                    if let XMLNode::Element(child) = child {
                        self._parseNode(child, (&content, &style), &mut Vec::new(), None, false, false);
                    }
                }
                patternUse.ids.push(id.to_string());
                self.applyDefs(patternUse);
                patternUse.ids.pop();

                let scene = Group::new();
                scene.add(&content);
                // A map is usually painted larger than it is written, and can be zoomed. So a small tile gets more pixels.
                let size = mathMax(width, height);
                let dpr = mathMin(mathMax(2.0, mathMin(8.0, 256.0 / size)), 2048.0 / size);
                let scene = Rc::new(SceneImage { scene, width, height, dpr });
                patternUse.scenes.insert(key, scene.clone());
                scene
            }
        };

        // The image has whole pixels.
        let pixels = |length: f64| mathMax(1.0, (length * scene.dpr).round());
        let patternTransform = get("patternTransform").and_then(parseTransform).unwrap_or_else(matrix::create);
        let [a, b, c, d, x, y] = matrix::mul(&patternTransform, &[1.0, 0.0, 0.0, 1.0, x, y]);
        let scaleX = a.hypot(b);
        let scaleY = (a * d - b * c) / scaleX;
        // (NaN if `scaleX` is 0)
        if !(scaleY != 0.0 && scaleY.is_finite() && scaleX.is_finite()) {
            return None;
        }
        let (pixelsX, pixelsY) = (pixels(width), pixels(height));
        Some(
            obj! {
                image: Value::Native(scene),
                repeat: "repeat",
                x: x,
                y: y,
                rotation: b.atan2(a),
                scaleX: scaleX * width / pixelsX,
                scaleY: scaleY * height / pixelsY
            }
            .into(),
        )
    }
}

/// The patterns that are being made, from the outer one to the inner one, and the tiles that exist
#[derive(Default)]
struct PatternUse {
    ids: Vec<String>,
    scenes: HashMap<(String, [u64; 4]), Rc<SceneImage>>,
}

const MAX_PATTERN_DEPTH: usize = 3;

/// upstream: `paintServerParsers[nodeName]`
fn paintServerParser(nodeName: SVGNodeTagLower, xmlNode: &XMLElement) -> Option<Value> {
    let number = |name: &str, default: &str| parseInt(attribute(xmlNode, name).unwrap_or(default));
    let mut gradient = match nodeName {
        // TODO:
        // Support that x1,y1,x2,y2 are not declared lineargradient but in node.
        "lineargradient" => obj! {
            type: "linear",
            x: number("x1", "0"),
            y: number("y1", "0"),
            x2: number("x2", "10"),
            y2: number("y2", "0")
        },
        // TODO:
        // Support that x1,y1,x2,y2 are not declared radialgradient but in node.
        // TODO:
        // Support fx, fy, fr.
        "radialgradient" => obj! {
            type: "radial",
            x: number("cx", "0"),
            y: number("cy", "0"),
            r: number("r", "0")
        },
        // 'pattern': see `_parsePattern`
        _ => return None,
    };

    // upstream: `parsePaintServerUnit`
    gradient.set("global", xmlNode.getAttribute("gradientUnits") == Some("userSpaceOnUse"));

    gradient.set("colorStops", parseGradientColorStops(xmlNode));

    Some(gradient.into())
}

fn parseGradientColorStops(xmlNode: &XMLElement) -> Vec<Value> {
    let mut colorStops = Vec::new();

    for stop in &xmlNode.childNodes {
        let XMLNode::Element(stop) = stop else { continue };
        // there might be some other irrelevant tags used by editor.
        if !stop.nodeName.eq_ignore_ascii_case("stop") {
            continue;
        }
        let offset = match attribute(stop, "offset") {
            // percentage
            Some(offsetStr) if offsetStr.find('%').is_some_and(|index| index > 0) => parseInt(offsetStr) / 100.0,
            // number from 0 to 1
            Some(offsetStr) => parseFloat(offsetStr),
            None => 0.0,
        };

        // <stop style="stop-color:red"/> has higher priority than
        // <stop stop-color="red"/>
        let mut styleVals = Object::new();
        parseInlineStyle(stop, &mut Object::new(), &mut styleVals);
        let stopColor = styleVals.at("stopColor").as_str().or(attribute(stop, "stop-color")).unwrap_or("#000000");
        let mut stopColor = Value::str(stopColor);
        // (Upstream looks for `styleVals.stopOpacity` first, which `parseInlineStyle` never sets.)
        if let Some(stopOpacity) = attribute(stop, "stop-opacity") {
            let rgba = stopColor.as_str().and_then(colorTool::parse);
            if let Some(mut rgba) = rgba.filter(|rgba| rgba[3] != 0.0) {
                rgba[3] *= colorTool::parseCssFloat(stopOpacity);
                stopColor = colorTool::stringify(&rgba, "rgba").into();
            }
        }

        colorStops.push(obj! { offset: offset, color: stopColor }.into());
    }

    colorStops
}

/// `parseInt(text, 10)`
fn parseInt(text: &str) -> f64 {
    let text = text.trim_start();
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    text[..text.len() - digits.len() + end].parse().unwrap_or(f64::NAN)
}

fn inheritStyle(parent: &ElementStyle) -> ElementStyle {
    ElementStyle { __inheritedStyle: parent.__inheritedStyle.clone(), __selfStyle: None }
}

fn parsePoints(pointsString: &str) -> Points {
    let list = splitNumberSequence(pointsString);
    Rc::new(list.chunks(2).map(|point| [point[0], point.get(1).copied().unwrap_or(f64::NAN)]).collect())
}

fn applyTextAlignment(text: &El, parentStyle: &ElementStyle) {
    if let Some(parentSelfStyle) = &parentStyle.__selfStyle {
        let zrTextBaseline = match parentSelfStyle.at("textBaseline").as_str().unwrap_or("") {
            // FIXME: 'auto' means the value is the dominant-baseline of the script to
            // which the character belongs - i.e., use the dominant-baseline of the parent.
            "" | "auto" | "baseline" => "alphabetic",
            "before-edge" | "text-before-edge" => "top",
            "after-edge" | "text-after-edge" => "bottom",
            "central" | "mathematical" => "middle",
            textBaseline => textBaseline,
        };
        text.style.borrow_mut().set("textBaseline", Value::str(zrTextBaseline));
    }

    // PENDING:
    // canvas `direction` is an experimental attribute.
    // so we do not support SVG direction "rtl" for text-anchor yet.
    let textAlign = parentStyle.__inheritedStyle.at("textAlign");
    if textAlign.truthy() {
        text.style.borrow_mut().set("textAlign", if textAlign.is("middle") { "center".into() } else { textAlign.clone() });
    }
}

// Support `fill:url(#someId)`.
/// upstream: `/^url\(\s*#(.*?)\)/`
fn urlOf(str: &str) -> Option<&str> {
    let url = str.strip_prefix("url(")?.trim_start().strip_prefix('#')?.split_once(')')?.0;
    Some(url.trim())
}

fn getFillStrokeStyle(el: &El, method: &'static str, str: &str, defsUsePending: &mut DefsUsePending) -> Value {
    if let Some(url) = urlOf(str) {
        defsUsePending.push((el.clone(), method, url.to_string()));
        return Value::Undefined;
    }
    // SVG fill and stroke can be 'none'.
    if str == "none" {
        return Value::Null;
    }
    Value::str(str)
}

// value can be like:
// '2e-4', 'l.5.9' (ignore 0), 'M-10-10', 'l-2.43e-1,34.9983',
// 'l-.5E1,54', '121-23-44-11' (no delimiter)
// PENDING: here continuous commas are treat as one comma, but the
// browser SVG parser treats this by printing error.
fn splitNumberSequence(rawStr: &str) -> Vec<f64> {
    numbers(rawStr)
}
// Most of the values can be separated by comma and/or white space.
// const DILIMITER_REG = /[\s,]+/;

const DEGREE_TO_ANGLE: f64 = std::f64::consts::PI / 180.0;

/// The types and the values of the operations.
///
/// upstream: `/(translate|scale|rotate|skewX|skewY|matrix)\(([\-\s0-9\.eE,]*)\)/g`
fn transformOps(transform: &str) -> Vec<(&'static str, &str)> {
    let mut ops = Vec::new();
    for (index, _) in transform.match_indices('(') {
        let types = ["translate", "scale", "rotate", "skewX", "skewY", "matrix"];
        let type_ = types.into_iter().find(|type_| transform[..index].ends_with(type_));
        let value = transform[index + 1..].split_once(')').map(|(value, _)| value);
        let isAllowed = |c: char| c.is_whitespace() || c.is_ascii_digit() || matches!(c, '-' | '.' | 'e' | 'E' | ',');
        if let (Some(type_), Some(value)) = (type_, value.filter(|value| value.chars().all(isAllowed))) {
            ops.push((type_, value));
        }
    }
    ops
}

fn parseTransformAttribute(xmlNode: &XMLElement, node: &Element) {
    if let Some(mt) = attribute(xmlNode, "transform").and_then(parseTransform) {
        node.tfMut().setLocalTransform(&mt);
    }
}

fn parseTransform(transform: &str) -> Option<MatrixArray> {
    let mut mt: Option<MatrixArray> = None;

    for (type_, value) in transformOps(transform).into_iter().rev() {
        let valueArr = splitNumberSequence(value);
        let first = valueArr.first().copied().unwrap_or(f64::NAN);
        let value = |index: usize, default: f64| valueArr.get(index).copied().unwrap_or(default);
        let m = mt.unwrap_or_else(matrix::create);
        mt = Some(match type_ {
            "translate" => matrix::translate(&m, [first, value(1, 0.0)] as VectorArray),
            "scale" => matrix::scale(&m, [first, value(1, first)]),
            // TODO: zrender use different hand in coordinate system.
            "rotate" => matrix::rotate(&m, -first * DEGREE_TO_ANGLE, [value(1, 0.0), value(2, 0.0)]),
            "skewX" => matrix::mul(&[1.0, 0.0, (first * DEGREE_TO_ANGLE).tan(), 1.0, 0.0, 0.0], &m),
            "skewY" => matrix::mul(&[1.0, (first * DEGREE_TO_ANGLE).tan(), 0.0, 1.0, 0.0, 0.0], &m),
            _ => [0, 1, 2, 3, 4, 5].map(|index| value(index, f64::NAN)),
        });
    }
    mt
}

/// The name and the value of each style.
///
/// upstream: `/([^\s:;]+)\s*:\s*([^:;]+)/g`
// Value may contain space.
fn styles(style: &str) -> Vec<(&str, &str)> {
    let mut result = Vec::new();
    let mut rest = style;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == ':' || c == ';');
        let name = &rest[..rest.find(|c: char| c.is_whitespace() || c == ':' || c == ';').unwrap_or(rest.len())];
        if name.is_empty() {
            return result;
        }
        rest = &rest[name.len()..];
        let Some(afterColon) = rest.trim_start().strip_prefix(':') else { continue };
        let untrimmed = &afterColon[..afterColon.find([':', ';']).unwrap_or(afterColon.len())];
        if untrimmed.is_empty() {
            continue;
        }
        let value = untrimmed.trim_start();
        // A value that is only white space is the last character of it.
        let last = untrimmed.char_indices().last().map_or(0, |(index, _)| index);
        result.push((name, if value.is_empty() { &untrimmed[last..] } else { value }));
        rest = &afterColon[untrimmed.len()..];
    }
}

fn parseInlineStyle(xmlNode: &XMLElement, inheritableStyleResult: &mut Object, selfStyleResult: &mut Object) {
    let Some(style) = attribute(xmlNode, "style") else { return };

    for (svgStlAttr, value) in styles(style) {
        let zrAttr = |map: &[(&str, &'static str)]| map.iter().find(|(known, _)| *known == svgStlAttr).map(|known| known.1);
        if let Some(zrInheritableStlAttr) = zrAttr(&INHERITABLE_STYLE_ATTRIBUTES_MAP) {
            inheritableStyleResult.set(zrInheritableStlAttr, Value::str(value));
        }
        if let Some(zrSelfStlAttr) = zrAttr(&SELF_STYLE_ATTRIBUTES_MAP) {
            selfStyleResult.set(zrSelfStlAttr, Value::str(value));
        }
    }
}

fn parseAttributeStyle(xmlNode: &XMLElement, inheritableStyleResult: &mut Object, selfStyleResult: &mut Object) {
    for (svgAttrName, zrAttr) in INHERITABLE_STYLE_ATTRIBUTES_MAP {
        if let Some(attrValue) = xmlNode.getAttribute(svgAttrName) {
            inheritableStyleResult.set(zrAttr, Value::str(attrValue));
        }
    }
    for (svgAttrName, zrAttr) in SELF_STYLE_ATTRIBUTES_MAP {
        if let Some(attrValue) = xmlNode.getAttribute(svgAttrName) {
            selfStyleResult.set(zrAttr, Value::str(attrValue));
        }
    }
}

pub fn makeViewBoxTransform(viewBoxRect: &BoundingRect, boundingRect: &BoundingRect) -> ViewBoxTransform {
    let scaleX = boundingRect.width / viewBoxRect.width;
    let scaleY = boundingRect.height / viewBoxRect.height;
    let scale = mathMin(scaleX, scaleY);
    // preserveAspectRatio 'xMidYMid'

    ViewBoxTransform {
        scale,
        x: -(viewBoxRect.x + viewBoxRect.width / 2.0) * scale + (boundingRect.x + boundingRect.width / 2.0),
        y: -(viewBoxRect.y + viewBoxRect.height / 2.0) * scale + (boundingRect.y + boundingRect.height / 2.0),
    }
}

/// None if `xml` has no `svg` as its root, for which upstream throws an error.
pub fn parseSVG(xml: &str, opt: &SVGParserOption) -> Option<SVGParserResult> {
    let svg = parseXML(xml)?;
    // (Upstream adds to `undefined` if a `tspan` is not in a `text`, which is NaN.)
    let mut parser = SVGParser {
        _defs: HashMap::new(),
        _patterns: HashMap::new(),
        _defsUsePending: Vec::new(),
        _textX: f64::NAN,
        _textY: f64::NAN,
    };
    Some(parser.parse(&svg, opt))
}

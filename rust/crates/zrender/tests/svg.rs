//! Compares with what upstream makes of SVG. `Oracle/dump-zrender.js` writes `fixtures/svg.json`.

use jsvalue::{obj, parse, Object, Value};
use std::rc::Rc;
use zrender::graphic::SceneImage;
use zrender::tool::parse_svg::{parseSVG, parseXML, SVGParserOption, XMLElement, XMLNode};
use zrender::tool::path::{clonePath, createFromString, extendFromString};
use zrender::El;

fn fixture(name: &str) -> Vec<Value> {
    let path = format!("{}/tests/fixtures/svg.json", env!("CARGO_MANIFEST_DIR"));
    parse(&std::fs::read_to_string(path).unwrap()).unwrap().get(name).as_array().unwrap().to_vec()
}

/// The first difference. The members of `expected` that are null can be missing in `actual`.
fn difference(actual: &Value, expected: &Value, at: &str) -> Option<String> {
    let same = match (actual, expected) {
        (Value::Num(a), Value::Num(b)) => (a - b).abs() <= 1e-9 * a.abs().max(1.0),
        // The fixture has a string for a number that JSON does not have.
        (Value::Num(a), Value::Str(b)) => jsvalue::num_to_string(*a) == **b,
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            return a.iter().zip(b.iter()).enumerate().find_map(|(i, (a, b))| difference(a, b, &format!("{at}[{i}]")));
        }
        (Value::Object(a), Value::Object(b)) => {
            let mut keys = b.keys().chain(a.keys().filter(|key| !b.contains_key(key)));
            return keys.find_map(|key| difference(a.at(key), b.at(key), &format!("{at}.{key}")));
        }
        _ => actual.is_nullish() && expected.is_nullish() || actual == expected,
    };
    (!same).then(|| format!("{at}: {} instead of {}", actual.to_json(), expected.to_json()))
}

fn dom(node: &XMLElement) -> Value {
    let attributes = node.attributes.iter().map(|(name, value)| vec![Value::str(name), Value::str(value)].into());
    let children = node.childNodes.iter().map(|child| match child {
        XMLNode::Element(child) => dom(child),
        XMLNode::Text(text) => Value::str(text),
    });
    let (attributes, children): (Vec<Value>, Vec<Value>) = (attributes.collect(), children.collect());
    vec![Value::str(node.nodeName), attributes.into(), children.into()].into()
}

const STYLE_KEYS: [&str; 30] = [
    "fill", "stroke", "lineWidth", "opacity", "fillOpacity", "strokeOpacity", "shadowBlur", "shadowColor", "shadowOffsetX",
    "shadowOffsetY", "lineDash", "lineDashOffset", "strokeFirst", "decal", "text", "x", "y", "font", "textAlign",
    "textBaseline", "image", "width", "height", "fontSize", "fontFamily", "fontWeight", "fontStyle", "lineCap", "lineJoin",
    "miterLimit",
];

fn typeOf(el: &El) -> Value {
    if el.isGroup() { "group".into() } else { el.type_.clone().into() }
}

fn tree(el: &El) -> Value {
    let rect = |el: El| ["x", "y", "width", "height"].map(|key| el.shapeValue(key)).to_vec();
    // (Upstream gives a group only the styles that it reads.)
    let style = |key: &'static str| (key, if el.isGroup() { el.style().at(key).clone() } else { el.styleValue(key) });
    let mut node = obj! {
        type: typeOf(el),
        style: STYLE_KEYS.map(style).into_iter().collect::<Object>(),
        transform: el.getLocalTransform().to_vec(),
        silent: el.silent.get(),
        ignore: el.ignore.get(),
        invisible: el.invisible.get(),
        clip: el.getClipPath().map_or(Value::Null, |clipPath| rect(clipPath).into())
    };
    if el.isGroup() {
        node.set("children", el.children().iter().map(tree).collect::<Vec<Value>>());
    } else if el.asPath().is_some() {
        node.set("path", el.getUpdatedPathProxy().data.to_vec());
    }
    node.into()
}

#[test]
fn xml() {
    for case in fixture("xml") {
        let actual = dom(&parseXML(case.at(0).as_str().unwrap()).unwrap());
        assert_eq!(difference(&actual, case.at(1), "svg"), None, "{}", case.at(0).to_json());
    }
}

/// Upstream leaves an error to the browser. Here the document ends in front of it.
#[test]
fn wrongXML() {
    let nodes = |text: &str| parseXML(text).map(|svg| dom(&svg).to_json());
    let without_svg = [
        "", "text", "<", "<svg", "<svg a", "<svg a=", "<svg a='", "<html/>", "<!DOCTYPE svg [", "<!--", "</svg>", "<>",
    ];
    for text in without_svg {
        assert_eq!(nodes(text), None, "{text}");
    }
    for (text, expected) in [
        ("<svg><g><a/>", r#"["svg",[],[["g",[],[["a",[],[]]]]]]"#),
        ("<svg><g></svg>", r#"["svg",[],[["g",[],[]]]]"#),
        ("<svg><a b=c/></svg>", r#"["svg",[],[]]"#),
        ("<svg>&nbsp; &#x110000; &</svg>", r#"["svg",[],["&nbsp; &#x110000; &"]]"#),
        ("<svg/><svg a='1'/>", r#"["svg",[],[]]"#),
    ] {
        assert_eq!(nodes(text).as_deref(), Some(expected), "{text}");
    }
}

/// Entities that contain each other do not grow without a limit.
#[test]
fn nestedEntities() {
    let mut text = String::from("<!DOCTYPE svg [<!ENTITY e0 \"0123456789\">");
    for i in 1..40 {
        text += &format!("<!ENTITY e{i} \"{}\">", format!("&e{};", i - 1).repeat(10));
    }
    text += "]><svg a=\"&e39;\"/>";
    assert!(parseXML(&text).unwrap().getAttribute("a").unwrap().len() < 0x100000);
}

#[test]
fn parsed() {
    for case in fixture("parsed") {
        let opt = case.get("opt");
        let opt = SVGParserOption {
            width: opt.get("width").as_f64(),
            height: opt.get("height").as_f64(),
            ignoreViewBox: opt.get("ignoreViewBox").truthy(),
            ignoreRootClip: opt.get("ignoreRootClip").truthy(),
        };
        let result = parseSVG(case.get("text").as_str().unwrap(), &opt).unwrap();
        let named = result.named.iter().map(|item| {
            let isFrom = |known: &_| item.namedFrom.as_ref().is_some_and(|from| Rc::ptr_eq(from, known));
            let namedFrom = result.named.iter().position(isFrom).map_or(-1.0, |index| index as f64);
            Value::from(vec![item.name.clone().into(), item.svgNodeTagLower.into(), typeOf(&item.el), namedFrom.into()])
        });
        let number = |number: Option<f64>| number.map_or(Value::Null, Value::from);
        let actual = obj! {
            text: case.get("text").clone(),
            opt: case.get("opt").clone(),
            root: tree(&result.root),
            width: number(result.width),
            height: number(result.height),
            viewBoxRect: result.viewBoxRect.map_or(Value::Null, |rect| vec![rect.x, rect.y, rect.width, rect.height].into()),
            viewBoxTransform: result
                .viewBoxTransform
                .map_or(Value::Null, |t| obj! { x: t.x, y: t.y, scale: t.scale }.into()),
            named: named.collect::<Vec<_>>()
        };
        let difference = difference(&actual.into(), &case, "");
        assert!(difference.is_none(), "{}\nin {}", difference.unwrap(), case.get("text").as_str().unwrap());
    }
}

#[test]
fn clones() {
    let text = "<svg><g transform=\"translate(5,6)rotate(10)\"><path d=\"M1 2L3 4\" fill=\"red\" transform=\"scale(2 3)\"/>\
        <path d=\"M0 0H9\" stroke=\"blue\"/></g><path d=\"M1 1V9\"/></svg>";
    for (expected, toLocal) in fixture("clones").iter().zip([false, true]) {
        let root = parseSVG(text, &SVGParserOption::default()).unwrap().root;
        let mut paths = Vec::new();
        root.traverse(&mut |el| {
            if !el.isGroup() {
                el.attr(&obj! { z: 3, z2: 4, zlevel: 5 });
                let clone = clonePath(el, toLocal);
                let levels = [clone.z.get(), clone.z2.get(), clone.zlevel.get()];
                paths.push([tree(&clone)].into_iter().chain(levels.map(Value::from)).collect::<Vec<_>>().into());
            }
            false
        });
        assert_eq!(difference(&Value::Array(Rc::new(paths)), expected, "paths"), None);
    }
}

#[test]
fn extended() {
    let string = "M10 10h5v5l-5 5z";
    let new = extendFromString(string);
    let (a, b) = (new(), new());
    assert!(!a.is(&b));
    assert_eq!(a.getUpdatedPathProxy().data, createFromString(string).getUpdatedPathProxy().data);
}

/// What an element is filled with if that is a pattern: the numbers of the pattern and its tile
fn patternOf(el: &El) -> Option<([f64; 5], Rc<SceneImage>)> {
    let fill = el.styleValue("fill");
    let image = fill.get("image").native::<SceneImage>()?;
    assert!(fill.get("repeat").is("repeat"));
    // The scale without that of the pixels
    let pixels = [image.width, image.height].map(|length| (length * image.dpr).round());
    let [x, y, rotation, scaleX, scaleY] =
        ["x", "y", "rotation", "scaleX", "scaleY"].map(|key| fill.get(key).as_f64().unwrap());
    Some(([x, y, rotation, scaleX * pixels[0] / image.width, scaleY * pixels[1] / image.height], image))
}

/// The elements with a shape in `svg`, in order
fn shapes(svg: &str) -> Vec<El> {
    let mut shapes = Vec::new();
    parseSVG(svg, &SVGParserOption::default()).unwrap().root.traverse(&mut |el| {
        if !el.isGroup() {
            shapes.push(el.clone());
        }
        false
    });
    shapes
}

fn assertNear(actual: &[f64], expected: &[f64]) {
    assert_eq!(actual.len(), expected.len());
    assert!(actual.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-9), "{actual:?} instead of {expected:?}");
}

/// Upstream paints nothing where an SVG has a pattern: `patternParser` is a TODO there. The numbers are those of the
/// specification, https://www.w3.org/TR/SVG11/pservers.html#Patterns
#[test]
fn patterns() {
    // Lengths of the user space, declared behind its use and outside of <defs>
    let hatch = r##"<svg><path d="M10 20h100v50h-100z" fill="url(#hatch)" stroke="url(#hatch)"/>
        <pattern id="hatch" patternUnits="userSpaceOnUse" x="3" y="4" width="8" height="6"
            patternTransform="translate(1 2) rotate(90) scale(2)" fill="blue">
            <rect width="8" height="6"/><path d="M0 0L8 6" stroke="red"/>
        </pattern></svg>"##;
    let shape = &shapes(hatch)[0];
    let (numbers, image) = patternOf(shape).unwrap();
    // The corner (3, 4) of the tile, scaled to (6, 8), turned to (-8, 6) and moved by (1, 2)
    assertNear(&numbers, &[-7.0, 8.0, std::f64::consts::FRAC_PI_2, 2.0, 2.0]);
    assert_eq!([image.width, image.height, image.dpr], [8.0, 6.0, 8.0]);
    assert!(Rc::ptr_eq(&image, &shape.styleValue("stroke").get("image").native::<SceneImage>().unwrap()));
    let contents = image.scene.children()[0].children();
    assert_eq!(contents.len(), 2);
    assert!(contents[0].styleValue("fill").is("blue") && contents[1].styleValue("stroke").is("red"));

    // Parts of the box of the shape, which is the default. Two shapes of the same size share a tile.
    let boxes = r##"<svg><defs><pattern id="p" x="10%" y=".5" width=".25" height="50%"><circle r="3" fill="red"/></pattern></defs>
        <rect x="10" y="20" width="100" height="40" fill="url(#p)" stroke="red" stroke-width="9"/>
        <rect width="100" height="40" fill="url(#p)"/><rect width="200" height="40" fill="url(#p)"/></svg>"##;
    let found: Vec<_> = shapes(boxes).iter().map(|el| patternOf(el).unwrap()).collect();
    assertNear(&found[0].0, &[20.0, 40.0, 0.0, 1.0, 1.0]);
    assertNear(&found[1].0, &[10.0, 20.0, 0.0, 1.0, 1.0]);
    assert_eq!([found[0].1.width, found[0].1.height, found[2].1.width], [25.0, 20.0, 50.0]);
    assert!(Rc::ptr_eq(&found[0].1, &found[1].1) && !Rc::ptr_eq(&found[0].1, &found[2].1));

    // The contents in parts of the box, or in a view box, and what comes from another pattern
    let units = r##"<svg><pattern id="a" width=".5" height=".5" patternContentUnits="objectBoundingBox">
            <rect width=".1" height=".1"/></pattern>
        <pattern id="b" xlink:href="#a" viewBox="10 0 10 10"/>
        <pattern id="c" href="#b" width="1"/>
        <rect width="100" height="40" fill="url(#a)"/><rect width="100" height="40" fill="url(#b)"/>
        <rect width="100" height="40" fill="url(#c)"/></svg>"##;
    let found: Vec<_> = shapes(units).iter().map(|el| patternOf(el).unwrap().1).collect();
    let transform = |image: &SceneImage| image.scene.children()[0].getLocalTransform();
    assertNear(&transform(&found[0]), &[100.0, 0.0, 0.0, 40.0, 0.0, 0.0]);
    assertNear(&transform(&found[1]), &[2.0, 0.0, 0.0, 2.0, -5.0, 0.0]);
    assertNear(&[found[2].width, found[2].height], &[100.0, 20.0]);
}

/// A pattern that paints nothing or can not be painted leaves the shape without a fill, as upstream does with all of them.
#[test]
fn patternsWithoutATile() {
    for (attributes, contents) in [
        (r#"width="1""#, "<rect/>"),
        (r#"width="0" height="1""#, "<rect/>"),
        (r#"width="-1" height="1""#, "<rect/>"),
        (r#"width="a" height="1""#, "<rect/>"),
        (r#"width="1e999" height="1""#, "<rect/>"),
        (r#"width="1" height="1""#, ""),
        (r#"width="1" height="1" viewBox="0 0 0 5""#, "<rect/>"),
        (r#"width="1" height="1" patternTransform="scale(0)""#, "<rect/>"),
        (r##"width="1" href="#p""##, "<rect/>"),
    ] {
        let svg = format!(r##"<svg><pattern id="p" {attributes}>{contents}</pattern><rect width="9" height="9" fill="url(#p)"/></svg>"##);
        assert!(shapes(&svg)[0].styleValue("fill").is_nullish(), "{svg}");
    }
    // A line has no box.
    let line = r##"<svg><pattern id="p" width="1" height="1"><rect/></pattern><path d="M0 0H9" stroke="url(#p)"/></svg>"##;
    assert!(shapes(line)[0].styleValue("stroke").is_nullish());
}

/// A pattern in itself ends, and so do patterns that use each other very often.
#[test]
fn patternsInPatterns() {
    let mut svg = String::from("<svg>");
    for i in 0..40 {
        let rects = (1..30).map(|n| format!(r##"<rect width="{n}" height="9" fill="url(#p{})"/>"##, (i + 1) % 40));
        svg += &format!(r#"<pattern id="p{i}" width=".5" height=".5">{}</pattern>"#, rects.collect::<String>());
    }
    svg += r##"<pattern id="self" width="1" height="1"><rect width="5" height="5" fill="url(#self)"/></pattern>
        <rect width="9" height="9" fill="url(#self)"/><rect width="9" height="9" fill="url(#p0)"/></svg>"##;
    let shapes = shapes(&svg);
    let inner = |el: &El| patternOf(el).map(|(_, image)| image.scene.children()[0].children()[0].clone());
    assert!(inner(&inner(&shapes[0]).unwrap()).is_none());
    assert!(inner(&inner(&shapes[1]).unwrap()).is_some());
}

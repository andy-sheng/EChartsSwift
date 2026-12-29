//! Compares with what upstream makes of SVG. `Oracle/dump-zrender.js` writes `fixtures/svg.json`.

use jsvalue::{obj, parse, Object, Value};
use std::rc::Rc;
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

use jsvalue::{num_to_string, parse, str_to_number, Object, Value};

#[test]
fn numbers_are_written_like_in_javascript() {
    for (n, s) in [
        (0.0, "0"), (-0.0, "0"), (1.0, "1"), (-1.5, "-1.5"), (100.0, "100"), (123456.789, "123456.789"),
        (1e21, "1e+21"), (1e20, "100000000000000000000"), (1.5e300, "1.5e+300"), (1e-6, "0.000001"),
        (1e-7, "1e-7"), (1.25e-9, "1.25e-9"), (0.1 + 0.2, "0.30000000000000004"), (f64::NAN, "NaN"),
        (f64::NEG_INFINITY, "-Infinity"),
    ] {
        assert_eq!(num_to_string(n), s);
    }
}

#[test]
fn strings_are_read_like_in_javascript() {
    for (s, n) in [("", 0.0), (" 12 ", 12.0), ("1.", 1.0), (".5", 0.5), ("-3e2", -300.0), ("0x1F", 31.0), ("0b11", 3.0),
                   ("Infinity", f64::INFINITY)] {
        assert_eq!(str_to_number(s), n, "{s}");
    }
    for s in ["12px", "inf", "nan", "1 2", "0xg", "-", "infinity"] {
        assert!(str_to_number(s).is_nan(), "{s}");
    }
}

#[test]
fn json_round_trip() {
    let text = r#"{"b":[1,-2.5,true,null,"a\"\\\n中😀"],"a":{"x":{}},"e":[]}"#;
    assert_eq!(parse(text).unwrap().to_json(), text);
    assert_eq!(parse(r#""\u4e2d\ud83d\ude00\/""#).unwrap().as_str(), Some("中😀/"));
    assert_eq!(parse(r#""\ud83d!""#).unwrap().as_str(), Some("\u{fffd}!"));
}

#[test]
fn bad_json_is_an_error() {
    for text in ["", "{", "[1,]", "{\"a\"}", "{a:1}", "tru", "\"abc", "1 2", "[1 2]", "\"\\x\"", "-", "\"\\u12"] {
        assert!(parse(text).is_err(), "{text}");
    }
    assert!(parse(&"[".repeat(100_000)).is_err());
}

#[test]
fn a_clone_does_not_change_with_the_original() {
    let mut a = parse(r#"{"list":[1,2]}"#).unwrap();
    let b = a.clone();
    a.object_mut().unwrap().get_mut("list").unwrap().array_mut().unwrap().push(3.into());
    assert_eq!(a.get("list").at(2).as_f64(), Some(3.0));
    assert_eq!(*b.get("list").at(2), Value::Undefined);
}

#[test]
fn objects_keep_their_order_when_they_grow() {
    let mut o: Object = (0..40).map(|i| (format!("k{i}"), i)).collect();
    o.remove("k3");
    o.set("k5", "five");
    let keys: Vec<&str> = o.keys().map(|k| &**k).collect();
    assert_eq!(keys.len(), 39);
    assert_eq!(keys[..5], ["k0", "k1", "k2", "k4", "k5"]);
    assert_eq!(o.get("k39"), Some(&39.into()));
    assert_eq!(o.get("k5"), Some(&"five".into()));
    assert!(!o.contains_key("k3"));
}

#[test]
fn conversions() {
    let v = parse(r#"[1,null,"a",[2,3]]"#).unwrap();
    assert_eq!(v.to_js_string(), "1,,a,2,3");
    assert_eq!(parse("[5]").unwrap().to_number(), 5.0);
    assert_eq!(Value::Null.to_number(), 0.0);
    assert!(Value::Undefined.to_number().is_nan());
    assert!(!Value::Num(f64::NAN).truthy());
    assert!(parse("[]").unwrap().truthy());
}

#[test]
fn merges_like_zrender() {
    let merge = |target: &str, source: &str, overwrite: bool| {
        parse(target).unwrap().merge(&parse(source).unwrap(), overwrite).to_json()
    };
    // Two arrays by index, but not those in an object or in an array
    assert_eq!(merge(r#"["a","b","c"]"#, r#"["x"]"#, true), r#"["x","b","c"]"#);
    assert_eq!(merge(r#"["a"]"#, r#"["x","y"]"#, false), r#"["a","y"]"#);
    assert_eq!(merge(r#"[{"a":1,"b":[1,2]},[1,2]]"#, r#"[{"b":[3]},[3]]"#, true), r#"[{"a":1,"b":[3]},[3]]"#);
    assert_eq!(merge(r#"{"a":[1,2],"b":{"c":1}}"#, r#"{"a":[3],"b":{"c":2,"d":3}}"#, true), r#"{"a":[3],"b":{"c":2,"d":3}}"#);
    assert_eq!(merge(r#"{"a":[1,2],"b":{"c":1}}"#, r#"{"a":[3],"b":{"c":2,"d":3}}"#, false), r#"{"a":[1,2],"b":{"c":1,"d":3}}"#);
    // And anything else as a whole
    assert_eq!(merge(r#"["a","b"]"#, r#""x""#, true), r#""x""#);
    assert_eq!(merge(r#"["a","b"]"#, r#""x""#, false), r#"["a","b"]"#);
}

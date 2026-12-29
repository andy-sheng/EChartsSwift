//! The callbacks that the cases of `Oracle/charts` mark with `native(name, …)`: the same functions as there.

use std::f64::consts::PI;

use jsvalue::{obj, Func, Value};

fn point(value: &Value) -> [f64; 2] {
    [value.at(0).to_number(), value.at(1).to_number()]
}

/// `None` near the poles
fn mercator([lng, lat]: [f64; 2]) -> Option<[f64; 2]> {
    (lat.abs() <= 80.0).then(|| [lng / 180.0 * PI, -((90.0 + lat) * PI / 360.0).tan().ln()])
}

/// A projection stream like those of d3: it leaves out what is not on the map, and cuts lines at the meridian 105
fn cutStream(out: &Value) -> Value {
    let out = out.clone();
    let call = move |method: &str, args: &[Value]| (out.get(method).as_func().unwrap().0)(args);
    let last: std::rc::Rc<std::cell::Cell<Option<f64>>> = std::rc::Rc::default();
    let forward = |method: &'static str| {
        let call = call.clone();
        Value::func(move |_| call(method, &[]))
    };
    let (start, point) = (last.clone(), last);
    let (callStart, callPoint) = (call.clone(), call.clone());
    obj! {
        polygonStart: forward("polygonStart"),
        polygonEnd: forward("polygonEnd"),
        lineStart: Value::func(move |_| {
            start.set(None);
            callStart("lineStart", &[])
        }),
        lineEnd: forward("lineEnd"),
        point: Value::func(move |args| {
            let (lng, lat) = (args[0].to_number(), args[1].to_number());
            if point.replace(Some(lng)).is_some_and(|last| (last < 105.0) != (lng < 105.0)) {
                callPoint("lineEnd", &[]);
                callPoint("lineStart", &[]);
            }
            let [x, y] = mercator([lng, lat]).unwrap_or([f64::NAN; 2]);
            callPoint("point", &[x.into(), y.into()])
        }),
    }
    .into()
}

pub fn native(name: &str) -> Value {
    match name {
        "mercatorProject" => Value::func(|args| mercator(point(&args[0])).map(|point| point.to_vec()).into()),
        "mercatorUnproject" => Value::func(|args| {
            let [x, y] = point(&args[0]);
            vec![x * 180.0 / PI, 2.0 * 180.0 / PI * (-y).exp().atan() - 90.0].into()
        }),
        "cutStream" => Value::Func(Func(std::rc::Rc::new(|args| cutStream(&args[0])))),
        _ => panic!("unknown native callback {name}"),
    }
}

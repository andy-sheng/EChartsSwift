//! Merging of options, compared with what the real ECharts does (`Oracle/dump-echarts.js`).

mod common;

use common::{fixture, same};
use echarts::model::{topologicalTravel, LayoutMode};
use echarts::util::layout::{getLayoutRect, mergeLayoutParam};
use echarts::util::model::{compressBatches, mappingToExists, MappingToExistsMode};
use jsvalue::Value;
use zrender::core::BoundingRect;

fn call(name: &str, args: &Value) -> Value {
    let [a, b, c] = [args.at(0), args.at(1), args.at(2)];
    let list = |value: &Value| value.as_array().unwrap().to_vec();
    match name {
        "mappingToExists" => {
            let existings = list(a).into_iter().map(|item| item.is_object().then_some(item)).collect();
            let mode = match c.as_str().unwrap() {
                "normalMerge" => MappingToExistsMode::NormalMerge,
                "replaceMerge" => MappingToExistsMode::ReplaceMerge,
                _ => MappingToExistsMode::ReplaceAll,
            };
            let result = mappingToExists(existings, list(b), mode).into_iter().map(|item| {
                let key = |key: jsvalue::Str| if item.newOption.is_some() { Value::Str(key) } else { Value::Null };
                let (name, id) = (key(item.name.clone()), key(item.id.clone()));
                Value::from(vec![item.existing.into(), item.newOption.into(), item.brandNew.into(), name, id])
            });
            result.collect::<Vec<_>>().into()
        }
        "mergeLayoutParam" => {
            let mut target = a.as_object().unwrap().clone();
            let ignoreSize = [c.at(0).truthy(), c.at(1).truthy()];
            mergeLayoutParam(&mut target, b.as_object().unwrap(), LayoutMode { ignoreSize });
            target.into()
        }
        "getLayoutRect" => {
            let n = |key: &str| b.get(key).to_number();
            let container = BoundingRect::new(n("x"), n("y"), n("width"), n("height"));
            let rect = getLayoutRect(a.as_object().unwrap(), &container, c);
            let mut all = vec![rect.x, rect.y, rect.width, rect.height];
            all.extend(rect.margin);
            all.into()
        }
        "topologicalTravel" => {
            let targets: Vec<jsvalue::Str> = list(a).iter().map(|name| name.to_js_string().into()).collect();
            let mut order = Vec::new();
            topologicalTravel(&targets, |name| order.push(Value::Str(name.clone())));
            order.into()
        }
        "compressBatches" => compressBatches(&list(a), &list(b)).map(Value::from).to_vec().into(),
        other => panic!("no function {other}"),
    }
}

/// A member that is undefined is as good as none.
fn withoutUndefined(value: &Value) -> Value {
    match value {
        Value::Object(object) => {
            object.iter().filter(|(_, v)| !v.is_nullish()).map(|(k, v)| (k.clone(), withoutUndefined(v))).collect::<jsvalue::Object>().into()
        }
        Value::Array(list) => list.iter().map(withoutUndefined).collect::<Vec<_>>().into(),
        _ => value.clone(),
    }
}

#[test]
fn functions() {
    echarts::installAll();
    let mut errors = Vec::new();
    for (name, cases) in fixture("model").as_object().unwrap().iter() {
        for case in cases.as_array().unwrap() {
            let actual = withoutUndefined(&call(name, case.at(0)));
            let expected = withoutUndefined(case.at(1));
            if !same(&actual, &expected, 1e-14) {
                errors.push(format!("{name}{}:\n    {actual:?} instead of\n    {expected:?}", case.at(0).to_json()));
            }
        }
    }
    assert!(errors.is_empty(), "{} differ\n{}", errors.len(), errors[..errors.len().min(12)].join("\n"));
}

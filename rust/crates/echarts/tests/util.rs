//! Compares pure functions with those of the real ECharts. `Oracle/dump-echarts.js` writes `fixtures/util.json`.

mod common;

use common::{fixture, same};
use echarts::component::helper::sliderMove::{sliderMove, SliderHandleIndex};
use echarts::scale::ScaleTick;
use echarts::util::date::Date;
use echarts::util::format::*;
use echarts::util::number::*;
use echarts::util::regExp::RegExp;
use echarts::util::time::{self, primaryTimeUnits, TickTime, TimeUnit};
use jsvalue::{Object, Value};

/// A number, which is a string in the fixture if JSON does not have it.
fn n(value: &Value) -> f64 {
    value.to_number()
}

fn pair(value: &Value) -> [f64; 2] {
    [n(value.at(0)), n(value.at(1))]
}

fn list(value: &Value) -> Vec<f64> {
    value.as_array().unwrap().iter().map(n).collect()
}

fn unit(value: &Value) -> TimeUnit {
    *primaryTimeUnits.iter().find(|unit| value.is(unit.name())).unwrap()
}

fn call(name: &str, args: &Value) -> Value {
    let (a, b, c, d) = (args.at(0), args.at(1), args.at(2), args.at(3));
    let number = if a.is("NaN") || a.is("Infinity") { n(a).into() } else { a.clone() };
    match name {
        "linearMap" => linearMap(n(a), pair(b), pair(c), d.truthy()).into(),
        "parsePositionOption" => parsePercent(a, n(b), n(c)).into(),
        "parsePositionSizeOption" => parsePositionSizeOption(a, n(b), 0.0).into(),
        "isPositionSizeOptionPercent" => isPositionSizeOptionPercent(a).into(),
        "round" => round(n(a), n(b)).into(),
        "roundToString" => roundToString(n(a), n(b)).into(),
        "getPrecision" => getPrecision(n(a)).into(),
        "getPrecisionSafe" => getPrecisionSafe(n(a)).into(),
        "getPixelPrecision" => getPixelPrecision(pair(a), pair(b)).into(),
        "getAcceptableTickPrecision" => getAcceptableTickPrecision(pair(a), n(b), c.as_f64()).into(),
        "getPercentWithPrecision" => getPercentWithPrecision(&list(a), n(b) as usize, n(c) as i32).into(),
        "addSafe" => addSafe(n(a), n(b)).into(),
        "remRadian" => remRadian(n(a)).into(),
        "quantity" => quantity(n(a)).into(),
        "quantityExponent" => quantityExponent(n(a)).into(),
        "nice" => nice(n(a), match b {
            Value::Num(_) => NiceMode::Min,
            Value::Bool(true) => NiceMode::Round,
            _ => NiceMode::Default,
        }).into(),
        "quantile" => quantile(&list(a), n(b)).into(),
        "reformIntervals" => {
            let items = a.as_array().unwrap().iter().map(|item| {
                let item = list(item);
                IntervalItem { interval: [item[0], item[1]], close: [item[2] as i32, item[3] as i32] }
            });
            let to_value = |i: &IntervalItem| {
                vec![i.interval[0], i.interval[1], i.close[0] as f64, i.close[1] as f64].into()
            };
            let mut items: Vec<IntervalItem> = items.collect();
            reformIntervals(&mut items);
            items.iter().map(to_value).collect::<Vec<Value>>().into()
        }
        "regExpTest" => {
            let regExp = RegExp::new(a.as_str().unwrap(), b.as_str().unwrap()).unwrap();
            regExp.test(c.as_str().unwrap()).into()
        }
        "regExpIsValid" => RegExp::new(a.as_str().unwrap(), "").is_ok().into(),
        "numericToNumber" => numericToNumber(a).into(),
        "getLeastCommonMultiple" => getLeastCommonMultiple(a.as_f64(), b.as_f64()).into(),
        "sliderMove" => {
            let index = match d.as_f64() {
                None => SliderHandleIndex::All,
                Some(index) => SliderHandleIndex::Handle(index as usize),
            };
            let mut ends = pair(b);
            sliderMove(n(a), &mut ends, pair(c), index, args.at(4).as_f64(), args.at(5).as_f64());
            ends.to_vec().into()
        }
        "parseDate" => parseDate(a).0.into(),
        "timeFormat" => {
            let locale = echarts::core::locale::getLocale(d.as_str().unwrap());
            time::format(Date(n(a)), b.as_str().unwrap(), c.truthy(), locale.as_ref()).into()
        }
        "getUnitFromValue" => time::getUnitFromValue(a, b.truthy()).name().into(),
        "roundTime" => time::roundTime(Date(n(a)), unit(b), c.truthy()).0.into(),
        "leveledFormat" => {
            let time = a.get("time");
            let time = time.is_object().then(|| TickTime {
                level: n(time.get("level")) as usize,
                upperTimeUnit: unit(time.get("upperTimeUnit")),
                lowerTimeUnit: unit(time.get("lowerTimeUnit")),
            });
            let formatter = time::parseTimeAxisLabelFormatter(b);
            let tick = ScaleTick { time, ..ScaleTick::new(n(a.get("value"))) };
            time::leveledFormat(&tick, 0, &formatter, true, None).into()
        }
        "addCommas" => addCommas(&number).into(),
        "toCamelCase" => toCamelCase(a.as_str().unwrap(), b.truthy()).into(),
        "makeValueReadable" => makeValueReadable(&number, b.as_str().unwrap(), c.truthy()).into(),
        "formatTpl" => {
            let params: Vec<Object> = b.as_array().unwrap().iter().map(|p| p.as_object().unwrap().clone()).collect();
            formatTpl(a.as_str().unwrap(), &params, c.truthy()).into()
        }
        "convertToColorString" => {
            let default = if let Value::Str(s) = b { Some(s) } else { None };
            convertToColorString(a, default).into()
        }
        "getTooltipMarker" => getTooltipMarker(&TooltipMarkerOpt {
            color: a.get("color").as_str().unwrap(),
            extraCssText: a.get("extraCssText").as_str().unwrap_or(""),
            subItem: a.get("type").is("subItem"),
            richText: a.get("renderMode").is("richText"),
            markerId: a.get("markerId").as_str(),
        }),
        other => panic!("no function {other}"),
    }
}

#[test]
fn functions() {
    let mut errors = Vec::new();
    for (name, cases) in fixture("util").as_object().unwrap().iter() {
        for case in cases.as_array().unwrap() {
            let actual = call(name, case.at(0));
            if !same(&actual, case.at(1), 1e-14) {
                errors.push(format!("{name}{}: {actual:?} instead of {:?}", case.at(0).to_json(), case.at(1)));
            }
        }
    }
    assert!(errors.is_empty(), "{} differ\n{}", errors.len(), errors[..errors.len().min(30)].join("\n"));
}

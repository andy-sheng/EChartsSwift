//! Scales with random extents, compared with what the real ECharts does (`Oracle/dump-echarts.js`).

mod common;

use std::rc::Rc;

use common::{fixture, same};
use echarts::coord::axisNiceTicks::{scaleCalcNiceDirectly, ScaleCalcNiceMethodOpt};
use echarts::data::OrdinalMeta;
use echarts::scale::break_::{simplyParseBreakOption, ParamPruneByBreak, VisualAxisBreakType};
use echarts::scale::breakImpl::installScaleBreakHelper;
use echarts::scale::{
    parseNumber, BreakTicks, IntervalScale, LogScale, OrdinalScale, Scale, ScaleExtentKind, ScaleGetTicksOpt,
    ScaleMapperDepth, TimeScale, TimeScaleSetting,
};
use jsvalue::{obj, Object, Value};

fn number(value: &Value) -> f64 {
    value.to_number()
}

/// The numbers in a list of labels; a label that isn't a number stays.
fn numbers(labels: &Value) -> Value {
    let number = |label: &Value| {
        let value = label.as_str().and_then(|label| label.replace(',', "").parse::<f64>().ok());
        value.map_or_else(|| label.clone(), Value::from)
    };
    Value::from(labels.as_array().unwrap().iter().map(number).collect::<Vec<_>>())
}

fn run(about: &Value) -> Value {
    let pair = |key: &str| [number(about.get(key).at(0)), number(about.get(key).at(1))];
    let optional = |key: &str| about.get(key).as_f64();
    let breaks = about.get("breaks");
    let scale: Scale = match about.get("type").as_str().unwrap() {
        "interval" => IntervalScale::new(simplyParseBreakOption(&parseNumber, breaks)).into(),
        "log" => LogScale::new(optional("logBase"), breaks).into(),
        "time" => {
            let useUTC = about.get("useUTC").truthy();
            TimeScale::new(TimeScaleSetting { locale: Value::Null, useUTC, breakOption: breaks.clone() }).into()
        }
        _ => {
            let categories = about.get("categories").as_array().unwrap().to_vec();
            let meta = OrdinalMeta::new(categories, false, false, None);
            OrdinalScale::new(Rc::new(meta), Some([f64::INFINITY, f64::NEG_INFINITY])).into()
        }
    };
    if let Some(order) = about.get("sort").as_array() {
        scale.ordinal().unwrap().setSortInfo(Some(&order.iter().map(number).collect::<Vec<_>>()));
    }
    let extent = pair("extent");
    scale.setExtent(extent[0], extent[1]);
    scale.setBlank(about.get("blank").truthy());
    scaleCalcNiceDirectly(
        &scale,
        &ScaleCalcNiceMethodOpt {
            splitNumber: optional("splitNumber"),
            minInterval: optional("minInterval"),
            maxInterval: optional("maxInterval"),
            userInterval: optional("userInterval"),
            fixMinMax: [about.get("fixMinMax").at(0).truthy(), about.get("fixMinMax").at(1).truthy()],
            containShape: about.get("ctnShp").truthy(),
        },
    );
    if about.get("mapping").is_array() {
        let mapping = pair("mapping");
        scale.setExtent2(ScaleExtentKind::Mapping, mapping[0], mapping[1]);
    }

    let list = |values: Vec<Value>| Value::from(values);
    let ticks = scale.getTicks(ScaleGetTicksOpt::default());
    let tick = |tick: &echarts::scale::ScaleTick| {
        let time = tick.time.as_ref().map(|time| list(vec![time.level.into(), time.upperTimeUnit.name().into()]));
        list(vec![tick.value.into(), time.into(), tick.notNice.into(), tick.offInterval.into()])
    };
    let expanded = || {
        let ticks = scale.getTicks(ScaleGetTicksOpt { expandToNicedExtent: true, ..Default::default() });
        list(ticks.iter().map(|tick| tick.value.into()).collect())
    };
    let span = extent[1] - extent[0];
    let mut probe = vec![extent[0], extent[1], extent[0] + span / 3.0, extent[1] + span, 3.0];
    probe.retain(|value| value.is_finite());
    let each = |f: &dyn Fn(f64) -> Value| list(probe.iter().map(|value| f(*value)).collect());
    let mut result = obj! {
        extent: list(scale.getExtent().map(Value::from).to_vec()),
        ticks: list(ticks.iter().map(tick).collect()),
        labels: list(ticks.iter().map(|tick| scale.getLabel(tick).into()).collect()),
        expanded: if scale.time().is_some() { Value::Null } else { expanded() },
        minor: list(scale.getMinorTicks(number(about.get("minor"))).into_iter().map(Value::from).collect()),
        normalize: each(&|value| scale.normalize(value).into()),
        scale: list([0.0, 0.25, 0.5, 1.0, 1.5].map(|value| scale.scale(value).into()).to_vec()),
        contain: each(&|value| scale.contain(value).into()),
        transformIn: each(&|value| scale.transformIn(value, ScaleMapperDepth::Outermost).into()),
        transformOut: each(&|value| scale.transformOut(value, ScaleMapperDepth::Outermost).into()),
    };
    if breaks.is_array() {
        withBreaks(&scale, about, &mut result);
    }
    result.into()
}

/// What only the cases with axis breaks have
fn withBreaks(scale: &Scale, about: &Value, result: &mut Object) {
    let [min, max] = [0, 1].map(|index| number(about.get("extent").at(index)));
    let at = |part: f64| match about.get("type").is("log") {
        true => min * (max / min).powf(part),
        false => min + (max - min) * part,
    };
    let mut probe: Vec<f64> = [-0.1, 0.0, 0.13, 0.4, 0.77, 1.0, 1.3].map(at).to_vec();
    for brk in about.get("breaks").as_array().unwrap() {
        let [start, end] = ["start", "end"].map(|key| number(brk.get(key)));
        probe.extend([start, end, (start + end) / 2.0]);
    }
    let list = |values: Vec<Value>| Value::from(values);
    let values = |pruneByBreak, breakTicks| {
        let ticks = scale.getTicks(ScaleGetTicksOpt { expandToNicedExtent: false, pruneByBreak, breakTicks });
        let value = |tick: &echarts::scale::ScaleTick| {
            let brk = tick.break_.as_ref().map(|brk| {
                let type_ = if brk.type_ == VisualAxisBreakType::Vmin { "vmin" } else { "vmax" };
                list(vec![type_.into(), brk.parsedBreak.vmin.into(), brk.parsedBreak.vmax.into()])
            });
            list(vec![tick.value.into(), brk.into()])
        };
        list(ticks.iter().map(value).collect())
    };
    let each = |f: &dyn Fn(f64) -> f64| list(probe.iter().map(|value| f(*value).into()).collect());
    let depths = [ScaleMapperDepth::Outermost, ScaleMapperDepth::OutOfBreak, ScaleMapperDepth::Innermost];
    result.set("breakTicks", values(ParamPruneByBreak::Auto, BreakTicks::Insert));
    result.set("noPrune", values(ParamPruneByBreak::No, BreakTicks::Insert));
    result.set("preserve", values(ParamPruneByBreak::PreserveExtentBound, BreakTicks::Insert));
    result.set("onlyBreak", values(ParamPruneByBreak::Auto, BreakTicks::OnlyBreak));
    result.set("noBreak", values(ParamPruneByBreak::Auto, BreakTicks::None));
    result.set("breakNormalize", each(&|value| scale.normalize(value)));
    result.set("breakIn", depths.map(|depth| each(&|value| scale.transformIn(value, depth))).to_vec());
    result.set("breakOut", depths.map(|depth| each(&|value| scale.transformOut(value, depth))).to_vec());
}

#[test]
fn scales() {
    zrender::core::platform::setPlatformAPI(|api| api.getTime = Rc::new(|| 1000.0));
    installScaleBreakHelper();
    let cases = fixture("scale");
    let mut wrong = 0;
    for (index, case) in cases.as_array().unwrap().iter().enumerate() {
        let actual = run(case.at(0));
        for (key, expected) in case.at(1).as_object().unwrap().iter() {
            // A log label shows all digits of a power, whose last one depends on the maths library.
            let logLabels = &**key == "labels" && case.at(0).get("type").is("log");
            let equal = match logLabels {
                true => same(&numbers(actual.get(key)), &numbers(expected), 1e-12),
                false => same(actual.get(key), expected, 1e-12),
            };
            if !equal {
                wrong += 1;
                if wrong <= 8 {
                    println!("{index} {key}: {}\n  is {}\n  not {}", case.at(0).to_json(), actual.get(key).to_json(), expected.to_json());
                }
            }
        }
    }
    assert_eq!(wrong, 0);
}

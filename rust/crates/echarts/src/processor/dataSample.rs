// Ported from echarts/src/processor/dataSample.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;
use zrender::core::jsMath::round as mathRound;

use crate::core::StageHandler;

type Sampler = Rc<dyn Fn(&[f64]) -> f64>;

fn finite(value: f64) -> f64 {
    // NaN will cause illegal axis extent.
    if value.is_finite() { value } else { f64::NAN }
}

fn samplers(name: &str) -> Option<Sampler> {
    Some(match name {
        "average" => Rc::new(|frame| {
            let mut sum = 0.0;
            let mut count = 0.0;
            for value in frame.iter().filter(|value| !value.is_nan()) {
                sum += value;
                count += 1.0;
            }
            // Return NaN if count is 0
            if count == 0.0 { f64::NAN } else { sum / count }
        }),
        // Ignore NaN
        "sum" => Rc::new(|frame| frame.iter().filter(|value| !value.is_nan()).fold(0.0, |sum, value| sum + value)),
        "max" => Rc::new(|frame| finite(frame.iter().fold(f64::NEG_INFINITY, |max, value| if *value > max { *value } else { max }))),
        "min" => Rc::new(|frame| finite(frame.iter().fold(f64::INFINITY, |min, value| if *value < min { *value } else { min }))),
        // TODO
        // Median
        "nearest" => Rc::new(|frame| frame.first().copied().unwrap_or(f64::NAN)),
        _ => return None,
    })
}

fn indexSampler(frame: &[f64], _value: f64) -> usize {
    mathRound(frame.len() as f64 / 2.0) as usize
}

pub fn dataSample(seriesType: &'static str) -> StageHandler {
    StageHandler::series(Some(seriesType), |seriesModel, _, api, _| {
        let data = seriesModel.getData();
        let sampling = seriesModel.get("sampling");
        let count = data.count();
        // Only cartesian2d support down sampling. Disable it when there is few data.
        if count <= 10 || !sampling.truthy() {
            return;
        }
        let Some(coordSys) = seriesModel.coordinateSystem().filter(|coordSys| coordSys.type_() == "cartesian2d") else {
            return;
        };
        let Some(baseAxis) = coordSys.getBaseAxis() else { return };
        let Some(valueAxis) = coordSys.getOtherAxis(&baseAxis) else { return };
        let extent = baseAxis.getExtent();
        let dpr = api.getDevicePixelRatio();
        // Coordinste system has been resized
        let size = (extent[1] - extent[0]).abs() * if dpr == 0.0 || dpr.is_nan() { 1.0 } else { dpr };
        let rate = mathRound(count as f64 / size);

        if !rate.is_finite() || rate <= 1.0 {
            return;
        }
        let Some(valueDim) = data.mapDimension(&valueAxis.dim) else { return };
        let sampler = match &sampling {
            Value::Str(name) if *name == "lttb" => return seriesModel.setData(data.lttbDownSample(&valueDim, 1.0 / rate)),
            Value::Str(name) if *name == "minmax" => {
                return seriesModel.setData(data.minmaxDownSample(&valueDim, 1.0 / rate))
            }
            Value::Str(name) => samplers(name),
            Value::Func(sampling) => {
                let sampling = sampling.clone();
                let sampler: Sampler = Rc::new(move |frame| {
                    let frame: Vec<Value> = frame.iter().map(|value| Value::Num(*value)).collect();
                    (sampling.0)(&[frame.into()]).to_number()
                });
                Some(sampler)
            }
            _ => None,
        };
        if let Some(sampler) = sampler {
            // Only support sample the first dim mapped from value axis.
            seriesModel.setData(data.downSample(&valueDim, 1.0 / rate, |frame| sampler(frame), indexSampler));
        }
    })
}

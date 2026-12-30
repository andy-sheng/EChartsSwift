// Ported from echarts/src/chart/boxplot/prepareBoxplotData.ts — keep in sync with upstream

use jsvalue::{obj, Object, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};

use crate::util::number::{asc, quantile};

/// `opt`: `boundIQR` (a number or `'none'`) and `itemNameFormatter`
/// (a string like `"experiment{value}"` or a callback producing the name from `{ value }`).
pub type PrepareBoxplotDataOpt = Value;

/// See:
///  <https://en.wikipedia.org/wiki/Box_plot#cite_note-frigge_hoaglin_iglewicz-2>
///  <http://stat.ethz.ch/R-manual/R-devel/library/grDevices/html/boxplot.stats.html>
///
/// Helper method for preparing data.
///
/// `rawData` is like `[[12, 232, 443], (raw data set for the first box) [3843, 5545, 1232], ...]`.
///
/// `opt.boundIQR`: data less than min bound is outlier.
/// Default 1.5, means Q1 - 1.5 * (Q3 - Q1).
/// If `'none'`/0 passed, min bound will not be used.
///
/// @return `{ boxData, outliers }`
pub fn prepareBoxplotData(rawData: &Value, opt: &PrepareBoxplotDataOpt) -> Object {
    let mut boxData: Vec<Value> = Vec::new();
    let mut outliers: Vec<Value> = Vec::new();
    let boundIQR = opt.get("boundIQR");
    let useExtreme = boundIQR.is("none") || boundIQR.as_f64() == Some(0.0);

    for (i, rawItem) in rawData.as_array().unwrap_or_default().iter().enumerate() {
        let mut ascList: Vec<f64> =
            rawItem.as_array().unwrap_or_default().iter().map(Value::to_number).collect();
        asc(&mut ascList);

        let q1 = quantile(&ascList, 0.25);
        let q2 = quantile(&ascList, 0.5);
        let q3 = quantile(&ascList, 0.75);
        let min = ascList.first().copied().unwrap_or(f64::NAN);
        let max = ascList.last().copied().unwrap_or(f64::NAN);

        let bound = boundIQR.as_f64().unwrap_or(1.5) * (q3 - q1);

        let low = if useExtreme { min } else { mathMax(min, q1 - bound) };
        let high = if useExtreme { max } else { mathMin(max, q3 + bound) };

        let itemNameFormatter = opt.get("itemNameFormatter");
        let itemName: Value = match itemNameFormatter {
            Value::Func(formatter) => (formatter.0)(&[obj! { value: i as f64 }.into()]),
            Value::Str(formatter) => formatter.replace("{value}", &i.to_string()).into(),
            _ => format!("{i}").into(),
        };

        boxData.push(vec![itemName.clone(), low.into(), q1.into(), q2.into(), q3.into(), high.into()].into());

        for dataItem in ascList {
            if dataItem < low || dataItem > high {
                let outlier = vec![itemName.clone(), dataItem.into()];
                outliers.push(outlier.into());
            }
        }
    }
    obj! {
        boxData: Value::from(boxData),
        outliers: Value::from(outliers)
    }
}

// Ported from echarts/src/processor/dataStack.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{Str, Value};

use crate::core::{Api, StageHandler};
use crate::data::SeriesData;
use crate::model::{GlobalModel, SeriesModel};
use crate::util::number::addSafe;

struct StackInfo {
    stackedDimension: Str,
    isStackedByIndex: bool,
    stackedByDimension: Str,
    stackResultDimension: Str,
    stackedOverDimension: Str,
    data: Rc<SeriesData>,
    seriesModel: Rc<SeriesModel>,
}

pub fn dataStackStageHandler() -> StageHandler {
    StageHandler::overall(dataStack)
}

// (1) [Caution]: the logic is correct based on the premises:
//     data processing stage is blocked in stream.
//     See <module:echarts/stream/Scheduler#performDataProcessorTasks>
// (2) Only register once when import repeatedly.
//     Should be executed after series is filtered and before stack calculation.
fn dataStack(ecModel: &Rc<GlobalModel>, _: &Api, _: &Value) {
    let mut stackInfoMap: Vec<(String, Vec<StackInfo>)> = Vec::new();
    ecModel.eachSeries(|seriesModel, _| {
        let stack = seriesModel.get("stack");
        // Compatible: when `stack` is set as '', do not stack.
        if !stack.truthy() {
            return;
        }
        let stack = stack.to_js_string();
        let index = stackInfoMap.iter().position(|(known, _)| *known == stack).unwrap_or_else(|| {
            stackInfoMap.push((stack, Vec::new()));
            stackInfoMap.len() - 1
        });
        let data = seriesModel.getData();
        let info = data.getCalculationInfo().clone();

        // If stacked on axis that do not support data stack.
        let Some(stackedDimension) = info.stackedDimension else { return };
        if !info.isStackedByIndex && info.stackedByDimension.is_none() {
            return;
        }

        stackInfoMap[index].1.push(StackInfo {
            // Used for calculate axis extent automatically.
            stackResultDimension: info.stackResultDimension.unwrap_or_default(),
            stackedOverDimension: info.stackedOverDimension.unwrap_or_default(),
            stackedDimension,
            stackedByDimension: info.stackedByDimension.unwrap_or_default(),
            isStackedByIndex: info.isStackedByIndex,
            data,
            seriesModel: seriesModel.clone(),
        });
    });

    // Process each stack group
    for (_, mut stackInfoList) in stackInfoMap {
        let Some(first) = stackInfoList.first() else { continue };
        // Check if stack order needs to be reversed
        if first.seriesModel.get("stackOrder").is("seriesDesc") {
            stackInfoList.reverse();
        }

        // Set stackedOnSeries for each series in the final order
        for (index, stackInfo) in stackInfoList.iter().enumerate() {
            let stackedOnSeries = index.checked_sub(1).map(|last| Rc::downgrade(&stackInfoList[last].seriesModel));
            stackInfo.data.setCalculationInfo(|info| info.stackedOnSeries = stackedOnSeries);
        }

        // Calculate stack values
        calculateStack(&stackInfoList);
    }
}

fn calculateStack(stackInfoList: &[StackInfo]) {
    for (idxInStack, targetStackInfo) in stackInfoList.iter().enumerate() {
        let dims = [targetStackInfo.stackResultDimension.clone(), targetStackInfo.stackedOverDimension.clone()];
        let targetData = &targetStackInfo.data;
        let isStackedByIndex = targetStackInfo.isStackedByIndex;
        let stackStrategy = targetStackInfo.seriesModel.get("stackStrategy").or_falsy("samesign").to_js_string();

        // Should not write on raw data, because stack series model list changes
        // depending on legend selection.
        // (upstream reads the data while it changes the other dimensions of it.)
        let column = |dim: &str| (0..targetData.count()).map(|idx| targetData.get(dim, idx)).collect::<Vec<f64>>();
        let stacked = column(&targetStackInfo.stackedDimension);
        let stackedBy = if isStackedByIndex { Vec::new() } else { column(&targetStackInfo.stackedByDimension) };
        let rawIndices: Vec<usize> = (0..targetData.count()).map(|idx| targetData.getRawIndex(idx)).collect();

        targetData.modify(&dims, |_, dataIndex, resultVal| {
            let mut sum = stacked[dataIndex];

            // Consider `connectNulls` of line area, if value is NaN, stackedOver
            // should also be NaN, to draw a appropriate belt area.
            if sum.is_nan() {
                resultVal.extend([f64::NAN, f64::NAN]);
                return;
            }

            // If stackOver is NaN, chart view will render point on value start.
            let mut stackedOver = f64::NAN;

            for stackInfo in stackInfoList[..idxInStack].iter().rev() {
                // Has been optimized by inverted indices on `stackedByDimension`.
                let stackedDataRawIndex = if isStackedByIndex {
                    Some(rawIndices[dataIndex])
                } else {
                    stackInfo.data.rawIndexOf(&stackInfo.stackedByDimension, stackedBy[dataIndex])
                };

                if let Some(stackedDataRawIndex) = stackedDataRawIndex {
                    let val = stackInfo.data.getByRawIndex(&stackInfo.stackResultDimension, stackedDataRawIndex);

                    // Considering positive stack, negative stack and empty data
                    let stacks = match &*stackStrategy {
                        "all" => true, // single stack group
                        "positive" => val > 0.0,
                        "negative" => val < 0.0,
                        // All positive stack, all negative stack
                        "samesign" => sum >= 0.0 && val > 0.0 || sum <= 0.0 && val < 0.0,
                        _ => false,
                    };
                    if stacks {
                        // The sum has to be very small to be affected by the
                        // floating arithmetic problem. An incorrect result will probably
                        // cause axis min/max to be filtered incorrectly.
                        sum = addSafe(sum, val);
                        stackedOver = val;
                        break;
                    }
                }
            }

            resultVal.extend([sum, stackedOver]);
        });
    }
}

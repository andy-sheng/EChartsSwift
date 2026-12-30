// Ported from echarts/src/chart/funnel/funnelLayout.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Str, Value};
use zrender::core::jsMath::{self, min as mathMin};

use super::SERIES_TYPE_FUNNEL;
use crate::core::{Api, StageHandler};
use crate::data::SeriesData;
use crate::model::{GlobalModel, SeriesModel};
use crate::util::layout::{getLayoutRect, getRefContainer};
use crate::util::model::{createSimpleOverallStageHandler, initExtentForUnion};
use crate::util::number::{linearMap, parsePercent};

fn getSortedIndices(data: &SeriesData, sort: &Value) -> Vec<usize> {
    let valueDim = data.mapDimension("value");
    // (Without the dimension the callback of `mapArray` gets the index instead of the value.)
    let mut valueArr: Vec<f64> = (0..data.count()).map(|i| i as f64).collect();
    if let Some(valueDim) = &valueDim {
        data.each(std::slice::from_ref(valueDim), |val, i| valueArr[i] = val[0]);
    }
    let mut indices: Vec<usize> = (0..data.count()).collect();
    let isAscending = sort.is("ascending");

    // Add custom sortable function & none sortable opetion by "options.sort"
    if let Value::Func(sort) = sort {
        jsMath::sort(&mut indices, |a, b| (sort.0)(&[(*a as f64).into(), (*b as f64).into()]).to_number());
    } else if !sort.is("none") {
        jsMath::sort(&mut indices, |a, b| {
            if isAscending { valueArr[*a] - valueArr[*b] } else { valueArr[*b] - valueArr[*a] }
        });
    }
    indices
}

fn labelLayout(data: &SeriesData) {
    let seriesModel = data.hostModel.upgrade().expect("the series of the layout exists");
    let isHorizontal = isOrientHorizontal(&seriesModel);
    for idx in 0..data.count() {
        let itemModel = data.getItemModel(idx);
        let labelModel = itemModel.getModel("label");
        let mut labelPosition = labelModel.get("position");

        let labelLineModel = itemModel.getModel("labelLine");

        let layout = data.getItemLayout(idx);
        let points = layout.get("points").clone();
        let point = |i: usize, j: usize| points.at(i).at(j).to_number();

        let isLabelInside = ["inner", "inside", "center", "insideLeft", "insideRight"]
            .iter()
            .any(|position| labelPosition.is(position));

        let textAlign: Str;
        let mut textX = f64::NAN;
        let mut textY = f64::NAN;
        let linePoints: Value;

        if isLabelInside {
            if labelPosition.is("insideLeft") {
                textX = (point(0, 0) + point(3, 0)) / 2.0 + 5.0;
                textY = (point(0, 1) + point(3, 1)) / 2.0;
                textAlign = "left".into();
            } else if labelPosition.is("insideRight") {
                textX = (point(1, 0) + point(2, 0)) / 2.0 - 5.0;
                textY = (point(1, 1) + point(2, 1)) / 2.0;
                textAlign = "right".into();
            } else {
                textX = (point(0, 0) + point(1, 0) + point(2, 0) + point(3, 0)) / 4.0;
                textY = (point(0, 1) + point(1, 1) + point(2, 1) + point(3, 1)) / 4.0;
                textAlign = "center".into();
            }
            linePoints = vec![Value::from(vec![textX, textY]), Value::from(vec![textX, textY])].into();
        } else {
            let x1: f64;
            let y1: f64;
            let mut x2 = f64::NAN;
            let mut y2 = f64::NAN;
            let labelLineLen = labelLineModel.get("length").to_number();
            if labelPosition.as_str().is_some() {
                if !isHorizontal && (labelPosition.is("top") || labelPosition.is("bottom")) {
                    labelPosition = "left".into();
                    // (Upstream warns: funnel chart on vertical orient does not support top and bottom.)
                }
                if isHorizontal && (labelPosition.is("left") || labelPosition.is("right")) {
                    labelPosition = "bottom".into();
                    // (Upstream warns: funnel chart on horizontal orient does not support left and right.)
                }
            }
            if labelPosition.is("left") {
                // Left side
                x1 = (point(3, 0) + point(0, 0)) / 2.0;
                y1 = (point(3, 1) + point(0, 1)) / 2.0;
                x2 = x1 - labelLineLen;
                textX = x2 - 5.0;
                textAlign = "right".into();
            } else if labelPosition.is("right") {
                // Right side
                x1 = (point(1, 0) + point(2, 0)) / 2.0;
                y1 = (point(1, 1) + point(2, 1)) / 2.0;
                x2 = x1 + labelLineLen;
                textX = x2 + 5.0;
                textAlign = "left".into();
            } else if labelPosition.is("top") {
                // Top side
                x1 = (point(3, 0) + point(0, 0)) / 2.0;
                y1 = (point(3, 1) + point(0, 1)) / 2.0;
                y2 = y1 - labelLineLen;
                textY = y2 - 5.0;
                textAlign = "center".into();
            } else if labelPosition.is("bottom") {
                // Bottom side
                x1 = (point(1, 0) + point(2, 0)) / 2.0;
                y1 = (point(1, 1) + point(2, 1)) / 2.0;
                y2 = y1 + labelLineLen;
                textY = y2 + 5.0;
                textAlign = "center".into();
            } else if labelPosition.is("rightTop") {
                // RightTop side
                x1 = if isHorizontal { point(3, 0) } else { point(1, 0) };
                y1 = if isHorizontal { point(3, 1) } else { point(1, 1) };
                if isHorizontal {
                    y2 = y1 - labelLineLen;
                    textY = y2 - 5.0;
                    textAlign = "center".into();
                } else {
                    x2 = x1 + labelLineLen;
                    textX = x2 + 5.0;
                    textAlign = "top".into();
                }
            } else if labelPosition.is("rightBottom") {
                // RightBottom side
                x1 = point(2, 0);
                y1 = point(2, 1);
                if isHorizontal {
                    y2 = y1 + labelLineLen;
                    textY = y2 + 5.0;
                    textAlign = "center".into();
                } else {
                    x2 = x1 + labelLineLen;
                    textX = x2 + 5.0;
                    textAlign = "bottom".into();
                }
            } else if labelPosition.is("leftTop") {
                // LeftTop side
                x1 = point(0, 0);
                y1 = if isHorizontal { point(0, 1) } else { point(1, 1) };
                if isHorizontal {
                    y2 = y1 - labelLineLen;
                    textY = y2 - 5.0;
                    textAlign = "center".into();
                } else {
                    x2 = x1 - labelLineLen;
                    textX = x2 - 5.0;
                    textAlign = "right".into();
                }
            } else if labelPosition.is("leftBottom") {
                // LeftBottom side
                x1 = if isHorizontal { point(1, 0) } else { point(3, 0) };
                y1 = if isHorizontal { point(1, 1) } else { point(2, 1) };
                if isHorizontal {
                    y2 = y1 + labelLineLen;
                    textY = y2 + 5.0;
                    textAlign = "center".into();
                } else {
                    x2 = x1 - labelLineLen;
                    textX = x2 - 5.0;
                    textAlign = "right".into();
                }
            } else {
                // Right side or Bottom side
                x1 = (point(1, 0) + point(2, 0)) / 2.0;
                y1 = (point(1, 1) + point(2, 1)) / 2.0;
                if isHorizontal {
                    y2 = y1 + labelLineLen;
                    textY = y2 + 5.0;
                    textAlign = "center".into();
                } else {
                    x2 = x1 + labelLineLen;
                    textX = x2 + 5.0;
                    textAlign = "left".into();
                }
            }
            if isHorizontal {
                x2 = x1;
                textX = x2;
            } else {
                y2 = y1;
                textY = y2;
            }
            linePoints = vec![Value::from(vec![x1, y1]), Value::from(vec![x2, y2])].into();
        }

        data.mergeItemLayout(
            idx,
            &obj! {
                label: obj! {
                    linePoints: linePoints,
                    x: textX,
                    y: textY,
                    verticalAlign: "middle",
                    textAlign: textAlign,
                    inside: isLabelInside
                }
            },
        );
    }
}

pub fn funnelLayoutStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_FUNNEL, |ecModel, api, _| funnelLayout(ecModel, api))
}

fn funnelLayout(ecModel: &Rc<GlobalModel>, api: &Api) {
    ecModel.eachSeriesByType(SERIES_TYPE_FUNNEL, |seriesModel: &Rc<SeriesModel>, _| {
        let data = seriesModel.getData();
        let valueDim = data.mapDimension("value");
        let sort = seriesModel.get("sort");

        let refContainer = getRefContainer(seriesModel, api);
        let viewRect = getLayoutRect(&seriesModel.getBoxLayoutParams(), &refContainer, &Value::Undefined);

        let isHorizontal = isOrientHorizontal(seriesModel);
        let viewWidth = viewRect.width;
        let viewHeight = viewRect.height;
        let mut indices = getSortedIndices(&data, &sort);
        let mut x = viewRect.x;
        let mut y = viewRect.y;

        let sizeExtent = if isHorizontal {
            [
                parsePercent(&seriesModel.get("minSize"), viewHeight, 0.0),
                parsePercent(&seriesModel.get("maxSize"), viewHeight, 0.0),
            ]
        } else {
            [
                parsePercent(&seriesModel.get("minSize"), viewWidth, 0.0),
                parsePercent(&seriesModel.get("maxSize"), viewWidth, 0.0),
            ]
        };
        let dataExtent =
            valueDim.as_ref().map_or_else(initExtentForUnion, |valueDim| data.getDataExtent(valueDim.clone()));
        let mut min = seriesModel.get("min").to_number();
        let mut max = seriesModel.get("max").to_number();
        if seriesModel.get("min").is_nullish() {
            min = mathMin(dataExtent[0], 0.0);
        }
        if seriesModel.get("max").is_nullish() {
            max = dataExtent[1];
        }

        let funnelAlign = seriesModel.get("funnelAlign");
        let mut gap = seriesModel.get("gap").to_number();
        let viewSize = if isHorizontal { viewWidth } else { viewHeight };
        let mut itemSize = (viewSize - gap * (data.count() as f64 - 1.0)) / data.count() as f64;

        // `None` is the end point index, which upstream assigns the value 0
        let value = |idx: Option<usize>| {
            let val = match (idx, &valueDim) {
                (Some(idx), Some(valueDim)) => data.get(valueDim, idx),
                _ => f64::NAN,
            };
            if val != 0.0 && !val.is_nan() { val } else { 0.0 }
        };
        let getLinePoints = |idx: Option<usize>, offset: f64, x: f64, y: f64| -> Vec<Vec<f64>> {
            if isHorizontal {
                let val = value(idx);
                let itemHeight = linearMap(val, [min, max], sizeExtent, true);
                let y0 = match funnelAlign.as_str() {
                    Some("top") => y,
                    Some("center") => y + (viewHeight - itemHeight) / 2.0,
                    Some("bottom") => y + (viewHeight - itemHeight),
                    _ => f64::NAN,
                };

                return vec![vec![offset, y0], vec![offset, y0 + itemHeight]];
            }
            let val = value(idx);
            let itemWidth = linearMap(val, [min, max], sizeExtent, true);
            let x0 = match funnelAlign.as_str() {
                Some("left") => x,
                Some("center") => x + (viewWidth - itemWidth) / 2.0,
                Some("right") => x + viewWidth - itemWidth,
                _ => f64::NAN,
            };
            vec![vec![x0, offset], vec![x0 + itemWidth, offset]]
        };

        if sort.is("ascending") {
            // From bottom to top
            itemSize = -itemSize;
            gap = -gap;
            if isHorizontal {
                x += viewWidth;
            } else {
                y += viewHeight;
            }
            indices.reverse();
        }

        for i in 0..indices.len() {
            let idx = indices[i];
            let nextIdx = indices.get(i + 1).copied();
            let itemModel = data.getItemModel(idx);

            if isHorizontal {
                let widthOption = itemModel.get(["itemStyle", "width"]);
                let width = if widthOption.is_nullish() {
                    itemSize
                } else {
                    let width = parsePercent(&widthOption, viewWidth, 0.0);
                    if sort.is("ascending") { -width } else { width }
                };

                let start = getLinePoints(Some(idx), x, x, y);
                let end = getLinePoints(nextIdx, x + width, x, y);

                x += width + gap;

                let points: Vec<Value> =
                    start.into_iter().chain(end.into_iter().rev()).map(Value::from).collect();
                data.setItemLayout(idx, obj! { points: points });
            } else {
                let heightOption = itemModel.get(["itemStyle", "height"]);
                let height = if heightOption.is_nullish() {
                    itemSize
                } else {
                    let height = parsePercent(&heightOption, viewHeight, 0.0);
                    if sort.is("ascending") { -height } else { height }
                };

                let start = getLinePoints(Some(idx), y, x, y);
                let end = getLinePoints(nextIdx, y + height, x, y);

                y += height + gap;

                let points: Vec<Value> =
                    start.into_iter().chain(end.into_iter().rev()).map(Value::from).collect();
                data.setItemLayout(idx, obj! { points: points });
            }
        }

        labelLayout(&data);
    });
}

fn isOrientHorizontal(seriesModel: &SeriesModel) -> bool {
    seriesModel.get("orient").is("horizontal")
}

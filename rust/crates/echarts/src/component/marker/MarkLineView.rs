// Ported from echarts/src/component/marker/MarkLineView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::El;

use super::markerHelper;
use super::markerModel::mapData;
use super::markerView::{MarkerDraw, MarkerKind};
use crate::chart::helper::LineDraw;
use crate::coord::CoordinateSystem;
use crate::core::Api;
use crate::data::helper::dataStackHelper::getStackedDimension;
use crate::data::SeriesData;
use crate::model::{ComponentModel, SeriesModel};
use crate::util::innerStore::getECData;
use crate::util::number as numberUtil;
use crate::visual::helper::getVisualFromData;

/// upstream: `inner` of the marker model
#[derive(Default)]
struct MarkLineInner {
    // from data
    from: RefCell<Option<Rc<SeriesData>>>,
    // to data
    to: RefCell<Option<Rc<SeriesData>>>,
}

/// The start point, the end point and the line option, which is merged from the configuration of the two ends.
type MarkLineItem = [Value; 3];

/// @return `None` for an invalid item. (Upstream logs an error and then fails.)
fn markLineTransform(
    seriesModel: &SeriesModel, coordSys: Option<&dyn CoordinateSystem>, mlModel: &ComponentModel, item: &mut Value,
) -> Option<MarkLineItem> {
    let data = seriesModel.getData();

    let normalizedItem = if let Some(item) = item.array_mut() {
        item.resize(item.len().max(2), Value::Undefined);
        let (ends, extra) = item.split_at_mut(2);
        let extra = extra.first().and_then(Value::as_object).cloned().unwrap_or_default();
        [
            markerHelper::dataTransform(seriesModel, &mut ends[0]),
            markerHelper::dataTransform(seriesModel, &mut ends[1]),
            extra.into(),
        ]
    } else {
        // Special type markLine like 'min', 'max', 'average', 'median'
        let mlType = item.get("type");
        let (xAxis, yAxis) = (item.get("xAxis"), item.get("yAxis"));
        if
            markerHelper::isStatisticType(mlType)
            // In case
            // data: [{
            //   yAxis: 10
            // }]
            || !xAxis.is_nullish() || !yAxis.is_nullish()
        {
            let coordSys = coordSys?;

            let valueAxis;
            let mut value;

            if !yAxis.is_nullish() || !xAxis.is_nullish() {
                valueAxis = coordSys.getAxis(if !yAxis.is_nullish() { "y" } else { "x" })?;
                value = yAxis.clone().or(xAxis.clone());
            } else {
                let axisInfo = markerHelper::getAxisInfo(item, &data, coordSys, seriesModel);
                valueAxis = axisInfo.valueAxis?;
                let valueDataDim = axisInfo.valueDataDim.map(|dim| getStackedDimension(&data, &dim));
                value = markerHelper::numCalculate(&data, valueDataDim.as_ref(), mlType.as_str().unwrap_or("")).into();
            }
            let valueIndex = if valueAxis.dim == "x" { 0 } else { 1 };
            let baseIndex = 1 - valueIndex;

            // Normized to 2d data with start and end point
            let mut mlFrom = item.as_object().cloned().unwrap_or_default();

            mlFrom.set("type", Value::Null);

            let precision = mlModel.get("precision");
            if let (Some(number), false) = (value.as_f64(), precision.is_nullish() || precision.to_number().is_nan()) {
                if precision.to_number() >= 0.0 {
                    value = markerHelper::toFixedNumber(number, precision.to_number()).into();
                }
            }

            let coord = |base: f64| {
                let mut coord = vec![Value::Undefined; 2];
                coord[baseIndex] = base.into();
                coord[valueIndex] = value.clone();
                coord
            };
            mlFrom.set("coord", coord(f64::NEG_INFINITY));
            let mlTo = obj! { coord: coord(f64::INFINITY) };

            // Extra option for tooltip and label
            let extra = obj! {
                type: mlType.clone(),
                valueIndex: item.get("valueIndex").clone(),
                // Force to use the value of calculated value.
                value: value
            };
            [
                markerHelper::dataTransform(seriesModel, &mut mlFrom.into()),
                markerHelper::dataTransform(seriesModel, &mut mlTo.into()),
                extra.into(),
            ]
        } else {
            // Invalid data
            return None;
        }
    };

    let [from, to, extra] = normalizedItem;
    if !from.is_object() || !to.is_object() {
        return None;
    }

    // Avoid line data type is extended by from(to) data type
    let mut extra = extra.as_object().cloned().unwrap_or_default();
    extra.set("type", extra.at("type").clone().or_falsy(Value::Null));

    // Merge from option and to option into line option
    for end in [&from, &to] {
        extra.merge(end.as_object().unwrap_or(&Object::new()), false);
    }

    Some([from, to, extra.into()])
}

fn isInfinity(val: &Value) -> bool {
    val.to_number().is_infinite()
}

// If a markLine has one dim
fn ifMarkLineHasOnlyDim(dimIndex: usize, fromCoord: &Value, toCoord: &Value, coordSys: &dyn CoordinateSystem) -> bool {
    let otherDimIndex = 1 - dimIndex;
    let dimName = &coordSys.dimensions()[dimIndex];
    isInfinity(fromCoord.at(otherDimIndex)) && isInfinity(toCoord.at(otherDimIndex))
        && fromCoord.at(dimIndex).strict_eq(toCoord.at(dimIndex))
        && coordSys.getAxis(dimName).is_some_and(|axis| axis.containData(fromCoord.at(dimIndex)))
}

fn markLineFilter(coordSys: Option<&dyn CoordinateSystem>, item: &MarkLineItem) -> bool {
    if let Some(coordSys) = coordSys.filter(|coordSys| coordSys.type_() == "cartesian2d") {
        let fromCoord = item[0].get("coord");
        let toCoord = item[1].get("coord");
        // In case
        // {
        //  markLine: {
        //    data: [{ yAxis: 2 }]
        //  }
        // }
        if fromCoord.truthy() && toCoord.truthy()
            && (ifMarkLineHasOnlyDim(1, fromCoord, toCoord, coordSys)
                || ifMarkLineHasOnlyDim(0, fromCoord, toCoord, coordSys))
        {
            return true;
        }
    }
    markerHelper::dataFilter(coordSys, &item[0]) && markerHelper::dataFilter(coordSys, &item[1])
}

fn updateSingleMarkerEndLayout(data: &SeriesData, idx: usize, isFrom: bool, seriesModel: &SeriesModel, api: &Api) {
    let coordSys = seriesModel.coordinateSystem();
    let itemModel = data.getItemModel(idx);

    let xPx = numberUtil::parsePercent(&itemModel.get("x"), api.getWidth(), 0.0);
    let yPx = numberUtil::parsePercent(&itemModel.get("y"), api.getHeight(), 0.0);
    let point = if !xPx.is_nan() && !yPx.is_nan() {
        Some([xPx, yPx])
    } else {
        // Chart like bar may have there own marker positioning logic
        let value = data.getValues(&data.dimensions, idx);
        // Use the getMarkerPosition
        let point = seriesModel.hooks.getMarkerPosition(seriesModel, &value, None, false).or_else(|| {
            let coordSys = coordSys.as_ref()?;
            // (A single axis has only one dimension.)
            let dimensions = coordSys.dimensions().iter().take(2).cloned().collect::<Vec<_>>();
            Some(coordSys.dataToPoint(&data.getValues(&dimensions, idx), false))
        });
        point.map(|mut point| {
            // Expand line to the edge of grid if value on one axis is Inifnity
            // In case
            //  markLine: {
            //    data: [{
            //      yAxis: 2
            //      // or
            //      type: 'average'
            //    }]
            //  }
            if let Some(coordSys) = coordSys.filter(|coordSys| coordSys.type_() == "cartesian2d") {
                let dims = coordSys.dimensions();
                let axisEnd = |dim: &str| {
                    let axis = coordSys.getAxis(dim)?;
                    Some(axis.toGlobalCoord(axis.getExtent()[if isFrom { 0 } else { 1 }]))
                };
                if isInfinity(&data.get(&dims[0], idx).into()) {
                    point[0] = axisEnd("x").unwrap_or(point[0]);
                } else if isInfinity(&data.get(&dims[1], idx).into()) {
                    point[1] = axisEnd("y").unwrap_or(point[1]);
                }
            }

            // Use x, y if has any
            if !xPx.is_nan() {
                point[0] = xPx;
            }
            if !yPx.is_nan() {
                point[1] = yPx;
            }
            point
        })
    };

    data.setItemLayout(idx, point.map(|point| point.to_vec()));
}

impl MarkerDraw for LineDraw {
    fn group(&self) -> &El {
        &self.group
    }
}

pub struct MarkLineView;

impl MarkerKind for MarkLineView {
    const type_: &'static str = "markLine";

    type Draw = LineDraw;

    fn updateSeriesTransform(lineDraw: &LineDraw, seriesModel: &Rc<SeriesModel>, mlModel: &Rc<ComponentModel>, api: &Api) {
        let mlData = mlModel.getData();
        let inner = mlModel.inner::<MarkLineInner>();
        let (Some(fromData), Some(toData)) = (inner.from.borrow().clone(), inner.to.borrow().clone()) else { return };
        // Update visual and layout of from symbol and to symbol
        for idx in 0..fromData.count() {
            updateSingleMarkerEndLayout(&fromData, idx, true, seriesModel, api);
            updateSingleMarkerEndLayout(&toData, idx, false, seriesModel, api);
        }
        // Update layout of line
        for idx in 0..mlData.count() {
            mlData.setItemLayout(idx, vec![fromData.getItemLayout(idx), toData.getItemLayout(idx)]);
        }

        lineDraw.updateLayout();
    }

    fn renderSeries(lineDraw: &LineDraw, seriesModel: &Rc<SeriesModel>, mlModel: &Rc<ComponentModel>, api: &Api) {
        let coordSys = seriesModel.coordinateSystem();
        let seriesData = seriesModel.getData();

        let MarkLineList { from: fromData, to: toData, line: lineData } = createList(coordSys.as_deref(), seriesModel, mlModel);

        let inner = mlModel.inner::<MarkLineInner>();
        inner.from.replace(Some(fromData.clone()));
        inner.to.replace(Some(toData.clone()));
        // Line data for tooltip and formatter
        mlModel.setData(lineData.clone());

        // TODO
        // Functionally, `symbolSize` & `symbolOffset` can also be 2D array now.
        // But the related logic and type definition are not finished yet.
        // Finish it if required
        // TODO: support callback function like markPoint
        let ofBothEnds = |key: &str| {
            let value = mlModel.get(key);
            if value.is_array() { value } else { vec![value.clone(), value].into() }
        };
        let symbolType = ofBothEnds("symbol");
        let symbolSize = ofBothEnds("symbolSize");
        let symbolRotate = ofBothEnds("symbolRotate");
        let symbolOffset = ofBothEnds("symbolOffset");

        let updateDataVisualAndLayout = |data: &SeriesData, idx: usize, isFrom: bool| {
            let itemModel = data.getItemModel(idx);

            updateSingleMarkerEndLayout(data, idx, isFrom, seriesModel, api);

            let mut style = itemModel.getModel("itemStyle").getItemStyle(&[], None);
            if style.at("fill").is_nullish() {
                style.set("fill", getVisualFromData(&seriesData, "color"));
            }

            let end = if isFrom { 0 } else { 1 };
            data.setItemVisuals(
                idx,
                &obj! {
                    symbolKeepAspect: itemModel.get("symbolKeepAspect"),
                    // `0` should be considered as a valid value, so use `retrieve2` instead of `||`
                    symbolOffset: itemModel.getIgnoreParent("symbolOffset").or(symbolOffset.at(end).clone()),
                    symbolRotate: itemModel.getIgnoreParent("symbolRotate").or(symbolRotate.at(end).clone()),
                    // TODO: when 2d array is supported, it should ignore parent
                    symbolSize: itemModel.get("symbolSize").or(symbolSize.at(end).clone()),
                    symbol: itemModel.getIgnoreParent("symbol").or(symbolType.at(end).clone()),
                    style: style
                },
            );
        };

        // Update visual and layout of from symbol and to symbol
        for idx in 0..fromData.count() {
            updateDataVisualAndLayout(&fromData, idx, true);
            updateDataVisualAndLayout(&toData, idx, false);
        }

        // Update visual and layout of line
        for idx in 0..lineData.count() {
            let itemModel = lineData.getItemModel(idx);
            let mut lineStyle = itemModel.getModel("lineStyle").getLineStyle(&[]);
            // lineData.setItemVisual(idx, {
            //     color: lineColor || fromData.getItemVisual(idx, 'color')
            // });
            lineData.setItemLayout(idx, vec![fromData.getItemLayout(idx), toData.getItemLayout(idx)]);
            let z2 = itemModel.get("z2");

            if lineStyle.at("stroke").is_nullish() {
                lineStyle.set("stroke", fromData.getItemVisual(idx, "style").get("fill").clone());
            }

            lineData.setItemVisuals(
                idx,
                &obj! {
                    z2: z2.or(0.0),
                    fromSymbolKeepAspect: fromData.getItemVisual(idx, "symbolKeepAspect"),
                    fromSymbolOffset: fromData.getItemVisual(idx, "symbolOffset"),
                    fromSymbolRotate: fromData.getItemVisual(idx, "symbolRotate"),
                    fromSymbolSize: fromData.getItemVisual(idx, "symbolSize"),
                    fromSymbol: fromData.getItemVisual(idx, "symbol"),
                    toSymbolKeepAspect: toData.getItemVisual(idx, "symbolKeepAspect"),
                    toSymbolOffset: toData.getItemVisual(idx, "symbolOffset"),
                    toSymbolRotate: toData.getItemVisual(idx, "symbolRotate"),
                    toSymbolSize: toData.getItemVisual(idx, "symbolSize"),
                    toSymbol: toData.getItemVisual(idx, "symbol"),
                    style: lineStyle
                },
            );
        }

        lineDraw.updateData(&lineData);

        // Set host model for tooltip
        // FIXME
        lineData.eachItemGraphicEl(|el, _| {
            // (`traverse` visits only the children.)
            let setDataModel = |el: &El| getECData(el).borrow_mut().dataModel = Some(Rc::downgrade(mlModel));
            setDataModel(el);
            el.traverse(&mut |child| {
                setDataModel(child);
                false
            });
        });
    }
}

struct MarkLineList {
    from: Rc<SeriesData>,
    to: Rc<SeriesData>,
    line: Rc<SeriesData>,
}

fn createList(
    coordSys: Option<&dyn CoordinateSystem>, seriesModel: &SeriesModel, mlModel: &Rc<ComponentModel>,
) -> MarkLineList {
    let coordDimsInfos = markerHelper::createCoordDimsInfos(coordSys, seriesModel);
    let dimValueGetter = markerHelper::createMarkerDimValueGetter(coordSys.is_some(), &coordDimsInfos);

    let fromData = SeriesData::fromDimensions(coordDimsInfos.clone(), Rc::downgrade(mlModel));
    let toData = SeriesData::fromDimensions(coordDimsInfos, Rc::downgrade(mlModel));
    // No dimensions
    let lineData = SeriesData::fromDimensions(Vec::new(), Rc::downgrade(mlModel));

    let mut optData: Vec<MarkLineItem> = Vec::new();
    mapData(mlModel, seriesModel, |item| {
        optData.extend(markLineTransform(seriesModel, coordSys, mlModel, item));
        Value::Undefined
    });
    optData.retain(|item| markLineFilter(coordSys, item));

    let part = |i: usize| Value::from(optData.iter().map(|item| item[i].clone()).collect::<Vec<_>>());
    fromData.initData(&part(0), Vec::new(), Some(dimValueGetter.clone()));
    toData.initData(&part(1), Vec::new(), Some(dimValueGetter));
    lineData.initData(&part(2), Vec::new(), None);
    lineData.hasItemOption.set(true);

    MarkLineList { from: Rc::new(fromData), to: Rc::new(toData), line: Rc::new(lineData) }
}

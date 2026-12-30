// Ported from echarts/src/component/axisPointer/axisTrigger.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};

use super::findPointFromSeries::findPointFromSeries;
use super::modelHelper::{self, AxisInfo, CoordSysAxesInfoStore};
use crate::core::Api;
use crate::model::GlobalModel;
use crate::util::number::isNullableNumberFinite;

/// upstream: `inner(zr).axisPointerLastHighlights`, on the chart's `api.innerStore()` here
#[derive(Default)]
struct LastHighlightsStore {
    /// `['seriesIndex|dataIndex']: BatchItem`
    axisPointerLastHighlights: RefCell<Vec<(String, Value)>>,
}

/// `{value, payloadBatch}` by the axis key
type ShowValueMap = Vec<(Str, (Value, Vec<Value>))>;

/// upstream: `DataByCoordSysCollection`. The key of `map` is kept beside each `list` item.
type DataByCoordSysCollection = Vec<(Str, Object)>;

/// `payload.dispatchAction or api.dispatchAction`
type DispatchAction<'a> = dyn Fn(Value) + 'a;

/// Basic logic: check all axis, if they do not demand show/highlight,
/// then hide/downplay them.
///
/// @return content of event obj for echarts.connect.
pub fn axisTrigger(payload: &Value, ecModel: &Rc<GlobalModel>, api: &Api) -> Option<Object> {
    let currTrigger = payload.get("currTrigger");
    let mut point = vec![payload.get("x").to_number(), payload.get("y").to_number()];
    let finder = payload;
    let payloadDispatchAction = payload.get("dispatchAction").clone();
    let dispatchAction: Box<DispatchAction> = match &payloadDispatchAction {
        Value::Func(func) => Box::new(move |payload: Value| {
            (func.0)(&[payload]);
        }),
        _ => Box::new(|payload: Value| api.dispatchAction(payload)),
    };
    let axisPointerComponent = ecModel.getComponent("axisPointer", None)?;
    let coordSysAxesInfo = axisPointerComponent.inner::<CoordSysAxesInfoStore>().coordSysAxesInfo.borrow().clone();

    // Pending
    // See #6121. But we are not able to reproduce it yet.
    let coordSysAxesInfo = coordSysAxesInfo?;

    if illegalPoint(&point) {
        // Used in the default behavior of `connection`: use the sample seriesIndex
        // and dataIndex. And also used in the tooltipView trigger.
        point = findPointFromSeries(
            &obj! {
                seriesIndex: finder.get("seriesIndex").clone(),
                // Do not use dataIndexInside from other ec instance.
                // FIXME: auto detect it?
                dataIndex: finder.get("dataIndex").clone()
            }
            .into(),
            ecModel,
        )
        .point;
    }
    let isIllegalPoint = illegalPoint(&point);

    // Axis and value can be specified when calling dispatchAction({type: 'updateAxisPointer'}).
    // Notice: In this case, it is difficult to get the `point` (which is necessary to show
    // tooltip, so if point is not given, we just use the point found by sample seriesIndex
    // and dataIndex.
    let inputAxesInfo = finder.get("axesInfo");

    let axesInfo = &coordSysAxesInfo.axesInfo;
    let shouldHide = currTrigger.is("leave") || illegalPoint(&point);
    let mut outputPayload = Object::new();

    let mut showValueMap: ShowValueMap = Vec::new();
    let mut dataByCoordSys: DataByCoordSysCollection = Vec::new();

    // Process for triggered axes.
    for (coordSysKey, coordSys) in &coordSysAxesInfo.coordSysMap {
        // If a point given, it must be contained by the coordinate system.
        let coordSysContainsPoint = isIllegalPoint || coordSys.containPoint([point[0], point[1]]);

        let axesInfoInCoordSys = coordSysAxesInfo.coordSysAxesInfo.iter().find(|(key, _)| key == coordSysKey);
        for (_, axisInfo) in axesInfoInCoordSys.map(|(_, list)| list.as_slice()).unwrap_or(&[]) {
            let axis = &axisInfo.axis;
            let inputAxisInfo = findInputAxisInfo(inputAxesInfo, axisInfo);
            // If no inputAxesInfo, no axis is restricted.
            if !shouldHide && coordSysContainsPoint && (inputAxesInfo.is_nullish() || inputAxisInfo.is_some()) {
                let mut val = inputAxisInfo.map(|info| info.get("value").clone()).unwrap_or_default();
                if val.is_nullish() && !isIllegalPoint {
                    val = axis.pointToData([point[0], point[1]], false).into();
                }
                if !val.is_nullish() {
                    processOnAxis(axisInfo, val, &mut showValueMap, &mut dataByCoordSys, false, &mut outputPayload);
                }
            }
        }
    }

    // Process for linked axes.
    let mut linkTriggers: Vec<(Str, Value)> = Vec::new();
    for (tarKey, tarAxisInfo) in axesInfo {
        let Some(linkGroup) = tarAxisInfo.linkGroup.get().map(|index| &coordSysAxesInfo.linkGroups[index]) else {
            continue;
        };

        // If axis has been triggered in the previous stage, it should not be triggered by link.
        if showValueMap.iter().any(|(key, _)| key == tarKey) {
            continue;
        }
        for srcKey in linkGroup.axesInfo.borrow().iter() {
            let Some(srcAxisInfo) = coordSysAxesInfo.axisInfo(srcKey) else { continue };
            let srcValItem = showValueMap.iter().find(|(key, _)| key == srcKey).map(|(_, item)| item);
            // If srcValItem exist, source axis is triggered, so link to target axis.
            if !Rc::ptr_eq(srcAxisInfo, tarAxisInfo) {
                if let Some(srcValItem) = srcValItem {
                    let mut val = srcValItem.0.clone();
                    if let Value::Func(mapper) = &*linkGroup.mapper.borrow() {
                        let mapped = (mapper.0)(&[
                            val.clone(),
                            makeMapperParam(srcAxisInfo).into(),
                            makeMapperParam(tarAxisInfo).into(),
                        ]);
                        val = tarAxisInfo.axis.scale.parse(&mapped).into();
                    }
                    match linkTriggers.iter_mut().find(|(key, _)| *key == tarAxisInfo.key) {
                        Some((_, known)) => *known = val,
                        None => linkTriggers.push((tarAxisInfo.key.clone(), val)),
                    }
                }
            }
        }
    }
    for (tarKey, val) in linkTriggers {
        let axisInfo = coordSysAxesInfo.axisInfo(&tarKey).expect("a link target is a collected axis").clone();
        processOnAxis(&axisInfo, val, &mut showValueMap, &mut dataByCoordSys, true, &mut outputPayload);
    }

    updateModelActually(&showValueMap, axesInfo, &mut outputPayload);
    dispatchTooltipActually(&dataByCoordSys, &point, payload, &dispatchAction);
    dispatchHighDownActually(axesInfo, &dispatchAction, api);

    Some(outputPayload)
}

fn processOnAxis(
    axisInfo: &Rc<AxisInfo>,
    mut newValue: Value,
    showValueMap: &mut ShowValueMap,
    dataByCoordSys: &mut DataByCoordSysCollection,
    noSnap: bool,
    outputFinder: &mut Object,
) {
    let axis = &axisInfo.axis;

    if axis.scale.isBlank() || !axis.containData(&newValue) {
        return;
    }

    if !axisInfo.involveSeries {
        showPointer(showValueMap, axisInfo, newValue, Vec::new());
        return;
    }

    // Heavy calculation. So put it after axis.containData checking.
    let (payloadBatch, snapToValue) = buildPayloadsBySeries(&newValue, axisInfo);

    // Fill content of event obj for echarts.connect.
    // By default use the first involved series data as a sample to connect.
    if let Some(first) = payloadBatch.first() {
        if outputFinder.at("seriesIndex").is_nullish() {
            outputFinder.extend(first.as_object().expect("a batch item is an object"));
        }
    }

    // If no linkSource input, this process is for collecting link
    // target, where snap should not be accepted.
    if !noSnap && axisInfo.snap && axis.containData(&snapToValue) && !snapToValue.is_nullish() {
        newValue = snapToValue.clone();
    }

    showPointer(showValueMap, axisInfo, newValue, payloadBatch.clone());
    // Tooltip should always be snapToValue, otherwise there will be
    // incorrect "axis value ~ series value" mapping displayed in tooltip.
    showTooltip(dataByCoordSys, axisInfo, &payloadBatch, &snapToValue);
}

/// (payloadBatch, snapToValue)
fn buildPayloadsBySeries(value: &Value, axisInfo: &AxisInfo) -> (Vec<Value>, Value) {
    let axis = &axisInfo.axis;
    let dim = &axis.dim;
    let mut snapToValue = value.clone();
    let mut payloadBatch: Vec<Value> = Vec::new();
    let mut minDist = f64::MAX;
    let mut minDiff = -1.0;

    for series in axisInfo.seriesModels.borrow().iter() {
        let dataDim = series.getData().mapDimensionsAll(dim);
        let dataDim0 = dataDim.first().cloned().unwrap_or_default();

        let (dataIndices, seriesNestestValue) =
            if let Some(result) = series.getAxisTooltipData(&dataDim, value.to_number(), axis) {
                (result.dataIndices, result.nestestValue)
            } else {
                let dataIndices = series.indicesOfNearest(
                    dim,
                    dataDim0.clone(),
                    value.to_number(),
                    // Add a threshold to avoid find the wrong dataIndex
                    // when data length is not same.
                    // false,
                    if axis.type_ == "category" { Some(0.5) } else { None },
                );
                if dataIndices.is_empty() {
                    continue;
                }
                let seriesNestestValue = series.getData().get(&dataDim0, dataIndices[0]);
                (dataIndices, seriesNestestValue.into())
            };

        if !isNullableNumberFinite(&seriesNestestValue) {
            continue;
        }

        let diff = value.to_number() - seriesNestestValue.to_number();
        let dist = diff.abs();
        // Consider category case
        if dist <= minDist {
            if dist < minDist || (diff >= 0.0 && minDiff < 0.0) {
                minDist = dist;
                minDiff = diff;
                snapToValue = seriesNestestValue;
                payloadBatch.clear();
            }
            for dataIndex in dataIndices {
                payloadBatch.push(
                    obj! {
                        seriesIndex: series.seriesIndex(),
                        dataIndexInside: dataIndex,
                        dataIndex: series.getData().getRawIndex(dataIndex)
                    }
                    .into(),
                );
            }
        }
    }

    (payloadBatch, snapToValue)
}

fn showPointer(showValueMap: &mut ShowValueMap, axisInfo: &AxisInfo, value: Value, payloadBatch: Vec<Value>) {
    match showValueMap.iter_mut().find(|(key, _)| *key == axisInfo.key) {
        Some((_, item)) => *item = (value, payloadBatch),
        None => showValueMap.push((axisInfo.key.clone(), (value, payloadBatch))),
    }
}

fn showTooltip(
    dataByCoordSys: &mut DataByCoordSysCollection,
    axisInfo: &AxisInfo,
    payloadBatch: &[Value],
    value: &Value,
) {
    let axis = &axisInfo.axis;
    let axisModel = axis.model();
    let axisPointerModel = &axisInfo.axisPointerModel;

    // If no data, do not create anything in dataByCoordSys,
    // whose length will be used to judge whether dispatch action.
    if !axisInfo.triggerTooltip || payloadBatch.is_empty() {
        return;
    }

    let Some(coordSysModel) = axisInfo.coordSys.model() else { return };
    let coordSysKey = modelHelper::makeKey(&coordSysModel);
    let index = match dataByCoordSys.iter().position(|(key, _)| *key == coordSysKey) {
        Some(index) => index,
        None => {
            dataByCoordSys.push((
                coordSysKey,
                obj! {
                    coordSysId: coordSysModel.id.clone(),
                    coordSysIndex: coordSysModel.componentIndex,
                    coordSysType: coordSysModel.type_().clone(),
                    coordSysMainType: coordSysModel.mainType.clone(),
                    dataByAxis: Vec::<Value>::new()
                },
            ));
            dataByCoordSys.len() - 1
        }
    };

    let dataByAxis = obj! {
        axisDim: axis.dim.clone(),
        axisIndex: axisModel.componentIndex,
        axisType: axisModel.type_().clone(),
        axisId: axisModel.id.clone(),
        value: value.clone(),
        // Caution: viewHelper.getValueLabel is actually on "view stage", which
        // depends that all models have been updated. So it should not be performed
        // here. Considering axisPointerModel used here is volatile, which is hard
        // to be retrieve in TooltipView, we prepare parameters here.
        valueLabelOpt: obj! {
            precision: axisPointerModel.get(["label", "precision"]),
            formatter: axisPointerModel.get(["label", "formatter"])
        },
        seriesDataIndices: payloadBatch.to_vec()
    };
    if let Some(list) = dataByCoordSys[index].1.get_mut("dataByAxis").and_then(Value::array_mut) {
        list.push(dataByAxis.into());
    }
}

fn updateModelActually(
    showValueMap: &ShowValueMap,
    axesInfo: &[(Str, Rc<AxisInfo>)],
    outputPayload: &mut Object,
) {
    let mut outputAxesInfo: Vec<Value> = Vec::new();
    // Basic logic: If no 'show' required, 'hide' this axisPointer.
    for (key, axisInfo) in axesInfo {
        let valItem = showValueMap.iter().find(|(known, _)| known == key).map(|(_, item)| item);

        modelHelper::setAxisPointerOption(axisInfo, |option| {
            if let Some((value, payloadBatch)) = valItem {
                if !axisInfo.useHandle {
                    option.set("status", "show");
                }
                option.set("value", value.clone());
                // For label formatter param and highlight.
                option.set("seriesDataIndices", payloadBatch.clone());
            }
            // When always show (e.g., handle used), remain
            // original value and status.
            else {
                // If hide, value still need to be set, consider
                // click legend to toggle axis blank.
                if !axisInfo.useHandle {
                    option.set("status", "hide");
                }
            }
        });

        let option = axisInfo.axisPointerModel.option();
        // If status is 'hide', should be no info in payload.
        if option.get("status").is("show") {
            outputAxesInfo.push(
                obj! {
                    axisDim: axisInfo.axis.dim.clone(),
                    axisIndex: axisInfo.axis.model().componentIndex,
                    value: option.get("value").clone()
                }
                .into(),
            );
        }
    }
    outputPayload.set("axesInfo", outputAxesInfo);
}

fn dispatchTooltipActually(
    dataByCoordSys: &DataByCoordSysCollection,
    point: &[f64],
    payload: &Value,
    dispatchAction: &DispatchAction,
) {
    // Basic logic: If no showTip required, hideTip will be dispatched.
    if illegalPoint(point) || dataByCoordSys.is_empty() {
        dispatchAction(obj! { type: "hideTip" }.into());
        return;
    }

    // In most case only one axis (or event one series is used). It is
    // convenient to fetch payload.seriesIndex and payload.dataIndex
    // directly. So put the first seriesIndex and dataIndex of the first
    // axis on the payload.
    let sampleItem = dataByCoordSys[0].1.at("dataByAxis").at(0).get("seriesDataIndices").at(0);

    dispatchAction(
        obj! {
            type: "showTip",
            escapeConnect: true,
            x: point[0],
            y: point[1],
            tooltipOption: payload.get("tooltipOption").clone(),
            position: payload.get("position").clone(),
            dataIndexInside: sampleItem.get("dataIndexInside").clone(),
            dataIndex: sampleItem.get("dataIndex").clone(),
            seriesIndex: sampleItem.get("seriesIndex").clone(),
            dataByCoordSys: dataByCoordSys.iter().map(|(_, item)| Value::from(item.clone())).collect::<Vec<Value>>()
        }
        .into(),
    );
}

fn dispatchHighDownActually(axesInfo: &[(Str, Rc<AxisInfo>)], _dispatchAction: &DispatchAction, api: &Api) {
    // FIXME
    // highlight status modification should be a stage of main process?
    // (Consider conflict (e.g., legend and axisPointer) and setOption)

    // (upstream: `inner(zr)`)
    let store = api.innerStore().get::<LastHighlightsStore>();
    let lastHighlights = store.axisPointerLastHighlights.take();
    let mut newHighlights: Vec<(String, Value)> = Vec::new();

    // Update highlight/downplay status according to axisPointer model.
    // Build hash map and remove duplicate incidentally.
    for (_, axisInfo) in axesInfo {
        let option = axisInfo.axisPointerModel.option();
        if option.get("status").is("show") && axisInfo.triggerEmphasis {
            for batchItem in option.get("seriesDataIndices").as_array().unwrap_or(&[]) {
                let key = format!(
                    "{}|{}",
                    batchItem.get("seriesIndex").to_js_string(),
                    batchItem.get("dataIndex").to_js_string()
                );
                match newHighlights.iter_mut().find(|(known, _)| *known == key) {
                    Some((_, known)) => *known = batchItem.clone(),
                    None => newHighlights.push((key, batchItem.clone())),
                }
            }
        }
    }

    // Diff.
    // `dataIndexInside` should be removed, since the last recorded `dataIndexInside` may have
    // been changed if `dataZoomInside` changed the view. Only `dataIndex` will suffice.
    let makeHighDownItem = |batchItem: &Value| -> Value {
        obj! {
            seriesIndex: batchItem.get("seriesIndex").clone(),
            dataIndex: batchItem.get("dataIndex").clone()
        }
        .into()
    };
    let toDownplay: Vec<Value> = lastHighlights
        .iter()
        .filter(|(key, _)| !newHighlights.iter().any(|(new, _)| new == key))
        .map(|(_, batchItem)| makeHighDownItem(batchItem))
        .collect();
    let toHighlight: Vec<Value> = newHighlights
        .iter()
        .filter(|(key, _)| !lastHighlights.iter().any(|(last, _)| last == key))
        .map(|(_, batchItem)| makeHighDownItem(batchItem))
        .collect();
    store.axisPointerLastHighlights.replace(newHighlights);

    if !toDownplay.is_empty() {
        api.dispatchAction(
            obj! {
                type: "downplay",
                escapeConnect: true,
                // Not blur others when highlight in axisPointer.
                notBlur: true,
                batch: toDownplay
            }
            .into(),
        );
    }
    if !toHighlight.is_empty() {
        api.dispatchAction(
            obj! {
                type: "highlight",
                escapeConnect: true,
                // Not blur others when highlight in axisPointer.
                notBlur: true,
                batch: toHighlight
            }
            .into(),
        );
    }
}

fn findInputAxisInfo<'a>(inputAxesInfo: &'a Value, axisInfo: &AxisInfo) -> Option<&'a Value> {
    let list = inputAxesInfo.as_array()?;
    list.iter().find(|inputAxisInfo| {
        inputAxisInfo.get("axisDim").is(&axisInfo.axis.dim)
            && inputAxisInfo.get("axisIndex").to_number() == axisInfo.axis.model().componentIndex as f64
    })
}

fn makeMapperParam(axisInfo: &AxisInfo) -> Object {
    let axisModel = axisInfo.axis.model();
    let mut item = Object::new();
    let dim = &axisInfo.axis.dim;
    item.set("axisDim", dim.clone());
    item.set("axisIndex", axisModel.componentIndex);
    item.set(format!("{dim}AxisIndex"), axisModel.componentIndex);
    item.set("axisName", axisModel.name());
    item.set(format!("{dim}AxisName"), axisModel.name());
    item.set("axisId", axisModel.id.clone());
    item.set(format!("{dim}AxisId"), axisModel.id.clone());
    item
}

fn illegalPoint(point: &[f64]) -> bool {
    point.len() < 2 || point[0].is_nan() || point[1].is_nan()
}

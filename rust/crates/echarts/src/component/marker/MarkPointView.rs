// Ported from echarts/src/component/marker/MarkPointView.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::El;

use super::markerHelper;
use super::markerModel::mapData;
use super::markerView::{MarkerDraw, MarkerKind};
use crate::chart::helper::{SymbolDraw, SymbolDrawUpdateOpt};
use crate::coord::CoordinateSystem;
use crate::core::Api;
use crate::data::SeriesData;
use crate::model::{ComponentModel, SeriesModel};
use crate::util::innerStore::getECData;
use crate::util::number as numberUtil;
use crate::visual::helper::getVisualFromData;

fn updateMarkerLayout(mpData: &SeriesData, seriesModel: &SeriesModel, api: &Api) {
    let coordSys = seriesModel.coordinateSystem();
    let apiWidth = api.getWidth();
    let apiHeight = api.getHeight();
    let coordRect = coordSys.as_ref().and_then(|coordSys| Some(coordSys.getArea(0.0)?.boundingBox()));
    for idx in 0..mpData.count() {
        let itemModel = mpData.getItemModel(idx);
        let isRelativeToCoordinate = itemModel.get("relativeTo").is("coordinate");
        let [left, top, width, height] = if isRelativeToCoordinate {
            coordRect.map_or([0.0; 4], |coordRect| [coordRect.x, coordRect.y, coordRect.width, coordRect.height])
        } else {
            [0.0, 0.0, apiWidth, apiHeight]
        };

        let xPx = numberUtil::parsePercent(&itemModel.get("x"), width, 0.0) + left;
        let yPx = numberUtil::parsePercent(&itemModel.get("y"), height, 0.0) + top;
        let mut point = if !xPx.is_nan() && !yPx.is_nan() {
            Some([xPx, yPx])
        } else {
            // Chart like bar may have there own marker positioning logic
            let value = mpData.getValues(&mpData.dimensions, idx);
            // Use the getMarkerPosition
            seriesModel.hooks.getMarkerPosition(seriesModel, &value, None, false).or_else(|| {
                let coordSys = coordSys.as_ref()?;
                // (A single axis has only one dimension.)
                let dimensions = coordSys.dimensions().iter().take(2).cloned().collect::<Vec<_>>();
                Some(coordSys.dataToPoint(&mpData.getValues(&dimensions, idx), false))
            })
        };

        // Use x, y if has any
        if let Some(point) = &mut point {
            if !xPx.is_nan() {
                point[0] = xPx;
            }
            if !yPx.is_nan() {
                point[1] = yPx;
            }
        }

        mpData.setItemLayout(idx, point.map(|point| point.to_vec()));
    }
}

impl MarkerDraw for SymbolDraw {
    fn group(&self) -> &El {
        &self.group
    }
}

pub struct MarkPointView;

impl MarkerKind for MarkPointView {
    const type_: &'static str = "markPoint";

    type Draw = SymbolDraw;

    fn updateSeriesTransform(symbolDraw: &SymbolDraw, seriesModel: &Rc<SeriesModel>, mpModel: &Rc<ComponentModel>, api: &Api) {
        updateMarkerLayout(&mpModel.getData(), seriesModel, api);
        symbolDraw.updateLayout(&SymbolDrawUpdateOpt::default());
    }

    fn renderSeries(symbolDraw: &SymbolDraw, seriesModel: &Rc<SeriesModel>, mpModel: &Rc<ComponentModel>, api: &Api) {
        let coordSys = seriesModel.coordinateSystem();
        let seriesData = seriesModel.getData();

        let mpData = createData(coordSys.as_deref(), seriesModel, mpModel);

        // FIXME
        mpModel.setData(mpData.clone());

        updateMarkerLayout(&mpData, seriesModel, api);

        for idx in 0..mpData.count() {
            let itemModel = mpData.getItemModel(idx);
            let mut symbol = itemModel.getShallow("symbol");
            let mut symbolSize = itemModel.getShallow("symbolSize");
            let mut symbolRotate = itemModel.getShallow("symbolRotate");
            let mut symbolOffset = itemModel.getShallow("symbolOffset");
            let symbolKeepAspect = itemModel.getShallow("symbolKeepAspect");

            // TODO: refactor needed: single data item should not support callback function
            let callbacks = [&mut symbol, &mut symbolSize, &mut symbolRotate, &mut symbolOffset];
            if callbacks.iter().any(|value| value.as_func().is_some()) {
                let rawIdx = mpModel.getRawValue(idx, None);
                let dataParams = Value::from(mpModel.getDataParams(idx, None));
                for value in callbacks {
                    // FIXME 这里不兼容 ECharts 2.x，2.x 貌似参数是整个数据？
                    if let Value::Func(callback) = value.clone() {
                        *value = (callback.0)(&[rawIdx.clone(), dataParams.clone()]);
                    }
                }
            }

            let mut style = itemModel.getModel("itemStyle").getItemStyle(&[], None);
            let z2 = itemModel.get("z2");
            let color = getVisualFromData(&seriesData, "color");
            if !style.at("fill").truthy() {
                style.set("fill", color);
            }

            mpData.setItemVisuals(
                idx,
                &obj! {
                    z2: z2.or(0.0),
                    symbol: symbol,
                    symbolSize: symbolSize,
                    symbolRotate: symbolRotate,
                    symbolOffset: symbolOffset,
                    symbolKeepAspect: symbolKeepAspect,
                    style: style
                },
            );
        }

        // TODO Text are wrong
        symbolDraw.updateData(&mpData, SymbolDrawUpdateOpt::default());

        // Set host model for tooltip
        // FIXME
        mpData.eachItemGraphicEl(|el, _| {
            el.traverse(&mut |child| {
                getECData(child).borrow_mut().dataModel = Some(Rc::downgrade(mpModel));
                false
            });
        });
    }
}

fn createData(
    coordSys: Option<&dyn CoordinateSystem>, seriesModel: &SeriesModel, mpModel: &Rc<ComponentModel>,
) -> Rc<SeriesData> {
    let coordDimsInfos = markerHelper::createCoordDimsInfos(coordSys, seriesModel);
    let dimValueGetter = markerHelper::createMarkerDimValueGetter(coordSys.is_some(), &coordDimsInfos);

    let mpData = SeriesData::fromDimensions(coordDimsInfos, Rc::downgrade(mpModel));
    let mut dataOpt = mapData(mpModel, seriesModel, |item| markerHelper::dataTransform(seriesModel, item));
    dataOpt.retain(|item| markerHelper::dataFilter(coordSys, item));

    mpData.initData(&Value::from(dataOpt), Vec::new(), Some(dimValueGetter));

    Rc::new(mpData)
}

// Ported from echarts/src/chart/heatmap/HeatmapView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::core::BoundingRect;
use zrender::graphic::shape::RectShape;
use zrender::graphic::{Path, ZRImage};
use zrender::El;

use super::heatmap_layer::{ColorFuncs, HeatmapLayer};
use crate::component::visualMap::piecewise_model::getPieceList;
use crate::component::visualMap::visual_map_model::{eachTargetSeries, getExtent, inner as visualMapInner};
use crate::coord::axisBand::{calcBandWidth, CalculateBandWidthOpt};
use crate::coord::{isGeoLikeCoordSys, CoordinateSystem};
use crate::core::{Api, TaskProgressParams};
use crate::label::labelStyle::{
    getLabelStatesModels, seriesLabelFetcher, setLabelStyle, DefaultText, LabelStatesModels, SetLabelStyleOpt,
    TextCommonParams,
};
use crate::model::{ComponentModel, GlobalModel, Model, SeriesModel};
use crate::util::graphic::{traverseRenderedElements, HOVER_LAYER_FOR_INCREMENTAL};
use crate::util::log::log;
use crate::util::model::getIncrementalId;
use crate::util::states::toggleHoverEmphasis;
use crate::view::{View, ViewHooks};
use crate::visual::VisualMapping::VisualMappingPiece;

fn getIsInPiecewiseRange(
    dataExtent: [f64; 2], pieceList: &[VisualMappingPiece], selected: &Value,
) -> impl FnMut(f64) -> bool {
    let dataSpan = dataExtent[1] - dataExtent[0];
    let pieceList: Vec<([f64; 2], bool)> = pieceList
        .iter()
        .enumerate()
        .map(|(i, piece)| {
            let interval = piece.interval.unwrap_or([f64::NAN; 2]).map(|value| (value - dataExtent[0]) / dataSpan);
            (interval, selected.get(&i.to_string()).truthy())
        })
        .collect();
    let mut lastIndex = 0;

    move |val| {
        let contains = |i: &usize| {
            let interval = pieceList[*i].0;
            interval[0] <= val && val <= interval[1]
        };
        // Try to find in the location of the last found
        let found = (lastIndex..pieceList.len())
            .find(contains)
            // Not found, back interation
            .or_else(|| (0..lastIndex).rev().find(contains));
        if let Some(i) = found {
            lastIndex = i;
        }
        found.is_some_and(|i| pieceList[i].1)
    }
}

fn getIsInContinuousRange(dataExtent: [f64; 2], range: [f64; 2]) -> impl FnMut(f64) -> bool {
    let dataSpan = dataExtent[1] - dataExtent[0];
    let range = range.map(|value| (value - dataExtent[0]) / dataSpan);
    move |val| val >= range[0] && val <= range[1]
}

/// The styles and the emphasis that all items have, or only one
struct ItemScope {
    emphasisStyle: Object,
    blurStyle: Object,
    selectStyle: Object,
    borderRadius: Value,
    labelStatesModels: LabelStatesModels,
    focus: Value,
    blurScope: Value,
    emphasisDisabled: bool,
}

impl ItemScope {
    fn new(model: &Model) -> ItemScope {
        let emphasisModel = model.getModel("emphasis");
        ItemScope {
            emphasisStyle: emphasisModel.getModel("itemStyle").getItemStyle(&[], None),
            blurStyle: model.getModel(["blur", "itemStyle"]).getItemStyle(&[], None),
            selectStyle: model.getModel(["select", "itemStyle"]).getItemStyle(&[], None),
            // Each item value struct in the data would be firstly
            // {
            //     itemStyle: { borderRadius: [30, 30] },
            //     value: [2022, 02, 22]
            // }
            borderRadius: model.get(["itemStyle", "borderRadius"]),
            labelStatesModels: getLabelStatesModels(model, "label"),
            focus: emphasisModel.get("focus"),
            blurScope: emphasisModel.get("blurScope"),
            emphasisDisabled: emphasisModel.get("disabled").truthy(),
        }
    }
}

#[derive(Default)]
pub struct HeatmapView {
    _progressiveEls: RefCell<Option<Vec<El>>>,
}

impl ViewHooks for HeatmapView {
    fn render(&self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, _: &Value) {
        let mut visualMapOfThisSeries = None;
        ecModel.eachComponent("visualMap", |visualMap, _| {
            eachTargetSeries(visualMap, |targetSeries| {
                if Rc::ptr_eq(targetSeries, seriesModel) {
                    visualMapOfThisSeries = Some(visualMap.clone());
                }
            });
        });

        // Clear previously rendered progressive elements.
        self._progressiveEls.replace(None);

        this.group.removeAll();

        let Some(coordSys) = seriesModel.coordinateSystem() else { return };
        // Heatmap must use with visualMap. Upstream throws in development.
        if matches!(coordSys.type_(), "cartesian2d" | "calendar" | "matrix") {
            self._renderOnGridLike(this, seriesModel, &*coordSys, 0..seriesModel.getData().count(), None);
        } else if isGeoLikeCoordSys(&*coordSys) {
            if let Some(visualMapModel) = visualMapOfThisSeries {
                _renderOnGeo(this, &*coordSys, seriesModel, &visualMapModel, api);
            }
        }
    }

    fn hasIncrementalRender(&self) -> bool {
        true
    }

    fn incrementalPrepareRender(&self, this: &Rc<View>, _: &Rc<SeriesModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value) {
        this.group.removeAll();
    }

    fn incrementalRender(
        &self, params: &TaskProgressParams, this: &Rc<View>, seriesModel: &Rc<SeriesModel>, ecModel: &Rc<GlobalModel>,
        api: &Api, payload: &Value,
    ) {
        if let Some(coordSys) = seriesModel.coordinateSystem() {
            // geo does not support incremental rendering?
            if isGeoLikeCoordSys(&*coordSys) {
                self.render(this, seriesModel, ecModel, api, payload);
            } else {
                self._progressiveEls.replace(Some(Vec::new()));
                self._renderOnGridLike(this, seriesModel, &*coordSys, params.start..params.end, Some(true));
            }
        }
    }

    fn eachRendered(&self, this: &View, cb: &mut dyn FnMut(&El) -> bool) {
        traverseRenderedElements(&self._progressiveEls, &this.group, cb);
    }
}

impl HeatmapView {
    fn _renderOnGridLike(
        &self, this: &Rc<View>, seriesModel: &Rc<SeriesModel>, coordSys: &dyn CoordinateSystem, range: Range<usize>,
        useIncremental: Option<bool>,
    ) {
        let isCartesian2d = coordSys.type_() == "cartesian2d";
        let isMatrix = coordSys.type_() == "matrix";
        let mut width = f64::NAN;
        let mut height = f64::NAN;
        let mut xAxisExtent = [f64::NAN; 2];
        let mut yAxisExtent = [f64::NAN; 2];

        if isCartesian2d {
            let (Some(xAxis), Some(yAxis)) = (coordSys.getAxis("x"), coordSys.getAxis("y")) else { return };

            // Heatmap on cartesian must have two category axes, with boundaryGap true. Upstream throws in development.
            // Its release build goes on. Without a band the cells have no size, so there is nothing to paint.
            if xAxis.type_ != "category" || yAxis.type_ != "category" {
                log("Heatmap on cartesian must have two category axes");
                return;
            }

            // add 0.5px to avoid the gaps
            width = calcBandWidth(&xAxis, CalculateBandWidthOpt::default()).w + 0.5;
            height = calcBandWidth(&yAxis, CalculateBandWidthOpt::default()).w + 0.5;
            xAxisExtent = xAxis.scale.getExtent();
            yAxisExtent = yAxis.scale.getExtent();
        }

        let group = &this.group;
        let data = seriesModel.getData();

        let ofSeries = ItemScope::new(seriesModel);

        let dataDims: Vec<_> = (if isCartesian2d || isMatrix { &["x", "y", "value"][..] } else { &["time", "value"] })
            .iter()
            .map(|dim| data.mapDimension(dim))
            .collect();
        let valueOf = |dim: usize, idx: usize| dataDims[dim].as_ref().map_or(f64::NAN, |dim| data.get(dim, idx));

        for idx in range {
            let style = data.getItemVisual(idx, "style").as_object().cloned().unwrap_or_default();
            let defaultOpacity = style.at("opacity").as_f64();

            let shape = if isCartesian2d {
                let dataDimX = valueOf(0, idx);
                let dataDimY = valueOf(1, idx);

                // Ignore empty data and out of extent data
                if valueOf(2, idx).is_nan()
                    || dataDimX.is_nan()
                    || dataDimY.is_nan()
                    || dataDimX < xAxisExtent[0]
                    || dataDimX > xAxisExtent[1]
                    || dataDimY < yAxisExtent[0]
                    || dataDimY > yAxisExtent[1]
                {
                    continue;
                }

                let point = coordSys.dataToPoint(&[dataDimX.into(), dataDimY.into()], false);
                BoundingRect { x: point[0] - width / 2.0, y: point[1] - height / 2.0, width, height }
            } else if isMatrix {
                // (With `null`, which is no category, where a number would be 0.)
                let dims: Vec<Str> = dataDims[..2].iter().map(|dim| dim.clone().unwrap_or_default()).collect();
                let value = data.getValues(&dims, idx);
                let Some(layout) = coordSys.dataToLayout(&value.into()) else { continue };
                if layout.rect.x.is_nan() {
                    continue;
                }
                layout.rect
            } else {
                // Calendar
                // Ignore empty data
                if valueOf(1, idx).is_nan() {
                    continue;
                }
                let value: Vec<Value> = vec![valueOf(0, idx).into()];
                let Some(layout) = coordSys.dataToLayout(&value.into()) else { continue };
                let shape = layout.contentRect.unwrap_or(layout.rect);
                if shape.x.is_nan() || shape.y.is_nan() {
                    continue;
                }
                shape
            };

            // Optimization for large dataset
            let ofItem = data.hasItemOption.get().then(|| ItemScope::new(&data.getItemModel(idx)));
            let scope = ofItem.as_ref().unwrap_or(&ofSeries);

            let BoundingRect { x, y, width, height } = shape;
            let rect = Path::new(RectShape { x, y, width, height, r: scope.borderRadius.clone() });
            rect.useStyle(style);
            if !isCartesian2d {
                rect.z2.set(1.0);
            }

            let rawValue = seriesModel.getRawValue(idx, None);
            let value = rawValue.at(2);
            let defaultText = if value.is_nullish() { "-".into() } else { value.to_js_string().into() };

            setLabelStyle(
                &rect,
                &scope.labelStatesModels,
                &SetLabelStyleOpt {
                    labelFetcher: Some(seriesLabelFetcher(seriesModel)),
                    labelDataIndex: idx,
                    common: TextCommonParams { defaultOpacity, ..TextCommonParams::default() },
                    defaultText: DefaultText::Text(defaultText),
                    ..SetLabelStyleOpt::default()
                },
                None,
            );

            rect.ensureState("emphasis", |state| state.set("style", scope.emphasisStyle.clone()));
            rect.ensureState("blur", |state| state.set("style", scope.blurStyle.clone()));
            rect.ensureState("select", |state| state.set("style", scope.selectStyle.clone()));

            toggleHoverEmphasis(&rect, &scope.focus, &scope.blurScope, scope.emphasisDisabled);

            // (This is not 0 without `useIncremental` either.)
            rect.incremental.set(getIncrementalId(seriesModel, useIncremental));
            // PENDING
            if useIncremental == Some(true) {
                // Rect must use hover layer if it's incremental.
                rect.ensureState("emphasis", |state| state.set("hoverLayer", HOVER_LAYER_FOR_INCREMENTAL));
            }

            group.add(&rect);
            data.setItemGraphicEl(idx, Some(&rect));

            if let Some(progressiveEls) = &mut *self._progressiveEls.borrow_mut() {
                progressiveEls.push(rect);
            }
        }
    }
}

fn _renderOnGeo(
    this: &Rc<View>, geo: &dyn CoordinateSystem, seriesModel: &SeriesModel, visualMapModel: &Rc<ComponentModel>, api: &Api,
) {
    let visualMap = visualMapInner(visualMapModel);
    let color = |state: &str| visualMap.targetVisuals.borrow().get(state).and_then(|visuals| visuals.get("color").cloned());
    // Data range must have color visuals
    let (Some(inRangeColor), Some(outOfRangeColor)) = (color("inRange"), color("outOfRange")) else { return };

    let data = seriesModel.getData();
    let number = |key: &str| seriesModel.get(key).to_number();
    let hmLayer = HeatmapLayer {
        blurSize: number("blurSize"),
        pointSize: number("pointSize"),
        minOpacity: number("minOpacity"),
        maxOpacity: number("maxOpacity"),
    };

    let Some(mut rect) = geo.getViewRect() else { return };
    rect.applyTransform(geo.getRoamTransform().as_ref());

    // Clamp on viewport
    let x = mathMax(rect.x, 0.0);
    let y = mathMax(rect.y, 0.0);
    let x2 = mathMin(rect.width + rect.x, api.getWidth());
    let y2 = mathMin(rect.height + rect.y, api.getHeight());
    let width = x2 - x;
    let height = y2 - y;

    let dims = ["lng", "lat", "value"].map(|dim| data.mapDimension(dim));
    let points: Vec<[f64; 3]> = (0..data.count())
        .map(|idx| {
            let [lng, lat, value] = [0, 1, 2].map(|i| dims[i].as_ref().map_or(f64::NAN, |dim| data.get(dim, idx)));
            let pt = geo.dataToPoint(&[lng.into(), lat.into()], false);
            [pt[0] - x, pt[1] - y, value]
        })
        .collect();

    let dataExtent = getExtent(visualMapModel);
    let mut isInRange: Box<dyn FnMut(f64) -> bool> = if visualMapModel.subType == "continuous" {
        let range = visualMapModel.get("range");
        Box::new(getIsInContinuousRange(dataExtent, [0, 1].map(|i| range.at(i).to_number())))
    } else {
        Box::new(getIsInPiecewiseRange(dataExtent, &getPieceList(visualMapModel), &visualMapModel.get("selected")))
    };

    let normalizer = inRangeColor.getNormalizer();
    let canvas = hmLayer.update(
        &points,
        width,
        height,
        |value| normalizer.call(&value.into()),
        &ColorFuncs { inRange: inRangeColor.getColorMapper(), outOfRange: outOfRangeColor.getColorMapper() },
        &mut isInRange,
    );
    let img = ZRImage::new(obj! { width: width, height: height, x: x, y: y, image: Value::Native(canvas) });
    img.silent.set(true);
    this.group.add(&img);
}

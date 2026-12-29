// Ported from echarts/src/chart/bar/BarView.ts — keep in sync with upstream
//!
//! TODO: polar (with `roundCap` and `sectorLabel`), progressive rendering

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::core::jsMath::{compare, max as mathMax, min as mathMin};
use zrender::core::platform::log;
use zrender::core::{BoundingRect, HandlerId, PathProxy};
use zrender::graphic::shape::{BuildOptions, FlatPoints, RectShape};
use zrender::graphic::{Group, Path};
use zrender::{El, ElementEvent};

use crate::animation::basicTransition::{initProps, removeElementWithFadeOut, saveOldStyle, updateProps};
use crate::chart::helper::createClipPathFromCoordSys::createClipPath;
use crate::chart::helper::labelHelper::{getDefaultInterpolatedLabel, getDefaultLabel};
use crate::coord::cartesian::Cartesian2D;
use crate::coord::{downcast, Axis, CoordinateSystem};
use crate::core::Api;
use crate::data::{DiffOp, SeriesData};
use crate::label::labelStyle::{
    getLabelStatesModels, labelInner, seriesLabelFetcher, setLabelStyle, setLabelValueAnimation, DefaultText,
    SetLabelStyleOpt, TextCommonParams,
};
use crate::model::{ComponentModel, GlobalModel, Model, SeriesModel};
use crate::util::graphic::{rectFrom, rectToObject};
use crate::util::innerStore::getECData;
use crate::util::states::{setStatesStylesFromModel, toggleHoverEmphasis};
use crate::util::types::getECElement;
use crate::view::{View, ViewHooks};

type RectLayout = BoundingRect;

#[derive(Clone)]
struct RealtimeSortConfig {
    baseAxis: Rc<Axis>,
    otherAxis: Rc<Axis>,
}

/// upstream: `OrdinalSortInfo['ordinalNumbers']`
type OrdinalNumbers = Vec<f64>;

/// The members of upstream's `BarView`
struct Members {
    _data: RefCell<Option<Rc<SeriesData>>>,

    _isLargeDraw: Cell<Option<bool>>,

    _isFirstFrame: Cell<bool>, // First frame after series added
    _onRendered: Cell<Option<HandlerId>>,

    _backgroundGroup: RefCell<Option<El>>,

    _backgroundEls: RefCell<Vec<Option<El>>>,

    _model: RefCell<Option<Rc<SeriesModel>>>,
}

pub struct BarView(Rc<Members>);

impl Default for BarView {
    fn default() -> Self {
        BarView(Rc::new(Members {
            _data: RefCell::default(),
            _isLargeDraw: Cell::new(None),
            _isFirstFrame: Cell::new(true),
            _onRendered: Cell::new(None),
            _backgroundGroup: RefCell::default(),
            _backgroundEls: RefCell::default(),
            _model: RefCell::default(),
        }))
    }
}

impl ViewHooks for BarView {
    fn render(
        &self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) {
        let me = &self.0;
        me._model.replace(Some(seriesModel.clone()));

        me._removeOnRenderedListener(api);

        me._updateDrawMode(&this.group, seriesModel);

        let Some(coord) = seriesModel.coordinateSystem().and_then(downcast::<Cartesian2D>) else {
            log("Only cartesian2d and polar supported for bar.");
            return;
        };
        if me._isLargeDraw.get() == Some(true) {
            me._renderLarge(&this.group, seriesModel);
        } else {
            me._renderNormal(&this.group, seriesModel, &coord, api, payload);
        }
    }

    fn remove(&self, this: &Rc<View>, _: &Rc<GlobalModel>, api: &Api) {
        let model = self.0._model.borrow().clone();
        self.0._clear(&this.group, model.as_ref());
        self.0._removeOnRenderedListener(api);
    }

    fn dispose(&self, _: &Rc<View>, _: &Rc<GlobalModel>, api: &Api) {
        self.0._removeOnRenderedListener(api);
    }
}

impl Members {
    fn _updateDrawMode(&self, group: &El, seriesModel: &SeriesModel) {
        let isLargeDraw = Some(seriesModel.series.pipelineContext.get().large);
        if isLargeDraw != self._isLargeDraw.get() {
            self._isLargeDraw.set(isLargeDraw);
            self._clear(group, None);
        }
    }

    fn _renderNormal(
        self: &Rc<Self>, group: &El, seriesModel: &Rc<SeriesModel>, coord: &Rc<Cartesian2D>, api: &Api, payload: &Value,
    ) {
        let data = seriesModel.getData();
        let oldData = self._data.borrow().clone();

        let Some(baseAxis) = coord.getBaseAxis() else { return };
        let isHorizontalOrRadial = baseAxis.isHorizontal();

        let hasAnimation = seriesModel.isAnimationEnabled();

        let realtimeSortCfg = shouldRealtimeSort(seriesModel, coord);

        if let Some(realtimeSortCfg) = &realtimeSortCfg {
            self._enableRealtimeSort(realtimeSortCfg, &data, api);
        }

        let needsClip = seriesModel.getShallowIgnoreParent("clip", true).truthy() || realtimeSortCfg.is_some();
        // Both `cartesian2d` and `polar` has `getArea()`.
        let coordSysClipArea = coord.getAreaRect(0.0);
        // If there is clipPath created in large mode. Remove it.
        group.removeClipPath();
        // We don't use clipPath in normal mode because we needs a perfect animation
        // And don't want the label are clipped.
        // Instead, `clip` is used in normal mode.

        let drawBackground = seriesModel.getShallowIgnoreParent("showBackground", true).truthy();
        let backgroundModel = seriesModel.getModel("backgroundStyle");
        let barBorderRadius = backgroundModel.get("borderRadius").or_falsy(0.0);

        let mut bgEls: Vec<Option<El>> = Vec::new();
        let oldBgEls = self._backgroundEls.borrow().clone();

        let isInitSort = payload.get("isInitSort").truthy();
        let isChangeOrder = payload.get("type").is("changeAxisOrder");

        let styleBackground = |bgEl: &El| {
            bgEl.useStyle(backgroundModel.getItemStyle(&[], None));
            // Only cartesian2d support borderRadius.
            bgEl.setShapeValue("r", barBorderRadius.clone());
        };
        let createBackground = |dataIndex: usize| {
            let bgLayout = getLayout(&data, dataIndex, None)?;
            let bgEl = Path::new(createBackgroundShape(isHorizontalOrRadial, &bgLayout, coord));
            bgEl.silent.set(true);
            bgEl.z2.set(0.0);
            styleBackground(&bgEl);
            Some(bgEl)
        };
        let setBackgroundEl = |bgEls: &mut Vec<Option<El>>, dataIndex: usize, bgEl: &Option<El>| {
            if bgEls.len() <= dataIndex {
                bgEls.resize(dataIndex + 1, None);
            }
            bgEls[dataIndex].clone_from(bgEl);
        };
        let toTarget = |el: &El, layout: &RectLayout, dataIndex: usize, isUpdate: bool| {
            let shape = obj! { shape: rectToObject(layout) };
            if isInitSort {
                el.attr(&shape);
            } else if let Some(realtimeSortCfg) = &realtimeSortCfg {
                updateRealtimeAnimation(
                    realtimeSortCfg,
                    seriesModel,
                    el,
                    layout,
                    dataIndex,
                    isHorizontalOrRadial,
                    isUpdate,
                    isUpdate && isChangeOrder,
                );
            } else if isUpdate {
                updateProps(el, &shape, seriesModel, dataIndex);
            } else {
                initProps(el, &shape, seriesModel, dataIndex);
            }
        };

        for op in data.diff(oldData.as_deref()).execute() {
            match op {
                DiffOp::Add(dataIndex) => {
                    let itemModel = data.getItemModel(dataIndex);
                    let Some(mut layout) = getLayout(&data, dataIndex, Some(&itemModel)) else { continue };

                    if drawBackground {
                        setBackgroundEl(&mut bgEls, dataIndex, &createBackground(dataIndex));
                    }

                    // If dataZoom in filteMode: 'empty', the baseValue can be set as NaN in "axisProxy".
                    if !data.hasValue(dataIndex) || !isValidLayout(&layout) {
                        continue;
                    }

                    // Clip will modify the layout params.
                    // And return a boolean to determine if the shape are fully clipped.
                    let isClipped = needsClip && clip(&coordSysClipArea, &mut layout);

                    let el = createElement(&layout, isHorizontalOrRadial, hasAnimation);
                    if realtimeSortCfg.is_some() {
                        // Force label animation because even if the element is
                        // ignored because it's clipped, it may not be clipped after
                        // changing order. Then, if not using forceLabelAnimation,
                        // the label animation was never started, in which case,
                        // the label will be the final value and doesn't have label
                        // animation.
                        getECElement(&el).forceLabelAnimation.set(true);
                    }

                    updateStyle(&el, &data, dataIndex, &itemModel, &layout, seriesModel, isHorizontalOrRadial, coord);
                    toTarget(&el, &layout, dataIndex, false);

                    data.setItemGraphicEl(dataIndex, Some(&el));

                    group.add(&el);
                    el.ignore.set(isClipped);
                }
                DiffOp::Update(newIndex, oldIndex) => {
                    let itemModel = data.getItemModel(newIndex);
                    let Some(mut layout) = getLayout(&data, newIndex, Some(&itemModel)) else { continue };

                    if drawBackground {
                        let bgEl = if oldBgEls.is_empty() {
                            let bgEl = createBackground(oldIndex);
                            setBackgroundEl(&mut bgEls, oldIndex, &bgEl);
                            bgEl
                        } else {
                            let bgEl = oldBgEls.get(oldIndex).cloned().flatten().or_else(|| createBackground(newIndex));
                            if let Some(bgEl) = &bgEl {
                                styleBackground(bgEl);
                            }
                            setBackgroundEl(&mut bgEls, newIndex, &bgEl);
                            bgEl
                        };
                        if let (Some(bgEl), Some(bgLayout)) = (bgEl, getLayout(&data, newIndex, None)) {
                            let shape = createBackgroundShape(isHorizontalOrRadial, &bgLayout, coord);
                            let shape = BoundingRect { x: shape.x, y: shape.y, width: shape.width, height: shape.height };
                            updateProps(&bgEl, &obj! { shape: rectToObject(&shape) }, seriesModel, newIndex);
                        }
                    }

                    let el = oldData.as_ref().and_then(|oldData| oldData.getItemGraphicEl(oldIndex));
                    if !data.hasValue(newIndex) || !isValidLayout(&layout) {
                        if let Some(el) = el {
                            group.remove(&el);
                        }
                        continue;
                    }

                    let isClipped = needsClip && clip(&coordSysClipArea, &mut layout);
                    if let Some(el) = el.as_ref().filter(|_| isClipped) {
                        group.remove(el);
                    }

                    let el = match el {
                        Some(el) => {
                            saveOldStyle(&el);
                            el
                        }
                        None => createElement(&layout, isHorizontalOrRadial, hasAnimation),
                    };

                    if realtimeSortCfg.is_some() {
                        getECElement(&el).forceLabelAnimation.set(true);
                    }

                    if isChangeOrder {
                        if let Some(textEl) = el.getTextContent() {
                            let labelInnerStore = labelInner(&textEl);
                            let mut labelInnerStore = labelInnerStore.borrow_mut();
                            if !labelInnerStore.prevValue.is_nullish() {
                                // Set preValue to be value so that no new label
                                // should be started, otherwise, it will take a full
                                // `animationDurationUpdate` time to finish the
                                // animation, which is not expected.
                                labelInnerStore.prevValue = labelInnerStore.value.clone();
                            }
                        }
                    }
                    // Not change anything if only order changed.
                    // Especially not change label.
                    else {
                        updateStyle(&el, &data, newIndex, &itemModel, &layout, seriesModel, isHorizontalOrRadial, coord);
                    }

                    toTarget(&el, &layout, newIndex, true);

                    data.setItemGraphicEl(newIndex, Some(&el));
                    el.ignore.set(isClipped);
                    group.add(&el);
                }
                DiffOp::Remove(dataIndex) => {
                    if let Some(el) = oldData.as_ref().and_then(|oldData| oldData.getItemGraphicEl(dataIndex)) {
                        removeElementWithFadeOut(&el, seriesModel, Some(dataIndex));
                    }
                }
                _ => {}
            }
        }

        let bgGroup = self._backgroundGroup.borrow_mut().get_or_insert_with(Group::new).clone();
        bgGroup.removeAll();

        for bgEl in bgEls.iter().flatten() {
            bgGroup.add(bgEl);
        }
        group.add(&bgGroup);
        self._backgroundEls.replace(bgEls);

        self._data.replace(Some(data));
    }

    fn _renderLarge(&self, group: &El, seriesModel: &Rc<SeriesModel>) {
        self._clear(group, None);
        createLarge(seriesModel, group);
        self._updateLargeClip(group, seriesModel);
    }

    fn _updateLargeClip(&self, group: &El, seriesModel: &Rc<SeriesModel>) {
        // Use clipPath in large mode.
        let clipPath = if seriesModel.getShallowIgnoreParent("clip", true).truthy() {
            createClipPath(seriesModel.coordinateSystem().as_ref(), false, seriesModel, None, None)
        } else {
            None
        };
        match clipPath {
            Some(clipPath) => group.setClipPath(&clipPath),
            None => group.removeClipPath(),
        }
    }

    fn _enableRealtimeSort(self: &Rc<Self>, realtimeSortCfg: &RealtimeSortConfig, data: &Rc<SeriesData>, api: &Api) {
        // If no data in the first frame, wait for data to initSort
        if data.count() == 0 {
            return;
        }

        let baseAxis = &realtimeSortCfg.baseAxis;

        if self._isFirstFrame.get() {
            self._dispatchInitSort(data, realtimeSortCfg, api);
            self._isFirstFrame.set(false);
        } else {
            let this = Rc::downgrade(self);
            let weakApi = Rc::downgrade(api);
            let data = data.clone();
            let baseAxis = baseAxis.clone();
            let handler = api.getZr().handler.events.on("rendered", move |_| {
                let (Some(this), Some(api)) = (this.upgrade(), weakApi.upgrade()) else { return };
                let isHorizontal = baseAxis.isHorizontal();
                let orderMapping = |idx: usize| {
                    let el = data.getItemGraphicEl(idx);
                    let shape = el.as_ref().and_then(|el| el.shape::<RectShape>());
                    // The result should be consistent with the initial sort by data value.
                    // Do not support the case that both positive and negative exist.
                    let size = shape.map_or(0.0, |shape| if isHorizontal { shape.height } else { shape.width }).abs();
                    // If data is NaN, shape.xxx may be NaN, so use || 0 here in case
                    if size.is_nan() { 0.0 } else { size }
                };
                this._updateSortWithinSameData(&data, &orderMapping, &baseAxis, &api);
            });
            self._onRendered.set(Some(handler));
        }
    }

    fn _updateSortWithinSameData(
        &self, data: &SeriesData, orderMapping: &dyn Fn(usize) -> f64, baseAxis: &Axis, api: &Api,
    ) {
        if !isOrderChangedWithinSameData(data, orderMapping, baseAxis) {
            return;
        }

        let sortInfo = dataSort(data, baseAxis, orderMapping);

        if isOrderDifferentInView(&sortInfo, baseAxis) {
            self._removeOnRenderedListener(api);
            api.dispatchAction(
                obj! {
                    type: "changeAxisOrder",
                    componentType: format!("{}Axis", baseAxis.dim),
                    axisId: baseAxis.model().componentIndex as f64,
                    sortInfo: obj! { ordinalNumbers: sortInfo }
                }
                .into(),
            );
        }
    }

    fn _dispatchInitSort(&self, data: &SeriesData, realtimeSortCfg: &RealtimeSortConfig, api: &Api) {
        let baseAxis = &realtimeSortCfg.baseAxis;
        let Some(valueDim) = data.mapDimension(&realtimeSortCfg.otherAxis.dim) else { return };
        let sortResult = dataSort(data, baseAxis, &|dataIdx| data.get(&valueDim, dataIdx));
        api.dispatchAction(
            obj! {
                type: "changeAxisOrder",
                componentType: format!("{}Axis", baseAxis.dim),
                isInitSort: true,
                axisId: baseAxis.model().componentIndex as f64,
                sortInfo: obj! { ordinalNumbers: sortResult }
            }
            .into(),
        );
    }

    fn _removeOnRenderedListener(&self, api: &Api) {
        if let Some(onRendered) = self._onRendered.take() {
            api.getZr().handler.events.off(None, Some(onRendered));
        }
    }

    fn _clear(&self, group: &El, model: Option<&Rc<SeriesModel>>) {
        let data = self._data.borrow_mut().take();
        match (model, data) {
            (Some(model), Some(data)) if model.isAnimationEnabled() && self._isLargeDraw.get() != Some(true) => {
                self._removeBackground(group);
                self._backgroundEls.take();

                data.eachItemGraphicEl(|el, _| {
                    let dataIndex = getECData(el).borrow().dataIndex;
                    removeElementWithFadeOut(el, model, dataIndex);
                });
            }
            _ => {
                group.removeAll();
            }
        }
        self._isFirstFrame.set(true);
    }

    fn _removeBackground(&self, group: &El) {
        if let Some(backgroundGroup) = self._backgroundGroup.borrow_mut().take() {
            group.remove(&backgroundGroup);
        }
    }
}

fn dataSort(data: &SeriesData, baseAxis: &Axis, orderMapping: &dyn Fn(usize) -> f64) -> OrdinalNumbers {
    let mut info = Vec::new();
    if let Some(dim) = data.mapDimension(&baseAxis.dim) {
        data.each(&[dim], |ordinalNumber, dataIdx| info.push((orderMapping(dataIdx), ordinalNumber[0])));
    }

    // If NaN, it will be treated as min val.
    let value = |mappedValue: f64| if mappedValue.is_nan() { f64::NEG_INFINITY } else { mappedValue };
    info.sort_by(|(a, _), (b, _)| compare(value(*b), value(*a)));

    info.into_iter().map(|(_, ordinalNumber)| ordinalNumber).collect()
}

fn isOrderChangedWithinSameData(data: &SeriesData, orderMapping: &dyn Fn(usize) -> f64, baseAxis: &Axis) -> bool {
    let (Some(scale), Some(ordinalDataDim)) = (baseAxis.scale.ordinal(), data.mapDimension(&baseAxis.dim)) else {
        return false;
    };

    let mut lastValue = f64::MAX;
    let len = scale.getOrdinalMeta().categories.borrow().len();
    for tickNum in 0..len {
        let rawIdx = data.rawIndexOf(&ordinalDataDim, scale.getRawOrdinalNumber(tickNum as f64));
        // If some tick have no bar, the tick will be treated as min.
        // PENDING: if dataZoom on baseAxis exits, is it a performance issue?
        let value = match rawIdx {
            // (`Number.MIN_VALUE`)
            None => 5e-324,
            Some(rawIdx) => data.indexOfRawIndex(rawIdx).map_or(0.0, orderMapping),
        };
        if value > lastValue {
            return true;
        }
        lastValue = value;
    }
    false
}

/// Consider the case when A and B changed order, whose representing
/// bars are both out of sight, we don't wish to trigger reorder action
/// as long as the order in the view doesn't change.
fn isOrderDifferentInView(orderInfo: &OrdinalNumbers, baseAxis: &Axis) -> bool {
    let Some(scale) = baseAxis.scale.ordinal() else { return false };
    let extent = baseAxis.scale.getExtent();

    let tickNum = mathMax(0.0, extent[0]) as usize;
    let tickMax = mathMin(extent[1], scale.getOrdinalMeta().categories.borrow().len() as f64 - 1.0);
    (tickNum..)
        .take_while(|tickNum| *tickNum as f64 <= tickMax)
        .any(|tickNum| orderInfo.get(tickNum).is_none_or(|number| *number != scale.getRawOrdinalNumber(tickNum as f64)))
}

fn clip(coordSysClipArea: &BoundingRect, layout: &mut RectLayout) -> bool {
    let isWidthNegative = layout.width < 0.0;
    let isHeightNegative = layout.height < 0.0;
    // Needs positive width and height
    if isWidthNegative {
        layout.x += layout.width;
        layout.width = -layout.width;
    }
    if isHeightNegative {
        layout.y += layout.height;
        layout.height = -layout.height;
    }

    let coordSysX2 = coordSysClipArea.x + coordSysClipArea.width;
    let coordSysY2 = coordSysClipArea.y + coordSysClipArea.height;
    let x = mathMax(layout.x, coordSysClipArea.x);
    let x2 = mathMin(layout.x + layout.width, coordSysX2);
    let y = mathMax(layout.y, coordSysClipArea.y);
    let y2 = mathMin(layout.y + layout.height, coordSysY2);

    let xClipped = x2 < x;
    let yClipped = y2 < y;

    // When xClipped or yClipped, the element will be marked as `ignore`.
    // But we should also place the element at the edge of the coord sys bounding rect.
    // Because if data changed and the bar shows again, its transition animation
    // will begin at this place.
    layout.x = if xClipped && x > coordSysX2 { x2 } else { x };
    layout.y = if yClipped && y > coordSysY2 { y2 } else { y };
    layout.width = if xClipped { 0.0 } else { x2 - x };
    layout.height = if yClipped { 0.0 } else { y2 - y };

    // Reverse back
    if isWidthNegative {
        layout.x += layout.width;
        layout.width = -layout.width;
    }
    if isHeightNegative {
        layout.y += layout.height;
        layout.height = -layout.height;
    }

    xClipped || yClipped
}

/// upstream: `elementCreator.cartesian2d`
fn createElement(layout: &RectLayout, isHorizontal: bool, hasAnimation: bool) -> El {
    let mut rectShape =
        RectShape { x: layout.x, y: layout.y, width: layout.width, height: layout.height, ..RectShape::default() };
    if hasAnimation {
        if isHorizontal {
            rectShape.height = 0.0;
        } else {
            rectShape.width = 0.0;
        }
    }
    let rect = Path::new(rectShape);
    rect.z2.set(1.0);

    rect.name.replace("item".into());

    rect
}

fn shouldRealtimeSort(seriesModel: &SeriesModel, coordSys: &Cartesian2D) -> Option<RealtimeSortConfig> {
    if !seriesModel.getShallowIgnoreParent("realtimeSort", true).truthy() {
        return None;
    }
    let baseAxis = coordSys.getBaseAxis()?;
    if baseAxis.scale.ordinal().is_none() {
        log("`realtimeSort` will not work because this bar series is not based on a category axis.");
        return None;
    }
    let otherAxis = coordSys.getOtherAxis(&baseAxis)?;
    Some(RealtimeSortConfig { baseAxis, otherAxis })
}

#[allow(clippy::too_many_arguments)]
fn updateRealtimeAnimation(
    realtimeSortCfg: &RealtimeSortConfig, seriesModel: &Rc<SeriesModel>, el: &El, layout: &RectLayout, newIndex: usize,
    isHorizontal: bool, isUpdate: bool, isChangeOrder: bool,
) {
    let x = obj! { x: layout.x, width: layout.width };
    let y = obj! { y: layout.y, height: layout.height };
    let [axisTarget, seriesTarget] = if isHorizontal { [x, y] } else { [y, x] };
    let setProps = |target: Object, model: &Rc<ComponentModel>| {
        let props = obj! { shape: target };
        if isUpdate {
            updateProps(el, &props, model, newIndex);
        } else {
            initProps(el, &props, model, newIndex);
        }
    };

    if !isChangeOrder {
        // Keep the original growth animation if only axis order changed.
        // Not start a new animation.
        setProps(seriesTarget, seriesModel);
    }

    let axisModel = realtimeSortCfg.baseAxis.model();
    setProps(axisTarget, if seriesModel.isAnimationEnabled() { &axisModel } else { seriesModel });
}

fn isValidLayout(layout: &RectLayout) -> bool {
    [layout.x, layout.y, layout.width, layout.height].iter().all(|value| value.is_finite())
}

/// itemModel is only used to get borderWidth, which is not needed
/// when calculating bar background layout.
fn getLayout(data: &SeriesData, dataIndex: usize, itemModel: Option<&Model>) -> Option<RectLayout> {
    let layout = rectFrom(&data.getItemLayout(dataIndex))?;

    let fixedLineWidth = itemModel.map_or(0.0, |itemModel| getLineWidth(itemModel, &layout));

    // fix layout with lineWidth
    let signX = if layout.width > 0.0 { 1.0 } else { -1.0 };
    let signY = if layout.height > 0.0 { 1.0 } else { -1.0 };
    Some(RectLayout {
        x: layout.x + signX * fixedLineWidth / 2.0,
        y: layout.y + signY * fixedLineWidth / 2.0,
        width: layout.width - signX * fixedLineWidth,
        height: layout.height - signY * fixedLineWidth,
    })
}

#[allow(clippy::too_many_arguments)]
fn updateStyle(
    el: &El, data: &Rc<SeriesData>, dataIndex: usize, itemModel: &Model, layout: &RectLayout,
    seriesModel: &Rc<SeriesModel>, isHorizontalOrRadial: bool, coordSys: &Cartesian2D,
) {
    let style = data.getItemVisual(dataIndex, "style").as_object().cloned().unwrap_or_default();

    let borderRadius = itemModel.get(["itemStyle", "borderRadius"]).or_falsy(0.0);
    el.setShapeValue("r", borderRadius);

    let fill = style.at("fill").clone();
    let opacity = style.at("opacity").clone();
    el.useStyle(style);

    let cursorStyle = itemModel.getShallow("cursor");
    if cursorStyle.truthy() {
        el.attrKV("cursor", cursorStyle);
    }

    let labelPositionOutside = if isHorizontalOrRadial {
        getLabelPositionForHorizontal(layout, coordSys)
    } else {
        getLabelPositionForVertical(layout, coordSys)
    };

    let labelStatesModels = getLabelStatesModels(itemModel, "label");

    setLabelStyle(
        el,
        &labelStatesModels,
        &SetLabelStyleOpt {
            common: TextCommonParams {
                inheritColor: fill,
                defaultOpacity: opacity.as_f64(),
                defaultOutsidePosition: labelPositionOutside.into(),
                ..Default::default()
            },
            labelFetcher: Some(seriesLabelFetcher(seriesModel)),
            labelDataIndex: dataIndex,
            defaultText: DefaultText::Text(getDefaultLabel(data, dataIndex)),
            ..Default::default()
        },
        None,
    );

    let label = el.getTextContent();

    setLabelValueAnimation(
        label.as_ref(),
        &labelStatesModels,
        seriesModel.getRawValue(dataIndex, None),
        getDefaultInterpolatedLabel(data),
    );

    let emphasisModel = itemModel.getModel("emphasis");
    toggleHoverEmphasis(
        el,
        &emphasisModel.get("focus"),
        &emphasisModel.get("blurScope"),
        emphasisModel.get("disabled").truthy(),
    );
    setStatesStylesFromModel(el, itemModel, "itemStyle", None);
}

/// In case width or height are too small.
fn getLineWidth(itemModel: &Model, rawLayout: &RectLayout) -> f64 {
    // Has no border.
    let borderColor = itemModel.get(["itemStyle", "borderColor"]);
    if !borderColor.truthy() || borderColor.is("none") {
        return 0.0;
    }
    let lineWidth = itemModel.get(["itemStyle", "borderWidth"]).or_falsy(0.0).to_number();
    // width or height may be NaN for empty data
    let size = |size: f64| if size.is_nan() { f64::MAX } else { size.abs() };
    mathMin(mathMin(lineWidth, size(rawLayout.width)), size(rawLayout.height))
}

zrender::shape! {
    /// upstream: `LargePath`
    LargeBarShape, "largeBar" {
        points: FlatPoints = FlatPoints::default(),
        baseDimIdx: f64 = 0.0,
        barWidth: f64 = 0.0,
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            // Drawing lines is more efficient than drawing
            // a whole line or drawing rects.
            for [x, y, width, height] in self.rects() {
                ctx.rect(x, y, width, height);
            }
        }
    }
}

impl LargeBarShape {
    fn rects(&self) -> impl Iterator<Item = [f64; 4]> + '_ {
        let isBaseX = self.baseDimIdx == 0.0;
        self.points.chunks_exact(3).map(move |bar| {
            let [width, height] = if isBaseX { [self.barWidth, bar[2]] } else { [bar[2], self.barWidth] };
            [bar[0], bar[1], width, height]
        })
    }
}

fn createLarge(seriesModel: &SeriesModel, group: &El) {
    // TODO support polar
    let data = seriesModel.getData();
    let baseDimIdx = if data.getLayout("valueAxisHorizontal").truthy() { 1.0 } else { 0.0 };

    let barWidth = data.getLayout("size").to_number();
    let createPath = |points: FlatPoints| Path::new(LargeBarShape { points, baseDimIdx, barWidth });

    if let Some(bgPoints) = data.getLayout("largeBackgroundPoints").native() {
        let bgEl = createPath(bgPoints);
        bgEl.silent.set(true);
        bgEl.z2.set(0.0);
        bgEl.useStyle(seriesModel.getModel("backgroundStyle").getItemStyle(&[], None));
        group.add(&bgEl);
    }

    let el = createPath(data.getLayout("largePoints").native().unwrap_or_default());
    el.ignoreCoarsePointer.set(true);
    el.z2.set(1.0);
    group.add(&el);
    el.useStyle(data.getVisual("style").as_object().cloned().unwrap_or_default());
    // Stroke is rendered first to avoid overlapping with fill. See #20465
    el.setStyleValue("stroke", Value::Null);
    // Enable tooltip and user mouse/touch event handlers.
    getECData(&el).borrow_mut().seriesIndex = Some(seriesModel.seriesIndex());

    if !seriesModel.get("silent").truthy() {
        el.events.on("mousedown", largePathUpdateDataIndex(&el));
        el.events.on("mousemove", largePathUpdateDataIndex(&el));
    }
}

/// (Upstream throttles it to avoid frequently traverse to find dataIndex.)
fn largePathUpdateDataIndex(largePath: &El) -> impl Fn(&ElementEvent) {
    let largePath = Rc::downgrade(largePath);
    move |event| {
        if let Some(largePath) = largePath.upgrade() {
            let dataIndex = largePathFindDataIndex(&largePath, event.offsetX, event.offsetY);
            getECData(&largePath).borrow_mut().dataIndex = dataIndex;
        }
    }
}

fn largePathFindDataIndex(largePath: &El, x: f64, y: f64) -> Option<usize> {
    let isInside = |from: f64, size: f64, value: f64| mathMin(from, from + size) <= value && value <= mathMax(from, from + size);
    let shape = largePath.shape::<LargeBarShape>()?;
    let found = shape.rects().position(|rect| isInside(rect[0], rect[2], x) && isInside(rect[1], rect[3], y));
    found
}

fn createBackgroundShape(isHorizontalOrRadial: bool, layout: &RectLayout, coord: &Cartesian2D) -> RectShape {
    let coordLayout = coord.getAreaRect(0.0);
    let [x, y, width, height] = if isHorizontalOrRadial {
        [layout.x, coordLayout.y, layout.width, coordLayout.height]
    } else {
        [coordLayout.x, layout.y, coordLayout.width, layout.height]
    };
    RectShape { x, y, width, height, ..RectShape::default() }
}

fn isValueAxisInverse(coordSys: &Cartesian2D) -> bool {
    let valueAxis = coordSys.getBaseAxis().and_then(|baseAxis| coordSys.getOtherAxis(&baseAxis));
    valueAxis.is_some_and(|valueAxis| valueAxis.inverse.get())
}

fn getLabelPositionForHorizontal(layout: &RectLayout, coordSys: &Cartesian2D) -> &'static str {
    if layout.height == 0.0 {
        // For zero height, determine position based on axis inverse status
        return if isValueAxisInverse(coordSys) { "bottom" } else { "top" };
    }
    if layout.height > 0.0 { "bottom" } else { "top" }
}

fn getLabelPositionForVertical(layout: &RectLayout, coordSys: &Cartesian2D) -> &'static str {
    if layout.width == 0.0 {
        // For zero width, determine position based on axis inverse status
        return if isValueAxisInverse(coordSys) { "left" } else { "right" };
    }
    if layout.width >= 0.0 { "right" } else { "left" }
}

// Ported from echarts/src/chart/bar/BarView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::core::jsMath::{compare, max as mathMax, min as mathMin};
use zrender::core::platform::log;
use zrender::core::{BoundingRect, HandlerId, PathProxy};
use zrender::graphic::shape::{BuildOptions, FlatPoints, RectShape, SectorShape};
use zrender::graphic::{Group, Path};
use zrender::{El, ElementEvent, ElementHooks};

use crate::animation::basicTransition::{initProps, removeElementWithFadeOut, saveOldStyle, updateProps};
use crate::chart::helper::createClipPathFromCoordSys::createClipPath;
use crate::chart::helper::labelHelper::{getDefaultInterpolatedLabel, getDefaultLabel};
use crate::chart::helper::sectorHelper::getSectorCornerRadius;
use crate::coord::cartesian::Cartesian2D;
use crate::coord::polar::{Polar, PolarArea};
use crate::coord::{downcast, Axis, CoordinateSystem, CoordinateSystemClipArea};
use crate::core::{Api, TaskProgressParams};
use crate::data::{DiffOp, SeriesData};
use crate::label::labelStyle::{
    getLabelStatesModels, labelInner, seriesLabelFetcher, setLabelStyle, setLabelValueAnimation, DefaultText,
    SetLabelStyleOpt, TextCommonParams,
};
use crate::label::sectorLabel::{setSectorTextRotation, PositionMapping, SectorCalculateTextPosition, SectorLike};
use crate::model::{ComponentModel, GlobalModel, Model, SeriesModel};
use crate::util::graphic::{rectFrom, rectToObject, traverseRenderedElements};
use crate::util::innerStore::getECData;
use crate::util::model::getIncrementalId;
use crate::util::shape::sausage::SausageShape;
use crate::util::states::{setStatesStylesFromModel, toggleHoverEmphasis};
use crate::util::types::getECElement;
use crate::view::{View, ViewHooks};

type RectLayout = BoundingRect;
type SectorLayout = SectorLike;

/// upstream: `RectLayout | SectorLayout`
#[derive(Clone, Copy)]
enum Layout {
    Rect(RectLayout),
    Sector(SectorLayout),
}

impl Layout {
    fn toShape(self) -> Object {
        match self {
            Layout::Rect(layout) => rectToObject(&layout),
            Layout::Sector(SectorLike { cx, cy, r0, r, startAngle, endAngle, clockwise }) => {
                obj! {
                    cx: cx,
                    cy: cy,
                    r0: r0,
                    r: r,
                    startAngle: startAngle,
                    endAngle: endAngle,
                    clockwise: clockwise
                }
            }
        }
    }
}

enum CoordSysOfBar {
    Cartesian2d(Rc<Cartesian2D>),
    Polar(Rc<Polar>),
}

impl CoordSysOfBar {
    fn of(seriesModel: &SeriesModel) -> Option<CoordSysOfBar> {
        let coordSys = seriesModel.coordinateSystem()?;
        let cartesian = downcast::<Cartesian2D>(coordSys.clone()).map(CoordSysOfBar::Cartesian2d);
        cartesian.or_else(|| downcast::<Polar>(coordSys).map(CoordSysOfBar::Polar))
    }

    fn isPolar(&self) -> bool {
        matches!(self, CoordSysOfBar::Polar(_))
    }

    fn getBaseAxis(&self) -> Option<Rc<Axis>> {
        match self {
            CoordSysOfBar::Cartesian2d(coordSys) => coordSys.getBaseAxis(),
            CoordSysOfBar::Polar(coordSys) => coordSys.getBaseAxis(),
        }
    }

    fn getArea(&self) -> CoordinateSystemClipArea {
        match self {
            CoordSysOfBar::Cartesian2d(coordSys) => CoordinateSystemClipArea::Rect(coordSys.getAreaRect(0.0)),
            CoordSysOfBar::Polar(coordSys) => CoordinateSystemClipArea::Polar(coordSys.getPolarArea()),
        }
    }
}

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

    _progressiveEls: RefCell<Option<Vec<El>>>,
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
            _progressiveEls: RefCell::default(),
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

        let Some(coord) = CoordSysOfBar::of(seriesModel) else {
            log("Only cartesian2d and polar supported for bar.");
            return;
        };
        // Clear previously rendered progressive elements.
        me._progressiveEls.replace(None);

        if me._isLargeDraw.get() == Some(true) {
            me._renderLarge(&this.group, seriesModel);
        } else {
            me._renderNormal(&this.group, seriesModel, &coord, api, payload);
        }
    }

    fn hasIncrementalRender(&self) -> bool {
        true
    }

    fn incrementalPrepareRender(
        &self, this: &Rc<View>, seriesModel: &Rc<SeriesModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value,
    ) {
        self.0._clear(&this.group, None);
        self.0._updateDrawMode(&this.group, seriesModel);
        // incremental also need to clip, otherwise might be overlow.
        // But must not set clip in each frame, otherwise all of the children will be marked redraw.
        self.0._updateLargeClip(&this.group, seriesModel);
    }

    fn incrementalRender(
        &self, _: &TaskProgressParams, this: &Rc<View>, seriesModel: &Rc<SeriesModel>, _: &Rc<GlobalModel>, _: &Api,
        _: &Value,
    ) {
        // Do not support progressive in normal mode.
        let progressiveEls = self.0._incrementalRenderLarge(&this.group, seriesModel);
        // Reset for eachRendered
        self.0._progressiveEls.replace(Some(progressiveEls));
    }

    fn eachRendered(&self, this: &View, cb: &mut dyn FnMut(&El) -> bool) {
        traverseRenderedElements(&self.0._progressiveEls, &this.group, cb);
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
        self: &Rc<Self>, group: &El, seriesModel: &Rc<SeriesModel>, coord: &CoordSysOfBar, api: &Api, payload: &Value,
    ) {
        let data = seriesModel.getData();
        let oldData = self._data.borrow().clone();

        let Some(baseAxis) = coord.getBaseAxis() else { return };
        let isHorizontalOrRadial = if coord.isPolar() { baseAxis.dim == "angle" } else { baseAxis.isHorizontal() };

        let hasAnimation = seriesModel.isAnimationEnabled();

        let realtimeSortCfg = shouldRealtimeSort(seriesModel, coord);

        if let Some(realtimeSortCfg) = &realtimeSortCfg {
            self._enableRealtimeSort(realtimeSortCfg, &data, api);
        }

        let needsClip = seriesModel.getShallowIgnoreParent("clip", true).truthy() || realtimeSortCfg.is_some();
        // Both `cartesian2d` and `polar` has `getArea()`.
        let coordSysClipArea = coord.getArea();
        // If there is clipPath created in large mode. Remove it.
        group.removeClipPath();
        // We don't use clipPath in normal mode because we needs a perfect animation
        // And don't want the label are clipped.
        // Instead, `clip` is used in normal mode.

        let roundCap = seriesModel.getShallowIgnoreParent("roundCap", true).truthy();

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
            bgEl.setShapeValue(if coord.isPolar() { "cornerRadius" } else { "r" }, barBorderRadius.clone());
        };
        let createBackground = |dataIndex: usize| {
            let bgLayout = getLayout(coord, &data, dataIndex, None)?;
            let bgEl = createBackgroundEl(coord, isHorizontalOrRadial, &bgLayout);
            styleBackground(&bgEl);
            Some(bgEl)
        };
        let setBackgroundEl = |bgEls: &mut Vec<Option<El>>, dataIndex: usize, bgEl: &Option<El>| {
            if bgEls.len() <= dataIndex {
                bgEls.resize(dataIndex + 1, None);
            }
            bgEls[dataIndex].clone_from(bgEl);
        };
        let toTarget = |el: &El, layout: &Layout, dataIndex: usize, isUpdate: bool| {
            let shape = obj! { shape: layout.toShape() };
            if isInitSort {
                el.attr(&shape);
            } else if let (Some(realtimeSortCfg), Layout::Rect(layout)) = (&realtimeSortCfg, layout) {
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
                    let Some(mut layout) = getLayout(coord, &data, dataIndex, Some(&itemModel)) else { continue };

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

                    let el = createElement(&layout, seriesModel, isHorizontalOrRadial, hasAnimation, false, roundCap);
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
                    let Some(mut layout) = getLayout(coord, &data, newIndex, Some(&itemModel)) else { continue };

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
                        if let (Some(bgEl), Some(bgLayout)) = (bgEl, getLayout(coord, &data, newIndex, None)) {
                            let shape = createBackgroundShape(isHorizontalOrRadial, &bgLayout, coord);
                            updateProps(&bgEl, &obj! { shape: shape }, seriesModel, newIndex);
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

                    let isRoundCapChanged =
                        |el: &El| el.type_ == "sector" && roundCap || el.type_ == "sausage" && !roundCap;
                    let el = match el {
                        // roundCap changed, there is no way to use animation from a `sector` to a `sausage` shape,
                        // so remove the old one and create a new shape
                        Some(el) if isRoundCapChanged(&el) => {
                            removeElementWithFadeOut(&el, seriesModel, Some(oldIndex));
                            None
                        }
                        el => el,
                    };
                    let el = match el {
                        Some(el) => {
                            saveOldStyle(&el);
                            el
                        }
                        None => createElement(&layout, seriesModel, isHorizontalOrRadial, hasAnimation, true, roundCap),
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
        createLarge(seriesModel, group, false);
        self._updateLargeClip(group, seriesModel);
    }

    /// @return `_progressiveEls`
    fn _incrementalRenderLarge(&self, group: &El, seriesModel: &Rc<SeriesModel>) -> Vec<El> {
        self._removeBackground(group);
        createLarge(seriesModel, group, true)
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

fn clip(coordSysClipArea: &CoordinateSystemClipArea, layout: &mut Layout) -> bool {
    match (coordSysClipArea, layout) {
        (CoordinateSystemClipArea::Rect(coordSysClipArea), Layout::Rect(layout)) => {
            clipOnCartesian2d(coordSysClipArea, layout)
        }
        (CoordinateSystemClipArea::Polar(coordSysClipArea), Layout::Sector(layout)) => {
            clipOnPolar(coordSysClipArea, layout)
        }
        _ => false,
    }
}

/// upstream: `clip.cartesian2d`
fn clipOnCartesian2d(coordSysClipArea: &BoundingRect, layout: &mut RectLayout) -> bool {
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

/// upstream: `clip.polar`
fn clipOnPolar(coordSysClipArea: &PolarArea, layout: &mut SectorLayout) -> bool {
    let isReversed = layout.r0 > layout.r;
    // Make sure r is larger than r0
    if isReversed {
        std::mem::swap(&mut layout.r, &mut layout.r0);
    }

    let r = mathMin(layout.r, coordSysClipArea.r);
    let r0 = mathMax(layout.r0, coordSysClipArea.r0);

    layout.r = r;
    layout.r0 = r0;

    let clipped = r - r0 < 0.0;

    // Reverse back
    if isReversed {
        std::mem::swap(&mut layout.r, &mut layout.r0);
    }

    clipped
}

/// upstream: `elementCreator`
fn createElement(
    layout: &Layout, seriesModel: &Rc<SeriesModel>, isHorizontalOrRadial: bool, hasAnimation: bool, isUpdate: bool,
    roundCap: bool,
) -> El {
    match layout {
        Layout::Rect(layout) => createRect(layout, isHorizontalOrRadial, hasAnimation),
        Layout::Sector(_) => {
            createSector(layout, seriesModel, isHorizontalOrRadial, hasAnimation, isUpdate, roundCap)
        }
    }
}

/// upstream: `elementCreator.polar`
fn createSector(
    layout: &Layout, seriesModel: &Rc<SeriesModel>, isRadial: bool, hasAnimation: bool, isUpdate: bool, roundCap: bool,
) -> El {
    let isRoundCap = !isRadial && roundCap;
    let sector =
        if isRoundCap { Path::new(SausageShape::default()) } else { Path::new(SectorShape::default()) };
    let layout = layout.toShape();
    sector.setShape(&layout);
    sector.z2.set(1.0);

    sector.name.replace("item".into());

    let positionMapping = createPolarPositionMapping(isRadial);
    sector.setHooks(SectorCalculateTextPosition { positionMapping, isRoundCap });

    // Animation
    if hasAnimation {
        let [animateProperty, start] = if isRadial { ["r", "r0"] } else { ["endAngle", "startAngle"] };
        sector.setShapeValue(animateProperty, layout.at(start).clone());
        let mut animateTarget = Object::new();
        animateTarget.set(animateProperty, layout.at(animateProperty).clone());
        let props = obj! { shape: animateTarget };
        if isUpdate {
            updateProps(&sector, &props, seriesModel, None);
        } else {
            initProps(&sector, &props, seriesModel, None);
        }
    }

    sector
}

/// upstream: `elementCreator.cartesian2d`
fn createRect(layout: &RectLayout, isHorizontal: bool, hasAnimation: bool) -> El {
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

fn shouldRealtimeSort(seriesModel: &SeriesModel, coordSys: &CoordSysOfBar) -> Option<RealtimeSortConfig> {
    if !seriesModel.getShallowIgnoreParent("realtimeSort", true).truthy() {
        return None;
    }
    let baseAxis = coordSys.getBaseAxis()?;
    if baseAxis.scale.ordinal().is_none() {
        log("`realtimeSort` will not work because this bar series is not based on a category axis.");
        return None;
    }
    let CoordSysOfBar::Cartesian2d(coordSys) = coordSys else {
        log("`realtimeSort` will not work because this bar series is not on cartesian2d.");
        return None;
    };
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

fn isValidLayout(layout: &Layout) -> bool {
    let isValid = |values: &[f64]| values.iter().all(|value| value.is_finite());
    match layout {
        Layout::Rect(layout) => isValid(&[layout.x, layout.y, layout.width, layout.height]),
        Layout::Sector(layout) => isValid(&[layout.cx, layout.cy, layout.r, layout.startAngle, layout.endAngle]),
    }
}

/// itemModel is only used to get borderWidth, which is not needed
/// when calculating bar background layout.
fn getLayout(
    coord: &CoordSysOfBar, data: &SeriesData, dataIndex: usize, itemModel: Option<&Model>,
) -> Option<Layout> {
    let layout = data.getItemLayout(dataIndex);
    if coord.isPolar() {
        let get = |key: &str| layout.get(key).to_number();
        // (Upstream throws an error if there is no layout.)
        return layout.is_object().then(|| {
            Layout::Sector(SectorLayout {
                cx: get("cx"),
                cy: get("cy"),
                r0: get("r0"),
                r: get("r"),
                startAngle: get("startAngle"),
                endAngle: get("endAngle"),
                clockwise: layout.get("clockwise").truthy(),
            })
        });
    }
    let layout = rectFrom(&layout)?;

    let fixedLineWidth = itemModel.map_or(0.0, |itemModel| getLineWidth(itemModel, &layout));

    // fix layout with lineWidth
    let signX = if layout.width > 0.0 { 1.0 } else { -1.0 };
    let signY = if layout.height > 0.0 { 1.0 } else { -1.0 };
    Some(Layout::Rect(RectLayout {
        x: layout.x + signX * fixedLineWidth / 2.0,
        y: layout.y + signY * fixedLineWidth / 2.0,
        width: layout.width - signX * fixedLineWidth,
        height: layout.height - signY * fixedLineWidth,
    }))
}

fn isZeroOnPolar(layout: &Layout) -> bool {
    matches!(layout, Layout::Sector(layout) if layout.startAngle == layout.endAngle)
}

/// Returns the `SectorTextPosition` of a `PolarBarLabelPosition`.
fn createPolarPositionMapping(isRadial: bool) -> PositionMapping {
    if isRadial {
        |position| match position {
            "start" => "startArc",
            "insideStart" => "insideStartArc",
            "end" => "endArc",
            "insideEnd" => "insideEndArc",
            position => position,
        }
    } else {
        |position| match position {
            "start" => "startAngle",
            "insideStart" => "insideStartAngle",
            "end" => "endAngle",
            "insideEnd" => "insideEndAngle",
            position => position,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn updateStyle(
    el: &El, data: &Rc<SeriesData>, dataIndex: usize, itemModel: &Model, layout: &Layout,
    seriesModel: &Rc<SeriesModel>, isHorizontalOrRadial: bool, coordSys: &CoordSysOfBar,
) {
    let style = data.getItemVisual(dataIndex, "style").as_object().cloned().unwrap_or_default();

    if !coordSys.isPolar() {
        let borderRadius = itemModel.get(["itemStyle", "borderRadius"]).or_falsy(0.0);
        el.setShapeValue("r", borderRadius);
    } else if !seriesModel.get("roundCap").truthy() {
        if let Some(sectorShape) = SectorLike::ofElement(el) {
            let cornerRadius =
                getSectorCornerRadius(&itemModel.getModel("itemStyle"), [sectorShape.r0, sectorShape.r], true);
            el.setShapeValue("cornerRadius", cornerRadius);
        }
    }

    let fill = style.at("fill").clone();
    let opacity = style.at("opacity").clone();
    el.useStyle(style);

    let cursorStyle = itemModel.getShallow("cursor");
    if cursorStyle.truthy() {
        el.attrKey("cursor", cursorStyle);
    }

    let labelPositionOutside = match (layout, coordSys, isHorizontalOrRadial) {
        (Layout::Sector(layout), _, true) if layout.r >= layout.r0 => "endArc",
        (Layout::Sector(_), _, true) => "startArc",
        (Layout::Sector(layout), _, false) if layout.endAngle >= layout.startAngle => "endAngle",
        (Layout::Sector(_), _, false) => "startAngle",
        (Layout::Rect(layout), CoordSysOfBar::Cartesian2d(coordSys), true) => {
            getLabelPositionForHorizontal(layout, coordSys)
        }
        (Layout::Rect(layout), CoordSysOfBar::Cartesian2d(coordSys), false) => {
            getLabelPositionForVertical(layout, coordSys)
        }
        (Layout::Rect(_), CoordSysOfBar::Polar(_), _) => unreachable!("the layout is that of the coordinate system"),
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
    if coordSys.isPolar() && label.is_some() {
        let position = itemModel.get(["label", "position"]);
        let inside = if position.is("middle") { true.into() } else { Value::Null };
        el.setTextConfig(&obj! { inside: inside });
        setSectorTextRotation(
            el,
            &if position.is("outside") { labelPositionOutside.into() } else { position },
            createPolarPositionMapping(isHorizontalOrRadial),
            &itemModel.get(["label", "rotate"]),
        );
    }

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

    if isZeroOnPolar(layout) {
        let none = obj! { fill: "none", stroke: "none" };
        el.setStyle(&none);
        for state in el.states.borrow_mut().values_mut() {
            if let Some(style) = state.object_mut().and_then(|state| state.get_mut("style")).and_then(Value::object_mut) {
                style.extend(&none);
            }
        }
    }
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
        largeDataIndices: FlatPoints = FlatPoints::default(),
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

/// The painter fills the bars in bulk, like one path. It cannot give them a border.
struct LargeBarHooks;

impl ElementHooks for LargeBarHooks {
    fn largeSymbolBoostRects(&self, el: &El) -> Option<Vec<f64>> {
        if el.hasStroke() {
            return None;
        }
        let rects = el.shape::<LargeBarShape>()?.rects().flat_map(|[x, y, width, height]| {
            [x.min(x + width), y.min(y + height), width.abs(), height.abs()]
        }).collect();
        Some(rects)
    }

    fn largeRectsAreCompound(&self, _: &El) -> bool {
        true
    }
}

/// @return The new elements, for `_progressiveEls`
fn createLarge(seriesModel: &SeriesModel, group: &El, incremental: bool) -> Vec<El> {
    // TODO support polar
    let data = seriesModel.getData();
    let baseDimIdx = if data.getLayout("valueAxisHorizontal").truthy() { 1.0 } else { 0.0 };

    let barWidth = data.getLayout("size").to_number();
    let largeDataIndices: FlatPoints = data.getLayout("largeDataIndices").native().unwrap_or_default();
    let incrementalId = if incremental { getIncrementalId(seriesModel, None) } else { 0 };
    let createPath = |points: FlatPoints| {
        let el = Path::new(LargeBarShape { points, baseDimIdx, barWidth, largeDataIndices: largeDataIndices.clone() });
        el.incremental.set(incrementalId);
        el.setHooks(LargeBarHooks);
        el
    };
    let mut els = Vec::new();

    if let Some(bgPoints) = data.getLayout("largeBackgroundPoints").native() {
        let bgEl = createPath(bgPoints);
        bgEl.silent.set(true);
        bgEl.z2.set(0.0);
        bgEl.useStyle(seriesModel.getModel("backgroundStyle").getItemStyle(&[], None));
        group.add(&bgEl);
        els.push(bgEl);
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
    els.push(el);
    els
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
    let found = shape.rects().position(|rect| isInside(rect[0], rect[2], x) && isInside(rect[1], rect[3], y))?;
    shape.largeDataIndices.get(found).map(|dataIndex| *dataIndex as usize)
}

fn createBackgroundShape(isHorizontalOrRadial: bool, layout: &Layout, coord: &CoordSysOfBar) -> Object {
    match (layout, coord.getArea()) {
        (Layout::Rect(rectShape), CoordinateSystemClipArea::Rect(coordLayout)) => {
            obj! {
                x: if isHorizontalOrRadial { rectShape.x } else { coordLayout.x },
                y: if isHorizontalOrRadial { coordLayout.y } else { rectShape.y },
                width: if isHorizontalOrRadial { rectShape.width } else { coordLayout.width },
                height: if isHorizontalOrRadial { coordLayout.height } else { rectShape.height }
            }
        }
        (Layout::Sector(sectorShape), CoordinateSystemClipArea::Polar(coordLayout)) => {
            obj! {
                cx: coordLayout.cx,
                cy: coordLayout.cy,
                r0: if isHorizontalOrRadial { coordLayout.r0 } else { sectorShape.r0 },
                r: if isHorizontalOrRadial { coordLayout.r } else { sectorShape.r },
                startAngle: if isHorizontalOrRadial { sectorShape.startAngle } else { 0.0 },
                endAngle: if isHorizontalOrRadial { sectorShape.endAngle } else { PI * 2.0 }
            }
        }
        _ => unreachable!("the layout is that of the coordinate system"),
    }
}

fn createBackgroundEl(coord: &CoordSysOfBar, isHorizontalOrRadial: bool, layout: &Layout) -> El {
    let bgEl = if coord.isPolar() { Path::new(SectorShape::default()) } else { Path::new(RectShape::default()) };
    bgEl.setShape(&createBackgroundShape(isHorizontalOrRadial, layout, coord));
    bgEl.silent.set(true);
    bgEl.z2.set(0.0);
    bgEl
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

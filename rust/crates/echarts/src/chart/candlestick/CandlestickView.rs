// Ported from echarts/src/chart/candlestick/CandlestickView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::PathProxy;
use zrender::graphic::shape::{BuildOptions, FlatPoints, Points, ShapeField};
use zrender::graphic::Path;
use zrender::El;

use super::candlestickVisual::{getBorderColor, getColor};
use crate::animation::basicTransition::{initProps, saveOldStyle, updateProps};
use crate::chart::helper::createClipPathFromCoordSys::{createClipPath, updateClipPath, ShapeClipKind};
use crate::chart::helper::whiskerBoxCommon::{getWhiskerBoxesLayout, resolveNormalBoxClipping};
use crate::core::{Api, TaskProgressParams};
use crate::data::{DiffOp, SeriesData};
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::util::graphic::traverseRenderedElements;
use crate::util::model::getIncrementalId;
use crate::util::states::{setStatesStylesFromModel, toggleHoverEmphasis};
use crate::view::{View, ViewHooks};

const SKIP_PROPS: [&str; 2] = ["color", "borderColor"];

#[derive(Default)]
pub struct CandlestickView {
    _isLargeDraw: Cell<Option<bool>>,

    _data: RefCell<Option<Rc<SeriesData>>>,

    _progressiveEls: RefCell<Option<Vec<El>>>,
}

impl ViewHooks for CandlestickView {
    fn render(&self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value) {
        // If there is clipPath created in large mode. Remove it.
        this.group.removeClipPath();
        // Clear previously rendered progressive elements.
        self._progressiveEls.replace(None);

        self._updateDrawMode(this, seriesModel);

        if self._isLargeDraw.get() == Some(true) {
            self._renderLarge(this, seriesModel);
        } else {
            self._renderNormal(this, seriesModel);
        }
    }

    fn hasIncrementalRender(&self) -> bool {
        true
    }

    fn incrementalPrepareRender(
        &self, this: &Rc<View>, seriesModel: &Rc<SeriesModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value,
    ) {
        self._clear(this);
        self._updateDrawMode(this, seriesModel);
    }

    fn incrementalRender(
        &self, params: &TaskProgressParams, this: &Rc<View>, seriesModel: &Rc<SeriesModel>, _: &Rc<GlobalModel>, _: &Api,
        _: &Value,
    ) {
        let progressiveEls = if self._isLargeDraw.get() == Some(true) {
            createLarge(seriesModel, &this.group, true)
        } else {
            self._incrementalRenderNormal(params, this, seriesModel)
        };
        self._progressiveEls.replace(Some(progressiveEls));
    }

    fn eachRendered(&self, this: &View, cb: &mut dyn FnMut(&El) -> bool) {
        traverseRenderedElements(&self._progressiveEls, &this.group, cb);
    }

    fn remove(&self, this: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        self._clear(this);
    }
}

impl CandlestickView {
    fn _updateDrawMode(&self, this: &Rc<View>, seriesModel: &SeriesModel) {
        let isLargeDraw = Some(seriesModel.series.pipelineContext.get().large);
        if isLargeDraw != self._isLargeDraw.get() {
            self._isLargeDraw.set(isLargeDraw);
            self._clear(this);
        }
    }

    fn _renderNormal(&self, this: &Rc<View>, seriesModel: &Rc<SeriesModel>) {
        let data = seriesModel.getData();
        let oldData = self._data.borrow().clone();
        let group = &this.group;
        let isSimpleBox = data.getLayout("isSimpleBox").truthy();

        let needClip = seriesModel.getIgnoreParent("clip").truthy();
        let coordSys = seriesModel.coordinateSystem();
        let clipArea = coordSys.as_ref().and_then(|coordSys| coordSys.getArea(0.0)?.rect());
        let clipPath =
            if needClip { createClipPath(coordSys.as_ref(), false, seriesModel, None, None) } else { None };

        // There is no old data only when first rendering or switching from
        // stream mode to normal mode, where previous elements should be removed.
        if oldData.is_none() {
            group.removeAll();
        }

        let transPointDim = getTransPointDimension(seriesModel);

        let resolveClipping = |itemLayout: &Value| -> ShapeClipKind {
            match clipArea.as_ref().filter(|_| needClip) {
                Some(clipArea) => resolveNormalBoxClipping(clipArea, &toPoints(itemLayout.get("ends"))),
                None => ShapeClipKind::NOT_CLIPPED,
            }
        };

        for op in data.diff(oldData.as_deref()).execute() {
            match op {
                DiffOp::Add(newIdx) => {
                    if data.hasValue(newIdx) {
                        let itemLayout = data.getItemLayout(newIdx);

                        let clipKind = resolveClipping(&itemLayout);
                        if clipKind == ShapeClipKind::FULLY_CLIPPED {
                            continue;
                        }

                        let el = createNormalBox(&itemLayout, transPointDim, true);
                        initProps(
                            &el, &obj! { shape: obj! { points: itemLayout.get("ends").clone() } }, seriesModel, newIdx,
                        );

                        // When an item is partially inside and partially outside the Cartesian bounding rect,
                        // the disappearance of the entire item may confuse users. Therefore, clipping is needed.
                        // Consider performance of zr Element['clipPath'], only set to partially clipped elements.
                        updateClipPath(clipKind == ShapeClipKind::PARTIALLY_CLIPPED, &el, clipPath.as_ref());

                        setBoxCommon(&el, &data, newIdx, isSimpleBox);

                        group.add(&el);

                        data.setItemGraphicEl(newIdx, Some(&el));
                    }
                }
                DiffOp::Update(newIdx, oldIdx) => {
                    let el = oldData.as_ref().and_then(|oldData| oldData.getItemGraphicEl(oldIdx));

                    // Empty data
                    if !data.hasValue(newIdx) {
                        if let Some(el) = el {
                            group.remove(&el);
                        }
                        continue;
                    }

                    let itemLayout = data.getItemLayout(newIdx);

                    let clipKind = resolveClipping(&itemLayout);
                    if clipKind == ShapeClipKind::FULLY_CLIPPED {
                        if let Some(el) = el {
                            group.remove(&el);
                        }
                        continue;
                    }

                    let el = match el {
                        None => createNormalBox(&itemLayout, transPointDim, false),
                        Some(el) => {
                            updateProps(
                                &el, &obj! { shape: obj! { points: itemLayout.get("ends").clone() } }, seriesModel, newIdx,
                            );

                            saveOldStyle(&el);
                            el
                        }
                    };

                    setBoxCommon(&el, &data, newIdx, isSimpleBox);

                    // See `updateClipPath` in `add`.
                    updateClipPath(clipKind == ShapeClipKind::PARTIALLY_CLIPPED, &el, clipPath.as_ref());

                    group.add(&el);
                    data.setItemGraphicEl(newIdx, Some(&el));
                }
                DiffOp::Remove(oldIdx) => {
                    if let Some(el) = oldData.as_ref().and_then(|oldData| oldData.getItemGraphicEl(oldIdx)) {
                        group.remove(&el);
                    }
                }
                _ => {}
            }
        }

        *self._data.borrow_mut() = Some(data);
    }

    fn _renderLarge(&self, this: &Rc<View>, seriesModel: &Rc<SeriesModel>) {
        self._clear(this);

        createLarge(seriesModel, &this.group, false);

        let clipPath = if seriesModel.getIgnoreParent("clip").truthy() {
            createClipPath(seriesModel.coordinateSystem().as_ref(), false, seriesModel, None, None)
        } else {
            None
        };
        updateClipPath(clipPath.is_some(), &this.group, clipPath.as_ref());
    }

    /// @return `_progressiveEls`
    fn _incrementalRenderNormal(
        &self, params: &TaskProgressParams, this: &Rc<View>, seriesModel: &Rc<SeriesModel>,
    ) -> Vec<El> {
        let data = seriesModel.getData();
        let isSimpleBox = data.getLayout("isSimpleBox").truthy();

        let transPointDim = getTransPointDimension(seriesModel);

        let mut progressiveEls = Vec::new();
        while let Some(dataIndex) = params.next() {
            let itemLayout = data.getItemLayout(dataIndex);
            let el = createNormalBox(&itemLayout, transPointDim, false);
            setBoxCommon(&el, &data, dataIndex, isSimpleBox);

            el.incremental.set(getIncrementalId(seriesModel, None));
            this.group.add(&el);

            progressiveEls.push(el);
        }
        progressiveEls
    }

    fn _clear(&self, this: &Rc<View>) {
        this.group.removeAll();
        updateClipPath(false, &this.group, None);
        *self._data.borrow_mut() = None;
    }
}

zrender::shape! {
    /// upstream: `NormalBoxPath`, with `__simpleBox` that upstream keeps on the element
    NormalBoxPathShape, "normalCandlestickBox" {
        points: Points = Points::default(),
        __simpleBox: bool = false,
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let ends = &self.points;

            if self.__simpleBox {
                if ends.len() < 7 {
                    return;
                }
                ctx.moveTo(ends[4][0], ends[4][1]);
                ctx.lineTo(ends[6][0], ends[6][1]);
            } else {
                if ends.len() < 8 {
                    return;
                }
                ctx.moveTo(ends[0][0], ends[0][1]);
                ctx.lineTo(ends[1][0], ends[1][1]);
                ctx.lineTo(ends[2][0], ends[2][1]);
                ctx.lineTo(ends[3][0], ends[3][1]);
                ctx.closePath();

                ctx.moveTo(ends[4][0], ends[4][1]);
                ctx.lineTo(ends[5][0], ends[5][1]);
                ctx.moveTo(ends[6][0], ends[6][1]);
                ctx.lineTo(ends[7][0], ends[7][1]);
            }
        }
    }
}

fn toPoints(ends: &Value) -> Points {
    Points::from_value(ends).unwrap_or_default()
}

fn createNormalBox(itemLayout: &Value, constDim: usize, isInit: bool) -> El {
    let ends = itemLayout.get("ends");
    let points = if isInit { transInit(ends, constDim, itemLayout) } else { toPoints(ends) };
    let el = Path::new(NormalBoxPathShape { points, __simpleBox: false });
    el.z2.set(100.0);
    el
}

fn setBoxCommon(el: &El, data: &Rc<SeriesData>, dataIndex: usize, isSimpleBox: bool) {
    let itemModel = data.getItemModel(dataIndex);

    el.useStyle(data.getItemVisual(dataIndex, "style").as_object().cloned().unwrap_or_default());
    el.setStyleValue("strokeNoScale", true);

    let cursorStyle = itemModel.getShallow("cursor");
    if cursorStyle.truthy() {
        el.attrKey("cursor", cursorStyle);
    }

    el.setShapeValue("__simpleBox", isSimpleBox);

    setStatesStylesFromModel(el, &itemModel, "itemStyle", None);

    let sign = data.getItemLayout(dataIndex).get("sign").to_number();
    let stateNames: Vec<Str> = el.states.borrow().keys().cloned().collect();
    for stateName in stateNames {
        let stateModel = itemModel.getModel(&*stateName);
        let color = getColor(sign, &stateModel);
        let borderColor = getBorderColor(sign, &stateModel).or_falsy(color.clone());
        el.ensureState(&stateName, |state| {
            if !state.at("style").is_object() {
                state.set("style", Object::new());
            }
            let stateStyle = state.get_mut("style").and_then(Value::object_mut).expect("the style was just ensured");
            if color.truthy() {
                stateStyle.set("fill", color.clone());
            }
            if borderColor.truthy() {
                stateStyle.set("stroke", borderColor.clone());
            }
        });
    }

    let emphasisModel = itemModel.getModel("emphasis");
    toggleHoverEmphasis(
        el,
        &emphasisModel.get("focus"),
        &emphasisModel.get("blurScope"),
        emphasisModel.get("disabled").truthy(),
    );
}

fn transInit(points: &Value, dim: usize, itemLayout: &Value) -> Points {
    let initBaseline = itemLayout.get("initBaseline").to_number();
    let transformed = toPoints(points)
        .iter()
        .map(|point| {
            let mut point = *point;
            point[dim] = initBaseline;
            point
        })
        .collect();
    Rc::new(transformed)
}

fn getTransPointDimension(seriesModel: &SeriesModel) -> usize {
    if getWhiskerBoxesLayout(seriesModel) == "horizontal" {
        1
    } else {
        0
    }
}

zrender::shape! {
    /// upstream: `LargeBoxPath`, with `__sign` that upstream keeps on the element
    LargeBoxPathShape, "largeCandlestickBox" {
        points: FlatPoints = FlatPoints::default(),
        __sign: f64 = 0.0,
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            // Drawing lines is more efficient than drawing
            // a whole line or drawing rects.
            for candle in self.points.chunks_exact(4) {
                if self.__sign == candle[0] {
                    let x = candle[1];
                    ctx.moveTo(x, candle[2]);
                    ctx.lineTo(x, candle[3]);
                }
            }
        }
    }
}

/// @return The new elements, for `_progressiveEls`
fn createLarge(seriesModel: &Rc<SeriesModel>, group: &El, incremental: bool) -> Vec<El> {
    let data = seriesModel.getData();
    let largePoints: FlatPoints = data.getLayout("largePoints").native().unwrap_or_default();

    let create = |sign: f64| {
        let el = Path::new(LargeBoxPathShape { points: largePoints.clone(), __sign: sign });
        el.ignoreCoarsePointer.set(true);
        group.add(&el);
        el
    };
    let elP = create(1.0);
    let elN = create(-1.0);
    let elDoji = create(0.0);

    setLargeStyle(1.0, &elP, seriesModel);
    setLargeStyle(-1.0, &elN, seriesModel);
    setLargeStyle(0.0, &elDoji, seriesModel);

    let els = vec![elP, elN, elDoji];
    if incremental {
        els.iter().for_each(|el| el.incremental.set(getIncrementalId(seriesModel, None)));
    }
    els
}

fn setLargeStyle(sign: f64, el: &El, seriesModel: &SeriesModel) {
    // TODO put in visual?
    let borderColor = getBorderColor(sign, seriesModel)
        // Use color for border color by default.
        .or_falsy(getColor(sign, seriesModel));

    // Color must be excluded.
    // Because symbol provide setColor individually to set fill and stroke
    let itemStyle = seriesModel.getModel("itemStyle").getItemStyle(&SKIP_PROPS, None);

    el.useStyle(itemStyle);
    el.setStyleValue("fill", Value::Null);
    el.setStyleValue("stroke", borderColor);

    let cursorStyle = seriesModel.get("cursor");
    if cursorStyle.truthy() {
        el.attrKey("cursor", cursorStyle);
    }
}

// Ported from echarts/src/chart/helper/SymbolDraw.ts and baseDraw.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::graphic::Group;
use zrender::El;

use super::{FadeOutOpt, Symbol, SymbolOpts};
use crate::animation::basicTransition::updateProps;
use crate::coord::CoordinateSystemClipArea;
use crate::core::TaskProgressParams;
use crate::data::{DiffOp, SeriesData};
use crate::label::labelStyle::{getLabelStatesModels, LabelStatesModels};
use crate::model::{Model, SeriesModel};
use crate::util::graphic::{setIncrementalAndHoverLayer, traverseRenderedElements};

/// A draw that `ScatterView` can use: `SymbolDraw` or `LargeSymbolDraw`.
///
/// upstream: `ISymbolDraw` of `baseDraw.ts`
pub trait ISymbolDraw {
    fn group(&self) -> &El;
    fn updateData(&self, data: &Rc<SeriesData>, opt: SymbolDrawUpdateOpt);
    fn incrementalPrepareUpdate(&self, data: &Rc<SeriesData>);
    fn incrementalUpdate(
        &self, taskParams: &TaskProgressParams, data: &Rc<SeriesData>, incrementalId: u32, opt: &SymbolDrawUpdateOpt,
    );
    fn eachRendered(&self, cb: &mut dyn FnMut(&El) -> bool);
    fn updateLayout(&self, opt: &SymbolDrawUpdateOpt);
    fn remove(&self, enableAnimation: bool);
}

impl ISymbolDraw for SymbolDraw {
    fn group(&self) -> &El {
        &self.group
    }
    fn updateData(&self, data: &Rc<SeriesData>, opt: SymbolDrawUpdateOpt) {
        SymbolDraw::updateData(self, data, opt);
    }
    fn incrementalPrepareUpdate(&self, data: &Rc<SeriesData>) {
        SymbolDraw::incrementalPrepareUpdate(self, data);
    }
    fn incrementalUpdate(
        &self, taskParams: &TaskProgressParams, data: &Rc<SeriesData>, incrementalId: u32, opt: &SymbolDrawUpdateOpt,
    ) {
        SymbolDraw::incrementalUpdate(self, taskParams, data, incrementalId, opt);
    }
    fn eachRendered(&self, cb: &mut dyn FnMut(&El) -> bool) {
        SymbolDraw::eachRendered(self, cb);
    }
    fn updateLayout(&self, opt: &SymbolDrawUpdateOpt) {
        SymbolDraw::updateLayout(self, opt);
    }
    fn remove(&self, enableAnimation: bool) {
        SymbolDraw::remove(self, enableAnimation);
    }
}

/// The class of the symbols. upstream: `SymbolLikeCtor` and the methods of `SymbolLike`
pub trait SymbolLike {
    fn new(&self, data: &Rc<SeriesData>, idx: usize, scope: Option<&SymbolDrawSeriesScope>, opt: &SymbolOpts) -> El {
        Symbol::new(data, idx, scope, opt)
    }
    fn updateData(
        &self, this: &El, data: &Rc<SeriesData>, idx: usize, scope: Option<&SymbolDrawSeriesScope>, opt: &SymbolOpts,
    ) {
        Symbol::updateData(this, data, idx, scope, opt);
    }
    fn fadeOut(&self, this: &El, cb: Rc<dyn Fn()>, seriesModel: &Rc<SeriesModel>) {
        Symbol::fadeOut(this, cb, seriesModel, FadeOutOpt::default());
    }
    fn getSymbolType(&self, this: &El) -> Option<Str> {
        Symbol::getSymbolType(this)
    }
}

impl SymbolLike for Symbol {}

#[derive(Clone, Default)]
pub struct SymbolDrawUpdateOpt {
    pub isIgnore: Option<Rc<dyn Fn(usize) -> bool>>,
    pub clipShape: Option<CoordinateSystemClipArea>,
    pub getSymbolPoint: Option<GetSymbolPoint>,

    pub disableAnimation: bool,
}

pub type GetSymbolPoint = Rc<dyn Fn(usize) -> Option<[f64; 2]>>;

fn symbolNeedsDraw(data: &SeriesData, point: Option<[f64; 2]>, idx: usize, opt: &SymbolDrawUpdateOpt) -> Option<[f64; 2]> {
    let point = point.filter(|point| !point[0].is_nan() && !point[1].is_nan())?;
    (!opt.isIgnore.as_ref().is_some_and(|isIgnore| isIgnore(idx))
        // We do not set clipShape on group, because it will cut part of
        // the symbol element shape. We use the same clip shape here as
        // the line clip.
        && opt.clipShape.is_none_or(|clipShape| clipShape.contain(point[0], point[1]))
        && !data.getItemVisual(idx, "symbol").is("none"))
    .then_some(point)
}

#[derive(Clone)]
pub struct SymbolDrawSeriesScope {
    pub emphasisItemStyle: Object,
    pub blurItemStyle: Object,
    pub selectItemStyle: Object,

    pub focus: Value,
    pub blurScope: Value,
    pub emphasisDisabled: bool,

    pub labelStatesModels: LabelStatesModels,

    pub itemModel: Option<Model>,

    /// `boolean | number`
    pub hoverScale: Value,

    pub cursorStyle: Value,
}

fn makeSeriesScope(seriesModel: &SeriesModel) -> SymbolDrawSeriesScope {
    let emphasisModel = seriesModel.getModel("emphasis");
    SymbolDrawSeriesScope {
        emphasisItemStyle: emphasisModel.getModel("itemStyle").getItemStyle(&[], None),
        blurItemStyle: seriesModel.getModel(["blur", "itemStyle"]).getItemStyle(&[], None),
        selectItemStyle: seriesModel.getModel(["select", "itemStyle"]).getItemStyle(&[], None),

        focus: emphasisModel.get("focus"),
        blurScope: emphasisModel.get("blurScope"),
        emphasisDisabled: emphasisModel.get("disabled").truthy(),

        hoverScale: emphasisModel.get("scale"),

        labelStatesModels: getLabelStatesModels(seriesModel, "label"),

        cursorStyle: seriesModel.get("cursor"),

        itemModel: None,
    }
}

/// The point that a layout with two numbers in a list stands for
pub fn pointOfLayout(layout: &Value) -> Option<[f64; 2]> {
    let point = layout.as_array()?;
    Some([0, 1].map(|i| point.get(i).map_or(f64::NAN, Value::to_number)))
}

pub struct SymbolDraw {
    pub group: El,

    _data: RefCell<Option<Rc<SeriesData>>>,

    _SymbolCtor: Box<dyn SymbolLike>,

    _seriesScope: RefCell<Option<Rc<SymbolDrawSeriesScope>>>,

    _getSymbolPoint: RefCell<Option<GetSymbolPoint>>,

    _progressiveEls: RefCell<Option<Vec<El>>>,
}

impl Default for SymbolDraw {
    fn default() -> Self {
        SymbolDraw::new(Symbol)
    }
}

impl SymbolDraw {
    pub fn new(SymbolCtor: impl SymbolLike + 'static) -> SymbolDraw {
        SymbolDraw {
            group: Group::new(),
            _data: RefCell::default(),
            _SymbolCtor: Box::new(SymbolCtor),
            _seriesScope: RefCell::default(),
            _getSymbolPoint: RefCell::default(),
            _progressiveEls: RefCell::default(),
        }
    }

    fn createEl(
        &self, data: &Rc<SeriesData>, newIdx: usize, seriesScope: &SymbolDrawSeriesScope, symbolUpdateOpt: &SymbolOpts,
        point: [f64; 2],
    ) -> El {
        let symbolEl = self._SymbolCtor.new(data, newIdx, Some(seriesScope), symbolUpdateOpt);
        symbolEl.setPosition(point[0], point[1]);
        data.setItemGraphicEl(newIdx, Some(&symbolEl));
        self.group.add(&symbolEl);
        symbolEl
    }

    /// Update symbols draw by new data
    pub fn updateData(&self, data: &Rc<SeriesData>, opt: SymbolDrawUpdateOpt) {
        // Remove progressive els.
        self._progressiveEls.replace(None);

        let group = &self.group;
        let Some(seriesModel) = data.hostModel.upgrade() else { return };
        let oldData = self._data.borrow().clone();
        let disableAnimation = opt.disableAnimation;

        let seriesScope = Rc::new(makeSeriesScope(&seriesModel));
        *self._seriesScope.borrow_mut() = Some(seriesScope.clone());

        let symbolUpdateOpt = SymbolOpts { disableAnimation, ..SymbolOpts::default() };

        let getSymbolPoint = opt.getSymbolPoint.clone().unwrap_or_else(|| {
            let data = Rc::downgrade(data);
            Rc::new(move |idx| pointOfLayout(&data.upgrade()?.getItemLayout(idx)))
        });

        // There is no oldLineData only when first rendering or switching from
        // stream mode to normal mode, where previous elements should be removed.
        if oldData.is_none() {
            group.removeAll();
        }
        let oldEl = |oldIdx| oldData.as_ref().and_then(|oldData| oldData.getItemGraphicEl(oldIdx));

        for op in data.diff(oldData.as_deref()).execute() {
            match op {
                DiffOp::Add(newIdx) => {
                    if let Some(point) = symbolNeedsDraw(data, getSymbolPoint(newIdx), newIdx, &opt) {
                        self.createEl(data, newIdx, &seriesScope, &symbolUpdateOpt, point);
                    }
                }
                DiffOp::Update(newIdx, oldIdx) => {
                    let symbolEl = oldEl(oldIdx);

                    let Some(point) = symbolNeedsDraw(data, getSymbolPoint(newIdx), newIdx, &opt) else {
                        if let Some(symbolEl) = symbolEl {
                            group.remove(&symbolEl);
                        }
                        continue;
                    };
                    let newSymbolType = data.getItemVisual(newIdx, "symbol").or_falsy("circle");
                    let symbolTypeChanged = |symbolEl: &El| {
                        self._SymbolCtor.getSymbolType(symbolEl).is_some_and(|oldSymbolType| !newSymbolType.is(&oldSymbolType))
                    };

                    let symbolEl = match symbolEl {
                        Some(symbolEl) if !symbolTypeChanged(&symbolEl) => {
                            self._SymbolCtor.updateData(&symbolEl, data, newIdx, Some(&seriesScope), &symbolUpdateOpt);
                            let target = obj! { x: point[0], y: point[1] };
                            if disableAnimation {
                                symbolEl.attr(&target);
                            } else {
                                updateProps(&symbolEl, &target, &seriesModel, None);
                            }
                            symbolEl
                        }
                        // Create a new if symbol type changed.
                        symbolEl => {
                            if let Some(symbolEl) = symbolEl {
                                group.remove(&symbolEl);
                            }
                            let symbolEl = self._SymbolCtor.new(data, newIdx, Some(&seriesScope), &symbolUpdateOpt);
                            symbolEl.setPosition(point[0], point[1]);
                            symbolEl
                        }
                    };

                    // Add back
                    group.add(&symbolEl);

                    data.setItemGraphicEl(newIdx, Some(&symbolEl));
                }
                DiffOp::Remove(oldIdx) => {
                    if let Some(el) = oldEl(oldIdx) {
                        self.fadeOut(&el, &seriesModel);
                    }
                }
                _ => {}
            }
        }

        *self._getSymbolPoint.borrow_mut() = Some(getSymbolPoint);
        *self._data.borrow_mut() = Some(data.clone());
    }

    fn fadeOut(&self, el: &El, seriesModel: &Rc<SeriesModel>) {
        let removed = Rc::downgrade(el);
        let group = Rc::downgrade(&self.group);
        let remove = move || {
            if let (Some(group), Some(el)) = (group.upgrade(), removed.upgrade()) {
                group.remove(&el);
            }
        };
        self._SymbolCtor.fadeOut(el, Rc::new(remove), seriesModel);
    }

    pub fn updateLayout(&self, opt: &SymbolDrawUpdateOpt) {
        let data = self._data.borrow().clone();
        let getSymbolPoint = self._getSymbolPoint.borrow().clone();
        let seriesScope = self._seriesScope.borrow().clone();
        let (Some(data), Some(getSymbolPoint), Some(seriesScope)) = (data, getSymbolPoint, seriesScope) else { return };
        for idx in 0..data.count() {
            let el = data.getItemGraphicEl(idx);

            // FIXME: [FIXME_SYMBOL_CLIP_CONSIDERING_COORD_SYS_ALIGNMENT_DURING_ANIMATION]
            //  See VIEW_COORD_SYS animation (by center/zoom change) and FIXME_VIEW_COORD_SYS_SYNC_BACK.
            //  If we create symbols when roaming them into the clip area, they can not be laid out
            //  based on the intermediate state but can only based on the final state of VIEW_COORD_SYS,
            //  and introduce visual artifacts.

            // Consider clip, need to handle create or remove.
            if let Some(point) = symbolNeedsDraw(&data, getSymbolPoint(idx), idx, opt) {
                let el = el.unwrap_or_else(|| {
                    let opts = SymbolOpts { disableAnimation: true, ..SymbolOpts::default() };
                    self.createEl(&data, idx, &seriesScope, &opts, point)
                });
                el.stopAnimation(None, false);
                el.setPosition(point[0], point[1]);
                el.markRedraw();
            } else if let Some(el) = el {
                self.group.remove(&el);
                data.setItemGraphicEl(idx, None);
            }
        }
    }

    pub fn incrementalPrepareUpdate(&self, data: &Rc<SeriesData>) {
        let Some(seriesModel) = data.hostModel.upgrade() else { return };
        *self._seriesScope.borrow_mut() = Some(Rc::new(makeSeriesScope(&seriesModel)));
        *self._data.borrow_mut() = None;
        self.group.removeAll();
    }

    pub fn incrementalUpdate(
        &self, taskParams: &TaskProgressParams, data: &Rc<SeriesData>, incrementalId: u32, opt: &SymbolDrawUpdateOpt,
    ) {
        let seriesScope = self._seriesScope.borrow().clone();
        let mut progressiveEls = Vec::new();

        for idx in taskParams.start..taskParams.end {
            let point = pointOfLayout(&data.getItemLayout(idx));
            if let Some(point) = symbolNeedsDraw(data, point, idx, opt) {
                let el = self._SymbolCtor.new(data, idx, seriesScope.as_deref(), &SymbolOpts::default());
                el.traverse(&mut |el| {
                    if !el.isGroup() {
                        setIncrementalAndHoverLayer(el, incrementalId);
                    }
                    false
                });
                el.setPosition(point[0], point[1]);
                self.group.add(&el);
                data.setItemGraphicEl(idx, Some(&el));
                progressiveEls.push(el);
            }
        }

        // Clear
        self._progressiveEls.replace(Some(progressiveEls));
    }

    pub fn eachRendered(&self, cb: &mut dyn FnMut(&El) -> bool) {
        traverseRenderedElements(&self._progressiveEls, &self.group, cb);
    }

    pub fn remove(&self, enableAnimation: bool) {
        let data = self._data.borrow().clone();
        // Incremental model do not have this._data.
        if let Some(data) = data.filter(|_| enableAnimation) {
            let Some(seriesModel) = data.hostModel.upgrade() else { return };
            data.eachItemGraphicEl(|el, _| self.fadeOut(el, &seriesModel));
        } else {
            self.group.removeAll();
        }
    }
}

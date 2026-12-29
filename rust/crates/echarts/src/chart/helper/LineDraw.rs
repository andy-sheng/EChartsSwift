// Ported from echarts/src/chart/helper/LineDraw.ts and baseDraw.ts — keep in sync with upstream
//!
//! TODO: progressive rendering (`incrementalPrepareUpdate`, `incrementalUpdate`, `eachRendered`), and with it
//! `_progressiveEls`, `_seriesScope` and `isEffectObject`

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{Object, Value};
use zrender::core::vector::VectorArray;
use zrender::graphic::Group;
use zrender::El;

use super::Line;
use crate::data::{DiffOp, SeriesData};
use crate::label::labelStyle::{getLabelStatesModels, LabelStatesModels};
use crate::model::ComponentModel;

/// A draw that `LinesView` can use: `LineDraw` or `LargeLineDraw`.
///
/// upstream: `ILineDraw` of `baseDraw.ts`
pub trait ILineDraw {
    fn group(&self) -> &El;
    fn updateData(&self, lineData: &Rc<SeriesData>);
    /// False if the draw does not have this method.
    fn updateLayout(&self) -> bool {
        false
    }
    fn remove(&self);
}

/// The class of the lines. upstream: `LineLikeCtor` and the methods of `LineLike`
pub trait LineLike {
    fn new(&self, data: &Rc<SeriesData>, idx: usize, scope: Option<&LineDrawSeriesScope>) -> El;
    fn updateData(&self, this: &El, data: &Rc<SeriesData>, idx: usize, scope: Option<&LineDrawSeriesScope>);
    fn updateLayout(&self, this: &El, data: &Rc<SeriesData>, idx: usize);
}

#[derive(Clone)]
pub struct LineDrawSeriesScope {
    pub emphasisLineStyle: Object,
    pub blurLineStyle: Object,
    pub selectLineStyle: Object,

    pub labelStatesModels: LabelStatesModels,

    pub focus: Value,
    pub blurScope: Value,
    pub emphasisDisabled: bool,
}

pub struct LineDraw {
    pub group: El,

    _LineCtor: Box<dyn LineLike>,

    _lineData: RefCell<Option<Rc<SeriesData>>>,
}

impl Default for LineDraw {
    fn default() -> LineDraw {
        LineDraw::new(Line)
    }
}

impl LineDraw {
    pub fn new(LineCtor: impl LineLike + 'static) -> LineDraw {
        LineDraw { group: Group::new(), _LineCtor: Box::new(LineCtor), _lineData: RefCell::default() }
    }

    pub fn updateData(&self, lineData: &Rc<SeriesData>) {
        let group = &self.group;
        let Some(hostModel) = lineData.hostModel.upgrade() else { return };

        let oldLineData = self._lineData.replace(Some(lineData.clone()));

        // There is no oldLineData only when first rendering or switching from
        // stream mode to normal mode, where previous elements should be removed.
        if oldLineData.is_none() {
            group.removeAll();
        }

        let seriesScope = makeSeriesScope(&hostModel);
        let oldEl = |oldIdx| oldLineData.as_ref().and_then(|oldLineData| oldLineData.getItemGraphicEl(oldIdx));

        for op in lineData.diff(oldLineData.as_deref()).execute() {
            match op {
                DiffOp::Add(idx) => self._doAdd(lineData, idx, &seriesScope),
                DiffOp::Update(newIdx, oldIdx) => self._doUpdate(oldEl(oldIdx), lineData, newIdx, &seriesScope),
                DiffOp::Remove(idx) => {
                    if let Some(el) = oldEl(idx) {
                        group.remove(&el);
                    }
                }
                _ => {}
            }
        }
    }

    pub fn updateLayout(&self) {
        // Do not support update layout in incremental mode.
        let Some(lineData) = self._lineData.borrow().clone() else { return };

        lineData.eachItemGraphicEl(|el, idx| self._LineCtor.updateLayout(el, &lineData, idx));
    }

    pub fn remove(&self) {
        self.group.removeAll();
    }

    fn _doAdd(&self, lineData: &Rc<SeriesData>, idx: usize, seriesScope: &LineDrawSeriesScope) {
        if !lineNeedsDraw(&lineData.getItemLayout(idx)) {
            return;
        }

        let el = self._LineCtor.new(lineData, idx, Some(seriesScope));
        lineData.setItemGraphicEl(idx, Some(&el));
        self.group.add(&el);
    }

    fn _doUpdate(
        &self, itemEl: Option<El>, newLineData: &Rc<SeriesData>, newIdx: usize, seriesScope: &LineDrawSeriesScope,
    ) {
        if !lineNeedsDraw(&newLineData.getItemLayout(newIdx)) {
            if let Some(itemEl) = itemEl {
                self.group.remove(&itemEl);
            }
            return;
        }

        let itemEl = match itemEl {
            None => self._LineCtor.new(newLineData, newIdx, Some(seriesScope)),
            Some(itemEl) => {
                self._LineCtor.updateData(&itemEl, newLineData, newIdx, Some(seriesScope));
                itemEl
            }
        };

        newLineData.setItemGraphicEl(newIdx, Some(&itemEl));

        self.group.add(&itemEl);
    }
}

impl ILineDraw for LineDraw {
    fn group(&self) -> &El {
        &self.group
    }
    fn updateData(&self, lineData: &Rc<SeriesData>) {
        LineDraw::updateData(self, lineData);
    }
    fn updateLayout(&self) -> bool {
        LineDraw::updateLayout(self);
        true
    }
    fn remove(&self) {
        LineDraw::remove(self);
    }
}

fn makeSeriesScope(hostModel: &ComponentModel) -> LineDrawSeriesScope {
    let emphasisModel = hostModel.getModel("emphasis");
    LineDrawSeriesScope {
        emphasisLineStyle: emphasisModel.getModel("lineStyle").getLineStyle(&[]),
        blurLineStyle: hostModel.getModel(["blur", "lineStyle"]).getLineStyle(&[]),
        selectLineStyle: hostModel.getModel(["select", "lineStyle"]).getLineStyle(&[]),

        emphasisDisabled: emphasisModel.get("disabled").truthy(),
        blurScope: emphasisModel.get("blurScope"),
        focus: emphasisModel.get("focus"),

        labelStatesModels: getLabelStatesModels(hostModel, "label"),
    }
}

fn isPointNaN(pt: VectorArray) -> bool {
    pt[0].is_nan() || pt[1].is_nan()
}

fn lineNeedsDraw(pts: &Value) -> bool {
    let point = |i: usize| [0, 1].map(|dim| pts.at(i).at(dim).to_number());
    pts.is_array() && !isPointNaN(point(0)) && !isPointNaN(point(1))
}

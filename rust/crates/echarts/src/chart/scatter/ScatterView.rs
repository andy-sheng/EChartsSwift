// Ported from echarts/src/chart/scatter/ScatterView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::Value;
use zrender::El;

use crate::chart::helper::createClipPathFromCoordSys::createCoordSysClipAreaSimply;
use crate::chart::helper::{ISymbolDraw, LargeSymbolDraw, SymbolDraw, SymbolDrawUpdateOpt};
use crate::core::{Api, TaskProgressParams};
use crate::data::SeriesData;
use crate::layout::points::pointsLayout;
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::util::model::getIncrementalId;
use crate::view::{View, ViewHooks};

#[derive(Default)]
pub struct ScatterView {
    _finished: Cell<bool>,

    _isLargeDraw: Cell<bool>,

    _symbolDraw: RefCell<Option<Rc<dyn ISymbolDraw>>>,
}

impl ViewHooks for ScatterView {
    fn render(&self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value) {
        let data = seriesModel.getData();

        let symbolDraw = self._updateSymbolDraw(&data, seriesModel, this);

        symbolDraw.updateData(&data, createSymbolDrawOpt(seriesModel));

        self._finished.set(true);
    }

    fn hasIncrementalRender(&self) -> bool {
        true
    }

    fn incrementalPrepareRender(
        &self, this: &Rc<View>, seriesModel: &Rc<SeriesModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value,
    ) {
        let data = seriesModel.getData();
        let symbolDraw = self._updateSymbolDraw(&data, seriesModel, this);

        symbolDraw.incrementalPrepareUpdate(&data);

        self._finished.set(false);
    }

    fn incrementalRender(
        &self, taskParams: &TaskProgressParams, _: &Rc<View>, seriesModel: &Rc<SeriesModel>, _: &Rc<GlobalModel>, _: &Api,
        _: &Value,
    ) {
        let data = seriesModel.getData();
        let symbolDraw = self._symbolDraw.borrow().clone();
        if let Some(symbolDraw) = symbolDraw {
            let incrementalId = getIncrementalId(seriesModel, None);
            symbolDraw.incrementalUpdate(taskParams, &data, incrementalId, &createSymbolDrawOpt(seriesModel));
        }

        self._finished.set(taskParams.end == data.count());
    }

    /// See also VIEW_COORD_SYS_ANIMATION
    fn updateTransform(
        &self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) -> Option<bool> {
        let _data = seriesModel.getData();
        // Must mark group dirty and make sure the incremental layer will be cleared
        // PENDING
        this.group.dirty();

        if !self._finished.get() {
            // FIXME: _finished checking is unnecessary?
            Some(true)
        } else {
            pointsLayout("", false).runSeries(seriesModel, ecModel, api, payload);

            if let Some(symbolDraw) = self._symbolDraw.borrow().as_ref() {
                symbolDraw.updateLayout(&createSymbolDrawOpt(seriesModel));
            }
            Some(false)
        }
    }

    fn eachRendered(&self, _: &View, cb: &mut dyn FnMut(&El) -> bool) {
        let symbolDraw = self._symbolDraw.borrow().clone();
        if let Some(symbolDraw) = symbolDraw {
            symbolDraw.eachRendered(cb);
        }
    }

    fn remove(&self, _: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        if let Some(symbolDraw) = self._symbolDraw.borrow().as_ref() {
            symbolDraw.remove(true);
        }
        *self._symbolDraw.borrow_mut() = None;
    }
}

impl ScatterView {
    fn _updateSymbolDraw(&self, _data: &Rc<SeriesData>, seriesModel: &SeriesModel, this: &Rc<View>) -> Rc<dyn ISymbolDraw> {
        let mut symbolDraw = self._symbolDraw.borrow().clone();
        let pipelineContext = seriesModel.series.pipelineContext.get();
        let isLargeDraw = pipelineContext.large;

        if symbolDraw.is_none() || isLargeDraw != self._isLargeDraw.get() {
            if let Some(symbolDraw) = &symbolDraw {
                symbolDraw.remove(false);
            }
            let created: Rc<dyn ISymbolDraw> =
                if isLargeDraw { Rc::new(LargeSymbolDraw::default()) } else { Rc::new(SymbolDraw::default()) };
            symbolDraw = Some(created.clone());
            *self._symbolDraw.borrow_mut() = Some(created);
            self._isLargeDraw.set(isLargeDraw);
            this.group.removeAll();
        }
        let symbolDraw = symbolDraw.unwrap();

        this.group.add(symbolDraw.group());

        symbolDraw
    }
}

fn createSymbolDrawOpt(seriesModel: &SeriesModel) -> SymbolDrawUpdateOpt {
    SymbolDrawUpdateOpt {
        // TODO
        // If this parameter should be a shape or a bounding volume
        // shape will be more general.
        // But bounding volume like bounding rect will be much faster in the contain calculation
        clipShape: createCoordSysClipAreaSimply(seriesModel),
        ..SymbolDrawUpdateOpt::default()
    }
}

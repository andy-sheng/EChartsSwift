// Ported from echarts/src/chart/effectScatter/EffectScatterView.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;

use crate::chart::helper::createClipPathFromCoordSys::createCoordSysClipAreaSimply;
use crate::chart::helper::{EffectSymbol, SymbolDraw, SymbolDrawUpdateOpt};
use crate::core::Api;
use crate::layout::points::pointsLayout;
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::view::{View, ViewHooks};

pub struct EffectScatterView {
    _symbolDraw: SymbolDraw,
}

impl Default for EffectScatterView {
    /// upstream: `init`
    fn default() -> EffectScatterView {
        EffectScatterView { _symbolDraw: SymbolDraw::new(EffectSymbol) }
    }
}

impl ViewHooks for EffectScatterView {
    fn render(&self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value) {
        let data = seriesModel.getData();
        let effectSymbolDraw = &self._symbolDraw;
        effectSymbolDraw.updateData(&data, createSymbolDrawOpt(seriesModel));
        this.group.add(&effectSymbolDraw.group);
    }

    fn updateTransform(
        &self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) -> Option<bool> {
        let _data = seriesModel.getData();

        this.group.dirty();

        pointsLayout("", false).runSeries(seriesModel, ecModel, api, payload);

        self._symbolDraw.updateLayout(&createSymbolDrawOpt(seriesModel));
        Some(false)
    }

    // TODO: `_updateGroupTransform` (roaming of a geo coordinate system; nothing calls it in upstream)

    fn remove(&self, _: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        self._symbolDraw.remove(true);
    }
}

fn createSymbolDrawOpt(seriesModel: &SeriesModel) -> SymbolDrawUpdateOpt {
    SymbolDrawUpdateOpt { clipShape: createCoordSysClipAreaSimply(seriesModel), ..SymbolDrawUpdateOpt::default() }
}

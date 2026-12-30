// Ported from echarts/src/chart/lines/LinesView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::El;

use super::linesLayout::linesLayout;
use crate::chart::helper::createClipPathFromCoordSys::createClipPath;
use crate::chart::helper::{EffectLine, EffectPolyline, ILineDraw, LargeLineDraw, Line, LineDraw, Polyline};
use crate::core::{Api, TaskProgressParams};
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::util::model::getIncrementalId;
use crate::view::{View, ViewHooks};

#[derive(Default)]
pub struct LinesView {
    _lastZlevel: Cell<Option<f64>>,
    _finished: Cell<bool>,

    _lineDraw: RefCell<Option<Rc<dyn ILineDraw>>>,

    _hasEffet: Cell<bool>,
    _isPolyline: Cell<bool>,
    _isLargeDraw: Cell<bool>,
}

impl ViewHooks for LinesView {
    fn render(&self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, api: &Api, _: &Value) {
        let data = seriesModel.getData();

        let lineDraw = self._updateLineDraw(this, seriesModel);

        let zlevel = seriesModel.get("zlevel").to_number();
        let trailLength = seriesModel.get(["effect", "trailLength"]).to_number();

        let zr = api.getZr();
        // Avoid the drag cause ghost shadow
        // FIXME Better way ?
        zr.painter.clearLayer(zlevel);
        // Config layer with motion blur
        if let Some(lastZlevel) = self._lastZlevel.get() {
            zr.configLayer(lastZlevel, &obj! { motionBlur: false }.into());
        }
        if showEffect(seriesModel) && trailLength > 0.0 {
            zr.configLayer(
                zlevel,
                &obj! {
                    motionBlur: true,
                    lastFrameAlpha: mathMax(mathMin(trailLength / 10.0 + 0.9, 1.0), 0.0)
                }
                .into(),
            );
        }

        lineDraw.updateData(&data);

        let clip = seriesModel.getIgnoreParent("clip").truthy();
        let coordSys = seriesModel.coordinateSystem();
        match clip.then(|| createClipPath(coordSys.as_ref(), false, seriesModel, None, None)).flatten() {
            Some(clipPath) => this.group.setClipPath(&clipPath),
            None => this.group.removeClipPath(),
        }

        // Undefined in upstream if no series needs a layer of its own
        self._lastZlevel.set(Some(zlevel).filter(|zlevel| !zlevel.is_nan()));

        self._finished.set(true);
    }

    fn hasIncrementalRender(&self) -> bool {
        true
    }

    fn incrementalPrepareRender(
        &self, this: &Rc<View>, seriesModel: &Rc<SeriesModel>, _: &Rc<GlobalModel>, api: &Api, _: &Value,
    ) {
        let data = seriesModel.getData();

        let lineDraw = self._updateLineDraw(this, seriesModel);

        lineDraw.incrementalPrepareUpdate(&data);

        self._clearLayer(api);

        self._finished.set(false);
    }

    fn incrementalRender(
        &self, taskParams: &TaskProgressParams, _: &Rc<View>, seriesModel: &Rc<SeriesModel>, _: &Rc<GlobalModel>, _: &Api,
        _: &Value,
    ) {
        let data = seriesModel.getData();
        let lineDraw = self._lineDraw.borrow().clone();
        if let Some(lineDraw) = lineDraw {
            lineDraw.incrementalUpdate(taskParams, &data, getIncrementalId(seriesModel, None));
        }

        self._finished.set(taskParams.end == data.count());
    }

    fn eachRendered(&self, _: &View, cb: &mut dyn FnMut(&El) -> bool) {
        let lineDraw = self._lineDraw.borrow().clone();
        if let Some(lineDraw) = lineDraw {
            lineDraw.eachRendered(cb);
        }
    }

    fn updateTransform(
        &self, _: &Rc<View>, seriesModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) -> Option<bool> {
        // TODO Don't have to do update in large mode. Only do it when there are millions of data.
        let lineDraw = self._lineDraw.borrow().clone().filter(|_| self._finished.get());
        let Some(lineDraw) = lineDraw else { return Some(true) };
        // TODO Use same logic with ScatterView.
        // Manually update layout
        linesLayout().runSeries(seriesModel, ecModel, api, payload);
        if !lineDraw.updateLayout() {
            return Some(true);
        }
        self._clearLayer(api);
        Some(false)
    }

    fn remove(&self, _: &Rc<View>, _: &Rc<GlobalModel>, api: &Api) {
        if let Some(lineDraw) = self._lineDraw.take() {
            lineDraw.remove();
        }
        // Clear motion when lineDraw is removed
        self._clearLayer(api);
        // (Upstream forgets this, so that whatever is painted in this layer later leaves traces.)
        if let Some(lastZlevel) = self._lastZlevel.take() {
            api.getZr().configLayer(lastZlevel, &obj! { motionBlur: false }.into());
        }
    }

    fn dispose(&self, this: &Rc<View>, ecModel: &Rc<GlobalModel>, api: &Api) {
        self.remove(this, ecModel, api);
    }
}

impl LinesView {
    fn _updateLineDraw(&self, this: &Rc<View>, seriesModel: &SeriesModel) -> Rc<dyn ILineDraw> {
        let mut lineDraw = self._lineDraw.borrow().clone();
        let hasEffect = showEffect(seriesModel);
        let isPolyline = seriesModel.get("polyline").truthy();
        let isLargeDraw = seriesModel.series.pipelineContext.get().large;

        // Large lines not support effect
        if hasEffect != self._hasEffet.get()
            || isPolyline != self._isPolyline.get()
            || isLargeDraw != self._isLargeDraw.get()
        {
            if let Some(lineDraw) = lineDraw.take() {
                lineDraw.remove();
            }
        }
        let lineDraw = lineDraw.unwrap_or_else(|| {
            let lineDraw: Rc<dyn ILineDraw> = if isLargeDraw {
                Rc::new(LargeLineDraw::default())
            } else {
                Rc::new(match (isPolyline, hasEffect) {
                    (true, true) => LineDraw::new(EffectPolyline),
                    (true, false) => LineDraw::new(Polyline),
                    (false, true) => LineDraw::new(EffectLine),
                    (false, false) => LineDraw::new(Line),
                })
            };
            self._lineDraw.replace(Some(lineDraw.clone()));
            self._hasEffet.set(hasEffect);
            self._isPolyline.set(isPolyline);
            self._isLargeDraw.set(isLargeDraw);
            lineDraw
        });

        this.group.add(lineDraw.group());

        lineDraw
    }

    fn _clearLayer(&self, api: &Api) {
        // Not use motion when dragging or zooming
        if let Some(lastZlevel) = self._lastZlevel.get() {
            api.getZr().painter.clearLayer(lastZlevel);
        }
    }
}

fn showEffect(seriesModel: &SeriesModel) -> bool {
    seriesModel.get(["effect", "show"]).truthy()
}

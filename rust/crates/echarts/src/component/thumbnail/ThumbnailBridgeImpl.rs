// Ported from echarts/src/component/thumbnail/ThumbnailBridgeImpl.ts — keep in sync with upstream

use std::cell::Cell;
use std::rc::{Rc, Weak};

use jsvalue::Value;
use zrender::core::BoundingRect;
use zrender::El;

use super::thumbnail_view;
use crate::component::helper::thumbnailBridge::{
    ThumbnailBridge, ThumbnailBridgeRenderContentOpt, ThumbnailTargetTransformRawToViewport,
};
use crate::core::Api;
use crate::model::ComponentModel;
use crate::util::graphic::calcZ2Range;
use crate::view::View;

#[derive(Clone)]
pub struct ThumbnailBridgeRendered {
    /// `RoamOptionMixin['roam']`
    pub roamType: Value,
    pub group: El,
    pub targetTrans: ThumbnailTargetTransformRawToViewport,
    /// `[min, max]`
    pub z2Range: [f64; 2],
    pub viewportRect: Option<BoundingRect>,
    // Use version because:
    //  - `renderContent` may be called asynchronously by graph force layout.
    //  - The order of `updateContent` and `ComponentView['render']` is not guaranteed.
    pub renderVersion: u32,
}

/// [CAVEAT]: the call order of `ThumbnailView['render']` and other
///  `ChartView['render']/ComponentView['render']` is not guaranteed.
pub struct ThumbnailBridgeImpl {
    /// (Weak: the model owns the bridge.)
    _thumbnailModel: Weak<ComponentModel>,
    _renderVersion: Cell<u32>,
}

impl ThumbnailBridgeImpl {
    pub fn new(thumbnailModel: &Rc<ComponentModel>) -> ThumbnailBridgeImpl {
        ThumbnailBridgeImpl { _thumbnailModel: Rc::downgrade(thumbnailModel), _renderVersion: Cell::new(0) }
    }

    fn thumbnailView(&self, api: &Api) -> Option<Rc<View>> {
        api.getViewOfModel(&*self._thumbnailModel.upgrade()?)
    }
}

impl ThumbnailBridge for ThumbnailBridgeImpl {
    fn reset(&self, api: &Api) {
        self._renderVersion.set(api.getECUpdateCycleVersion());
    }

    fn renderContent(&self, opt: ThumbnailBridgeRenderContentOpt) {
        let Some(thumbnailView) = self.thumbnailView(&opt.api) else { return };
        opt.group.silent.set(true);
        let rendered = ThumbnailBridgeRendered {
            z2Range: calcZ2Range(&opt.group),
            group: opt.group,
            targetTrans: opt.targetTrans,
            roamType: opt.roamType,
            viewportRect: opt.viewportRect,
            renderVersion: self._renderVersion.get(),
        };
        thumbnail_view::renderContent(&thumbnailView, rendered);
    }

    fn updateWindow(&self, targetTrans: ThumbnailTargetTransformRawToViewport, api: &Api) {
        let Some(thumbnailView) = self.thumbnailView(api) else { return };
        thumbnail_view::updateWindow(&thumbnailView, targetTrans, self._renderVersion.get());
    }
}

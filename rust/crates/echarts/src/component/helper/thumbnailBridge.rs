// Ported from echarts/src/component/helper/thumbnailBridge.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::Value;
use zrender::core::matrix::MatrixArray;
use zrender::core::BoundingRect;
use zrender::El;

use crate::core::Api;
use crate::model::ComponentModel;

// @caveat Do not import other `src/component/thumbnail/*` files.
//  This file should be decoupled from them for sake of the size consideration.

// FIXME: This is a temporary implementation. May need refactor to decouple
//  the direct call from series.graph to thumbnail.

/// upstream: `makeInner<{bridge: ThumbnailBridge}, ComponentModel>()`
#[derive(Default)]
struct Inner {
    bridge: RefCell<Option<Rc<dyn ThumbnailBridge>>>,
}

pub fn getThumbnailBridge(model: &ComponentModel) -> Option<Rc<dyn ThumbnailBridge>> {
    model.inner::<Inner>().bridge.borrow().clone()
}

pub fn injectThumbnailBridge(model: &ComponentModel, thumbnailBridge: Option<Rc<dyn ThumbnailBridge>>) {
    model.inner::<Inner>().bridge.replace(thumbnailBridge);
}

/// This is the transform from the rendered target elements (e.g., the graph elements, the geo map elements)
/// in their local unit (e.g., geo in longitude-latitude) to screen coord.
/// Typically it is `View['transform']` if `coord/View` is used.
pub type ThumbnailTargetTransformRawToViewport = MatrixArray;

pub struct ThumbnailBridgeRenderContentOpt {
    /// `RoamOptionMixin['roam']`
    pub roamType: Value,
    // `viewportRect`:
    //  - If clip is suppored, this should be the clip rect.
    //  - Otherwise (can pass NullUndefined), this should be the canvas rect.
    pub viewportRect: Option<BoundingRect>,
    pub group: El,
    pub targetTrans: ThumbnailTargetTransformRawToViewport,
    pub api: Api,
}

pub trait ThumbnailBridge {
    /// Must be called in `ChartView['render']`/`ComponentView['render']`
    fn reset(&self, api: &Api);

    /// Trigger content rendering.
    /// Some series, such graph force layout, will update elements asynchronously,
    /// therefore rendering and register are separated.
    fn renderContent(&self, opt: ThumbnailBridgeRenderContentOpt);

    fn updateWindow(&self, targetTrans: ThumbnailTargetTransformRawToViewport, api: &Api);
}

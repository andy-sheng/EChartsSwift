// Ported from echarts/src/core/ExtensionAPI.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{Str, Value};
use zrender::core::platform::ChartsImage;
use zrender::core::HandlerId;
use zrender::{El, ZRender};

use super::DataURLOpts;
use crate::coord::CoordinateSystemMaster;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::innerStore::Inner;
use crate::view::View;

pub type Api = Rc<dyn ExtensionAPI>;

/// What the components and charts see of the chart instance
pub trait ExtensionAPI {
    fn getZr(&self) -> Rc<ZRender>;
    fn getWidth(&self) -> f64;
    fn getHeight(&self) -> f64;
    fn getDevicePixelRatio(&self) -> f64;
    fn dispatchAction(&self, payload: Value);
    fn isSSR(&self) -> bool;
    fn isDisposed(&self) -> bool;
    fn on(&self, eventName: &str, query: Value, handler: Rc<dyn Fn(&Value)>) -> HandlerId;
    fn off(&self, eventName: Option<&str>, handler: Option<HandlerId>);
    /// See `ECharts::getDataURL`
    fn getDataURL(&self, opts: &DataURLOpts, render: &dyn Fn(&ChartsImage));
    fn getConnectedDataURL(&self, opts: &DataURLOpts, render: &dyn Fn(&ChartsImage));
    fn getOption(&self) -> Value;
    fn getId(&self) -> Str;
    fn updateLabelLayout(&self);

    // Implemented in echarts.js
    fn getCoordinateSystems(&self) -> Vec<Rc<dyn CoordinateSystemMaster>>;
    fn getComponentByElement(&self, el: &El) -> Option<Rc<ComponentModel>>;
    fn enterEmphasis(&self, el: &El, highlightDigit: Option<u32>);
    fn leaveEmphasis(&self, el: &El, highlightDigit: Option<u32>);
    fn enterSelect(&self, el: &El);
    fn leaveSelect(&self, el: &El);
    fn enterBlur(&self, el: &El);
    fn leaveBlur(&self, el: &El);
    /// upstream: `getViewOfComponentModel` and `getViewOfSeriesModel`
    fn getViewOfModel(&self, model: &ComponentModel) -> Option<Rc<View>>;
    // These methods are not planned to be exposed to outside.
    fn getModel(&self) -> Rc<GlobalModel>;
    fn getECUpdateCycleVersion(&self) -> u32;
    /// PENDING: a temporary method - may be refactored.
    /// Whether a "threshold hoverLayer" is used.
    /// `true` means using hover layer due to over `hoverLayerThreshold`.
    /// Otherwise, if `false`, hover layer may be still used due to progressive (incremental),
    /// but this method does not need to cover this case.
    fn usingTHL(&self) -> bool;

    /// Members that others add to the chart
    ///
    /// upstream: `makeInner()(api)`
    fn innerStore(&self) -> &Inner;
}

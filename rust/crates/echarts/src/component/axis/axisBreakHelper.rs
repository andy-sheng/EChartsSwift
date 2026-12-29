// Ported from echarts/src/component/axis/axisBreakHelper.ts — keep in sync with upstream
//! The facade of axis break view and mode.
//! Separate the impl to reduce code size.
//!
//! \[caution]
//!  Must not use `axis/axisBreakHelperImpl.rs` directly or indirctly.
//!  Must not implement anything in this file.

use std::sync::OnceLock;

use jsvalue::{Object, Value};
use zrender::core::BoundingRect;
use zrender::El;

use crate::core::Api;
use crate::label::labelLayoutHelper::LabelLayoutData;
use crate::model::ComponentModel;
use crate::view::View;

pub struct AxisBreakHelper {
    /// @param labelIdxPair the indices of the labels of the start and the end of a break in the list
    pub adjustBreakLabelPair: fn(
        axisInverse: bool, axisRotation: f64, labelLayoutList: &mut [LabelLayoutData], labelIdxPair: [usize; 2],
    ),
    /// @param createSegment creates a part of the axis line with `pathBaseProp` of upstream, without the optimization
    pub buildAxisBreakLine: fn(
        axisModel: &ComponentModel, group: &El, transformGroup: &El, lineWidth: f64,
        createSegment: &dyn Fn([f64; 4]) -> El,
    ),
    pub rectCoordBuildBreakAxis: fn(
        axisGroup: &El, axisView: &View, axisModel: &ComponentModel, coordSysRect: BoundingRect, api: &Api,
    ),
    /// @return upstream: `AxisBreakUpdateResult['breaks']`
    pub updateModelAxisBreak: fn(model: &ComponentModel, payload: &Value) -> Vec<Object>,
}

static _impl: OnceLock<AxisBreakHelper> = OnceLock::new();

pub fn registerAxisBreakHelperImpl(helper: AxisBreakHelper) {
    let _ = _impl.set(helper);
}

pub fn getAxisBreakHelper() -> Option<&'static AxisBreakHelper> {
    _impl.get()
}

// Ported from echarts/src/chart/helper/axisSnippets.ts — keep in sync with upstream

use jsvalue::Str;

use crate::coord::axisBand::{calcBandWidth, CalculateBandWidthOpt, FromStat};
use crate::coord::axisStatistics::{AxisStatMetrics, AXIS_STAT_KEY_DELIMITER};
use crate::coord::scaleRawExtentInfo::AxisContainShapeHandler;
use crate::coord::Axis;
use crate::scale::helper::isOrdinalScale;

/// Require `requireAxisStatistics`.
///
/// Simply expand `Scale` extent by half bandWidth.
/// Do nothing if an `OrdinalScale` has `boundaryGap: true`.
pub fn createBandWidthBasedAxisContainShapeHandler(axisStatKey: Str) -> AxisContainShapeHandler {
    // [AXIS_CONTAIN_SHAPE_COMMON_STRATEGY]:
    //  The calculation below is based on a proportion mapping
    //  from `[barsBoundVal[0], barsBoundVal[1]]` to `[minValNew, maxValNew]`:
    //                  |------|------------------------------|---|
    //     barsBoundVal[0]   minValOld                 maxValOld barsBoundVal[1]
    //                         |----|----------------------|--|
    //                  minValNew    minValOld     maxValOld maxValNew
    //     (Note: `|---|` above represents "pixels" rather than "data".)

    Box::new(move |axis, _ecModel| {
        let opt = CalculateBandWidthOpt { fromStat: Some(FromStat::Key(&axisStatKey)), min: None };
        let w2 = calcBandWidth(axis, opt).w2;
        w2.is_finite().then_some([-w2 / 2.0, w2 / 2.0])
    })
}

/// A pre-built `makeAxisStatKey`.
/// See `makeAxisStatKey2`. Use two functions rather than a optional parameter to impose checking.
pub fn makeAxisStatKey(seriesType: &str) -> Str {
    format!("{seriesType}{AXIS_STAT_KEY_DELIMITER}").into()
}
pub fn makeAxisStatKey2(seriesType: &str, coordSysType: &str) -> Str {
    format!("{seriesType}{AXIS_STAT_KEY_DELIMITER}{coordSysType}").into()
}

/// A pre-built `getMetrics`.
pub fn createMetricsNonOrdinalLinearPositiveMinGap(axis: &Axis) -> AxisStatMetrics {
    AxisStatMetrics {
        // non-category scale do not use `liPosMinGap` to calculate `bandWidth`.
        liPosMinGap: !isOrdinalScale(&axis.scale),
    }
}

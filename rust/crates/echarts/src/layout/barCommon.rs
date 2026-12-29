// Ported from echarts/src/layout/barCommon.ts — keep in sync with upstream

use jsvalue::Str;

use crate::chart::helper::axisSnippets::createMetricsNonOrdinalLinearPositiveMinGap;
use crate::coord::axisStatistics::{requireAxisStatistics, AxisStatKeyedClient};
use crate::coord::Axis;

pub const SERIES_TYPE_BAR: &str = "bar";
pub const SERIES_TYPE_PICTORIAL_BAR: &str = "pictorialBar";

/// @param coordSysType 'cartesian2d' | 'polar'
pub fn requireAxisStatisticsForBaseBar(axisStatKey: Str, seriesType: &'static str, coordSysType: &'static str) {
    requireAxisStatistics(AxisStatKeyedClient {
        key: axisStatKey,
        seriesType,
        baseAxis: true,
        coordSysType: Some(coordSysType),
        getMetrics: createMetricsNonOrdinalLinearPositiveMinGap,
    });
}

/// See cases in `test/bar-start.html` and `#7412`, `#8747`.
pub fn getStartValue(baseAxis: &Axis) -> f64 {
    baseAxis.scale.rawExtentInfo.borrow().as_ref().and_then(|info| info.startValue()).unwrap_or(f64::NAN)
}

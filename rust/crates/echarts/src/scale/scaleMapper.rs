// Ported from echarts/src/scale/scaleMapper.ts — keep in sync with upstream

use std::cell::Cell;

use super::Scale;
use crate::util::model::{initExtentForUnion, isValidBoundsForExtent};

pub type Extent = [f64; 2];

/// Illustration:
/// ```text
///  SCALE_EXTENT_KIND_EFFECTIVE:     |------------|     (always exist)
///  SCALE_EXTENT_KIND_MAPPING:   |---|------------|--|  (present only when it is specified by `setExtent2`)
/// ```
///
///  - `Effective`:
///    It is a portion of a scale extent that is functional on most features, including:
///      - All tick/label-related calculation.
///      - `dataZoom` controlled ends.
///      - Cartesian2D `clampData`.
///      - line series start.
///      - heatmap series range.
///      - markerArea range.
///      - etc.
///    It always exists.
///
///  - `Mapping`:
///    It is an expanded extent from ends of `Effective` to accommodate shapes at edges to
///    avoid overflow. They can be typically used by bar/candlestick series on category axis with
///    `boundaryGap: false`, or on other numeric axes. ec option `xxxAxis.containShape` is the switch.
///    In this case, we need to:
///      - Do not render ticks and labels in the portion "Mapping - Effective",
///        since they are considered meaningless there.
///      - Prevent "nice strategy" from triggering unexpectedly by the "contain shape expansion".
///        Otherwise, for example, the original extent is `[0, 1000]`, then the expanded
///        extent, say `[-5, 1000]`, can cause a considerable negative expansion by "nice",
///        like `[-200, 10000]`, which is commonly unexpected. And it is exacerbated in LogScale.
///      - Prevent the min/max tick label from displaying, since they are commonly meaningless
///        and probably misleading.
///    Therefore, `Mapping` is only used for:
///      - mapping between data and pixel, such as,
///        - `scaleMapper.normalize/scale`;
///        - Cartesian2D `calcAffineTransform` (a quick path of `scaleMapper.normalize/scale`).
///      - `grid` boundary related calculation in view rendering, such as, `barGrid` calculates
///        `barWidth` for numeric scales based on the data extent.
///      - Axis line position determination (such as `canOnZeroToAxis`);
///      - `axisPointer` triggering (otherwise users may be confused if using `Effective`).
///    It can be absent, which can be used to determine whether it is used.
///
/// The full construction processing of the scale extent in EC_FULL_UPDATE_CYCLE:
///  - step#1. At `CoordinateSystem#create` stage, requirements of collecting series data extents are
///            committed to `associateSeriesWithAxis`, and `Scale` instances are created.
///  - step#2. Call `scaleRawExtentInfoCreate` to really collect series data extent and create
///            `ScaleRawExtentInfo` instances to manage extent related configurations
///              - at "data processing" stage for dataZoom controlled axes, if any, or
///              - at "CoordinateSystem#update" stage for all other axes.
///  - step#3. Perform "nice" (see `scaleCalcNice`) or "align" (see `scaleCalcAlign`) strategies to
///            modify the original extent from `ScaleRawExtentInfo` instance, if needed, at
///            "CoordinateSystem#update" stage.
///  - step#4. `calcContainShape` is performed. Set `Mapping` if needed.
///            See AXIS_CONTAIN_SHAPE_PROCESSING_ORDER for more details.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleExtentKind {
    Effective,
    Mapping,
}

/// - `OutOfBreak`:
///   In `transformIn`, it transforms a value from the outermost space to the space before break being applied.
///   In `transformOut`, it transforms a value from the space before break being applied to the outermost space.
///   Typically nice axis ticks are picked in that space due to the current design of nice ticks
///   algorithm, while size related features may use `Innermost`.
/// - `Innermost`:
///   Currently only linear space is used as the innermost space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleMapperDepth {
    /// `null` in upstream. (There it means `Innermost` for `transformIn` and `transformOut`.)
    Outermost,
    OutOfBreak,
    Innermost,
}

/// upstream: `LinearScaleMapper`
#[derive(Debug)]
pub struct LinearScaleMapper {
    /// - Should update only by `setExtent` or `setExtent2`!
    /// - The caller of `setExtent()` should ensure `extent[0] <= extent[1]`,
    ///   but it is initialized as `[Infinity, -Infinity]`.
    ///   With these restriction, `extent` can only be either:
    ///     + `extent[0] < extent[1]` and both finite, or
    ///     + `extent[0] === extent[1]` and both finite, or
    ///     + `extent[0] === Infinity && extent[1] === -Infinity`
    effective: Cell<Extent>,
    mapping: Cell<Option<Extent>>,
}

impl LinearScaleMapper {
    pub fn new(initialExtent: Option<Extent>) -> LinearScaleMapper {
        LinearScaleMapper {
            effective: Cell::new(initialExtent.unwrap_or_else(initExtentForUnion)),
            mapping: Cell::new(None),
        }
    }

    fn mappingExtent(&self) -> Extent {
        self.mapping.get().unwrap_or(self.effective.get())
    }

    pub fn normalize(&self, val: f64) -> f64 {
        let extent = self.mappingExtent();
        if extent[1] == extent[0] {
            return 0.5;
        }
        (val - extent[0]) / (extent[1] - extent[0])
    }

    pub fn scale(&self, val: f64) -> f64 {
        let extent = self.mappingExtent();
        val * (extent[1] - extent[0]) + extent[0]
    }

    pub fn contain(&self, val: f64) -> bool {
        // This method is typically used in axis trigger and markers.
        // Users may be confused if the extent is restricted to `SCALE_EXTENT_KIND_EFFECTIVE`.
        let extent = self.mappingExtent();
        val >= extent[0] && val <= extent[1]
    }

    pub fn getExtent(&self) -> Extent {
        self.effective.get()
    }

    pub fn getExtentUnsafe(&self, kind: ScaleExtentKind) -> Option<Extent> {
        match kind {
            ScaleExtentKind::Effective => Some(self.effective.get()),
            ScaleExtentKind::Mapping => self.mapping.get(),
        }
    }

    pub fn setExtent2(&self, kind: ScaleExtentKind, start: f64, end: f64) {
        // NOTE: `NaN` should be excluded. e.g., `scaleRawExtentInfo.resultMinMax` may be `[NaN, NaN]`.
        let isValid = isValidBoundsForExtent(start, end);
        match kind {
            ScaleExtentKind::Effective if isValid => self.effective.set([start, end]),
            ScaleExtentKind::Effective => {}
            ScaleExtentKind::Mapping => {
                self.mapping.set(Some(if isValid { [start, end] } else { self.mappingExtent() }));
            }
        }
    }
}

pub fn getScaleExtentForTickUnsafe(mapper: &Scale) -> Extent {
    mapper.effectiveExtent(ScaleMapperDepth::OutOfBreak)
}

pub fn getScaleExtentForMappingUnsafe(mapper: &Scale, depth: ScaleMapperDepth) -> Extent {
    mapper.getExtentUnsafe(ScaleExtentKind::Mapping, depth).unwrap_or_else(|| mapper.effectiveExtent(depth))
}

pub fn getScaleLinearSpanForMapping(mapper: &Scale) -> f64 {
    let extent = getScaleExtentForMappingUnsafe(mapper, ScaleMapperDepth::Innermost);
    extent[1] - extent[0]
}

pub fn getScaleLinearSpanEffective(mapper: &Scale) -> f64 {
    let extent = mapper.effectiveExtent(ScaleMapperDepth::Innermost);
    extent[1] - extent[0]
}

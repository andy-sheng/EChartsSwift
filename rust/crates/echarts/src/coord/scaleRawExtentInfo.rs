// Ported from echarts/src/coord/scaleRawExtentInfo.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::{obj, Str, Value};
use zrender::contain::text::parsePercent;
use zrender::core::platform;

use super::axisHelper::{discourageOnAxisZero, getDataDimensionsOnAxis, isAxisOnBand};
use super::axisStatistics::{eachKeyOnAxis, eachSeriesOnAxis};
use super::Axis;
use crate::core::coordinateSystem::getCoordForCoordSysUsageKindBox;
use crate::model::{ComponentModel, GlobalModel};
use crate::scale::helper::{isIntervalScale, isOrdinalScale};
use crate::scale::scaleMapper::Extent;
use crate::scale::{Scale, ScaleExtentKind, ScaleMapperDepth};
use crate::util::model::{
    extentHasValue, initExtentForUnion, isValidNumberForExtent, unionExtentEndFromNumber, unionExtentFromExtent,
    unionExtentFromNumber, unionExtentStartFromNumber,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisExtentInfoBuildFrom {
    CoordSysUpdate,
    DataZoom,
    Empty,
}

/// It is originally created as `ScaleRawExtentResultFinal['fixMinMax']` and may be
/// modified in the subsequent process.
/// It suggests axes to use `scaleRawExtentResult.min/max` directly as their bounds,
/// instead of expanding the extent by some "nice strategy". But axes may refuse to
/// comply with it in some special cases, for example, when their scale extents are
/// invalid, or when they need to be expanded to visually contain series bars.
///
/// In `ScaleRawExtentResultFinal['fixMinMax']`, it is `true` iff:
///  - ec option `xxxAxis.min/max` are specified, or
///  - `scaleRawExtentResult.zoomFixMinMax[]` are `true`.
///  - `min` `max` are expanded by `AxisContainShapeHandler`.
///
/// In the subsequent process, it may be modified to `true` for customization.
pub type ScaleExtentFixMinMax = [bool; 2];

#[derive(Debug, Clone, Copy)]
pub struct ScaleRawExtentResultFinal {
    pub fixMM: ScaleExtentFixMinMax,
    pub zoomFixMM: ScaleExtentFixMinMax,
    pub isBlank: bool,
    pub incl0: bool,
    pub tggAxInv: bool,
    pub ctnShp: bool,
    // This is the effective min max. "effective" indicates `SCALE_EXTENT_KIND_EFFECTIVE`.
    // It is determined by series data extent and ec options such as `xxxAxis.min/max`,
    // `xxxAxis.boundaryGap`, etc. And this is the input of "nice" strategy.
    // `NaN` means min/max axis is blank.
    pub effMM: Extent,
}

/// CAVEAT: MUST NOT be modified outside!
///
/// upstream: `ScaleRawExtentInternal`
pub struct ScaleRawExtentInfo {
    // The effective min max before `dataZoom` being applied.
    // "effective" means `SCALE_EXTENT_KIND_EFFECTIVE`.
    noZoomEffMM: Extent,

    // data min max, an union from series data on this axis and `model.dataMin/dataMax`.
    // May be at the initial state `[Infinity, -Infinity]`.
    dataMM: Extent,

    // See `ScaleRawExtentInfo['setZoomMM']`
    zoomMM: Cell<[Option<f64>; 2]>,

    // See comments of `ScaleExtentFixMinMax`
    fixMM: Cell<ScaleExtentFixMinMax>,

    // It indicates that the min max have been fixed by `dataZoom` when its start/end is not 0%/100%.
    zoomFixMM: Cell<ScaleExtentFixMinMax>,

    // Parsed from `AxisBaseOptionCommon['startValue'`]`.
    // If it is not explicitly specified in ec option, and no series has a true return
    // of `__requireStartValue()`, it will be a null/undefined.
    startValue: Option<f64>,

    // Mark that the axis should be blank.
    isBlank: bool,

    // Need to include zero
    incl0: bool,

    // Need to toggle axis inverse.
    tggAxInv: bool,

    // Whether "containShape" is required on this axis.
    // NOTICE: This is just a requirement; "containShape" is performed only if possible.
    ctnShp: bool,

    pub from: AxisExtentInfoBuildFrom,
}

/// @return: supplement in linear space.
///  Must ensure: `supplement[0] <= 0 && supplement[1] >= 0`
///  - e.g., [-50, 70] indicates the final extent should calculated by adding this supplement:
///    ```js
///    [
///        scale.transformOut(scale.transformIn(extent[0]) - 50),
///        scale.transformOut(scale.transformIn(extent[1]) + 70)
///    ]
///    ```
///  - `None` means no supplement.
pub type AxisContainShapeHandler = Box<dyn Fn(&Axis, &GlobalModel) -> Option<[f64; 2]>>;

impl ScaleRawExtentInfo {
    fn new(
        scale: &Scale,
        model: &ComponentModel,
        // Typically: data extent from all series on this axis.
        dataExtent: Extent,
        requireStartValue: bool,
        requireContainShape: bool,
        from: AxisExtentInfoBuildFrom,
    ) -> ScaleRawExtentInfo {
        let isOrdinal = isOrdinalScale(scale);

        // FIXME: there is a flaw here: if there is no "block" data processor like `dataZoom`,
        // and progressive rendering is using, here the category result might just only contain
        // the processed chunk rather than the entire result.
        let axisDataLen =
            if isOrdinal { model.getOrdinalMeta().map_or(0, |meta| meta.categories.borrow().len()) } else { 0 };

        // [CATEGORY_AXIS_MODEL_DATA_IS_EMPTY_ARRAY]:
        // This is only for backward compatibility - `xxxAxis: {data: []}` can declare this axis as
        // a "category" axis and use `series.data` to determine its extent but the axis is blank - only
        // axis line is displayed. This is a conincidence, but it is used in some cases.
        let categoryAxisModelDataIsEmptyArray =
            isOrdinal && model.option().get("data").as_array().is_some_and(<[Value]>::is_empty);

        // NOTE: also considered the input dataExtent may be still in the initialized state `[Infinity, -Infinity]`.
        let mut dataMM = dataExtent;
        // custom dataMin/dataMax.
        // Also considered `modelDataMinMax[0] > modelDataMinMax[1]` may occur.
        if !isOrdinal {
            let custom = |key: &str| parseAxisModelMinMax(scale, &model.getIgnoreParent([key])).unwrap_or(f64::NAN);
            unionExtentStartFromNumber(&mut dataMM, custom("dataMin"));
            unionExtentEndFromNumber(&mut dataMM, custom("dataMax"));
        }
        if !extentHasValue(dataMM) {
            // dataMM may be still `[Infinity, -Infinity]`, we use `NaN` on the subsequent calculations
            // to force the `noZoomEffMM` to be `[NaN, NaN]` if needed.
            dataMM = [f64::NAN; 2];
        }

        // Notice: When min/max is not set (that is, when there are null/undefined,
        // which is the most common case), these cases should be ensured:
        // (1) For 'ordinal', show all axis.data.
        // (2) For others:
        //      + `boundaryGap` is applied (if min/max set, boundaryGap is
        //      disabled).
        //      + If `needIncludeZero`, min/max should be zero, otherwise, min/max should
        //      be the result that originalExtent enlarged by boundaryGap.
        // (3) If no data, it should be ensured that `scale.setBlank` is set.

        let modelMinMax = |key: &str, dataKey: &str, idx: usize| {
            let raw = model.getIgnoreParent([key]);
            if raw.is(dataKey) {
                return Some(dataMM[idx]);
            }
            let raw = match raw {
                // This callback always provides users the full data extent (before data is filtered).
                Value::Func(callback) => (callback.0)(&[obj! { min: dataMM[0], max: dataMM[1] }.into()]),
                raw => raw,
            };
            // If `xxxAxis.min: null/undefined`, min should not be fixed.
            parseAxisModelMinMax(scale, &raw)
        };
        let modelMM = [modelMinMax("min", "dataMin", 0), modelMinMax("max", "dataMax", 1)];
        let mut fixMM = modelMM.map(|value| value.is_some());

        let boundaryGap = parseBoundaryGapOption(scale, model);

        // PENDING: Historicall behavior but may not reasonable enough.
        let span = match dataMM[1] - dataMM[0] {
            span if span == 0.0 || span.is_nan() => dataMM[0].abs(),
            span => span,
        };
        // NOTE: If a numeric axis min/max is specified as 'dataMin'/'dataMax',
        // `boundaryGap` will not be used.
        let default = |idx: usize| {
            if !isOrdinal {
                let gap = boundaryGap[idx] * span;
                dataMM[idx] + if idx == 0 { -gap } else { gap }
            } else if categoryAxisModelDataIsEmptyArray {
                dataMM[idx]
            } else if axisDataLen == 0 {
                f64::NAN
            } else {
                [0.0, axisDataLen as f64 - 1.0][idx]
            }
        };
        let mut noZoomEffMM = [0, 1].map(|idx| modelMM[idx].unwrap_or_else(|| default(idx)));

        // Normalize to `NaN` if invalid; e.g., this may occur when `dataMM` has Infinity.
        noZoomEffMM = noZoomEffMM.map(|value| if isValidNumberForExtent(value) { value } else { f64::NAN });

        let isBlank = categoryAxisModelDataIsEmptyArray
            || noZoomEffMM.iter().any(|value| value.is_nan())
            || (isOrdinal && axisDataLen == 0);

        // NOTE: `needIncludeZero` is not applicable to LogScale, TimeScale, OrdinalScale.
        let needIncludeZeroApplicable = isIntervalScale(scale);
        let needIncludeZero = needIncludeZeroApplicable && model.needIncludeZero();
        if needIncludeZero {
            if noZoomEffMM[0] > 0.0 && noZoomEffMM[1] > 0.0 && !fixMM[0] {
                noZoomEffMM[0] = 0.0;
                // fixMM[0] = true;
            }
            if noZoomEffMM[0] < 0.0 && noZoomEffMM[1] < 0.0 && !fixMM[1] {
                noZoomEffMM[1] = 0.0;
                // fixMM[1] = true;
            }
        }

        let mut needToggleAxisInverse = false;
        if noZoomEffMM[0] > noZoomEffMM[1] {
            // Historically, if users set `xxxAxis.min > xxxAxis.max`, or `xxxAxis.max < dataExtent[0]`,
            // or `xxxAxis.min > dataExtent[1]` the behavior is sometimes like `xxxAxis.inverse = true`,
            // sometimes abnormal. We remain backward compatible with the former one, though this feature
            // may not be reasonable.
            // And handle it after "needIncludeZero" is also for backward compatibility.
            noZoomEffMM.reverse();
            needToggleAxisInverse = true;
        }

        let mut startValue = parseAxisModelMinMax(scale, &model.getIgnoreParent("startValue"));
        let startValueSpecified = startValue.is_some();
        if !startValue.is_some_and(f64::is_finite) && requireStartValue {
            startValue = Some(scale.getDefaultStartValue());
        }
        // Keep backward compatibility and enable `xxxAxis.scale: true` enabled on bar series:
        // if `xxxAxis.scale: true` and `startValue` is not specified, do not union the default `startValue`,
        let useStartValue = startValueSpecified || !needIncludeZeroApplicable || needIncludeZero;
        if let Some(startValue) = startValue.filter(|value| value.is_finite() && useStartValue) {
            if startValue < noZoomEffMM[0] && !fixMM[0] {
                noZoomEffMM[0] = startValue;
                fixMM[0] = true;
            } else if startValue > noZoomEffMM[1] && !fixMM[1] {
                noZoomEffMM[1] = startValue;
                fixMM[1] = true;
            }
        }

        ScaleRawExtentInfo {
            noZoomEffMM: sanitizeExtent(scale, dataMM, noZoomEffMM),
            dataMM,
            zoomMM: Cell::default(),
            fixMM: Cell::new(fixMM),
            zoomFixMM: Cell::default(),
            startValue,
            isBlank,
            incl0: needIncludeZero,
            tggAxInv: needToggleAxisInverse,
            ctnShp: requireContainShape,
            from,
        }
    }

    /// Return the min max before `dataZoom` applied.
    /// This is `noZoomEffMM`, corresponding to `SCALE_EXTENT_KIND_EFFECTIVE`.
    pub fn makeNoZoom(&self) -> Extent {
        self.noZoomEffMM
    }

    pub fn makeFinal(&self, scale: &Scale) -> ScaleRawExtentResultFinal {
        let mut effMM = self.noZoomEffMM;
        let mut fixMM = self.fixMM.get();
        let mut zoomFixMM = self.zoomFixMM.get();

        // NOTE: Switching `fixMM` probably leads to abrupt extent changes when draging a `dataZoom`
        //  handle, since `fixMM` impact the "nice extent" and "nice ticks" calculation.
        //  Consider a case:
        //    dataZoom `start` is 2% but its `end` is 100%, (or vice versa), we currently only set `fixMM[0]`
        //    as `true` but remain `fixMM[1]` as `false` for this case to avoid unnecessary abrupt change.
        //    Incidentally, the effect is not unacceptable if we set both `fixMM[0]/[1]` as `true`.
        for (idx, zoom) in self.zoomMM.get().into_iter().enumerate() {
            if let Some(zoom) = zoom {
                effMM[idx] = zoom;
                fixMM[idx] = true;
                zoomFixMM[idx] = true;
            }
        }
        self.fixMM.set(fixMM);
        self.zoomFixMM.set(zoomFixMM);

        ScaleRawExtentResultFinal {
            fixMM,
            zoomFixMM,
            isBlank: self.isBlank,
            incl0: self.incl0,
            tggAxInv: self.tggAxInv,
            ctnShp: self.ctnShp,
            effMM: sanitizeExtent(scale, self.dataMM, effMM),
        }
    }

    /// upstream: `makeRenderInfo().startValue`
    pub fn startValue(&self) -> Option<f64> {
        self.startValue
    }

    /// NOTICE:
    ///  - Do not set them if the percent are 0% or 100%. (See `AxisProxy['reset']`.)
    ///  - The caller must ensure `start <= end` and the range is equal or less then `noZoomEffMM`.
    ///    (See `AxisProxy['calculateDataWindow']`.)
    ///  - The outcome `_zoomMM` may have both `NullUndefined` and a finite value, like `[undefined, 123]`.
    pub fn setZoomMM(&self, idxMinMax: usize, val: Option<f64>) {
        let mut zoomMM = self.zoomMM.get();
        zoomMM[idxMinMax] = val;
        self.zoomMM.set(zoomMM);
    }
}

/// Should be called when a new extent is created or modified.
fn sanitizeExtent(scale: &Scale, dataMM: Extent, mm: Extent) -> Extent {
    let mut mm = mm.map(|value| scale.sanitize(value, dataMM));
    // upstream: `ensureExtentAscSimply`
    if mm[0] > mm[1] {
        mm.reverse();
    }
    mm
}

/// `None` means not specified and other default values can be applied.
fn parseAxisModelMinMax(scale: &Scale, minMax: &Value) -> Option<f64> {
    match minMax {
        Value::Undefined | Value::Null => None,
        // NaN means a deliberate invalid number.
        Value::Num(minMax) if minMax.is_nan() => Some(f64::NAN),
        _ => Some(scale.parse(minMax)),
    }
}

fn parseBoundaryGapOption(scale: &Scale, model: &ComponentModel) -> [f64; 2] {
    if isOrdinalScale(scale) {
        return [0.0; 2];
    }
    let boundaryGap = model.get("boundaryGap");
    if boundaryGap.as_bool() == Some(true) {
        platform::log(
            "Boolean type for boundaryGap is only allowed for ordinal axis. Please use string in \
             percentage instead, e.g., \"20%\". Currently, boundaryGap is set to 0.",
        );
    }
    let item = |idx: usize| parseBoundaryGapOptionItem(if boundaryGap.is_array() { boundaryGap.at(idx) } else { &boundaryGap });
    [item(0), item(1)]
}

fn parseBoundaryGapOptionItem(opt: &Value) -> f64 {
    let gap = if opt.as_bool().is_some() { 0.0 } else { parsePercent(opt, 1.0) };
    if gap.is_nan() { 0.0 } else { gap }
}

/// This supports union extent on case like: pie (or other similar series)
/// lays out on cartesian2d.
/// @see scaleRawExtentInfoCreate
pub fn scaleRawExtentInfoEnableBoxCoordSysUsage(axis: &Axis, coordSysDims: &[&str]) {
    axis.dimIdxInCoord.set(coordSysDims.iter().position(|dim| *axis.dim == **dim));
}

/// ```js
///  class SomeCoordSys {
///      static create() {
///          ecModel.eachSeries(function (seriesModel) {
///              associateSeriesWithAxis(axis1, seriesModel, ...);
///              associateSeriesWithAxis(axis2, seriesModel, ...);
///              // ...
///          });
///      }
///      update() {
///          scaleRawExtentInfoCreate(axis1);
///          scaleRawExtentInfoCreate(axis2);
///      }
///  }
///  class AxisProxy {
///      reset() {
///          scaleRawExtentInfoCreate(axis1);
///      }
///  }
/// ```
///
/// NOTICE:
///  - `associateSeriesWithAxis`(in `axisStatistics.ts`) should be called in:
///    - Coord sys create method.
///  - `scaleRawExtentInfoCreate` should be typically called in:
///    - `dataZoom` processor. It requires processing like:
///      1. Filter series data by dataZoom1;
///      2. Union the filtered data and init the extent of the orthogonal axes, which is the 100% of dataZoom2;
///      3. Filter series data by dataZoom2;
///      4. ...
///    - Coord sys update method, for other axes that not covered by `dataZoom`.
///      NOTE: If a `dataZoom` covers this series, this data and its extent has been dataZoom-filtered.
///      Therefore this handling should not before `dataZoom`.
///  - The callback of `min`/`max` in ec option should NOT be called multiple times,
///    therefore, we initialize `ScaleRawExtentInfo` uniformly in `scaleRawExtentInfoCreate`.
///
/// @see SCALE_EXTENT_CONSTRUCTION for the full processing flow.
pub fn scaleRawExtentInfoCreate(axis: &Axis, from: AxisExtentInfoBuildFrom) {
    // The duplicated calling of this method is only allowed in these cases:
    //  - First in `AxisProxy['reset']` (for dataZoom)
    //  - Then in `CoordinateSystem['update']`.
    //  - Then after `chart.appendData()` due to `dirtyOnOverallProgress: true`
    if axis.scale.rawExtentInfo.borrow().is_some() {
        return;
    }
    scaleRawExtentInfoCreateDeal(axis, from);
}

fn scaleRawExtentInfoCreateDeal(axis: &Axis, from: AxisExtentInfoBuildFrom) {
    let scale = &axis.scale;
    let model = axis.model();
    let mut extent = initExtentForUnion();
    let mut requireStartValue = false;

    eachSeriesOnAxis(axis, |seriesModel| {
        let boxCoordinateSystem = seriesModel.boxCoordinateSystem.borrow().clone();
        if let Some(boxCoordinateSystem) = boxCoordinateSystem {
            // This supports union extent on case like: pie (or other similar series)
            // lays out on cartesian2d.
            let (coord, _) = getCoordForCoordSysUsageKindBox(seriesModel);
            match axis.dimIdxInCoord.get() {
                // Require `scaleRawExtentInfoEnableBoxCoordSysUsage` have been called to support it.
                // But if users set it, give a error log but no exceptions.
                None => platform::log(&format!(
                    "Property \"series.coord\" is not supported on axis {}.",
                    boxCoordinateSystem.type_()
                )),
                // Only `[val1, val2]` case needs to be supported currently.
                Some(dimIdx) if coord.is_array() => {
                    let coordItem = coord.at(dimIdx);
                    if !coordItem.is_nullish() && !coordItem.is_array() {
                        unionExtentFromNumber(&mut extent, scale.parse(coordItem));
                    }
                }
                Some(_) => {}
            }
        } else if seriesModel.coordinateSystem().is_some() {
            // NOTE: This data may have been filtered by dataZoom on orthogonal axes.
            let data = seriesModel.getData();
            for dim in getDataDimensionsOnAxis(&data, &axis.dim) {
                unionExtentFromExtent(&mut extent, data.getApproximateExtent(&dim, scale.getFilter()));
            }
            requireStartValue |= seriesModel.hooks.__requireStartValue(seriesModel, axis);
        }
    });

    let requireContainShape = determineRequireContainShape(axis, &model);

    let info = ScaleRawExtentInfo::new(scale, &model, extent, requireStartValue, requireContainShape, from);
    scale.rawExtentInfo.replace(Some(Rc::new(info)));
}

/// See `axisSnippets.ts` for some commonly used handlers.
///
/// FIXME:
///  `boundaryGap: true` (i.e., `onBand: true` in code) has long been supported on category axis.
///  And it is implemented in different code and not merged to this implementation yet.
pub fn registerAxisContainShapeHandler(
    // `axisStatKey` is used to quickly omit irrelevant handlers,
    // since handlers need to be iterated per axis.
    axisStatKey: Str,
    handler: AxisContainShapeHandler,
) {
    axisContainShapeHandlerMap.with_borrow_mut(|handlers| handlers.push((axisStatKey, Rc::new(handler))));
}

type Handlers = Vec<(Str, Rc<AxisContainShapeHandler>)>;

thread_local! {
    static axisContainShapeHandlerMap: RefCell<Handlers> = const { RefCell::new(Vec::new()) };
}

fn getHandler(axisStatKey: &Str) -> Option<Rc<AxisContainShapeHandler>> {
    axisContainShapeHandlerMap
        .with_borrow(|handlers| handlers.iter().find(|(key, _)| key == axisStatKey).map(|(_, handler)| handler.clone()))
}

/// Prepare axis scale extent before "nice".
/// Item of returned array can only be number (including Infinity and NaN).
pub fn adoptScaleRawExtentInfoAndPrepare(
    axis: &Axis,
    model: &ComponentModel,
    ecModel: &GlobalModel,
) -> ScaleRawExtentResultFinal {
    let scale = &axis.scale;
    // `rawExtentInfo` may not be created in some cases, such as no series declared or extra useless
    // axes declared in ec option. In this case we still create a default one for that empty axis.
    let rawExtentInfo = scale.rawExtentInfo.borrow_mut().get_or_insert_with(|| {
        let from = AxisExtentInfoBuildFrom::Empty;
        Rc::new(ScaleRawExtentInfo::new(scale, model, initExtentForUnion(), false, false, from))
    }).clone();
    let rawExtentResult = rawExtentInfo.makeFinal(scale);

    // NOTE: This `scale.setExtent()` is required by:
    //  - `axisNiceTicks.ts` and `axisAlignTicks.ts`, where the internal `scaleMapper` may be required.
    let effectiveMinMax = rawExtentResult.effMM;
    scale.setExtent(effectiveMinMax[0], effectiveMinMax[1]);

    scale.setBlank(rawExtentResult.isBlank);

    if rawExtentResult.tggAxInv && !ecModel.get("legacyMinMaxDontInverseAxis").truthy() {
        axis.inverse.set(!axis.inverse.get());
    }

    rawExtentResult
}

fn determineRequireContainShape(axis: &Axis, model: &ComponentModel) -> bool {
    let onBand = isAxisOnBand(&axis.scale, model);
    let modelContainShape = match model.getIgnoreParent("containShape") {
        value if value.is_nullish() => !onBand,
        value => value.truthy(),
    };
    if !modelContainShape {
        return false;
    }
    let mut requireContainShape = false;
    eachKeyOnAxis(axis, |axisStatKey| requireContainShape |= getHandler(axisStatKey).is_some());
    requireContainShape
}

/// This implements ec option `someAxis.containShape`. That is, expand scale extent slightly to
/// ensure shapes of specific series are fully contained in the axis extent without overflow.
///
/// NOTICE:
///  Scale extent (data extent) and axis pixel extent (pixel extent) and are required as inputs.
///    - See BAND_WIDTH_USED_SCALE_LINEAR_SPAN.
///    - Axis pixel extent has been set outside, though it may be modified later (e.g., via `outerBounds`).
///
/// @tutorial \[AXIS_CONTAIN_SHAPE_PROCESSING_ORDER]
///  This is a trade-off between the following 2 approaches:
///    - Steps: (the current implementation)
///        1. Process `dataZoom` based on a full window `noZoomEffMM`.
///        2. Perform "nice" or "align" scale, where `intervalScaleEnsureValidExtent`-ish may be performed to
///           expand extent to avoid `extent[0] === extent[1]`.
///        3. Calculate linear supplement of containShape based on the final result.
///      Cons:
///        - Abrupt changes occur when zooming away from 0% or 100%.
///        - Edge shapes are clipped in "dataZoom shadow".
///    - Steps: (discarded)
///        1. Calculate linear supplement of containShape based on `noZoomEffMM` and
///           `intervalScaleEnsureValidExtent`-ish.
///        2. Process `dataZoom` based on a full window `noZoomEffMM + linearSupplement`.
///        3. Perform "nice"/"align" scale.
///      Cons:
///        - Input `startValue: 0` (in ec option or action) does not corresponds to `0%`, which is unacceptable.
///        - Not easy to perform `intervalScaleEnsureValidExtent`-ish before "nice"/"align" processing.
///
/// @see SCALE_EXTENT_CONSTRUCTION for the full processing flow.
pub fn adoptScaleExtentKindMapping(axis: &Axis, rawExtentResult: &ScaleRawExtentResultFinal, ecModel: &GlobalModel) {
    let scale = &axis.scale;

    if !rawExtentResult.ctnShp {
        return;
    }

    let mut linearSupplement: Option<Extent> = None;
    eachKeyOnAxis(axis, |axisStatKey| {
        // This feature can be implemented by either expanding axis extent or scale extent. The choice depends
        // on whether series shape sizes are defined in pixels or data space. For example, scatter series glyph
        // sizes is mainly defined in pixel, while bar series `bandWidth` is mainly determined by given percents
        // of data scale. Since currently scatter does not require this feature, we implement it only on the
        // data scale.
        if let Some(singleLinearSupplement) = getHandler(axisStatKey).and_then(|handler| handler(axis, ecModel)) {
            let linearSupplement = linearSupplement.get_or_insert([0.0, 0.0]);
            unionExtentStartFromNumber(linearSupplement, singleLinearSupplement[0]);
            unionExtentEndFromNumber(linearSupplement, singleLinearSupplement[1]);

            // Consider the consistency of `onZero` behavior (not varying by series data; otherwise error-prone
            // to users), if any `containShape` really performed on this axis, discourage `onZero`.
            discourageOnAxisZero(axis);
        }
    });

    let Some(linearSupplement) = linearSupplement else { return };

    let scaleExtent = scale.getExtent();

    if isOrdinalScale(scale) {
        if !axis.onBand.get() {
            // - Zooming on `OrdinalScale` auto "snaps" to integer ticks, which causes edge shapes to
            //   always overlap and be clipped at the boundaries. Therefore we always supplement it with
            //   half bandWith to avoid that overlapping.
            // - `linearSupplement` is typically [-0.5, 0.5] in this case. `linearSupplement` exists only
            //   if any series call `registerAxisContainShapeHandler`.
            // - PENDING: For historical reason, `onBand: true` has another implementation to handle
            //   this case. Merge them to this?
            scale.setExtent2(
                ScaleExtentKind::Mapping,
                scaleExtent[0].min(scaleExtent[0] + linearSupplement[0]),
                scaleExtent[1].max(scaleExtent[1] + linearSupplement[1]),
            );
        }
    } else {
        // For other cases, `SCALE_EXTENT_KIND_MAPPING` is only used on the full window of `dataZoom`,
        // where the visual result is more intuitive when zooming: when dataZoom is applied and its ends
        // (i.e., `zoomMM`) do not reach 0% or 100%, the axis ends should exactly respect to the dataZoom
        // ends, and shapes are clipped if overflowing.
        let mut scaleExtentExpanded = scaleExtent;
        let depth = ScaleMapperDepth::Innermost;
        let expand = |idx: usize| {
            scale.transformOut(scale.transformIn(scaleExtent[idx], depth) + linearSupplement[idx], depth)
        };

        if !rawExtentResult.zoomFixMM[0] {
            scaleExtentExpanded[0] = scaleExtent[0].min(expand(0));
        }
        if !rawExtentResult.zoomFixMM[1] {
            scaleExtentExpanded[1] = scaleExtent[1].max(expand(1));
        }

        if scaleExtentExpanded[0] < scaleExtent[0] || scaleExtentExpanded[1] > scaleExtent[1] {
            scale.setExtent2(ScaleExtentKind::Mapping, scaleExtentExpanded[0], scaleExtentExpanded[1]);
        }
    }
    // NOTE: since currently `SCALE_EXTENT_KIND_MAPPING` is never required to be displayed, we
    // do not need to find a proper precision for that. But if it is required in the future, We
    // can use `getAcceptableTickPrecision` to find a proper precision.
}

// Ported from echarts/src/component/dataZoom/AxisProxy.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{Object, Str};
use zrender::core::jsMath;

use crate::component::helper::sliderMove::{sliderMove, SliderHandleIndex};
use crate::coord::scaleRawExtentInfo::{scaleRawExtentInfoCreate, AxisExtentInfoBuildFrom};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::scale::helper::{isOrdinalScale, isTimeScale};
use crate::util::model::{ensureExtentAscSimply, SINGLE_REFERRING};
use crate::util::number::{asc, getAcceptableTickPrecision, linearMap, round};

use super::dataZoomModel;
use super::helper::{getAxisMainType, isCoordSupported};

#[derive(Clone, Default)]
pub struct MinMaxSpan {
    pub minSpan: Option<f64>,
    pub maxSpan: Option<f64>,
    pub minValueSpan: Option<f64>,
    pub maxValueSpan: Option<f64>,
}

#[derive(Clone)]
pub struct AxisProxyWindow {
    // NOTE: May include non-effective portion.
    pub value: [f64; 2],
    pub percent: [f64; 2],
    // Percent invert from "value window", which may be slightly different from "percent window" due to some
    // handling such as rounding. The difference may be magnified in cases like "alignTicks", so we use
    // `percentInverted` in these cases.
    // But we retain the original input percent in `percent` whenever possible, since they have been used in views.
    pub percentInverted: [f64; 2],
    pub valuePrecision: f64,
}

/// Operate single axis.
/// One axis can only operated by one axis operator.
/// Different dataZoomModels may be defined to operate the same axis.
/// (i.e. 'inside' data zoom and 'slider' data zoom components)
/// So dataZoomModels share one axisProxy in that case.
pub struct AxisProxy {
    ecModel: Weak<GlobalModel>,

    // NOTICE: The lifetime of `AxisProxy` instance is different from `Axis` instance.
    // It is recreated in each run of "ec prepare".
    _dimName: Str,
    _axisIndex: usize,

    _window: RefCell<Option<AxisProxyWindow>>,

    _extent: Cell<[f64; 2]>,

    _minMaxSpan: RefCell<MinMaxSpan>,

    /// The host `dataZoom` model. An axis may be controlled by multiple `dataZoom`s,
    /// but only the first declared `dataZoom` is the host.
    _dataZoomModel: Rc<ComponentModel>,
}

impl AxisProxy {
    pub fn new(
        dimName: Str,
        axisIndex: usize,
        dataZoomModel: &Rc<ComponentModel>,
        ecModel: &Rc<GlobalModel>,
    ) -> AxisProxy {
        AxisProxy {
            ecModel: Rc::downgrade(ecModel),
            _dimName: dimName,
            _axisIndex: axisIndex,
            _window: RefCell::new(None),
            _extent: Cell::new([f64::NAN, f64::NAN]),
            _minMaxSpan: RefCell::new(MinMaxSpan::default()),
            _dataZoomModel: dataZoomModel.clone(),
        }
    }

    fn ecModel(&self) -> Rc<GlobalModel> {
        self.ecModel.upgrade().expect("the AxisProxy cache lives inside the GlobalModel")
    }

    /// Whether the axisProxy is hosted by dataZoomModel.
    pub fn hostedBy(&self, dataZoomModel: &Rc<ComponentModel>) -> bool {
        Rc::ptr_eq(&self._dataZoomModel, dataZoomModel)
    }

    /// @return `getWindow().value` can only have NaN or finite value.
    pub fn getWindow(&self) -> AxisProxyWindow {
        self._window.borrow().clone().expect("`reset` has run in the dataZoom processor")
    }

    pub fn getTargetSeriesModels(&self) -> Vec<Rc<SeriesModel>> {
        let mut seriesModels: Vec<Rc<SeriesModel>> = Vec::new();

        self.ecModel().eachSeries(|seriesModel, _| {
            if isCoordSupported(seriesModel) {
                let axisMainType = getAxisMainType(&self._dimName);
                let axisModel =
                    seriesModel.getReferringComponents(&axisMainType, SINGLE_REFERRING).models.into_iter().next();
                if axisModel.is_some_and(|axisModel| self._axisIndex == axisModel.componentIndex) {
                    seriesModels.push(seriesModel.clone());
                }
            }
        });

        seriesModels
    }

    pub fn getAxisModel(&self) -> Option<Rc<ComponentModel>> {
        self.ecModel().getComponent(&format!("{}Axis", self._dimName), Some(self._axisIndex))
    }

    pub fn getMinMaxSpan(&self) -> MinMaxSpan {
        self._minMaxSpan.borrow().clone()
    }

    /// [CAVEAT] Keep this method pure, so that it can be called multiple times.
    ///
    /// `opt`: `start`/`end` (percent, 0 ~ 100), `startValue`/`endValue`.
    pub fn calculateDataWindow(&self, opt: &Object) -> AxisProxyWindow {
        let dataExtent = self._extent.get();
        let axis = self.getAxisModel().and_then(|model| model.axis()).expect("the target axis exists");
        let scale = &axis.scale;
        let dataZoomModel = &self._dataZoomModel;
        let rangePropMode = dataZoomModel::getRangePropMode(dataZoomModel);
        let percentExtent = [0.0, 100.0];
        let mut percentWindow = [0.0; 2];
        let mut valueWindow = [0.0; 2];
        let mut hasPropModeValue = false;
        let mut needRound = [false, false];

        // NOTE:
        //  The current percentage base calculation strategy:
        //    - If the window boundary is NOT at 0% or 100%, boundary values are derived from the raw extent
        //      (series data + axis.min/max; see `ScaleRawExtentInfo['makeForZoom']`). Any subsequent "nice"
        //      expansion are excluded.
        //    - If the window boundary is at 0% or 100%, the "nice"-expanded portion is included.
        //  Pros:
        //    - The effect may be preferable when users intend to quickly narrow down to data details,
        //      especially when "nice strategy" excessively expands the extent.
        //    - It simplifies the logic, otherwise, "nice strategy" would need to be applied twice (full window
        //      + current window).
        //  Cons:
        //    - This strategy causes jitter when switching dataZoom to/from 0%/100% (though generally acceptable).

        for (idx, prop) in ["start", "end"].into_iter().enumerate() {
            let percentProp = opt.at(prop);
            let valueProp = opt.at(if idx == 0 { "startValue" } else { "endValue" });

            // NOTE: dataZoom is based either on `percentProp` ('start', 'end') or
            // on `valueProp` ('startValue', 'endValue').
            // The former one is suitable for cases that a dataZoom component controls multiple
            // axes with different unit or extent, and the latter one is suitable for accurate
            // zoom by pixel (e.g., in dataZoomSelect).
            // we use `getRangePropMode()` to mark which prop is used. `rangePropMode` is updated
            // only when setOption or dispatchAction, otherwise it remains its original value.
            // (Why not only record `percentProp` and always map to `valueProp`? Because
            // the map `valueProp` -> `percentProp` -> `valueProp` probably not the original
            // `valueProp`. consider two axes constrolled by one dataZoom. They have different
            // data extent. All of values that are overflow the `dataExtent` will be calculated
            // to percent '100%').

            let boundPercent: f64;
            let boundValue: f64;
            if &*rangePropMode[idx] == "percent" {
                boundPercent = if percentProp.is_nullish() { percentExtent[idx] } else { percentProp.to_number() };
                boundValue = linearMap(boundPercent, percentExtent, dataExtent, false);
                needRound[idx] = true;
            } else {
                hasPropModeValue = true;
                // NOTE: `scale.parse` can also round input for 'time' or 'ordinal' scale.
                boundValue = if valueProp.is_nullish() {
                    dataExtent[idx]
                } else {
                    // Need to parse user inputs from ec option or action param.
                    scale.sanitize(scale.parse(valueProp), dataExtent)
                };
                // Calculating `percent` from `value` may be not accurate, because
                // This calculation can not be inverted, because all of values that
                // are overflow the `dataExtent` will be calculated to percent '100%'
                boundPercent = linearMap(boundValue, dataExtent, percentExtent, false);
            }

            // fallback to extent start/end when parsed value or percent is invalid
            valueWindow[idx] = if boundValue.is_nan() { dataExtent[idx] } else { boundValue };
            percentWindow[idx] = if boundPercent.is_nan() { percentExtent[idx] } else { boundPercent };
        }

        // Historical behavior - enable switching.
        asc(&mut valueWindow);
        asc(&mut percentWindow);

        // The windows specified from `dispatchAction` or `setOption` may:
        //  (1) be out of the extent, or
        //  (2) do not comply with `minSpan/maxSpan`, `minValueSpan/maxValueSpan`.
        // So we clamp them here.
        // But we don't restrict window by `zoomLock` here, because we see `zoomLock` just as a
        // interaction constraint, where API is able to initialize/modify the window size even
        // though `zoomLock` specified.
        // PENDING: For historical reason, the option design is partially incompatible:
        //  If `option.start` and `option.endValue` are specified, and when we choose whether
        //  `min/maxValueSpan` or `minSpan/maxSpan` is applied, neither one is intuitive.
        //  (Currently using `minValueSpan/maxValueSpan`.)
        let spans = self._minMaxSpan.borrow().clone();

        fn restrictSet(
            fromWindow: &mut [f64; 2],
            toWindow: &mut [f64; 2],
            fromExtent: [f64; 2],
            toExtent: [f64; 2],
            toValue: bool,
            spans: &MinMaxSpan,
            needRound: &mut [bool; 2],
        ) {
            let (minSpan, maxSpan) =
                if toValue { (spans.minSpan, spans.maxSpan) } else { (spans.minValueSpan, spans.maxValueSpan) };
            sliderMove(0.0, fromWindow, fromExtent, SliderHandleIndex::All, minSpan, maxSpan);
            for i in 0..2 {
                toWindow[i] = linearMap(fromWindow[i], fromExtent, toExtent, true);
                if toValue {
                    needRound[i] = true;
                }
            }
            ensureExtentAscSimply(toWindow);
        }

        if hasPropModeValue {
            restrictSet(&mut valueWindow, &mut percentWindow, dataExtent, percentExtent, false, &spans, &mut needRound);
        } else {
            restrictSet(&mut percentWindow, &mut valueWindow, percentExtent, dataExtent, true, &spans, &mut needRound);
        }

        // - In 'time' and 'ordinal' scale, rounding by 0 is required.
        // - In 'interval' and 'log' scale, we round values for acceptable display with acceptable accuracy loose.
        //  "Values" can be rounded only if they are generated from `percent`, since user-specified "value"
        //  should be respected, and `DataZoomSelect` already performs its own rounding.
        // - Currently we only round "value" but not "percent", since there is no need so far.
        // - MEMO: See also #3228 and commit a89fd0d7f1833ecf08a4a5b7ecf651b4a0d8da41
        // - PENDING: The rounding result may slightly overflow the restriction from `min/maxSpan`,
        //  but it is acceptable so far.
        let isScaleOrdinalOrTime = isOrdinalScale(scale) || isTimeScale(scale);
        // Typically pxExtent has been ready in coordSys create. (See `create` of `Grid.ts`)
        let pxExtent = axis.getExtent();
        // NOTICE: this pxSpan may be not accurate yet due to "outerBounds" logic, but acceptable.
        let pxSpan = (pxExtent[1] - pxExtent[0]).abs();
        let precision = if isScaleOrdinalOrTime {
            0.0
        } else {
            // NOTICE: We deliberately do not allow specifying this precision by users, until real requirements
            // occur. Otherwise, unnecessary complexity and bad case may be introduced. A small precision may
            // cause the rounded ends overflow the expected min/max significantly. And this precision effectively
            // determines the size of a roaming step, and a big step would likely constantly cut through series
            // shapes in an unexpected place and cause visual artifacts (e.g., for bar series). Although
            // theroetically that defect can be resolved by introducing extra spaces between axis min/max tick
            // and axis boundary (see `SCALE_EXTENT_KIND_MAPPING`), it's complicated and unnecessary.
            getAcceptableTickPrecision(valueWindow, pxSpan, Some(0.5))
        };
        let ceilOrFloorFns: [(usize, fn(f64) -> f64); 2] = [(0, f64::ceil), (1, f64::floor)];
        for (idx, ceilOrFloor) in ceilOrFloorFns {
            if !needRound[idx] || !precision.is_finite() {
                continue;
            }
            valueWindow[idx] = round(valueWindow[idx], precision);
            valueWindow[idx] = jsMath::min(dataExtent[1], jsMath::max(dataExtent[0], valueWindow[idx])); // Clamp.
            if percentWindow[idx] == percentExtent[idx] {
                // When `percent` is 0 or 100, `value` must be `dataExtent[0]` or `dataExtent[1]`
                // regardless of the calculated precision.
                // NOTE: `percentWindow` is never over [0, 100] at this moment.
                valueWindow[idx] = dataExtent[idx];
                if isScaleOrdinalOrTime {
                    // In case that dataExtent[idx] is not an integer (may occur since it comes from user input)
                    valueWindow[idx] = ceilOrFloor(valueWindow[idx]);
                }
            }
        }
        ensureExtentAscSimply(&mut valueWindow);

        let mut percentInvertedWindow = [
            linearMap(valueWindow[0], dataExtent, percentExtent, true),
            linearMap(valueWindow[1], dataExtent, percentExtent, true),
        ];
        ensureExtentAscSimply(&mut percentInvertedWindow);

        AxisProxyWindow {
            value: valueWindow,
            percent: percentWindow,
            percentInverted: percentInvertedWindow,
            valuePrecision: precision,
        }
    }

    /// Notice: reset should not be called before series.restoreData() is called,
    /// so it is recommended to be called in "process stage" but not "model init
    /// stage".
    pub fn reset(&self, dataZoomModel: &Rc<ComponentModel>, alignToPercentInverted: Option<[f64; 2]>) {
        if !self.hostedBy(dataZoomModel) {
            return;
        }

        // It is important to get "consistent" extent when more then one axes is
        // controlled by a `dataZoom`, otherwise those axes will not be synchronized
        // when zooming. But it is difficult to know what is "consistent", considering
        // axes have different type or even different meanings (For example, two
        // time axes are used to compare data of the same date in different years).
        // So basically dataZoom just obtains extent by series.data (in category axis
        // extent can be obtained from axis.data).
        // Nevertheless, user can set min/max/scale on axes to make extent of axes
        // consistent.
        let axis = self.getAxisModel().and_then(|model| model.axis()).expect("the target axis exists");
        scaleRawExtentInfoCreate(&axis, AxisExtentInfoBuildFrom::DataZoom);

        let rawExtentInfo = axis.scale.rawExtentInfo.borrow().clone().expect("just created");
        self._extent.set(rawExtentInfo.makeNoZoom());

        // `calculateDataWindow` uses min/maxSpan.
        self._updateMinMaxSpan();

        let mut opt = dataZoomModel.inner::<dataZoomModel::DataZoomModelStore>().settledOption.borrow().clone();
        if let Some(alignToPercentInverted) = alignToPercentInverted {
            let mut aligned = Object::new();
            aligned.set("start", alignToPercentInverted[0]);
            aligned.set("end", alignToPercentInverted[1]);
            aligned.defaults(&opt);
            opt = aligned;
        }
        let window = self.calculateDataWindow(&opt);
        let (percent, value) = (window.percent, window.value);
        self._window.replace(Some(window));

        if percent[0] != 0.0 {
            rawExtentInfo.setZoomMM(0, Some(value[0]));
        }
        if percent[1] != 100.0 {
            rawExtentInfo.setZoomMM(1, Some(value[1]));
        }
    }

    pub fn filterData(&self, dataZoomModel: &Rc<ComponentModel>, api: &Api) {
        let _ = api;
        if !self.hostedBy(dataZoomModel) {
            return;
        }

        let axisDim = &self._dimName;
        let seriesModels = self.getTargetSeriesModels();
        let filterMode = dataZoomModel.get("filterMode");
        let filterMode = filterMode.as_str().unwrap_or("");
        let valueWindow = self.getWindow().value;

        if filterMode == "none" {
            return;
        }

        // FIXME
        // Toolbox may has dataZoom injected. And if there are stacked bar chart
        // with NaN data, NaN will be filtered and stack will be wrong.
        // So we need to force the mode to be set empty.
        // In fact, it is not a big deal that do not support filterMode-'filter'
        // when using toolbox#dataZoom, util tooltip#dataZoom support "single axis
        // selection" some day, which might need "adapt to data extent on the
        // otherAxis", which is disabled by filterMode-'empty'.
        // But currently, stack has been fixed to based on value but not index,
        // so this is not an issue any more.

        // TODO
        // filterMode 'weakFilter' and 'empty' is not optimized for huge data yet.

        for seriesModel in seriesModels {
            let mut seriesData = seriesModel.getData();
            let dataDims = seriesData.mapDimensionsAll(axisDim);

            if dataDims.is_empty() {
                continue;
            }

            if filterMode == "weakFilter" {
                // (Upstream reads the values from the data store by dimension index; the Rust
                // `filterSelf` already provides the values of `dataDims` to the callback.)
                seriesData.filterSelf(&dataDims, |values, _dataIndex| {
                    let mut leftOut = false;
                    let mut rightOut = false;
                    let mut hasValue = false;
                    for &value in &values[..dataDims.len()] {
                        let thisHasValue = !value.is_nan();
                        let thisLeftOut = value < valueWindow[0];
                        let thisRightOut = value > valueWindow[1];
                        if thisHasValue && !thisLeftOut && !thisRightOut {
                            return true;
                        }
                        if thisHasValue {
                            hasValue = true;
                        }
                        if thisLeftOut {
                            leftOut = true;
                        }
                        if thisRightOut {
                            rightOut = true;
                        }
                    }
                    // If both left out and right out, do not filter.
                    hasValue && leftOut && rightOut
                });
            } else {
                for dim in &dataDims {
                    if filterMode == "empty" {
                        let isInWindow = |value: f64| value >= valueWindow[0] && value <= valueWindow[1];
                        seriesData = seriesData.map(std::slice::from_ref(dim), move |values, _dataIndex, out| {
                            out.push(if !isInWindow(values[0]) { f64::NAN } else { values[0] });
                        });
                        seriesModel.setData(seriesData.clone());
                    } else {
                        seriesData.selectRange(&[(dim.clone(), valueWindow)]);
                    }
                }
            }

            for dim in &dataDims {
                seriesData.setApproximateExtent(valueWindow, dim.clone());
            }
        }
    }

    fn _updateMinMaxSpan(&self) {
        let mut minMaxSpan = MinMaxSpan::default();
        let dataZoomModel = &self._dataZoomModel;
        let dataExtent = self._extent.get();

        for minMax in ["min", "max"] {
            let percentSpanValue = dataZoomModel.get(&*format!("{minMax}Span"));
            let valueSpanValue = dataZoomModel.get(&*format!("{minMax}ValueSpan"));
            let mut percentSpan: Option<f64> =
                if percentSpanValue.is_nullish() { None } else { Some(percentSpanValue.to_number()) };
            let mut valueSpan: Option<f64> = if valueSpanValue.is_nullish() {
                None
            } else {
                let axis = self.getAxisModel().and_then(|model| model.axis()).expect("the target axis exists");
                Some(axis.scale.parse(&valueSpanValue))
            };

            // minValueSpan and maxValueSpan has higher priority than minSpan and maxSpan
            if let Some(valueSpan) = valueSpan {
                percentSpan = Some(linearMap(dataExtent[0] + valueSpan, dataExtent, [0.0, 100.0], true));
            } else if let Some(percentSpan) = percentSpan {
                valueSpan = Some(linearMap(percentSpan, [0.0, 100.0], dataExtent, true) - dataExtent[0]);
            }

            if minMax == "min" {
                minMaxSpan.minSpan = percentSpan;
                minMaxSpan.minValueSpan = valueSpan;
            } else {
                minMaxSpan.maxSpan = percentSpan;
                minMaxSpan.maxValueSpan = valueSpan;
            }
        }

        self._minMaxSpan.replace(minMaxSpan);
    }
}

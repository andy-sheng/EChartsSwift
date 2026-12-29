// Ported from echarts/src/coord/radar/Radar.ts — keep in sync with upstream

use std::cell::Cell;
use std::f64::consts::PI;
use std::rc::{Rc, Weak};

use jsvalue::{Str, Value};
use zrender::core::platform;

use super::{
    getIndicatorModels, IndicatorAxis, COMPONENT_TYPE_RADAR, COORD_SYS_TYPE_RADAR, RADAR_DEFAULT_SPLIT_NUMBER,
    SERIES_TYPE_RADAR,
};
use crate::coord::axisAlignTicks::scaleCalcAlign;
use crate::coord::axisStatistics::associateSeriesWithAxis;
use crate::coord::scaleRawExtentInfo::{scaleRawExtentInfoCreate, AxisExtentInfoBuildFrom};
use crate::coord::{downcast, Axis, CoordinateSystem, CoordinateSystemMaster};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::scale::helper::ensureValidSplitNumber;
use crate::scale::{IntervalScale, IntervalScaleConfig, Scale};
use crate::util::layout::getRefContainer;
use crate::util::model::ParsedModelFinder;
use crate::util::number::{optionalNumber, parsePercent};

#[derive(Debug, Clone, Copy, Default)]
struct RadarLayout {
    cx: f64,

    cy: f64,

    r: f64,

    r0: f64,

    startAngle: f64,
}

pub struct Radar {
    /// Radar dimensions
    dimensions: Vec<Str>,

    layout: Cell<RadarLayout>,

    _model: Weak<ComponentModel>,

    _indicatorAxes: Vec<Rc<Axis>>,
}

/// The radar of a radar component or of a radar series
pub fn radarOf(model: &ComponentModel) -> Option<Rc<Radar>> {
    downcast(model.coordinateSystem()?)
}

impl Radar {
    fn new(radarModel: &Rc<ComponentModel>, api: &Api) -> Radar {
        let mut dimensions = Vec::new();
        let toAxis = |(idx, indicatorModel): (usize, &Rc<ComponentModel>)| {
            let dim = Str::from(format!("indicator_{idx}"));
            let indicatorAxis = Rc::new(Axis::new(
                dim.clone(),
                IntervalScale::default().into(),
                // (indicatorModel.get('axisType') === 'log') ? new LogScale() : new IntervalScale()
                [0.0, 0.0],
            ));
            indicatorAxis.inner::<IndicatorAxis>().name.replace(indicatorModel.get("name"));
            // Inject model and axis
            indicatorAxis.setModel(indicatorModel);
            indicatorModel.setAxis(&indicatorAxis);
            dimensions.push(dim);
            indicatorAxis
        };
        let indicatorAxes = getIndicatorModels(radarModel).iter().enumerate().map(toAxis).collect();

        let radar = Radar {
            dimensions,
            layout: Cell::default(),
            _model: Rc::downgrade(radarModel),
            _indicatorAxes: indicatorAxes,
        };
        radar.resize(radarModel, api);
        radar
    }

    pub fn cx(&self) -> f64 {
        self.layout.get().cx
    }

    pub fn cy(&self) -> f64 {
        self.layout.get().cy
    }

    pub fn r(&self) -> f64 {
        self.layout.get().r
    }

    pub fn r0(&self) -> f64 {
        self.layout.get().r0
    }

    pub fn startAngle(&self) -> f64 {
        self.layout.get().startAngle
    }

    pub fn getIndicatorAxes(&self) -> &[Rc<Axis>] {
        &self._indicatorAxes
    }

    /// (The method of `CoordinateSystem` with this name has other parameters.)
    pub fn valueToPoint(&self, value: impl Into<Value>, indicatorIndex: usize) -> [f64; 2] {
        let indicatorAxis = &self._indicatorAxes[indicatorIndex];

        self.coordToPoint(indicatorAxis.dataToCoord(value, false), indicatorIndex)
    }

    // TODO: API should be coordToPoint([coord, indicatorIndex])
    pub fn coordToPoint(&self, coord: f64, indicatorIndex: usize) -> [f64; 2] {
        let indicatorAxis = &self._indicatorAxes[indicatorIndex];
        let angle = indicatorAxis.inner::<IndicatorAxis>().angle.get();
        let x = self.cx() + coord * angle.cos();
        let y = self.cy() - coord * angle.sin();
        [x, y]
    }

    fn resize(&self, radarModel: &ComponentModel, api: &Api) {
        let refContainer = getRefContainer(radarModel, api);

        let center = radarModel.get("center");
        let clockwise = radarModel.get("clockwise").truthy();
        let viewSize = refContainer.width.min(refContainer.height) / 2.0;
        let cx = parsePercent(center.at(0), refContainer.width, 0.0) + refContainer.x;
        let cy = parsePercent(center.at(1), refContainer.height, 0.0) + refContainer.y;

        let startAngle = radarModel.get("startAngle").to_number() * PI / 180.0;

        // radius may be single value like `20`, `'80%'`, or array like `[10, '80%']`
        let mut radius = radarModel.get("radius");
        if radius.as_str().is_some() || radius.as_f64().is_some() {
            radius = vec![0.0.into(), radius].into();
        }
        let r0 = parsePercent(radius.at(0), viewSize, 0.0);
        let r = parsePercent(radius.at(1), viewSize, 0.0);

        self.layout.set(RadarLayout { cx, cy, r, r0, startAngle });

        let sign = if clockwise { -1.0 } else { 1.0 };

        for (idx, indicatorAxis) in self._indicatorAxes.iter().enumerate() {
            indicatorAxis.setExtent(r0, r);
            let angle = startAngle + sign * idx as f64 * PI * 2.0 / self._indicatorAxes.len() as f64;
            // Normalize to [-PI, PI]
            let angle = angle.sin().atan2(angle.cos());
            indicatorAxis.inner::<IndicatorAxis>().angle.set(angle);
        }
    }

    pub fn create(ecModel: &Rc<GlobalModel>, api: &Api) -> Vec<Rc<dyn CoordinateSystemMaster>> {
        let mut radarList: Vec<Rc<Radar>> = Vec::new();
        ecModel.eachComponent(COMPONENT_TYPE_RADAR, |radarModel, _| {
            let radar = Rc::new(Radar::new(radarModel, api));
            radarList.push(radar.clone());
            radarModel.series.coordinateSystem.replace(Some(radar));
        });
        ecModel.eachSeriesByType(SERIES_TYPE_RADAR, |radarSeries, _| {
            if radarSeries.get("coordinateSystem").is(COORD_SYS_TYPE_RADAR) {
                // Inject coordinate system
                let index = radarSeries.get("radarIndex").or_falsy(0.0).as_f64();
                let radar = index.and_then(|index| radarList.get(index as usize)).cloned();
                for indicatorAxis in radar.iter().flat_map(|radar| radar.getIndicatorAxes()) {
                    associateSeriesWithAxis(indicatorAxis, radarSeries, COORD_SYS_TYPE_RADAR);
                }
                let radar = radar.map(|radar| radar as Rc<dyn CoordinateSystem>);
                radarSeries.series.coordinateSystem.replace(radar);
            }
        });
        radarList.into_iter().map(|radar| radar as Rc<dyn CoordinateSystemMaster>).collect()
    }
}

impl CoordinateSystem for Radar {
    fn type_(&self) -> &'static str {
        COORD_SYS_TYPE_RADAR
    }

    fn dimensions(&self) -> Vec<Str> {
        self.dimensions.clone()
    }

    /// Of no use without the index of an indicator, see `valueToPoint`
    fn dataToPoint(&self, _data: &[Value], _clamp: bool) -> [f64; 2] {
        [f64::NAN; 2]
    }

    fn pointToData(&self, pt: [f64; 2], _clamp: bool) -> Vec<f64> {
        let mut dx = pt[0] - self.cx();
        let mut dy = pt[1] - self.cy();
        let radius = (dx * dx + dy * dy).sqrt();
        dx /= radius;
        dy /= radius;

        let radian = (-dy).atan2(dx);

        // Find the closest angle
        // FIXME index can calculated directly
        let mut minRadianDiff = f64::INFINITY;
        let mut closestAxis = None;
        let mut closestAxisIdx = -1.0;
        for (i, indicatorAxis) in self._indicatorAxes.iter().enumerate() {
            let diff = (radian - indicatorAxis.inner::<IndicatorAxis>().angle.get()).abs();
            if diff < minRadianDiff {
                closestAxis = Some(indicatorAxis);
                closestAxisIdx = i as f64;
                minRadianDiff = diff;
            }
        }

        vec![closestAxisIdx, closestAxis.map_or(f64::NAN, |closestAxis| closestAxis.coordToData(radius, false))]
    }

    fn containPoint(&self, _point: [f64; 2]) -> bool {
        platform::log("Not implemented.");
        false
    }
}

impl CoordinateSystemMaster for Radar {
    fn dimensions(&self) -> Vec<Str> {
        self.dimensions.clone()
    }

    fn update(&self, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        let Some(radarModel) = self._model.upgrade() else { return };

        let splitNumber =
            ensureValidSplitNumber(optionalNumber(&radarModel.get("splitNumber")), RADAR_DEFAULT_SPLIT_NUMBER);
        let dummyScale = IntervalScale::default();
        dummyScale.setExtent(0.0, splitNumber);
        dummyScale.setConfig(IntervalScaleConfig { interval: 1.0, ..Default::default() });
        let dummyScale: Scale = dummyScale.into();
        // Force all the axis fixing the maxSplitNumber.
        for indicatorAxis in &self._indicatorAxes {
            scaleRawExtentInfoCreate(indicatorAxis, AxisExtentInfoBuildFrom::CoordSysUpdate);
            scaleCalcAlign(indicatorAxis, &dummyScale);
        }
    }

    fn convertToPixel(&self, _: &GlobalModel, _finder: &ParsedModelFinder, _value: &Value, _opt: &Value) -> Option<Value> {
        platform::log("Not implemented.");
        None
    }

    fn convertFromPixel(&self, _: &GlobalModel, _finder: &ParsedModelFinder, _pixel: &Value, _opt: &Value) -> Option<Value> {
        platform::log("Not implemented.");
        None
    }

    fn containPoint(&self, point: [f64; 2]) -> bool {
        CoordinateSystem::containPoint(self, point)
    }
}

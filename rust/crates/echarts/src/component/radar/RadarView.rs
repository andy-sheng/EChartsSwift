// Ported from echarts/src/component/radar/RadarView.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::graphic::shape::{CircleShape, PolygonShape, PolylineShape, RingShape};
use zrender::graphic::Path;
use zrender::El;

use crate::component::axis::{AxisBuilder, AxisBuilderAxisPartMap, AxisBuilderBuildExtraParams, AxisBuilderCfg};
use crate::coord::radar::{radarOf, IndicatorAxis};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::graphic::mergePath;
use crate::view::{View, ViewHooks};

pub struct RadarView;

impl ViewHooks for RadarView {
    fn render(&self, this: &Rc<View>, radarModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, api: &Api, _: &Value) {
        let group = &this.group;
        group.removeAll();

        self._buildAxes(group, radarModel, api);
        self._buildSplitLineAndArea(group, radarModel);
    }
}

impl RadarView {
    fn _buildAxes(&self, group: &El, radarModel: &ComponentModel, api: &Api) {
        let Some(radar) = radarOf(radarModel) else { return };
        for indicatorAxis in radar.getIndicatorAxes() {
            let indicator = indicatorAxis.inner::<IndicatorAxis>();
            let axisModel = indicatorAxis.model();
            let axisName =
                if axisModel.get("showName").truthy() { indicator.name.borrow().clone() } else { "".into() }; // hide name
            let axisBuilder = AxisBuilder::new(
                &axisModel,
                api,
                AxisBuilderCfg {
                    axisName,
                    position: [radar.cx(), radar.cy()],
                    rotation: indicator.angle.get(),
                    labelDirection: Some(-1.0),
                    tickDirection: Some(-1.0),
                    nameDirection: Some(1.0),
                    ..Default::default()
                },
                None,
            );
            axisBuilder.build(AxisBuilderAxisPartMap::ALL, AxisBuilderBuildExtraParams::default());
            group.add(&axisBuilder.group);
        }
    }

    fn _buildSplitLineAndArea(&self, group: &El, radarModel: &ComponentModel) {
        let Some(radar) = radarOf(radarModel) else { return };
        let indicatorAxes = radar.getIndicatorAxes();
        if indicatorAxes.is_empty() {
            return;
        }
        let shape = radarModel.get("shape");
        let splitLineModel = radarModel.getModel("splitLine");
        let splitAreaModel = radarModel.getModel("splitArea");
        let lineStyleModel = splitLineModel.getModel("lineStyle");
        let areaStyleModel = splitAreaModel.getModel("areaStyle");

        let showSplitLine = splitLineModel.get("show").truthy();
        let showSplitArea = splitAreaModel.get("show").truthy();
        let splitLineColors = lineStyleModel.get("color");
        let splitAreaColors = areaStyleModel.get("color");

        let toArray = |colors: Value| colors.as_array().map(<[Value]>::to_vec).unwrap_or_else(|| vec![colors]);
        let splitLineColorsArr = toArray(splitLineColors);
        let splitAreaColorsArr = toArray(splitAreaColors);

        // By the index of their color
        let mut splitLines: Vec<Vec<El>> = vec![Vec::new(); splitLineColorsArr.len()];
        let mut splitAreas: Vec<Vec<El>> = vec![Vec::new(); splitAreaColorsArr.len()];

        fn pushByColorIndex(areaOrLine: &mut [Vec<El>], idx: i32, el: El) {
            // Upstream pushes the one at `-1`, the area inside of the first tick, to the member `-1` of an array, whose
            // elements it does not visit. (`-1 % 1` is 0.)
            let colorIndex = usize::try_from(idx.checked_rem(areaOrLine.len() as i32).unwrap_or(-1));
            if let Ok(colorIndex) = colorIndex {
                areaOrLine[colorIndex].push(el);
            }
        }

        if shape.is("circle") {
            let ticksRadius = indicatorAxes[0].getTicksCoords(None);
            let cx = radar.cx();
            let cy = radar.cy();
            for i in 0..ticksRadius.len() {
                if showSplitLine {
                    let circle = Path::new(CircleShape { cx, cy, r: ticksRadius[i].coord });
                    pushByColorIndex(&mut splitLines, i as i32, circle);
                }
                if showSplitArea && i + 1 < ticksRadius.len() {
                    let ring = Path::new(RingShape { cx, cy, r0: ticksRadius[i].coord, r: ticksRadius[i + 1].coord });
                    pushByColorIndex(&mut splitAreas, i as i32, ring);
                }
            }
        }
        // Polyyon
        else {
            let mut realSplitNumber = usize::MAX;
            let axesTicksPoints: Vec<Vec<[f64; 2]>> = indicatorAxes
                .iter()
                .enumerate()
                .map(|(idx, indicatorAxis)| {
                    let ticksCoords = indicatorAxis.getTicksCoords(None);
                    realSplitNumber = realSplitNumber.min(ticksCoords.len());
                    ticksCoords.iter().map(|tickCoord| radar.coordToPoint(tickCoord.coord, idx)).collect()
                })
                .collect();

            let mut prevPoints: Vec<[f64; 2]> = Vec::new();
            for i in 0..realSplitNumber {
                let mut points: Vec<[f64; 2]> = axesTicksPoints.iter().map(|axisTicksPoints| axisTicksPoints[i]).collect();
                // Close
                points.push(points[0]);

                if showSplitLine {
                    let polyline =
                        Path::new(PolylineShape { points: Some(Rc::new(points.clone())), ..Default::default() });
                    pushByColorIndex(&mut splitLines, i as i32, polyline);
                }
                if showSplitArea {
                    let ring = [&*points, &*prevPoints].concat();
                    let polygon = Path::new(PolygonShape { points: Some(Rc::new(ring)), ..Default::default() });
                    pushByColorIndex(&mut splitAreas, i as i32 - 1, polygon);
                }
                points.reverse();
                prevPoints = points;
            }
        }

        let lineStyle = lineStyleModel.getLineStyle(&[]);
        let areaStyle = areaStyleModel.getAreaStyle(&[], None);
        // Add splitArea before splitLine
        for (splitAreas, color) in splitAreas.iter().zip(&splitAreaColorsArr).filter(|(els, _)| !els.is_empty()) {
            let path = mergePath(splitAreas);
            let mut style = obj! {
                stroke: "none",
                fill: color.clone()
            };
            style.defaults(&areaStyle);
            path.setStyle(&style);
            path.silent.set(true);
            group.add(&path);
        }

        for (splitLines, color) in splitLines.iter().zip(&splitLineColorsArr).filter(|(els, _)| !els.is_empty()) {
            let path = mergePath(splitLines);
            let mut style = obj! {
                fill: "none",
                stroke: color.clone()
            };
            style.defaults(&lineStyle);
            path.setStyle(&style);
            path.silent.set(true);
            group.add(&path);
        }
    }
}

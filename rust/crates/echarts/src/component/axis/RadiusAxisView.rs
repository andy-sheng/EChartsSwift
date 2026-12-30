// Ported from echarts/src/component/axis/RadiusAxisView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::core::jsMath::max as mathMax;
use zrender::graphic::shape::{ArcShape, CircleShape, SectorShape};
use zrender::graphic::{Group, Path};
use zrender::El;

use super::angle_axis_view::{addMergedPath, byColor, colorList};
use super::{AxisBuilder, AxisBuilderAxisPartMap, AxisBuilderBuildExtraParams, AxisBuilderCfg, AxisView};
use crate::coord::polar::{polarOf, Polar};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::graphic::groupTransition;
use crate::view::{View, ViewHooks};

pub struct RadiusAxisView {
    /// The embedded base class, see `AxisView`
    axisView: AxisView,

    _axisGroup: RefCell<Option<El>>,
}

impl Default for RadiusAxisView {
    fn default() -> Self {
        // upstream: `axisPointerClass = 'PolarAxisPointer'`
        RadiusAxisView { axisView: AxisView::new("PolarAxisPointer"), _axisGroup: RefCell::default() }
    }
}

impl ViewHooks for RadiusAxisView {
    fn render(
        &self, this: &Rc<View>, radiusAxisModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, api: &Api, _: &Value,
    ) {
        this.group.removeAll();
        if !radiusAxisModel.get("show").truthy() {
            return;
        }

        let newAxisGroup = Group::new();
        let oldAxisGroup = self._axisGroup.replace(Some(newAxisGroup.clone()));
        this.group.add(&newAxisGroup);

        let Some(radiusAxis) = radiusAxisModel.axis() else { return };
        let Some(polar) = polarOf(radiusAxisModel) else { return };
        let angleAxis = polar.getAngleAxis();
        let ticksCoords: Vec<f64> = radiusAxis.getTicksCoords(None).iter().map(|tick| tick.coord).collect();
        let axisAngle = angleAxis.getExtent()[0];

        let layout = layoutAxis(&polar, radiusAxisModel, axisAngle);
        let axisBuilder = AxisBuilder::new(radiusAxisModel, api, layout, None);
        axisBuilder.build(AxisBuilderAxisPartMap::ALL, AxisBuilderBuildExtraParams::default());
        newAxisGroup.add(&axisBuilder.group);

        groupTransition(oldAxisGroup.as_ref(), Some(&newAxisGroup), &**radiusAxisModel);

        // upstream: `selfBuilderAttrs`
        let isShown = |name: &str| radiusAxisModel.get([name, "show"]).truthy() && !radiusAxis.scale.isBlank();
        if isShown("splitLine") {
            splitLine(&this.group, radiusAxisModel, &polar, &ticksCoords);
        }
        if isShown("splitArea") {
            splitArea(&this.group, radiusAxisModel, &polar, &ticksCoords);
        }
        if isShown("minorSplitLine") {
            minorSplitLine(&this.group, radiusAxisModel, &polar);
        }
    }

    /// The methods that actions can call: `updateAxisPointer` renders the axis pointer of this axis.
    ///
    /// upstream: `render` does not call that of `AxisView`, so only the action renders it.
    fn callMethod(
        &self, _: &Rc<View>, method: &str, axisModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, api: &Api, _: &Value,
    ) {
        if method == "updateAxisPointer" {
            self.axisView.updateAxisPointer(axisModel, api);
        }
    }

    fn remove(&self, _: &Rc<View>, _: &Rc<GlobalModel>, api: &Api) {
        self.axisView.remove(api);
    }

    fn dispose(&self, _: &Rc<View>, _: &Rc<GlobalModel>, api: &Api) {
        self.axisView.dispose(api);
    }
}

fn splitLine(group: &El, radiusAxisModel: &ComponentModel, polar: &Polar, ticksCoords: &[f64]) {
    let splitLineModel = radiusAxisModel.getModel("splitLine");
    let lineStyleModel = splitLineModel.getModel("lineStyle");
    let lineColors = colorList(lineStyleModel.get("color"));

    let angleAxis = polar.getAngleAxis();
    const RADIAN: f64 = PI / 180.0;
    let angleExtent = angleAxis.getExtent();
    let isCircle = (angleExtent[1] - angleExtent[0]).abs() == 360.0;
    let (cx, cy) = (polar.cx.get(), polar.cy.get());

    let createLine = |tickCoord: &f64| {
        // ensure circle radius >= 0
        let r = mathMax(*tickCoord, 0.0);
        if isCircle {
            Path::new(CircleShape { cx, cy, r })
        } else {
            Path::new(ArcShape {
                cx,
                cy,
                r,
                startAngle: -angleExtent[0] * RADIAN,
                endAngle: -angleExtent[1] * RADIAN,
                clockwise: angleAxis.inverse.get(),
            })
        }
    };

    // Simple optimization
    // Batching the lines if color are the same
    for (i, splitLines) in byColor(ticksCoords.iter().map(createLine).collect(), lineColors.len()).iter().enumerate() {
        let mut style = obj! { stroke: lineColors[i].clone(), fill: Value::Null };
        style.defaults(&lineStyleModel.getLineStyle(&[]));
        addMergedPath(group, splitLines, style, true);
    }
}

fn minorSplitLine(group: &El, radiusAxisModel: &ComponentModel, polar: &Polar) {
    let minorTicksCoords = polar.getRadiusAxis().getMinorTicksCoords();
    if minorTicksCoords.is_empty() {
        return;
    }

    let minorSplitLineModel = radiusAxisModel.getModel("minorSplitLine");
    let lineStyleModel = minorSplitLineModel.getModel("lineStyle");

    let createLine = |r: f64| Path::new(CircleShape { cx: polar.cx.get(), cy: polar.cy.get(), r });
    let lines: Vec<El> = minorTicksCoords.iter().flatten().map(|tick| createLine(tick.coord)).collect();

    let mut style = obj! { fill: Value::Null };
    style.defaults(&lineStyleModel.getLineStyle(&[]));
    addMergedPath(group, &lines, style, true);
}

fn splitArea(group: &El, radiusAxisModel: &ComponentModel, polar: &Polar, ticksCoords: &[f64]) {
    if ticksCoords.is_empty() {
        return;
    }

    let splitAreaModel = radiusAxisModel.getModel("splitArea");
    let areaStyleModel = splitAreaModel.getModel("areaStyle");
    let areaColors = colorList(areaStyleModel.get("color"));

    let createSector = |tickCoords: &[f64]| {
        Path::new(SectorShape {
            cx: polar.cx.get(),
            cy: polar.cy.get(),
            r0: tickCoords[0],
            r: tickCoords[1],
            startAngle: 0.0,
            endAngle: PI * 2.0,
            ..SectorShape::default()
        })
    };

    // Simple optimization
    // Batching the lines if color are the same
    let sectors = ticksCoords.windows(2).map(createSector).collect();
    for (i, splitAreas) in byColor(sectors, areaColors.len()).iter().enumerate() {
        let mut style = obj! { fill: areaColors[i].clone() };
        style.defaults(&areaStyleModel.getAreaStyle(&[], None));
        addMergedPath(group, splitAreas, style, true);
    }
}

/// @inner
fn layoutAxis(polar: &Polar, radiusAxisModel: &ComponentModel, axisAngle: f64) -> AxisBuilderCfg {
    AxisBuilderCfg {
        position: [polar.cx.get(), polar.cy.get()],
        rotation: axisAngle / 180.0 * PI,
        labelDirection: Some(-1.0),
        tickDirection: Some(-1.0),
        nameDirection: Some(1.0),
        labelRotate: radiusAxisModel.getModel("axisLabel").get("rotate"),
        // (upstream: `z2: 1`, "Over splitLine and splitArea", which nothing reads)
        ..AxisBuilderCfg::default()
    }
}

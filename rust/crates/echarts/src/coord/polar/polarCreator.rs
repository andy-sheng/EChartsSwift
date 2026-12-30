// Ported from echarts/src/coord/polar/polarCreator.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::num_to_string;
use jsvalue::Value;
use zrender::core::jsMath::min as mathMin;

use super::{findAxisModel, polarOf, Polar, COMPONENT_TYPE_POLAR, COORD_SYS_TYPE_POLAR};
use crate::coord::axisHelper::{createScaleByModel, determineAxisType, isAxisOnBand};
use crate::coord::axisNiceTicks::scaleCalcNice;
use crate::coord::axisStatistics::associateSeriesWithAxis;
use crate::coord::scaleRawExtentInfo::{scaleRawExtentInfoCreate, AxisExtentInfoBuildFrom};
use crate::coord::{Axis, AxisPosition, CoordinateSystem, CoordinateSystemMaster};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::layout::getRefContainer;
use crate::util::model::SINGLE_REFERRING;
use crate::util::number::parsePercent;

/// Resize method bound to the polar
fn resizePolar(polar: &Polar, polarModel: &ComponentModel, api: &Api) {
    let center = polarModel.get("center");

    let refContainer = getRefContainer(polarModel, api);

    polar.cx.set(parsePercent(center.at(0), refContainer.width, 0.0) + refContainer.x);
    polar.cy.set(parsePercent(center.at(1), refContainer.height, 0.0) + refContainer.y);

    let radiusAxis = polar.getRadiusAxis();
    let size = mathMin(refContainer.width, refContainer.height) / 2.0;

    let radius = polarModel.get("radius");
    let [r0, r]: [Value; 2] = if radius.is_nullish() {
        [0.0.into(), "100%".into()]
    } else if !radius.is_array() {
        // r0 = 0
        [0.0.into(), radius]
    } else {
        [radius.at(0).clone(), radius.at(1).clone()]
    };
    let parsedRadius = [parsePercent(&r0, size, 0.0), parsePercent(&r, size, 0.0)];

    if radiusAxis.inverse.get() {
        radiusAxis.setExtent(parsedRadius[1], parsedRadius[0]);
    } else {
        radiusAxis.setExtent(parsedRadius[0], parsedRadius[1]);
    }
}

/// Update polar
pub(super) fn updatePolarScale(polar: &Polar) {
    let angleAxis = polar.getAngleAxis();
    let radiusAxis = polar.getRadiusAxis();

    scaleRawExtentInfoCreate(angleAxis, AxisExtentInfoBuildFrom::CoordSysUpdate);
    scaleRawExtentInfoCreate(radiusAxis, AxisExtentInfoBuildFrom::CoordSysUpdate);

    scaleCalcNice(angleAxis);
    scaleCalcNice(radiusAxis);

    // Fix extent of category angle axis
    if let Some(scale) = angleAxis.scale.ordinal().filter(|_| !angleAxis.onBand.get()) {
        let mut extent = angleAxis.getExtent();
        let diff = 360.0 / scale.count();
        if angleAxis.inverse.get() {
            extent[1] += diff;
        } else {
            extent[1] -= diff;
        }
        angleAxis.setExtent(extent[0], extent[1]);
    }
}

/// Set common axis properties
///
/// upstream: `setAxis`, for an axis that `Polar` has created
fn createAxis(dim: &'static str, axisModel: &Rc<ComponentModel>) -> Rc<Axis> {
    let type_ = determineAxisType(axisModel);
    let scale = createScaleByModel(axisModel, type_, false);
    let axis = Rc::new(Axis::new2D(dim, scale, [0.0, 0.0], type_, AxisPosition::Bottom));
    axis.onBand.set(isAxisOnBand(&axis.scale, axisModel));
    axis.inverse.set(axisModel.get("inverse").truthy());

    if dim == "angle" {
        // (The values themselves, so `clockwise: 0` is not the same as `inverse: false`.)
        axis.inverse.set(axisModel.get("inverse") != axisModel.get("clockwise"));
        let startAngle = axisModel.get("startAngle").to_number();
        let endAngle =
            axisModel.get("endAngle").or(startAngle + if axis.inverse.get() { -360.0 } else { 360.0 }).to_number();
        axis.setExtent(startAngle, endAngle);
    }

    // Inject axis instance
    axisModel.setAxis(&axis);
    axis.setModel(axisModel);
    axis
}

pub fn createPolar(ecModel: &Rc<GlobalModel>, api: &Api) -> Vec<Rc<dyn CoordinateSystemMaster>> {
    let mut polarList: Vec<Rc<dyn CoordinateSystemMaster>> = Vec::new();
    ecModel.eachComponent(COMPONENT_TYPE_POLAR, |polarModel, idx| {
        let radiusAxisModel = findAxisModel(polarModel, "radiusAxis");
        let angleAxisModel = findAxisModel(polarModel, "angleAxis");
        // (Upstream throws an error if one is missing.)
        let (Some(radiusAxisModel), Some(angleAxisModel)) = (radiusAxisModel, angleAxisModel) else {
            polarModel.series.coordinateSystem.replace(None);
            return;
        };

        let radiusAxis = createAxis("radius", &radiusAxisModel);
        let angleAxis = createAxis("angle", &angleAxisModel);
        let polar = Rc::new(Polar::new(num_to_string(idx as f64).into(), radiusAxis, angleAxis, polarModel));

        resizePolar(&polar, polarModel, api);

        polarList.push(polar.clone());

        polarModel.series.coordinateSystem.replace(Some(polar));
    });
    // Inject coordinateSystem to series
    ecModel.eachSeries(|seriesModel, _| {
        if seriesModel.get("coordinateSystem").is(COORD_SYS_TYPE_POLAR) {
            let polarModels = seriesModel.getReferringComponents(COMPONENT_TYPE_POLAR, SINGLE_REFERRING).models;
            // (Upstream throws an error if there is no such component.)
            let polar = polarModels.first().and_then(|polarModel| polarOf(polarModel));
            let coordSys = polar.clone().map(|polar| polar as Rc<dyn CoordinateSystem>);
            seriesModel.series.coordinateSystem.replace(coordSys);
            if let Some(polar) = polar {
                associateSeriesWithAxis(polar.getRadiusAxis(), seriesModel, COORD_SYS_TYPE_POLAR);
                associateSeriesWithAxis(polar.getAngleAxis(), seriesModel, COORD_SYS_TYPE_POLAR);
            }
        }
    });

    polarList
}

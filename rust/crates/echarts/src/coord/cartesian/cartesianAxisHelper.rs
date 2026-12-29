// Ported from echarts/src/coord/cartesian/cartesianAxisHelper.ts — keep in sync with upstream

use std::f64::consts::PI;
use std::rc::Rc;

use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::core::{platform, BoundingRect};

use super::{Cartesian2D, COORD_SYS_TYPE_CARTESIAN_2D};
use crate::component::axis::{AxisBuilder, AxisBuilderCfg, AxisBuilderSharedContext};
use crate::coord::{Axis, AxisPosition, CoordinateSystem};
use crate::core::Api;
use crate::model::{ComponentModel, SeriesModel};
use crate::scale::helper::isIntervalOrLogScale;
use crate::util::model::SINGLE_REFERRING;

/// \[__CAUTION__]
///  MUST guarantee: if only the input `rect` and `axis.extent` changed,
///  only `layout.position` changes.
///  This character is replied on `grid.contain` calculation in `AxisBuilder`.
///  @see updateCartesianAxisViewCommonPartBuilder
///
/// Can only be called after coordinate system creation stage.
/// (Can be called before coordinate system update stage).
///
/// (Upstream's result also has `z2: 1`, which nothing uses.)
pub fn layout(rect: &BoundingRect, axisModel: &ComponentModel, labelInside: Option<bool>) -> AxisBuilderCfg {
    let Some(axis) = axisModel.axis() else { return AxisBuilderCfg::default() };
    let mut layout = AxisBuilderCfg::default();
    let otherAxisOnZeroOf = axis.getAxesOnZeroOf();

    let rawAxisPosition = axis.position;
    let isX = axis.dim == "x";

    let rectBound = [rect.x, rect.x + rect.width, rect.y, rect.y + rect.height];
    let idx = |position: AxisPosition| match position {
        AxisPosition::Left | AxisPosition::Top => 0,
        AxisPosition::Right | AxisPosition::Bottom => 1,
    };
    let axisOffset = axisModel.get("offset").or_falsy(0.0).to_number();

    let posBound = if isX {
        [rectBound[2] - axisOffset, rectBound[3] + axisOffset]
    } else {
        [rectBound[0] - axisOffset, rectBound[1] + axisOffset]
    };

    let rawPos = posBound[idx(rawAxisPosition)];
    let onZeroPos = otherAxisOnZeroOf.map(|otherAxisOnZeroOf| {
        let onZeroCoord = otherAxisOnZeroOf.toGlobalCoord(otherAxisOnZeroOf.dataToCoord(0.0, false));
        mathMax(mathMin(onZeroCoord, posBound[1]), posBound[0])
    });

    // Axis position
    let pos = onZeroPos.unwrap_or(rawPos);
    layout.position = if isX { [rectBound[0], pos] } else { [pos, rectBound[3]] };

    // Axis rotation
    layout.rotation = if isX { 0.0 } else { PI / 2.0 };

    // Tick and label direction, x y is axisDim
    let dir = match rawAxisPosition {
        AxisPosition::Top | AxisPosition::Left => -1.0,
        AxisPosition::Bottom | AxisPosition::Right => 1.0,
    };

    layout.nameDirection = Some(dir);
    layout.labelOffset = Some(onZeroPos.map_or(0.0, |onZeroPos| rawPos - onZeroPos));

    layout.tickDirection = Some(if axisModel.get(["axisTick", "inside"]).truthy() { -dir } else { dir });
    let labelInside = labelInside.unwrap_or_else(|| axisModel.get(["axisLabel", "inside"]).truthy());
    layout.labelDirection = Some(if labelInside { -dir } else { dir });

    // Special label rotation
    let labelRotate = axisModel.get(["axisLabel", "rotate"]);
    layout.labelRotate = if onZeroPos.is_none() && rawAxisPosition == AxisPosition::Top {
        (-labelRotate.to_number()).into()
    } else {
        labelRotate
    };

    layout
}

pub fn isCartesian2DDeclaredSeries(seriesModel: &SeriesModel) -> bool {
    seriesModel.get("coordinateSystem").is(COORD_SYS_TYPE_CARTESIAN_2D)
}

/// Note: If pie (or other similar series) use cartesian2d, here
///  option `seriesModel.get('coordinateSystem') === 'cartesian2d'`
///  and `seriesModel.coordinateSystem !== cartesian2dCoordSysInstance`
///  and `seriesModel.boxCoordinateSystem === cartesian2dCoordSysInstance`,
///  the logic below is probably wrong, therefore skip it temporarily.
pub fn isCartesian2DInjectedAsDataCoordSys(seriesModel: &SeriesModel) -> bool {
    seriesModel.coordinateSystem().is_some_and(|coordSys| coordSys.type_() == COORD_SYS_TYPE_CARTESIAN_2D)
}

/// @return the models of the x axis and the y axis. `None` if one is missing.
pub fn findAxisModels(seriesModel: &SeriesModel) -> Option<[Rc<ComponentModel>; 2]> {
    let find = |axisType: &str| {
        let axisModel = seriesModel.getReferringComponents(axisType, SINGLE_REFERRING).models.into_iter().next();
        if axisModel.is_none() {
            let index = seriesModel.get([&*format!("{axisType}Index")]);
            let id = seriesModel.get([&*format!("{axisType}Id")]);
            platform::log(&format!("{axisType} \"{}\" not found", index.or(id).or(0.0).to_js_string()));
        }
        axisModel
    };
    Some([find("xAxis")?, find("yAxis")?])
}

pub(super) fn createCartesianAxisViewCommonPartBuilder(
    gridRect: &BoundingRect,
    cartesians: &[Rc<Cartesian2D>],
    axisModel: &Rc<ComponentModel>,
    api: &Api,
    ctx: Option<&Rc<AxisBuilderSharedContext>>,
    defaultNameMoveOverlap: Option<bool>,
) -> AxisBuilder {
    let mut layoutResult = layout(gridRect, axisModel, None);

    let mut axisLineAutoShow = false;
    let mut axisTickAutoShow = false;
    // Not show axisTick or axisLine if other axis is category / time
    if let Some(axis) = axisModel.axis() {
        for cartesian in cartesians {
            if cartesian.getOtherAxis(&axis).is_some_and(|otherAxis| isIntervalOrLogScale(&otherAxis.scale)) {
                // Still show axis tick or axisLine if other axis is value / log
                axisLineAutoShow = true;
                axisTickAutoShow = !(axis.type_ == "category" && axis.onBand.get());
            }
        }
    }
    layoutResult.axisLineAutoShow = Some(axisLineAutoShow);
    layoutResult.axisTickAutoShow = Some(axisTickAutoShow);
    layoutResult.defaultNameMoveOverlap = defaultNameMoveOverlap;

    AxisBuilder::new(axisModel, api, layoutResult, ctx)
}

pub(super) fn updateCartesianAxisViewCommonPartBuilder(
    axisBuilder: &AxisBuilder,
    gridRect: &BoundingRect,
    axisModel: &ComponentModel,
) {
    let newRaw = layout(gridRect, axisModel, None);

    axisBuilder.updateCfg(newRaw.position, newRaw.labelOffset);
}

pub fn getCartesianAxisHashKey(axis: &Axis) -> String {
    format!("{}_{}", axis.dim, axis.index.get())
}

// Ported from echarts/src/component/axis/axisSplitHelper.ts — keep in sync with upstream

use std::cell::RefCell;

use jsvalue::{num_to_string, obj, Value};
use zrender::core::BoundingRect;
use zrender::graphic::shape::RectShape;
use zrender::graphic::Path;
use zrender::El;

use crate::model::ComponentModel;
use crate::scale::break_::ParamPruneByBreak;
use crate::scale::{BreakTicks, ScaleGetTicksOpt};
use crate::view::View;

/// upstream: `inner(axisView)`. The index of the color of each tick value.
#[derive(Default)]
struct SplitAreaColors(RefCell<Option<Vec<(f64, usize)>>>);

pub fn rectCoordAxisBuildSplitArea(
    axisView: &View,
    axisGroup: &El,
    axisModel: &ComponentModel,
    gridRect: BoundingRect,
) {
    let Some(axis) = axisModel.axis().filter(|axis| !axis.scale.isBlank()) else { return };

    let splitAreaModel = axisModel.getModel("splitArea");
    let areaStyleModel = splitAreaModel.getModel("areaStyle");
    let areaColors = areaStyleModel.get("color");

    let ticksCoords = axis.getTicksCoordsWithBreaks(
        Some(&splitAreaModel),
        ScaleGetTicksOpt {
            breakTicks: BreakTicks::None,
            pruneByBreak: ParamPruneByBreak::PreserveExtentBound,
            ..Default::default()
        },
    );

    let Some(firstTick) = ticksCoords.first() else { return };

    // For Making appropriate splitArea animation, the color and anid
    // should be corresponding to previous one if possible.
    let areaColors: Vec<Value> = areaColors.as_array().map_or_else(|| vec![areaColors.clone()], <[Value]>::to_vec);
    let areaColorsLen = areaColors.len();
    let inner = axisView.inner::<SplitAreaColors>();
    let mut newSplitAreaColors = Vec::new();
    let mut colorIndex = 0;
    if let Some(lastSplitAreaColors) = &*inner.0.borrow() {
        for (i, tick) in ticksCoords.iter().enumerate() {
            if let Some((_, cIndex)) = lastSplitAreaColors.iter().find(|(tickValue, _)| *tickValue == tick.tickValue) {
                colorIndex = (cIndex + areaColorsLen.saturating_sub(1) * i) % areaColorsLen.max(1);
                break;
            }
        }
    }

    let mut prev = axis.toGlobalCoord(firstTick.coord);

    let areaStyle = areaStyleModel.getAreaStyle(&[], None);

    for ticks in ticksCoords.windows(2) {
        let tickCoord = axis.toGlobalCoord(ticks[1].coord);

        let rect = if axis.isHorizontal() {
            [prev, gridRect.y, tickCoord - prev, gridRect.height]
        } else {
            [gridRect.x, prev, gridRect.width, tickCoord - prev]
        };
        prev = tickCoord;

        let tickValue = ticks[0].tickValue;
        newSplitAreaColors.push((tickValue, colorIndex));
        let [x, y, width, height] = rect;
        let area = Path::new(RectShape { x, y, width, height, ..Default::default() });
        area.anid.replace(Some(format!("area_{}", num_to_string(tickValue)).into()));
        let mut style = obj! { fill: areaColors.get(colorIndex).cloned().unwrap_or_default() };
        style.defaults(&areaStyle);
        area.setStyle(&style);
        if let Some(path) = area.asPath() {
            path.autoBatch.set(true);
        }
        area.silent.set(true);
        axisGroup.add(&area);

        colorIndex = (colorIndex + 1) % areaColorsLen.max(1);
    }

    inner.0.replace(Some(newSplitAreaColors));
}

pub fn rectCoordAxisHandleRemove(axisView: &View) {
    axisView.inner::<SplitAreaColors>().0.replace(None);
}

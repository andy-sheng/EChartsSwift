// Ported from echarts/src/coord/single/singleAxisHelper.ts — keep in sync with upstream

use std::f64::consts::PI;

use super::singleOf;
use crate::component::axis::AxisBuilderCfg;
use crate::coord::AxisPosition;
use crate::model::ComponentModel;
use crate::util::layout::LayoutOrient;

/// (Upstream's result also has `z2: 1`, which nothing uses.)
pub fn layout(axisModel: &ComponentModel, labelInside: Option<bool>) -> AxisBuilderCfg {
    let mut layout = AxisBuilderCfg::default();
    let Some(single) = singleOf(axisModel) else { return layout };
    let axis = single.getAxis();

    let axisPosition = axis.position;
    let orient = axis.orient.get();

    let rect = single.getRect();
    let rectBound = [rect.x, rect.x + rect.width, rect.y, rect.y + rect.height];

    // NaN: the position does not fit to the orient, where upstream gets `undefined`.
    layout.position = match orient {
        LayoutOrient::Horizontal => {
            let y = match axisPosition {
                AxisPosition::Top => rectBound[2],
                AxisPosition::Bottom => rectBound[3],
                _ => f64::NAN,
            };
            [rectBound[0], y]
        }
        LayoutOrient::Vertical => {
            let x = match axisPosition {
                AxisPosition::Left => rectBound[0],
                AxisPosition::Right => rectBound[1],
                _ => f64::NAN,
            };
            [x, rectBound[3]]
        }
    };

    layout.rotation = PI / 2.0 * orient.index() as f64;

    let direction = match axisPosition {
        AxisPosition::Top | AxisPosition::Left => -1.0,
        AxisPosition::Bottom | AxisPosition::Right => 1.0,
    };

    layout.nameDirection = Some(direction);
    layout.tickDirection = Some(if axisModel.get(["axisTick", "inside"]).truthy() { -direction } else { direction });

    let labelInside = labelInside.unwrap_or_else(|| axisModel.get(["axisLabel", "inside"]).truthy());
    layout.labelDirection = Some(if labelInside { -direction } else { direction });

    let labelRotate = axisModel.get(["axisLabel", "rotate"]);
    layout.labelRotate =
        if axisPosition == AxisPosition::Top { (-labelRotate.to_number()).into() } else { labelRotate };

    layout
}

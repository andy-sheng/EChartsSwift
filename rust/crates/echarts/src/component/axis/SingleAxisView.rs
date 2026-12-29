// Ported from echarts/src/component/axis/SingleAxisView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::graphic::helper::subPixelOptimize::subPixelOptimizeLine;
use zrender::graphic::shape::LineShape;
use zrender::graphic::{Group, Path};
use zrender::El;

use super::angle_axis_view::{addMergedPath, byColor, colorList};
use super::cartesian_axis_view::breakArea;
use super::axisSplitHelper::{rectCoordAxisBuildSplitArea, rectCoordAxisHandleRemove};
use super::{AxisBuilder, AxisBuilderAxisPartMap, AxisBuilderBuildExtraParams, AxisView};
use crate::coord::single::{singleAxisHelper, singleOf, Single};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::scale::break_::ParamPruneByBreak;
use crate::scale::{BreakTicks, ScaleGetTicksOpt};
use crate::util::graphic::groupTransition;
use crate::view::{View, ViewHooks};

pub struct SingleAxisView {
    /// The embedded base class, see `AxisView`
    axisView: AxisView,
    _axisGroup: RefCell<Option<El>>,
}

impl Default for SingleAxisView {
    fn default() -> Self {
        // upstream: `axisPointerClass = 'SingleAxisPointer'`
        SingleAxisView { axisView: AxisView::new("SingleAxisPointer"), _axisGroup: RefCell::default() }
    }
}

impl ViewHooks for SingleAxisView {
    fn render(
        &self, this: &Rc<View>, axisModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, api: &Api, _: &Value,
    ) {
        let group = &this.group;

        group.removeAll();

        let axisGroup = Group::new();
        let oldAxisGroup = self._axisGroup.replace(Some(axisGroup.clone()));

        let layout = singleAxisHelper::layout(axisModel, None);

        let axisBuilder = AxisBuilder::new(axisModel, api, layout, None);

        axisBuilder.build(AxisBuilderAxisPartMap::ALL, AxisBuilderBuildExtraParams::default());

        group.add(&axisGroup);
        group.add(&axisBuilder.group);

        if let Some(single) = singleOf(axisModel) {
            let shown = |name: &str| axisModel.get([name, "show"]).truthy();
            if shown("splitArea") {
                rectCoordAxisBuildSplitArea(this, &axisGroup, axisModel, single.getRect());
            }
            if shown("splitLine") {
                splitLine(group, axisModel, &single);
            }
            if shown("breakArea") {
                breakArea(this, &axisGroup, axisModel, single.getRect(), api);
            }
        }

        groupTransition(oldAxisGroup.as_ref(), Some(&axisGroup), &**axisModel);

        self.axisView.render(axisModel, api);
    }

    /// The methods that actions can call: `updateAxisPointer` renders the axis pointer of this axis.
    fn callMethod(
        &self, _: &Rc<View>, method: &str, axisModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, api: &Api, _: &Value,
    ) {
        if method == "updateAxisPointer" {
            self.axisView.updateAxisPointer(axisModel, api);
        }
    }

    // upstream: `SingleAxisView['remove']` overrides `AxisView['remove']` without calling it,
    // so the axis pointer is not removed here.
    fn remove(&self, this: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        rectCoordAxisHandleRemove(this);
    }

    fn dispose(&self, _: &Rc<View>, _: &Rc<GlobalModel>, api: &Api) {
        self.axisView.dispose(api);
    }
}

fn splitLine(group: &El, axisModel: &ComponentModel, single: &Single) {
    let axis = single.getAxis();

    if axis.scale.isBlank() {
        return;
    }

    let splitLineModel = axisModel.getModel("splitLine");
    let lineStyleModel = splitLineModel.getModel("lineStyle");
    let lineColors = colorList(lineStyleModel.get("color"));
    let lineWidth = lineStyleModel.get("width").to_number();

    let gridRect = single.getRect();
    let isHorizontal = axis.isHorizontal();

    let ticksCoords = axis.getTicksCoordsWithBreaks(
        Some(&splitLineModel),
        ScaleGetTicksOpt {
            breakTicks: BreakTicks::None,
            pruneByBreak: ParamPruneByBreak::PreserveExtentBound,
            ..Default::default()
        },
    );

    let lines = ticksCoords.iter().map(|tick| {
        let tickCoord = axis.toGlobalCoord(tick.coord);
        let line = if isHorizontal {
            [tickCoord, gridRect.y, tickCoord, gridRect.y + gridRect.height]
        } else {
            [gridRect.x, tickCoord, gridRect.x + gridRect.width, tickCoord]
        };
        let [x1, y1, x2, y2] = subPixelOptimizeLine(line, lineWidth);
        Path::new(LineShape { x1, y1, x2, y2, ..Default::default() })
    });

    let lineStyle = lineStyleModel.getLineStyle(&["color"]);
    for (i, splitLines) in byColor(lines.collect(), lineColors.len()).iter().enumerate() {
        let mut style = obj! { stroke: lineColors[i % lineColors.len()].clone() };
        style.defaults(&lineStyle);
        addMergedPath(group, splitLines, style, true);
    }
}

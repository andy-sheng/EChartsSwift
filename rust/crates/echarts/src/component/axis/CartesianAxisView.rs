// Ported from echarts/src/component/axis/CartesianAxisView.ts and AxisView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{num_to_string, obj, Value};
use zrender::core::BoundingRect;
use zrender::graphic::Group;
use zrender::El;

use super::axisBreakHelper::getAxisBreakHelper;
use super::axisSplitHelper::{rectCoordAxisBuildSplitArea, rectCoordAxisHandleRemove};
use super::{createLine, AxisView};
use crate::coord::axisHelper::shouldAxisShow;
use crate::coord::cartesian::gridOfAxisModel;
use crate::coord::Axis;
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::scale::break_::ParamPruneByBreak;
use crate::scale::helper::isOrdinalScale;
use crate::scale::{BreakTicks, ScaleGetTicksOpt};
use crate::util::graphic::groupTransition;
use crate::view::{View, ViewHooks};

/// The view of an x axis or a y axis
pub struct CartesianAxisView {
    /// The embedded base class, see `AxisView`
    axisView: AxisView,
    _axisGroup: RefCell<Option<El>>,
}

impl Default for CartesianAxisView {
    fn default() -> Self {
        CartesianAxisView {
            // upstream: `axisPointerClass = 'CartesianAxisPointer'`
            axisView: AxisView::new("CartesianAxisPointer"),
            _axisGroup: RefCell::default(),
        }
    }
}

impl ViewHooks for CartesianAxisView {
    fn render(
        &self,
        this: &Rc<View>,
        axisModel: &Rc<ComponentModel>,
        _ecModel: &Rc<GlobalModel>,
        api: &Api,
        payload: &Value,
    ) {
        this.group.removeAll();

        let axisGroup = Group::new();
        let oldAxisGroup = self._axisGroup.replace(Some(axisGroup.clone()));

        this.group.add(&axisGroup);

        if !shouldAxisShow(axisModel) {
            return;
        }

        let Some(axis) = axisModel.axis() else { return };
        if let Some(axisBuilder) = &*axis.axisBuilder.borrow() {
            axisGroup.add(&axisBuilder.group);
        }

        if let Some(gridRect) = gridOfAxisModel(axisModel).map(|grid| grid.getRect()) {
            let shown = |name: &str| axisModel.get([name, "show"]).truthy();
            if shown("splitArea") {
                rectCoordAxisBuildSplitArea(this, &axisGroup, axisModel, gridRect);
            }
            if shown("splitLine") {
                splitLine(&axisGroup, axisModel, &axis, gridRect);
            }
            if shown("minorSplitLine") {
                minorSplitLine(&axisGroup, axisModel, &axis, gridRect);
            }
            if shown("breakArea") {
                breakArea(this, &axisGroup, axisModel, gridRect, api);
            }
        }

        // THIS is a special case for bar racing chart.
        // Update the axis label from the natural initial layout to
        // sorted layout should has no animation.
        let isInitialSortFromBarRacing =
            payload.get("type").is("changeAxisOrder") && payload.get("isInitSort").truthy();

        if !isInitialSortFromBarRacing {
            groupTransition(oldAxisGroup.as_ref(), Some(&axisGroup), &**axisModel);
        }

        // upstream: `super.render(axisModel, ecModel, api, payload)`, the axis pointer part
        self.axisView.render(axisModel, api);
    }

    /// The methods that actions can call: `updateAxisPointer` renders the axis pointer of this axis.
    fn callMethod(
        &self,
        _this: &Rc<View>,
        method: &str,
        axisModel: &Rc<ComponentModel>,
        _ecModel: &Rc<GlobalModel>,
        api: &Api,
        _payload: &Value,
    ) {
        if method == "updateAxisPointer" {
            self.axisView.updateAxisPointer(axisModel, api);
        }
    }

    // upstream: `CartesianAxisView['remove']` overrides `AxisView['remove']` without calling it,
    // so the axis pointer is not removed here.
    fn remove(&self, this: &Rc<View>, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        rectCoordAxisHandleRemove(this);
    }

    fn dispose(&self, _this: &Rc<View>, _ecModel: &Rc<GlobalModel>, api: &Api) {
        self.axisView.dispose(api);
    }
}

/// The ends of a line across the grid
fn lineAcross(axis: &Axis, coord: f64, gridRect: BoundingRect) -> [[f64; 2]; 2] {
    let tickCoord = axis.toGlobalCoord(coord);
    if axis.isHorizontal() {
        [[tickCoord, gridRect.y], [tickCoord, gridRect.y + gridRect.height]]
    } else {
        [[gridRect.x, tickCoord], [gridRect.x + gridRect.width, tickCoord]]
    }
}

fn splitLine(axisGroup: &El, axisModel: &ComponentModel, axis: &Rc<Axis>, gridRect: BoundingRect) {
    if axis.scale.isBlank() {
        return;
    }

    let splitLineModel = axisModel.getModel("splitLine");
    let lineStyleModel = splitLineModel.getModel("lineStyle");
    let lineColors = lineStyleModel.get("color");
    let showMinLine = splitLineModel.get("showMinLine").as_bool() != Some(false);
    let showMaxLine = splitLineModel.get("showMaxLine").as_bool() != Some(false);

    let lineColors: Vec<Value> = lineColors.as_array().map_or_else(|| vec![lineColors.clone()], <[Value]>::to_vec);

    let mut lineCount = 0;

    let ticksCoords = axis.getTicksCoordsWithBreaks(
        Some(&splitLineModel),
        ScaleGetTicksOpt {
            breakTicks: BreakTicks::None,
            pruneByBreak: ParamPruneByBreak::PreserveExtentBound,
            ..Default::default()
        },
    );

    let lineStyle = lineStyleModel.getLineStyle(&[]);
    for (i, tick) in ticksCoords.iter().enumerate() {
        if (i == 0 && !showMinLine) || (i == ticksCoords.len() - 1 && !showMaxLine) {
            continue;
        }

        let [p1, p2] = lineAcross(axis, tick.coord, gridRect);

        let color = if lineColors.is_empty() { Value::Undefined } else { lineColors[lineCount % lineColors.len()].clone() };
        lineCount += 1;
        let mut style = obj! { stroke: color };
        style.defaults(&lineStyle);
        let line = createLine(p1, p2, style);
        line.anid.replace(Some(format!("line_{}", num_to_string(tick.tickValue)).into()));
        if let Some(path) = line.asPath() {
            path.autoBatch.set(true);
        }
        axisGroup.add(&line);
    }
}

/// upstream: `axisElementBuilders.breakArea`, for a cartesian axis and a single axis
pub(super) fn breakArea(
    axisView: &View, axisGroup: &El, axisModel: &ComponentModel, coordSysRect: BoundingRect, api: &Api,
) {
    let isOrdinal = axisModel.axis().is_some_and(|axis| isOrdinalScale(&axis.scale));
    if let Some(axisBreakHelper) = getAxisBreakHelper().filter(|_| !isOrdinal) {
        (axisBreakHelper.rectCoordBuildBreakAxis)(axisGroup, axisView, axisModel, coordSysRect, api);
    }
}

fn minorSplitLine(axisGroup: &El, axisModel: &ComponentModel, axis: &Rc<Axis>, gridRect: BoundingRect) {
    let minorSplitLineModel = axisModel.getModel("minorSplitLine");
    let lineStyleModel = minorSplitLineModel.getModel("lineStyle");

    let lineStyle = lineStyleModel.getLineStyle(&[]);

    for tick in axis.getMinorTicksCoords().iter().flatten() {
        let [p1, p2] = lineAcross(axis, tick.coord, gridRect);
        let line = createLine(p1, p2, lineStyle.clone());
        line.anid.replace(Some(format!("minor_line_{}", num_to_string(tick.tickValue)).into()));
        if let Some(path) = line.asPath() {
            path.autoBatch.set(true);
        }
        axisGroup.add(&line);
    }
}

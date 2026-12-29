// Ported from echarts/src/component/axis/axisAction.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Value};

use crate::core::{registerAction, ActionInfo, Api};
use crate::model::GlobalModel;
use crate::util::model::{parseFinder, ParseFinderOpt};

pub const AXIS_BREAK_EXPAND_ACTION_TYPE: &str = "expandAxisBreak";
pub const AXIS_BREAK_COLLAPSE_ACTION_TYPE: &str = "collapseAxisBreak";
pub const AXIS_BREAK_TOGGLE_ACTION_TYPE: &str = "toggleAxisBreak";

const AXIS_BREAK_CHANGED_EVENT_TYPE: &str = "axisbreakchanged";

/// @param payload `BaseAxisBreakPayload`: `{type, xAxisIndex, …, breaks: [{start, end}]}`
///
/// The event is an `AxisBreakChangedEvent`:
/// `{type, fromAction, fromActionPayload, breaks: [{xAxisIndex, start, end, isExpanded, old: {isExpanded}}]}`.
/// Only include specified breaks.
fn refineAxisBreakChangeEvent(
    actionResultBatch: &[Object], _payload: &Value, _: &Rc<GlobalModel>, _: &Api,
) -> Object {
    let breaks = actionResultBatch.iter().flat_map(|actionResult| actionResult.at("eventBreaks").as_array());
    obj! { breaks: breaks.flatten().cloned().collect::<Vec<Value>>() }
}

/// upstream: `registerAction`
pub fn registerAxisBreakActions() {
    for type_ in [AXIS_BREAK_EXPAND_ACTION_TYPE, AXIS_BREAK_COLLAPSE_ACTION_TYPE, AXIS_BREAK_TOGGLE_ACTION_TYPE] {
        registerAction(
            ActionInfo::new(type_, actionHandler)
                .event(AXIS_BREAK_CHANGED_EVENT_TYPE)
                .refineEvent(refineAxisBreakChangeEvent, false),
        );
    }
}

fn actionHandler(payload: &Value, ecModel: &Rc<GlobalModel>, _: &Api) -> Option<Object> {
    let mut eventBreaks: Vec<Value> = Vec::new();
    let finderResult = parseFinder(ecModel, payload, ParseFinderOpt::default());

    for (mainType, indexProp) in
        [("xAxis", "xAxisIndex"), ("yAxis", "yAxisIndex"), ("singleAxis", "singleAxisIndex")]
    {
        for axisModel in finderResult.models(mainType) {
            for item in axisModel.updateAxisBreaks(payload) {
                let mut eventBreak = Object::new();
                eventBreak.set(indexProp, axisModel.componentIndex);
                eventBreak.defaults(&item);
                eventBreaks.push(eventBreak.into());
            }
        }
    }

    Some(obj! { eventBreaks: eventBreaks })
}

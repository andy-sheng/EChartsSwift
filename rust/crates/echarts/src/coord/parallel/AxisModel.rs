// Ported from echarts/src/coord/parallel/AxisModel.ts — keep in sync with upstream
//! The methods that the model of a `parallelAxis` has in addition to those of `axisModelCreator`

use std::cell::RefCell;

use jsvalue::{Object, Value};

use crate::model::mixin::makeStyleMapper;
use crate::model::ComponentModel;

/// 'normal' means there is no "active intervals" existing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParallelActiveState {
    Normal,
    Active,
    Inactive,
}

/// upstream: the members of `ParallelAxisModel`
#[derive(Default)]
struct ParallelAxisModelProps {
    activeIntervals: RefCell<Vec<[Value; 2]>>,
}

pub fn getAreaSelectStyle(axisModel: &ComponentModel) -> Object {
    makeStyleMapper(
        &[
            ("fill", "color"),
            ("lineWidth", "borderWidth"),
            ("stroke", "borderColor"),
            ("width", "width"),
            ("opacity", "opacity"),
            // Option decal is in `DecalObject` but style.decal is in `PatternObject`.
            // So do not transfer decal directly.
        ],
        &axisModel.getModel("areaSelectStyle"),
        &[],
        None,
        false,
    )
}

pub fn getActiveIntervals(axisModel: &ComponentModel) -> Vec<[Value; 2]> {
    axisModel.inner::<ParallelAxisModelProps>().activeIntervals.borrow().clone()
}

/// The code of this feature is put on AxisModel but not ParallelAxis,
/// because axisModel can be alive after echarts updating but instance of
/// ParallelAxis having been disposed. this._activeInterval should be kept
/// when action dispatched (i.e. legend click).
///
/// @param intervals `interval.length === 0` means set all active.
pub fn setActiveIntervals(axisModel: &ComponentModel, intervals: &Value) {
    // Normalize
    let asc = |interval: &Value| {
        let [start, end] = [0, 1].map(|i| interval.at(i).clone());
        if end.to_number() < start.to_number() { [end, start] } else { [start, end] }
    };
    let activeIntervals = intervals.as_array().unwrap_or(&[]).iter().map(asc).collect();
    axisModel.inner::<ParallelAxisModelProps>().activeIntervals.replace(activeIntervals);
}

/// @param value When only attempting detect whether 'no activeIntervals set',
///        `value` is not needed to be input.
pub fn getActiveState(axisModel: &ComponentModel, value: &Value) -> ParallelActiveState {
    let props = axisModel.inner::<ParallelAxisModelProps>();
    let activeIntervals = props.activeIntervals.borrow();

    if activeIntervals.is_empty() {
        return ParallelActiveState::Normal;
    }

    let number = value.to_number();
    if value.is_nullish() || number.is_nan() {
        return ParallelActiveState::Inactive;
    }

    let isIn = |interval: &[Value; 2]| interval[0].to_number() <= number && number <= interval[1].to_number();
    if activeIntervals.iter().any(isIn) { ParallelActiveState::Active } else { ParallelActiveState::Inactive }
}

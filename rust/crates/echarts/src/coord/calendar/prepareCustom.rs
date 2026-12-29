// Ported from echarts/src/coord/calendar/prepareCustom.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Value};

use super::Calendar;

/// @return `coordSys` and `api` for the callback of a custom series
pub fn calendarPrepareCustom(coordSys: Rc<Calendar>) -> (Object, Object) {
    let rect = coordSys.getRect();
    let rangeInfo = coordSys.getRangeInfo();

    let coordSysInfo = obj! {
        type: "calendar",
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
        cellWidth: coordSys.getCellWidth(),
        cellHeight: coordSys.getCellHeight(),
        rangeInfo: obj! {
            start: rangeInfo.start.to_value(),
            end: rangeInfo.end.to_value(),
            weeks: rangeInfo.weeks,
            dayCount: rangeInfo.allDay,
        },
    };
    // `clamp`: by default `true`
    let clamp = |args: &[Value]| args.get(1).is_none_or(|clamp| clamp.is_nullish() || clamp.truthy());
    let data = |args: &[Value]| args.first().cloned().unwrap_or_default();
    let forLayout = coordSys.clone();
    let api = obj! {
        coord: Value::func(move |args| coordSys.valueToPoint(&data(args), clamp(args)).to_vec().into()),
        layout: Value::func(move |args| forLayout.valueToLayout(&data(args), clamp(args)).to_value()),
    };
    (coordSysInfo, api)
}

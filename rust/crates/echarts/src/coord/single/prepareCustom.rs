// Ported from echarts/src/coord/single/prepareCustom.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Value};

use super::{Single, COORD_SYS_TYPE_SINGLE_AXIS_COMPATIBLE};
use crate::coord::axisBand::{calcBandWidth, CalculateBandWidthOpt};
use crate::coord::CoordinateSystem;

fn dataToCoordSize(coordSys: &Single, dataSize: &Value, dataItem: &Value) -> f64 {
    // dataItem is necessary in log axis.
    let axis = coordSys.getAxis();
    let first = |value: &Value| if value.as_array().is_some() { value.at(0).to_number() } else { value.to_number() };
    let val = first(dataItem);
    let halfSize = first(dataSize) / 2.0;
    if axis.type_ == "category" {
        calcBandWidth(axis, CalculateBandWidthOpt::default()).w
    } else {
        (axis.dataToCoord(val - halfSize, false) - axis.dataToCoord(val + halfSize, false)).abs()
    }
}

/// @return `coordSys` and `api` for the callback of a custom series
pub fn singlePrepareCustom(coordSys: Rc<Single>) -> (Object, Object) {
    let rect = coordSys.getRect();

    let coordSysInfo = obj! {
        type: COORD_SYS_TYPE_SINGLE_AXIS_COMPATIBLE,
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
    };
    let arg = |args: &[Value], index: usize| args.get(index).cloned().unwrap_or_default();
    let forSize = coordSys.clone();
    let api = obj! {
        coord: Value::func(move |args| {
            // (`dataToPoint` takes `val` or `[val]`)
            let val = arg(args, 0);
            coordSys.dataToPoint(val.as_array().unwrap_or(std::slice::from_ref(&val)), false).to_vec().into()
        }),
        size: Value::func(move |args| dataToCoordSize(&forSize, &arg(args, 0), &arg(args, 1)).into()),
    };
    (coordSysInfo, api)
}

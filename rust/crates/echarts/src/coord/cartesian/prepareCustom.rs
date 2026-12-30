// Ported from echarts/src/coord/cartesian/prepareCustom.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Value};

use super::Cartesian2D;
use crate::coord::axisBand::{calcBandWidth, CalculateBandWidthOpt};
use crate::coord::CoordinateSystem;

fn dataToCoordSize(coordSys: &Cartesian2D, dataSize: &Value, dataItem: &Value) -> Value {
    // dataItem is necessary in log axis.
    let sizes = [coordSys.xAxis(), coordSys.yAxis()].into_iter().enumerate().map(|(dimIdx, axis)| {
        if axis.type_ == "category" {
            return calcBandWidth(axis, CalculateBandWidthOpt::default()).w;
        }
        let val = if dataItem.truthy() { dataItem.at(dimIdx).to_number() } else { 0.0 };
        let halfSize = dataSize.at(dimIdx).to_number() / 2.0;
        (axis.dataToCoord(val - halfSize, false) - axis.dataToCoord(val + halfSize, false)).abs()
    });
    sizes.collect::<Vec<f64>>().into()
}

/// @return `coordSys` and `api` for the callback of a custom series
pub fn cartesianPrepareCustom(coordSys: Rc<Cartesian2D>) -> (Object, Object) {
    let rect = coordSys.master().and_then(|master| master.getRect()).unwrap_or_default();
    let coordSysInfo = obj! {
        // The name exposed to user is always 'cartesian2d' but not 'grid'.
        type: "cartesian2d",
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
    };
    let arg = |args: &[Value], index: usize| args.get(index).cloned().unwrap_or_default();
    let forSize = coordSys.clone();
    let api = obj! {
        // do not provide "out" param
        coord: Value::func(move |args| {
            coordSys.dataToPoint(arg(args, 0).as_array().unwrap_or_default(), false).to_vec().into()
        }),
        size: Value::func(move |args| dataToCoordSize(&forSize, &arg(args, 0), &arg(args, 1))),
    };
    (coordSysInfo, api)
}

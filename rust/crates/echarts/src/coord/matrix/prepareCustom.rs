// Ported from echarts/src/coord/matrix/prepareCustom.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Value};

use super::Matrix;

/// @return `coordSys` and `api` for the callback of a custom series
pub fn matrixPrepareCustom(coordSys: Rc<Matrix>) -> (Object, Object) {
    let rect = coordSys.getRect();

    let coordSysInfo = obj! {
        type: "matrix",
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
    };
    let arg = |args: &[Value], index: usize| args.get(index).cloned().unwrap_or_default();
    let forLayout = coordSys.clone();
    let api = obj! {
        coord: Value::func(move |args| coordSys.valueToPoint(&arg(args, 0), &arg(args, 1)).to_vec().into()),
        layout: Value::func(move |args| forLayout.valueToLayout(&arg(args, 0), &arg(args, 1)).to_value()),
    };
    (coordSysInfo, api)
}

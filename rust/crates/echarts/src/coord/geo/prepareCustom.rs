// Ported from echarts/src/coord/geo/prepareCustom.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Value};

use super::Geo;
use crate::coord::view::viewCoordSysGetZoomOption;

fn dataToCoordSize(coordSys: &Geo, dataSize: &Value, dataItem: &Value) -> Value {
    let dataItem = [0, 1].map(|i| if dataItem.truthy() { dataItem.at(i).to_number() } else { 0.0 });
    let size = |dimIdx: usize| {
        let val = dataItem[dimIdx];
        let halfSize = dataSize.at(dimIdx).to_number() / 2.0;
        let mut p1 = dataItem;
        let mut p2 = dataItem;
        p1[dimIdx] = val - halfSize;
        p2[dimIdx] = val + halfSize;
        let point = |p| coordSys.dataToPoint(p, false).unwrap_or([f64::NAN; 2])[dimIdx];
        (point(p1) - point(p2)).abs()
    };
    vec![size(0), size(1)].into()
}

/// @return `coordSys` and `api` for the callback of a custom series
pub fn geoPrepareCustom(coordSys: Rc<Geo>) -> (Object, Object) {
    let viewCoordSys = &coordSys.view;
    let rect = viewCoordSys.getBoundingRect();
    let coordSysInfo = obj! {
        type: "geo",
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
        zoom: viewCoordSysGetZoomOption(viewCoordSys),
    };
    let at = |args: &[Value], index: usize| args.get(index).cloned().unwrap_or_default();
    let forSize = coordSys.clone();
    let api = obj! {
        // do not provide "out" and noRoam param,
        // Compatible with this usage:
        // echarts.util.map(item.points, api.coord)
        coord: Value::func(move |args| coordSys.valueToPoint(&at(args, 0)).map(|point| point.to_vec()).into()),
        size: Value::func(move |args| dataToCoordSize(&forSize, &at(args, 0), &at(args, 1))),
    };
    (coordSysInfo, api)
}

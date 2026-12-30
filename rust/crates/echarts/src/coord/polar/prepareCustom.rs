// Ported from echarts/src/coord/polar/prepareCustom.ts — keep in sync with upstream

use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Object, Value};

use super::Polar;
use crate::coord::axisBand::{calcBandWidth, CalculateBandWidthOpt};

fn dataToCoordSize(coordSys: &Polar, dataSize: &Value, dataItem: &Value) -> Value {
    // dataItem is necessary in log axis.
    let sizes = [coordSys.getRadiusAxis(), coordSys.getAngleAxis()].into_iter().enumerate().map(|(dimIdx, axis)| {
        let result = if axis.type_ == "category" {
            calcBandWidth(axis, CalculateBandWidthOpt::default()).w
        } else {
            let val = if dataItem.truthy() { dataItem.at(dimIdx).to_number() } else { 0.0 };
            let halfSize = dataSize.at(dimIdx).to_number() / 2.0;
            (axis.dataToCoord(val - halfSize, false) - axis.dataToCoord(val + halfSize, false)).abs()
        };
        // The angle
        if dimIdx == 1 { result * PI / 180.0 } else { result }
    });
    sizes.collect::<Vec<f64>>().into()
}

/// @return `coordSys` and `api` for the callback of a custom series
pub fn polarPrepareCustom(coordSys: Rc<Polar>) -> (Object, Object) {
    let mut radius = coordSys.getRadiusAxis().getExtent();
    if radius[0] > radius[1] {
        radius.reverse();
    }

    let coordSysInfo = obj! {
        type: "polar",
        cx: coordSys.cx.get(),
        cy: coordSys.cy.get(),
        r: radius[1],
        r0: radius[0],
    };
    let arg = |args: &[Value], index: usize| args.get(index).cloned().unwrap_or_default();
    let forSize = coordSys.clone();
    let api = obj! {
        coord: Value::func(move |args| {
            let data = arg(args, 0);
            let radius = coordSys.getRadiusAxis().dataToCoord(data.at(0).clone(), false);
            let angle = coordSys.getAngleAxis().dataToCoord(data.at(1).clone(), false);
            let coord = coordSys.coordToPoint([radius, angle]);
            vec![coord[0], coord[1], radius, angle * PI / 180.0].into()
        }),
        size: Value::func(move |args| dataToCoordSize(&forSize, &arg(args, 0), &arg(args, 1))),
    };
    (coordSysInfo, api)
}

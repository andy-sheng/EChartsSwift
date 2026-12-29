// Ported from echarts/src/component/axisPointer/CartesianAxisPointer.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::core::jsMath;

use super::{viewHelper, BaseAxisPointer, BaseAxisPointerHooks};
use crate::coord::cartesian::{cartesianAxisHelper, gridOfAxisModel, Cartesian2D, Grid};
use crate::coord::{Axis, CoordinateSystem as _};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel, Model};

pub struct CartesianAxisPointer;

impl CartesianAxisPointer {
    pub fn new() -> Rc<BaseAxisPointer> {
        BaseAxisPointer::new(Box::new(CartesianAxisPointer))
    }
}

impl BaseAxisPointerHooks for CartesianAxisPointer {
    /// @override
    fn makeElOption(
        &self,
        elOption: &mut Object,
        value: &Value,
        axisModel: &Rc<ComponentModel>,
        axisPointerModel: &Model,
        api: &Api,
    ) {
        let Some(axis) = axisModel.axis() else { return };
        let Some(grid) = gridOfAxisModel(axisModel) else { return };
        let axisPointerType = axisPointerModel.get("type");
        let thisExtent = axis.getGlobalExtent(false);
        let Some(otherAxis) = getCartesian(&grid, &axis).and_then(|cartesian| cartesian.getOtherAxis(&axis))
        else {
            return;
        };
        let otherExtent = otherAxis.getGlobalExtent(false);
        let pixelValue = axis.toGlobalCoord(axis.dataToCoord(value.clone(), true));

        if axisPointerType.truthy() && !axisPointerType.is("none") {
            let elStyle = viewHelper::buildElStyle(axisPointerModel);
            let pointerOption = match axisPointerType.as_str() {
                Some("line") => Some(pointerShapeBuilder::line(&axis, pixelValue, thisExtent, otherExtent)),
                Some("shadow") => axisPointerModel.ecModel().map(|ecModel| {
                    pointerShapeBuilder::shadow(
                        &axis,
                        pixelValue,
                        thisExtent,
                        otherExtent,
                        axisPointerModel.get("seriesDataIndices").as_array().unwrap_or(&[]),
                        &ecModel,
                    )
                }),
                _ => None,
            };
            if let Some(mut pointerOption) = pointerOption {
                pointerOption.set("style", elStyle);
                elOption.set("graphicKey", pointerOption.at("type").clone());
                elOption.set("pointer", pointerOption);
            }
        }

        let layoutInfo = cartesianAxisHelper::layout(&grid.getRect(), axisModel, None);
        let mut layoutInfo = viewHelper::AxisTransformedPositionLayoutInfo::from(&layoutInfo);
        viewHelper::buildCartesianSingleLabelElOption(
            value,
            elOption,
            &mut layoutInfo,
            axisModel,
            axisPointerModel,
            api,
        );
    }

    /// (upstream: whether `updateHandleTransform` is implemented)
    fn supportsHandle(&self) -> bool {
        true
    }

    /// @override
    fn getHandleTransform(&self, value: &Value, axisModel: &Rc<ComponentModel>, axisPointerModel: &Model) -> Object {
        let Some(axis) = axisModel.axis() else { return Object::new() };
        let Some(grid) = gridOfAxisModel(axisModel) else { return Object::new() };
        let layoutInfo = cartesianAxisHelper::layout(&grid.getRect(), axisModel, Some(false));
        let mut layoutInfo = viewHelper::AxisTransformedPositionLayoutInfo::from(&layoutInfo);
        layoutInfo.labelMargin = Some(axisPointerModel.get(["handle", "margin"]).to_number());
        let pos = viewHelper::getTransformedPosition(&axis, value, &layoutInfo);
        obj! {
            x: pos[0],
            y: pos[1],
            rotation: layoutInfo.rotation
                + if layoutInfo.labelDirection.unwrap_or(1.0) < 0.0 { std::f64::consts::PI } else { 0.0 }
        }
    }

    /// @override
    fn updateHandleTransform(
        &self,
        transform: Object,
        delta: [f64; 2],
        axisModel: &Rc<ComponentModel>,
        _axisPointerModel: &Model,
    ) -> Object {
        let Some(axis) = axisModel.axis() else { return transform };
        let Some(grid) = gridOfAxisModel(axisModel) else { return transform };
        let axisExtent = axis.getGlobalExtent(true);
        let Some(otherAxis) = getCartesian(&grid, &axis).and_then(|cartesian| cartesian.getOtherAxis(&axis))
        else {
            return transform;
        };
        let otherExtent = otherAxis.getGlobalExtent(false);
        let dimIndex = if axis.dim == "x" { 0 } else { 1 };

        let mut currPosition = [transform.at("x").to_number(), transform.at("y").to_number()];
        currPosition[dimIndex] += delta[dimIndex];
        currPosition[dimIndex] = jsMath::min(axisExtent[1], currPosition[dimIndex]);
        currPosition[dimIndex] = jsMath::max(axisExtent[0], currPosition[dimIndex]);

        let cursorOtherValue = (otherExtent[1] + otherExtent[0]) / 2.0;
        let mut cursorPoint = [cursorOtherValue, cursorOtherValue];
        cursorPoint[dimIndex] = currPosition[dimIndex];

        // Make tooltip do not overlap axisPointer and in the middle of the grid.
        let tooltipOptions = [obj! { verticalAlign: "middle" }, obj! { align: "center" }];

        obj! {
            x: currPosition[0],
            y: currPosition[1],
            rotation: transform.at("rotation").clone(),
            cursorPoint: &cursorPoint[..],
            tooltipOption: tooltipOptions[dimIndex].clone()
        }
    }
}

fn getCartesian(grid: &Grid, axis: &Rc<Axis>) -> Option<Rc<Cartesian2D>> {
    let index = Some(axis.index.get());
    if axis.dim == "x" {
        grid.getCartesian(index, None)
    } else {
        grid.getCartesian(None, index)
    }
}

mod pointerShapeBuilder {
    use super::*;

    pub fn line(axis: &Axis, pixelValue: f64, _thisExtent: [f64; 2], otherExtent: [f64; 2]) -> Object {
        let targetShape = viewHelper::makeLineShape(
            [pixelValue, otherExtent[0]],
            [pixelValue, otherExtent[1]],
            getAxisDimIndex(axis),
        );
        obj! {
            type: "Line",
            subPixelOptimize: true,
            shape: targetShape
        }
    }

    pub fn shadow(
        axis: &Axis,
        pixelValue: f64,
        thisExtent: [f64; 2],
        otherExtent: [f64; 2],
        seriesDataIndices: &[Value],
        ecModel: &GlobalModel,
    ) -> Object {
        let bandWidth = viewHelper::calcAxisPointerShadowBandWidth(axis, seriesDataIndices, ecModel);
        let otherSpan = otherExtent[1] - otherExtent[0];
        let [min, max] = viewHelper::calcAxisPointerShadowEnds(pixelValue, thisExtent, bandWidth);
        obj! {
            type: "Rect",
            shape: viewHelper::makeRectShape(
                [min, otherExtent[0]],
                [max - min, otherSpan],
                getAxisDimIndex(axis),
            )
        }
    }
}

fn getAxisDimIndex(axis: &Axis) -> usize {
    if axis.dim == "x" { 0 } else { 1 }
}

// Ported from echarts/src/component/axisPointer/SingleAxisPointer.ts — keep in sync with upstream

use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::core::jsMath;

use super::{viewHelper, BaseAxisPointer, BaseAxisPointerHooks};
use crate::coord::single::{singleAxisHelper, singleOf, Single};
use crate::coord::{Axis, CoordinateSystem as _};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel, Model};

pub struct SingleAxisPointer;

impl SingleAxisPointer {
    pub fn new() -> Rc<BaseAxisPointer> {
        BaseAxisPointer::new(Box::new(SingleAxisPointer))
    }
}

impl BaseAxisPointerHooks for SingleAxisPointer {
    /// @override
    fn makeElOption(
        &self, elOption: &mut Object, value: &Value, axisModel: &Rc<ComponentModel>, axisPointerModel: &Model, api: &Api,
    ) {
        let Some(coordSys) = singleOf(axisModel) else { return };
        let axis = coordSys.getAxis();
        let pointDimIndex = getPointDimIndex(axis);
        let thisExtent = getGlobalExtent(&coordSys, pointDimIndex);
        let otherExtent = getGlobalExtent(&coordSys, 1 - pointDimIndex);
        let pixelValue = coordSys.dataToPoint(std::slice::from_ref(value), false)[0];

        let axisPointerType = axisPointerModel.get("type");
        if axisPointerType.truthy() && !axisPointerType.is("none") {
            let elStyle = viewHelper::buildElStyle(axisPointerModel);
            let pointerOption = match axisPointerType.as_str() {
                Some("line") => Some(pointerShapeBuilder::line(axis, pixelValue, otherExtent)),
                Some("shadow") => axisPointerModel.ecModel().map(|ecModel| {
                    pointerShapeBuilder::shadow(
                        axis,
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

        let layoutInfo = singleAxisHelper::layout(axisModel, None);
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
        let layoutInfo = singleAxisHelper::layout(axisModel, Some(false));
        let mut layoutInfo = viewHelper::AxisTransformedPositionLayoutInfo::from(&layoutInfo);
        layoutInfo.labelMargin = Some(axisPointerModel.get(["handle", "margin"]).to_number());
        let position = viewHelper::getTransformedPosition(&axis, value, &layoutInfo);
        obj! {
            x: position[0],
            y: position[1],
            rotation: layoutInfo.rotation + if layoutInfo.labelDirection.unwrap_or(1.0) < 0.0 { PI } else { 0.0 }
        }
    }

    /// @override
    fn updateHandleTransform(
        &self, transform: Object, delta: [f64; 2], axisModel: &Rc<ComponentModel>, _: &Model,
    ) -> Object {
        let Some(coordSys) = singleOf(axisModel) else { return transform };
        let dimIndex = getPointDimIndex(coordSys.getAxis());
        let axisExtent = getGlobalExtent(&coordSys, dimIndex);
        let mut currPosition = [transform.at("x").to_number(), transform.at("y").to_number()];
        currPosition[dimIndex] += delta[dimIndex];
        currPosition[dimIndex] = jsMath::min(axisExtent[1], currPosition[dimIndex]);
        currPosition[dimIndex] = jsMath::max(axisExtent[0], currPosition[dimIndex]);
        let otherExtent = getGlobalExtent(&coordSys, 1 - dimIndex);
        let cursorOtherValue = (otherExtent[1] + otherExtent[0]) / 2.0;
        let mut cursorPoint = [cursorOtherValue, cursorOtherValue];
        cursorPoint[dimIndex] = currPosition[dimIndex];

        obj! {
            x: currPosition[0],
            y: currPosition[1],
            rotation: transform.at("rotation").clone(),
            cursorPoint: &cursorPoint[..],
            tooltipOption: obj! { verticalAlign: "middle" }
        }
    }
}

mod pointerShapeBuilder {
    use super::*;

    pub fn line(axis: &Axis, pixelValue: f64, otherExtent: [f64; 2]) -> Object {
        let targetShape = viewHelper::makeLineShape(
            [pixelValue, otherExtent[0]],
            [pixelValue, otherExtent[1]],
            getPointDimIndex(axis),
        );
        obj! {
            type: "Line",
            subPixelOptimize: true,
            shape: targetShape
        }
    }

    pub fn shadow(
        axis: &Axis, pixelValue: f64, thisExtent: [f64; 2], otherExtent: [f64; 2], seriesDataIndices: &[Value],
        ecModel: &GlobalModel,
    ) -> Object {
        let bandWidth = viewHelper::calcAxisPointerShadowBandWidth(axis, seriesDataIndices, ecModel);
        let span = otherExtent[1] - otherExtent[0];
        let [min, max] = viewHelper::calcAxisPointerShadowEnds(pixelValue, thisExtent, bandWidth);
        obj! {
            type: "Rect",
            shape: viewHelper::makeRectShape([min, otherExtent[0]], [max - min, span], getPointDimIndex(axis))
        }
    }
}

fn getPointDimIndex(axis: &Axis) -> usize {
    if axis.isHorizontal() { 0 } else { 1 }
}

fn getGlobalExtent(coordSys: &Single, dimIndex: usize) -> [f64; 2] {
    let rect = coordSys.getRect();
    if dimIndex == 0 { [rect.x, rect.x + rect.width] } else { [rect.y, rect.y + rect.height] }
}

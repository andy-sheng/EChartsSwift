// Ported from echarts/src/component/axisPointer/PolarAxisPointer.ts — keep in sync with upstream

use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::core::matrix;

use super::{viewHelper, BaseAxisPointer, BaseAxisPointerHooks};
use crate::component::axis::{getLabelAligns, AxisBuilder};
use crate::coord::polar::{polarOf, Polar};
use crate::coord::{Axis, CoordinateSystem as _};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel, Model};
use crate::util::graphic;

pub struct PolarAxisPointer;

impl PolarAxisPointer {
    pub fn new() -> Rc<BaseAxisPointer> {
        BaseAxisPointer::new(Box::new(PolarAxisPointer))
    }
}

impl BaseAxisPointerHooks for PolarAxisPointer {
    fn animationThreshold(&self, axis: &Axis) -> f64 {
        if axis.dim == "angle" { PI / 18.0 } else { 15.0 }
    }

    /// @override
    fn makeElOption(
        &self, elOption: &mut Object, value: &Value, axisModel: &Rc<ComponentModel>, axisPointerModel: &Model, api: &Api,
    ) {
        let Some(axis) = axisModel.axis() else { return };
        let Some(polar) = polarOf(axisModel) else { return };
        let thisExtent = axis.getExtent();
        let otherExtent = polar.getOtherAxis(&axis).expect("a polar has two axes").getExtent();

        let coordValue = axis.dataToCoord(value.clone(), false);

        let axisPointerType = axisPointerModel.get("type");
        if axisPointerType.truthy() && !axisPointerType.is("none") {
            let elStyle = viewHelper::buildElStyle(axisPointerModel);
            let pointerOption = match axisPointerType.as_str() {
                Some("line") => Some(pointerShapeBuilder::line(&axis, &polar, coordValue, otherExtent)),
                Some("shadow") => axisPointerModel.ecModel().map(|ecModel| {
                    pointerShapeBuilder::shadow(
                        &axis,
                        &polar,
                        coordValue,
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

        let labelMargin = axisPointerModel.get(["label", "margin"]).to_number();
        let labelPos = getLabelPosition(value, axisModel, &axis, &polar, labelMargin);
        viewHelper::buildLabelElOption(elOption, axisModel, axisPointerModel, api, labelPos);
    }

    // Do not support handle, util any user requires it.
}

fn getLabelPosition(
    value: &Value, axisModel: &ComponentModel, axis: &Axis, polar: &Polar, labelMargin: f64,
) -> viewHelper::LabelPos {
    let coord = axis.dataToCoord(value.clone(), false);
    let axisAngle = polar.getAngleAxis().getExtent()[0] / 180.0 * PI;
    let radiusExtent = polar.getRadiusAxis().getExtent();

    if axis.dim == "radius" {
        let transform = matrix::create();
        let transform = matrix::rotate(&transform, axisAngle, [0.0, 0.0]);
        let transform = matrix::translate(&transform, [polar.cx.get(), polar.cy.get()]);
        let position = graphic::applyTransform([coord, -labelMargin], &transform, false);

        let labelRotation = axisModel.getModel("axisLabel").get("rotate").or_falsy(0.0).to_number();
        let labelLayout = AxisBuilder::innerTextLayout(axisAngle, labelRotation * PI / 180.0, -1.0);
        viewHelper::LabelPos {
            position,
            align: Some(labelLayout.textAlign),
            verticalAlign: Some(labelLayout.textVerticalAlign),
        }
    } else {
        // angle axis
        let r = radiusExtent[1];
        let position = polar.coordToPoint([r + labelMargin, coord]);
        let (align, verticalAlign) = getLabelAligns(polar, position, r);
        viewHelper::LabelPos { position, align: Some(align), verticalAlign: Some(verticalAlign) }
    }
}

mod pointerShapeBuilder {
    use super::*;

    pub fn line(axis: &Axis, polar: &Polar, coordValue: f64, otherExtent: [f64; 2]) -> Object {
        if axis.dim == "angle" {
            obj! {
                type: "Line",
                shape: viewHelper::makeLineShape(
                    polar.coordToPoint([otherExtent[0], coordValue]),
                    polar.coordToPoint([otherExtent[1], coordValue]),
                    0,
                )
            }
        } else {
            obj! { type: "Circle", shape: obj! { cx: polar.cx.get(), cy: polar.cy.get(), r: coordValue } }
        }
    }

    pub fn shadow(
        axis: &Axis, polar: &Polar, coordValue: f64, thisExtent: [f64; 2], otherExtent: [f64; 2],
        seriesDataIndices: &[Value], ecModel: &GlobalModel,
    ) -> Object {
        const radian: f64 = PI / 180.0;
        let (cx, cy) = (polar.cx.get(), polar.cy.get());
        let bandWidth = viewHelper::calcAxisPointerShadowBandWidth(axis, seriesDataIndices, ecModel);
        let shape = if axis.dim == "angle" {
            viewHelper::makeSectorShape(
                cx,
                cy,
                otherExtent[0],
                otherExtent[1],
                // In ECharts the screen y is negative if angle is positive,
                // opposite to zrender shape.
                // No need clamp.
                (-coordValue - bandWidth / 2.0) * radian,
                (-coordValue + bandWidth / 2.0) * radian,
            )
        } else {
            let [min, max] = viewHelper::calcAxisPointerShadowEnds(coordValue, thisExtent, bandWidth);
            viewHelper::makeSectorShape(cx, cy, min, max, 0.0, PI * 2.0)
        };

        obj! { type: "Sector", shape: shape }
    }
}

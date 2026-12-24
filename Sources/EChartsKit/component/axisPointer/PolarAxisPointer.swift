// Ported from echarts/src/component/axisPointer/PolarAxisPointer.ts — keep in sync with upstream
/*
* Licensed to the Apache Software Foundation (ASF) under one
* or more contributor license agreements.  See the NOTICE file
* distributed with this work for additional information
* regarding copyright ownership.  The ASF licenses this file
* to you under the Apache License, Version 2.0 (the
* "License"); you may not use this file except in compliance
* with the License.  You may obtain a copy of the License at
*
*   http://www.apache.org/licenses/LICENSE-2.0
*
* Unless required by applicable law or agreed to in writing,
* software distributed under the License is distributed on an
* "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
* KIND, either express or implied.  See the License for the
* specific language governing permissions and limitations
* under the License.
*/

import Foundation
import ZRenderKit

// import BaseAxisPointer, { AxisPointerElementOptions } from './BaseAxisPointer'; -> sibling BaseAxisPointer.swift
// import * as graphic from '../../util/graphic';                   -> vector.applyTransform (ZRenderKit)
// import * as viewHelper from './viewHelper';                      -> viewHelper.* (sibling)
// import * as matrix from 'zrender/src/core/matrix';               -> matrix.* (ZRenderKit)
// import AxisBuilder from '../axis/AxisBuilder';                   -> AxisBuilder
// import { PolarAxisModel } from '../../coord/polar/AxisModel';    -> AngleAxisModel / RadiusAxisModel
// import Polar from '../../coord/polar/Polar';                     -> Polar
// import AngleAxis from '../../coord/polar/AngleAxis';             -> AngleAxis
// import RadiusAxis from '../../coord/polar/RadiusAxis';           -> RadiusAxis
//
// type AxisPointerModel = Model<CommonAxisPointerOption>  -> `Model` (non-generic in the port).

// class PolarAxisPointer extends BaseAxisPointer
public final class PolarAxisPointer: BaseAxisPointer {

    /**
     * @override
     */
    public override func makeElOption(
        _ elOption: inout AxisPointerElementOptions,
        _ value: Any?,
        _ axisModel: AxisBaseModel,
        _ axisPointerModel: Model,
        _ api: ExtensionAPI
    ) {
        guard let axis = axisModel.axis as? Axis, let polar = getPolar(axis) else { return }

        if axis.dim == "angle" {
            self.animationThreshold = Double.pi / 18
        }

        let thisExtent = axis.getExtent()
        let otherExtent = polar.getOtherAxis(axis).getExtent()

        let coordValue = axis.dataToCoord(value ?? NSNull())

        let axisPointerType = axisPointerModel.get("type") as? String
        if let axisPointerType = axisPointerType, axisPointerType != "none" {
            let elStyle = viewHelper.buildElStyle(axisPointerModel)
            var pointerOption: PointerElementOption?
            if axisPointerType == "line" {
                pointerOption = pointerShapeBuilderLine(axis, polar, coordValue, thisExtent, otherExtent)
            }
            else if axisPointerType == "shadow", let ecModel = axisPointerModel.ecModel {
                pointerOption = pointerShapeBuilderShadow(
                    axis, polar, coordValue, thisExtent, otherExtent,
                    AxisTriggerDataIndex.fromOption(axisPointerModel.get("seriesDataIndices")),
                    ecModel
                )
            }
            if var pointerOption = pointerOption {
                pointerOption.style = elStyle
                elOption.graphicKey = pointerOption.type
                elOption.pointer = pointerOption
            }
        }

        let labelMargin = number.optionNumber(axisPointerModel.get(["label", "margin"])) ?? 0
        let labelPos = getLabelPosition(value, axisModel, axisPointerModel, polar, labelMargin)
        viewHelper.buildLabelElOption(&elOption, axisModel, axisPointerModel, api, labelPos)
    }

    // Do not support handle, util any user requires it.

}

// upstream: axis.polar
private func getPolar(_ axis: Axis) -> Polar? {
    return (axis as? AngleAxis)?.polar ?? (axis as? RadiusAxis)?.polar
}

private func getLabelPosition(
    _ value: Any?,
    _ axisModel: AxisBaseModel,
    _ axisPointerModel: Model,
    _ polar: Polar,
    _ labelMargin: Double
) -> viewHelper.LabelPos {
    let axis = axisModel.axis as! Axis
    let coord = axis.dataToCoord(value ?? NSNull())
    var axisAngle = polar.getAngleAxis().getExtent()[0]
    axisAngle = axisAngle / 180 * Double.pi
    let radiusExtent = polar.getRadiusAxis().getExtent()
    let position: [Double]
    let align: ZRTextAlign
    let verticalAlign: ZRTextVerticalAlign

    if axis.dim == "radius" {
        var transform = matrix.create()
        transform = matrix.rotate(transform, axisAngle)
        transform = matrix.translate(transform, VectorArray(polar.cx, polar.cy))
        let out = vector.applyTransform(VectorArray(coord, -labelMargin), transform)
        position = [out[0], out[1]]

        let labelRotation = number.optionNumber(axisModel.getModel("axisLabel").get("rotate")) ?? 0
        // @ts-ignore
        let labelLayout = AxisBuilder.innerTextLayout(
            axisAngle, labelRotation * Double.pi / 180, -1
        )
        align = labelLayout.textAlign
        verticalAlign = labelLayout.textVerticalAlign
    }
    else { // angle axis
        let r = radiusExtent[1]
        position = polar.coordToPoint([r + labelMargin, coord])
        let cx = polar.cx
        let cy = polar.cy
        align = abs(position[0] - cx) / r < 0.3
            ? .center : (position[0] > cx ? .left : .right)
        verticalAlign = abs(position[1] - cy) / r < 0.3
            ? .middle : (position[1] > cy ? .top : .bottom)
    }

    return viewHelper.LabelPos(
        align: align,
        verticalAlign: verticalAlign,
        position: position
    )
}

// upstream: const pointerShapeBuilder = { line: ..., shadow: ... }
private func pointerShapeBuilderLine(
    _ axis: Axis,
    _ polar: Polar,
    _ coordValue: Double,
    _ thisExtent: [Double],
    _ otherExtent: [Double]
) -> PointerElementOption {
    if axis.dim == "angle" {
        return PointerElementOption(
            type: "Line",
            shape: viewHelper.makeLineShape(
                polar.coordToPoint([otherExtent[0], coordValue]),
                polar.coordToPoint([otherExtent[1], coordValue])
            )
        )
    }
    var shape = CircleShape()
    shape.cx = polar.cx
    shape.cy = polar.cy
    shape.r = coordValue
    return PointerElementOption(type: "Circle", shape: shape)
}

private func pointerShapeBuilderShadow(
    _ axis: Axis,
    _ polar: Polar,
    _ coordValue: Double,
    _ thisExtent: [Double],
    _ otherExtent: [Double],
    _ seriesDataIndices: [AxisTriggerDataIndex]?,
    _ ecModel: GlobalModel
) -> PointerElementOption {
    let radian = Double.pi / 180
    let bandWidth = viewHelper.calcAxisPointerShadowBandWidth(axis, seriesDataIndices, ecModel)
    let shape: SectorShape
    if axis.dim == "angle" {
        shape = viewHelper.makeSectorShape(
            polar.cx,
            polar.cy,
            otherExtent[0],
            otherExtent[1],
            // In ECharts the screen y is negative if angle is positive,
            // opposite to zrender shape.
            // No need clamp.
            (-coordValue - bandWidth / 2) * radian,
            (-coordValue + bandWidth / 2) * radian
        )
    }
    else {
        let ends = viewHelper.calcAxisPointerShadowEnds(coordValue, thisExtent, bandWidth)
        shape = viewHelper.makeSectorShape(
            polar.cx,
            polar.cy,
            ends[0],
            ends[1],
            0,
            Double.pi * 2
        )
    }

    return PointerElementOption(type: "Sector", shape: shape)
}

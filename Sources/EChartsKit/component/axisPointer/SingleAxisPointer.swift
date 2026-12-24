// Ported from echarts/src/component/axisPointer/SingleAxisPointer.ts — keep in sync with upstream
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
// import * as viewHelper from './viewHelper';                          -> viewHelper.* (sibling)
// import * as singleAxisHelper from '../../coord/single/singleAxisHelper'; -> singleAxisHelper.*
// import SingleAxis from '../../coord/single/SingleAxis';              -> SingleAxis
// import Single from '../../coord/single/Single';                      -> Single
// import SingleAxisModel from '../../coord/single/AxisModel';          -> SingleAxisModel
//
// type AxisPointerModel = Model<CommonAxisPointerOption>  -> `Model` (non-generic in the port).

// class SingleAxisPointer extends BaseAxisPointer
public final class SingleAxisPointer: BaseAxisPointer {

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
        guard let axisModel = axisModel as? SingleAxisModel,
              let axis = axisModel.axis as? SingleAxis,
              let coordSys = axis.coordinateSystem else { return }
        let pointDimIndex = getPointDimIndex(axis)
        let thisExtent = getGlobalExtent(coordSys, pointDimIndex)
        let otherExtent = getGlobalExtent(coordSys, 1 - pointDimIndex)
        // NOTE: faithful to upstream, which reads `[0]` for a vertical axis too (cf. `Single.containPoint`).
        let pixelValue = coordSys.dataToPoint(value ?? NSNull())[0]

        let axisPointerType = axisPointerModel.get("type") as? String
        if let axisPointerType = axisPointerType, axisPointerType != "none" {
            let elStyle = viewHelper.buildElStyle(axisPointerModel)
            var pointerOption: PointerElementOption?
            if axisPointerType == "line" {
                pointerOption = pointerShapeBuilderLine(axis, pixelValue, thisExtent, otherExtent)
            }
            else if axisPointerType == "shadow", let ecModel = axisPointerModel.ecModel {
                pointerOption = pointerShapeBuilderShadow(
                    axis, pixelValue, thisExtent, otherExtent,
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

        let layoutInfo = AxisTransformedPositionLayoutInfo(singleAxisHelper.layout(axisModel))
        viewHelper.buildCartesianSingleLabelElOption(
            value, &elOption, layoutInfo, axisModel, axisPointerModel, api
        )
    }

    // It implements the handle transform (below), so `_renderHandle` builds the handle.
    public override var hasHandleSupport: Bool { true }

    /**
     * @override
     */
    public override func getHandleTransform(
        _ value: Any?,
        _ axisModel: AxisBaseModel,
        _ axisPointerModel: Model
    ) -> AxisPointerHandleTransform? {
        guard let axisModel = axisModel as? SingleAxisModel,
              let axis = axisModel.axis as? SingleAxis else { return nil }
        var layoutInfo = AxisTransformedPositionLayoutInfo(
            singleAxisHelper.layout(axisModel, SingleAxisLayoutOpt(labelInside: false))
        )
        layoutInfo.labelMargin = number.optionNumber(axisPointerModel.get(["handle", "margin"]))
        let position = viewHelper.getTransformedPosition(axis, value, layoutInfo)
        return AxisPointerHandleTransform(
            x: position[0],
            y: position[1],
            rotation: layoutInfo.rotation + ((layoutInfo.labelDirection ?? 1) < 0 ? Double.pi : 0)
        )
    }

    /**
     * @override
     */
    public override func updateHandleTransform(
        _ transform: AxisPointerHandleTransform,
        _ delta: [Double],
        _ axisModel: AxisBaseModel,
        _ axisPointerModel: Model
    ) -> AxisPointerUpdatedHandleTransform? {
        guard let axis = axisModel.axis as? SingleAxis, let coordSys = axis.coordinateSystem else { return nil }
        let dimIndex = getPointDimIndex(axis)
        let axisExtent = getGlobalExtent(coordSys, dimIndex)
        var currPosition = [transform.x, transform.y]
        currPosition[dimIndex] += delta[dimIndex]
        currPosition[dimIndex] = number.mathMin(axisExtent[1], currPosition[dimIndex])
        currPosition[dimIndex] = number.mathMax(axisExtent[0], currPosition[dimIndex])
        let otherExtent = getGlobalExtent(coordSys, 1 - dimIndex)
        let cursorOtherValue = (otherExtent[1] + otherExtent[0]) / 2
        var cursorPoint = [cursorOtherValue, cursorOtherValue]
        cursorPoint[dimIndex] = currPosition[dimIndex]

        return AxisPointerUpdatedHandleTransform(
            x: currPosition[0],
            y: currPosition[1],
            rotation: transform.rotation,
            cursorPoint: cursorPoint,
            tooltipOption: [
                "verticalAlign": "middle"
            ]
        )
    }
}

// upstream: const pointerShapeBuilder = { line: ..., shadow: ... }
private func pointerShapeBuilderLine(
    _ axis: SingleAxis,
    _ pixelValue: Double,
    _ thisExtent: [Double],
    _ otherExtent: [Double]
) -> PointerElementOption {
    let targetShape = viewHelper.makeLineShape(
        [pixelValue, otherExtent[0]],
        [pixelValue, otherExtent[1]],
        getPointDimIndex(axis)
    )
    return PointerElementOption(
        type: "Line",
        shape: targetShape,
        subPixelOptimize: true
    )
}

private func pointerShapeBuilderShadow(
    _ axis: SingleAxis,
    _ pixelValue: Double,
    _ thisExtent: [Double],
    _ otherExtent: [Double],
    _ seriesDataIndices: [AxisTriggerDataIndex]?,
    _ ecModel: GlobalModel
) -> PointerElementOption {
    let bandWidth = viewHelper.calcAxisPointerShadowBandWidth(axis, seriesDataIndices, ecModel)
    let span = otherExtent[1] - otherExtent[0]
    let ends = viewHelper.calcAxisPointerShadowEnds(pixelValue, thisExtent, bandWidth)
    let min = ends[0]
    let max = ends[1]
    return PointerElementOption(
        type: "Rect",
        shape: viewHelper.makeRectShape(
            [min, otherExtent[0]],
            [max - min, span],
            getPointDimIndex(axis)
        )
    )
}

private func getPointDimIndex(_ axis: SingleAxis) -> Int {
    return axis.isHorizontal() ? 0 : 1
}

private func getGlobalExtent(_ coordSys: Single, _ dimIndex: Int) -> [Double] {
    let rect = coordSys.getRect()
    return dimIndex == 0
        ? [rect.x, rect.x + rect.width]
        : [rect.y, rect.y + rect.height]
}

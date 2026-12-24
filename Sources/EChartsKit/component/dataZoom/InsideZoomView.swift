// Ported from echarts/src/component/dataZoom/InsideZoomView.ts — keep in sync with upstream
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

import ZRenderKit

// upstream imports:
//   import DataZoomView from './DataZoomView';                  -> `DataZoomView` (sibling)
//   import sliderMove from '../helper/sliderMove';              -> `sliderMove`
//   import * as roams from './roams';                           -> `roams` (sibling)
//   import InsideZoomModel from './InsideZoomModel';            -> `InsideZoomModel` (sibling)
//   import GlobalModel from '../../model/Global';               -> `GlobalModel`
//   import ExtensionAPI from '../../core/ExtensionAPI';         -> `ExtensionAPI`
//   import { bind } from 'zrender/src/core/util';               -> closures
//   import RoamController, {RoamEventParams} from '../helper/RoamController';
//   import { AxisBaseModel } from '../../coord/AxisBaseModel';  -> `AxisBaseModel`
//   import Polar from '../../coord/polar/Polar';                -> `Polar`
//   import SingleAxis from '../../coord/single/SingleAxis';     -> `SingleAxis`
//   import { DataZoomCoordSysMainType, DataZoomReferCoordSysInfo } from './helper'; -> dataZoomHelper.swift


// class InsideZoomView extends DataZoomView
public final class InsideZoomView: DataZoomView {
    // static type = 'dataZoom.inside';
    // type = 'dataZoom.inside';
    public override class var type: String { return "dataZoom.inside" }

    /**
     * 'throttle' is used in this.dispatchAction, so we save range
     * to avoid missing some 'pan' info.
     */
    var range: [Double]?

    public override func render(
        _ dataZoomModel: ComponentModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        super.render(dataZoomModel, ecModel, api, payload)

        guard let dataZoomModel = dataZoomModel as? InsideZoomModel, !dataZoomModel.noTarget() else {
            self._clear()
            return
        }

        // Hence the `throttle` util ensures to preserve command order,
        // here simply updating range all the time will not cause missing
        // any of the the roam change.
        self.range = dataZoomModel.getPercentRange()

        // Reset controllers.
        // note (ownership): the records are kept in a side table of the api, so they hold this view weakly.
        roams.setViewInfoToCoordSysRecord(
            api,
            dataZoomModel,
            DataZoomGetRangeHandlers(
                pan: { [weak self] in self?._pan($0, $1, $2, $3) },
                zoom: { [weak self] in self?._zoom($0, $1, $2, $3) },
                scrollMove: { [weak self] in self?._scrollMove($0, $1, $2, $3) }
            )
        )
    }

    public override func dispose(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        self._clear()
        super.dispose(ecModel, api)
    }

    private func _clear() {
        if let api = self.api, let dataZoomModel = self.dataZoomModel as? InsideZoomModel {
            roams.disposeCoordSysRecordIfNeeded(api, dataZoomModel)
        }
        self.range = nil
    }

    // upstream: const getRangeHandlers: {pan, zoom, scrollMove} & ThisType<InsideZoomView>
    // Swift closures have no `this`, so the three handlers are methods of the view.

    private func _zoom(
        _ coordSysInfo: DataZoomReferCoordSysInfo,
        _ coordSysMainType: DataZoomCoordSysMainType,
        _ controller: RoamController,
        _ e: RoamEventParams
    ) -> [Double]? {
        guard let lastRange = self.range else { return nil }
        var range = lastRange

        // Calculate transform by the first axis.
        guard let axisModel = coordSysInfo.axisModels.first else {
            return nil
        }

        guard let directionInfo = getDirectionInfo(
            coordSysMainType, nil, [e.originX, e.originY], axisModel, controller, coordSysInfo
        ) else {
            return nil
        }
        let percentPoint = (
            directionInfo.signal > 0
                ? (directionInfo.pixelStart + directionInfo.pixelLength - directionInfo.pixel)
                : (directionInfo.pixel - directionInfo.pixelStart)
            ) / directionInfo.pixelLength * (range[1] - range[0]) + range[0]

        let scale = Swift.max(1 / e.scale, 0)
        range[0] = (range[0] - percentPoint) * scale + percentPoint
        range[1] = (range[1] - percentPoint) * scale + percentPoint

        // Restrict range.
        guard let minMaxSpan = self.dataZoomModel?.findRepresentativeAxisProxy()?.getMinMaxSpan() else {
            return nil
        }

        sliderMove(0, &range, [0, 100], .at(0), minMaxSpan.minSpan, minMaxSpan.maxSpan)

        return self._updateRange(lastRange, range)
    }

    private func _pan(
        _ coordSysInfo: DataZoomReferCoordSysInfo,
        _ coordSysMainType: DataZoomCoordSysMainType,
        _ controller: RoamController,
        _ e: RoamEventParams
    ) -> [Double]? {
        return self._makeMove(coordSysInfo, coordSysMainType, controller, e) {
            range, axisModel, coordSysInfo, coordSysMainType, controller, e in
            guard let directionInfo = getDirectionInfo(
                coordSysMainType, [e.oldX, e.oldY], [e.newX, e.newY], axisModel, controller, coordSysInfo
            ) else { return nil }

            return directionInfo.signal
                * (range[1] - range[0])
                * directionInfo.pixel / directionInfo.pixelLength
        }
    }

    private func _scrollMove(
        _ coordSysInfo: DataZoomReferCoordSysInfo,
        _ coordSysMainType: DataZoomCoordSysMainType,
        _ controller: RoamController,
        _ e: RoamEventParams
    ) -> [Double]? {
        return self._makeMove(coordSysInfo, coordSysMainType, controller, e) {
            range, axisModel, coordSysInfo, coordSysMainType, controller, e in
            guard let directionInfo = getDirectionInfo(
                coordSysMainType, [0, 0], [e.scrollDelta, e.scrollDelta], axisModel, controller, coordSysInfo
            ) else { return nil }
            return directionInfo.signal * (range[1] - range[0]) * e.scrollDelta
        }
    }

    // upstream: function makeMover(getPercentDelta) { return function (this: InsideZoomView, ...) {...} }
    private func _makeMove(
        _ coordSysInfo: DataZoomReferCoordSysInfo,
        _ coordSysMainType: DataZoomCoordSysMainType,
        _ controller: RoamController,
        _ e: RoamEventParams,
        _ getPercentDelta: (
            _ range: [Double],
            _ axisModel: AxisBaseModel,
            _ coordSysInfo: DataZoomReferCoordSysInfo,
            _ coordSysMainType: DataZoomCoordSysMainType,
            _ controller: RoamController,
            _ e: RoamEventParams
        ) -> Double?
    ) -> [Double]? {
        guard let lastRange = self.range else { return nil }
        var range = lastRange

        // Calculate transform by the first axis.
        guard let axisModel = coordSysInfo.axisModels.first else {
            return nil
        }

        guard let percentDelta = getPercentDelta(
            range, axisModel, coordSysInfo, coordSysMainType, controller, e
        ) else {
            return nil
        }

        sliderMove(percentDelta, &range, [0, 100], .all)

        return self._updateRange(lastRange, range)
    }

    // The common end of the handlers of upstream.
    private func _updateRange(_ lastRange: [Double], _ range: [Double]) -> [Double]? {
        // upstream continues with NaN when the coordinate system has no size, and the window is lost.
        guard range[0].isFinite && range[1].isFinite else { return nil }

        self.range = range

        if lastRange[0] != range[0] || lastRange[1] != range[1] {
            return range
        }
        return nil
    }
}

// upstream: interface DataZoomGetRangeHandler<T>
typealias DataZoomGetRangeHandler = (
    _ coordSysInfo: DataZoomReferCoordSysInfo,
    _ coordSysMainType: DataZoomCoordSysMainType,
    _ controller: RoamController,
    _ e: RoamEventParams
) -> [Double]?

// upstream: type DataZoomGetRangeHandlers = typeof getRangeHandlers;
struct DataZoomGetRangeHandlers {
    let pan: DataZoomGetRangeHandler
    let zoom: DataZoomGetRangeHandler
    let scrollMove: DataZoomGetRangeHandler

    // upstream: `getRange[eventName]`
    subscript(_ eventName: String) -> DataZoomGetRangeHandler? {
        switch eventName {
        case "pan": return pan
        case "zoom": return zoom
        case "scrollMove": return scrollMove
        default: return nil
        }
    }
}

private struct DirectionInfo {
    var pixel: Double
    var pixelLength: Double
    var pixelStart: Double
    var signal: Double
}

// upstream: const getDirectionInfo: Record<'grid' | 'polar' | 'singleAxis', GetDirectionInfo>
// nil if the coordinate system is not built, e.g. because it was removed since the last render.
private func getDirectionInfo(
    _ coordSysMainType: DataZoomCoordSysMainType,
    _ oldPoint: [Double]?,
    _ newPoint: [Double],
    _ axisModel: AxisBaseModel,
    _ controller: RoamController,
    _ coordSysInfo: DataZoomReferCoordSysInfo
) -> DirectionInfo? {
    guard let axis = axisModel.axis as? Axis,
          let coordinateSystem = (coordSysInfo.model as? CoordinateSystemHostModel)?.coordinateSystem else {
        return nil
    }

    switch coordSysMainType {

    case "grid":
        guard let rect = coordinateSystem.getRect() else { return nil }
        let oldPoint = oldPoint ?? [0, 0]

        if axis.dim == "x" {
            return DirectionInfo(
                pixel: newPoint[0] - oldPoint[0],
                pixelLength: rect.width,
                pixelStart: rect.x,
                signal: axis.inverse ? 1 : -1
            )
        }
        else { // axis.dim === 'y'
            return DirectionInfo(
                pixel: newPoint[1] - oldPoint[1],
                pixelLength: rect.height,
                pixelStart: rect.y,
                signal: axis.inverse ? -1 : 1
            )
        }

    case "polar":
        guard let polar = coordinateSystem as? Polar else { return nil }
        let radiusExtent = polar.getRadiusAxis().getExtent()
        let angleExtent = polar.getAngleAxis().getExtent()

        let oldPoint = oldPoint.map { polar.pointToCoord($0) } ?? [0, 0]
        let newPoint = polar.pointToCoord(newPoint)

        if axisModel.mainType == "radiusAxis" {
            return DirectionInfo(
                pixel: newPoint[0] - oldPoint[0],
                // ret.pixelLength = Math.abs(radiusExtent[1] - radiusExtent[0]);
                // ret.pixelStart = Math.min(radiusExtent[0], radiusExtent[1]);
                pixelLength: radiusExtent[1] - radiusExtent[0],
                pixelStart: radiusExtent[0],
                signal: axis.inverse ? 1 : -1
            )
        }
        else { // 'angleAxis'
            return DirectionInfo(
                pixel: newPoint[1] - oldPoint[1],
                // ret.pixelLength = Math.abs(angleExtent[1] - angleExtent[0]);
                // ret.pixelStart = Math.min(angleExtent[0], angleExtent[1]);
                pixelLength: angleExtent[1] - angleExtent[0],
                pixelStart: angleExtent[0],
                signal: axis.inverse ? -1 : 1
            )
        }

    case "singleAxis":
        guard let rect = coordinateSystem.getRect() else { return nil }

        let oldPoint = oldPoint ?? [0, 0]

        if (axis as? SingleAxis)?.orient == .horizontal {
            return DirectionInfo(
                pixel: newPoint[0] - oldPoint[0],
                pixelLength: rect.width,
                pixelStart: rect.x,
                signal: axis.inverse ? 1 : -1
            )
        }
        else { // 'vertical'
            return DirectionInfo(
                pixel: newPoint[1] - oldPoint[1],
                pixelLength: rect.height,
                pixelStart: rect.y,
                signal: axis.inverse ? -1 : 1
            )
        }

    default:
        return nil
    }
}

// export default InsideZoomView; -> `public final class InsideZoomView` above.

// Ported from echarts/src/chart/helper/Polyline.ts — keep in sync with upstream.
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

// upstream: class Polyline extends graphic.Group — `Polyline` is the shape in Swift.
public final class PolylineGroup: Group, LineLike {
    public init(_ lineData: SeriesData, _ idx: Int, _ seriesScope: LineDrawSeriesScope?) {
        super.init()
        self._createPolyline(lineData, idx, seriesScope)
    }

    private func _createPolyline(_ lineData: SeriesData, _ idx: Int, _ seriesScope: LineDrawSeriesScope?) {
        // let seriesModel = lineData.hostModel;
        let points = polylineGroupPoints(lineData, idx, seriesScope?.toPixel)

        var shape = PolylineShape()
        shape.points = points.map { VectorArray($0[0], $0[1]) }
        let line = Polyline(["shape": shape as PathShape])
        line.name = "line"

        _ = self.add(line)

        self._updateCommonStl(lineData, idx, seriesScope)
    }

    public func updateData(_ lineData: SeriesData, _ idx: Int, _ seriesScope: LineDrawSeriesScope?) {
        let seriesModel = lineData.hostModel

        guard let line = self.childAt(0) as? Polyline else { return }
        updateProps(
            line, ["shape": ["points": polylineGroupPoints(lineData, idx, seriesScope?.toPixel)] as [String: Any]],
            seriesModel, idx
        )

        self._updateCommonStl(lineData, idx, seriesScope)
    }

    private func _updateCommonStl(_ lineData: SeriesData, _ idx: Int, _ seriesScope: LineDrawSeriesScope?) {
        guard let line = self.childAt(0) as? Polyline else { return }
        let itemModel = lineData.getItemModel(idx)


        var emphasisLineStyle = seriesScope?.emphasisLineStyle
        var focus = seriesScope?.focus
        var blurScope = seriesScope?.blurScope
        var emphasisDisabled = seriesScope?.emphasisDisabled ?? false


        if seriesScope == nil || lineData.hasItemOption {
            let emphasisModel = itemModel.getModel("emphasis")
            emphasisLineStyle = emphasisModel.getModel("lineStyle").getLineStyle()
            emphasisDisabled = number.jsTruthy(emphasisModel.get("disabled"))
            focus = emphasisModel.get("focus")
            blurScope = (emphasisModel.get("blurScope") as? String).flatMap { BlurScope(rawValue: $0) }
        }
        line.useStyle(barStyleFromDict(lineData.getItemVisual(idx, "style")))
        line.pathStyle.fill = nil
        line.pathStyle.strokeNoScale = true

        let lineEmphasisState = line.ensureState("emphasis")
        lineEmphasisState.style = emphasisLineStyle

        EChartsKit.states.toggleHoverEmphasis(self, focus, blurScope, emphasisDisabled)
    }

    public func updateLayout(_ lineData: SeriesData, _ idx: Int, _ toPixel: (([Double]) -> [Double])?) {
        guard let polyline = self.childAt(0) as? Polyline else { return }
        _ = polyline.stopAnimation()
        var shape = (polyline.shape as? PolylineShape) ?? PolylineShape()
        shape.points = polylineGroupPoints(lineData, idx, toPixel).map { VectorArray($0[0], $0[1]) }
        _ = polyline.setShape(shape)
    }

}

// A canvas skips points that are not finite, Core Graphics does not.
func polylineGroupPoints(_ lineData: SeriesData, _ idx: Int, _ toPixel: (([Double]) -> [Double])?) -> [[Double]] {
    return eclinePoints(lineData, idx, toPixel).filter { $0.count >= 2 && $0[0].isFinite && $0[1].isFinite }
}

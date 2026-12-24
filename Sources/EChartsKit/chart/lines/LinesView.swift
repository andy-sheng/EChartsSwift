// Ported from echarts/src/chart/lines/LinesView.ts — keep in sync with upstream.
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

// upstream imports:
//   import LineDraw from '../helper/LineDraw';            -> LineDraw (chart/helper/LineDraw.swift).
//   import EffectLine from '../helper/EffectLine';        -> EffectLine (chart/helper/EffectLine.swift).
//   import Line from '../helper/Line';                    -> ECLine (chart/helper/ECLine.swift), the default of LineDraw.
//   import Polyline from '../helper/Polyline';            -> PolylineGroup (chart/helper/PolylineGroup.swift).
//   import EffectPolyline from '../helper/EffectPolyline';-> EffectPolyline (chart/helper/EffectPolyline.swift).
//   import LargeLineDraw from '../helper/LargeLineDraw';  -> LargeLineDraw (chart/helper/LargeLineDraw.swift).
//   import linesLayout from './linesLayout';              -> chart/lines/linesLayout.swift, used by `updateTransform`.
//   import {createClipPath} from '../helper/createClipPathFromCoordSys';
//       -> createClipPathFromCoordSys, see `applyClipPath`.
//   import ChartView from '../../view/Chart';             -> ChartView (view/Chart.swift).
//   import LinesSeriesModel from './LinesSeries';         -> LinesSeries.swift.
//   import GlobalModel from '../../model/Global';         -> GlobalModel.
//   import ExtensionAPI from '../../core/ExtensionAPI';   -> ExtensionAPI.
//   import CanvasPainter from 'zrender/src/canvas/Painter';   -> see `EChartsView._setupLinesEffectLayers`.
//   import { StageHandlerProgressParams, StageHandlerProgressExecutor } from '../../util/types';
//       -> util/types.swift.
//   import SeriesData from '../../data/SeriesData';       -> SeriesData.
//   import type Polar from '../../coord/polar/Polar';     -> Polar.
//   import type Cartesian2D from '../../coord/cartesian/Cartesian2D';   -> Cartesian2D.
//   import Element from 'zrender/src/Element';            -> Element.
//   import { getIncrementalId } from '../../util/model';  -> unused, see the TODO at `updateTransform`.
//   import { getCurrentCanvasPainter } from '../../util/graphic';   -> unused, see `EChartsView._setupLinesEffectLayers`.
//   import { ILineDraw } from '../helper/baseDraw';       -> not ported, see `_lineDraw`.

// upstream: class LinesView extends ChartView
open class LinesView: ChartView {

    // upstream: static readonly type = 'lines';  /  readonly type = LinesView.type;
    //   The base `ChartView.type` is a settable stored `var` (default "chart"), so it is assigned in
    //   `init` (can't override a read-write stored property with a read-only computed one) — same
    //   convention as ScatterView.
    public static let type = "lines"

    public override init() {
        super.init()
        self.type = LinesView.type
    }

    // upstream fields: _lastZlevel / _finished / _lineDraw / _hasEffet / _isPolyline / _isLargeDraw.
    //   `_finished` belongs to the incremental rendering (see the TODO at `updateTransform`), `_lastZlevel` to
    //   the motion blur of the layer, which the host sets.
    //   `ILineDraw` is not ported, so the two kinds of draw have a field each. One of them is set.
    private var _lineDraw: LineDraw?
    private var _largeLineDraw: LargeLineDraw?

    private var _hasEffet = false
    private var _isPolyline = false
    private var _isLargeDraw = false

    // upstream: render(seriesModel: LinesSeriesModel, ecModel: GlobalModel, api: ExtensionAPI)
    open override func render(
        _ seriesModel: SeriesModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        let data = seriesModel.getData()

        self._updateLineDraw(data, seriesModel)

        // `configLayer` motion-blur (the trail effect's `lastFrameAlpha`) is applied by the
        //   live host (EChartsView._setupLinesEffectLayers).

        if let largeLineDraw = self._largeLineDraw {
            largeLineDraw.updateData(data)
        }
        else {
            self._lineDraw?.updateData(data)
        }

        applyClipPath(seriesModel)
    }

    // upstream:
    //   const clipPath = seriesModel.get('clip', true) && createClipPath(
    //       (seriesModel.coordinateSystem as Polar | Cartesian2D), false, seriesModel
    //   );
    //   if (clipPath) { this.group.setClipPath(clipPath); } else { this.group.removeClipPath(); }
    private func applyClipPath(_ seriesModel: SeriesModel) {
        let clip = number.jsTruthy(seriesModel.get("clip", true))
        let clipPath: Path? = clip
            ? createClipPath(seriesModel.coordinateSystem, false, seriesModel)
            : nil
        if let clipPath = clipPath {
            self.group.setClipPath(clipPath)
        }
        else {
            self.group.removeClipPath()
        }
    }

    private func _updateLineDraw(_ data: SeriesData, _ seriesModel: SeriesModel) {
        let hasEffect = self._showEffect(seriesModel)
        let isPolyline = number.jsTruthy(seriesModel.get("polyline"))
        let isLargeDraw = seriesModel.pipelineContext?.large ?? false

        if __DEV__ {
            if hasEffect && isLargeDraw {
                log.warn("Large lines not support effect")
            }
        }
        if (self._lineDraw == nil && self._largeLineDraw == nil)
            || hasEffect != self._hasEffet
            || isPolyline != self._isPolyline
            || isLargeDraw != self._isLargeDraw
        {
            self._removeLineDraw()
            if isLargeDraw {
                self._largeLineDraw = LargeLineDraw()
            }
            else {
                self._lineDraw = LineDraw(
                    isPolyline
                        ? (hasEffect ? { EffectPolyline($0, $1, $2) } : { PolylineGroup($0, $1, $2) })
                        : (hasEffect ? { EffectLine($0, $1, $2) } : { ECLine($0, $1, $2) })
                )
            }
            self._hasEffet = hasEffect
            self._isPolyline = isPolyline
            self._isLargeDraw = isLargeDraw
        }

        _ = self.group.add(self._largeLineDraw?.group ?? self._lineDraw?.group)
    }

    // `lineDraw.remove()` of upstream leaves the empty group of the old draw in the group of the view.
    private func _removeLineDraw() {
        if let lineDraw = self._lineDraw {
            lineDraw.remove()
            _ = self.group.remove(lineDraw.group)
        }
        if let largeLineDraw = self._largeLineDraw {
            largeLineDraw.remove()
            _ = self.group.remove(largeLineDraw.group)
        }
        self._lineDraw = nil
        self._largeLineDraw = nil
    }

    private func _showEffect(_ seriesModel: SeriesModel) -> Bool {
        return number.jsTruthy(seriesModel.get(["effect", "show"]))
    }

    // TODO: incrementalPrepareRender / incrementalRender / eachRendered are not ported: nothing calls them
    //   (`ECharts.renderSeries` calls `ChartView.render` directly).

    // upstream: updateTransform(seriesModel: LinesSeriesModel, ecModel: GlobalModel, api: ExtensionAPI)
    open override func updateTransform(
        _ seriesModel: SeriesModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) -> Bool? {
        let data = seriesModel.getData()
        let pipelineContext = seriesModel.pipelineContext

        // upstream also tests `!this._finished`, see above.
        guard let lineDraw = self._lineDraw,
              !(pipelineContext?.large ?? false), !(pipelineContext?.progressiveRender ?? false)
        else {
            return true
        }
        // TODO Use same logic with ScatterView.
        // Manually update layout
        let res = linesLayout.reset?(seriesModel, ecModel, api, payload) as? StageHandlerProgressExecutor
        if let progress = res?.progress {
            let count = data.count()
            var cursor = 0
            progress(
                StageHandlerProgressParams(start: 0, end: Double(count), count: Double(count), next: {
                    guard cursor < count else { return nil }
                    defer { cursor += 1 }
                    return Double(cursor)
                }),
                data
            )
        }

        // Not in large mode
        lineDraw.updateLayout()

        // `_clearLayer` (motion blur) belongs to the host, see `remove`.
        return false
    }

    // upstream: remove(ecModel, api) { this._lineDraw && this._lineDraw.remove(); this._lineDraw = null; this._clearLayer(api); }
    open override func remove(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        // _clearLayer (canvas motion-blur layer clear) is host-managed (EChartsView configLayer).
        self._removeLineDraw()
    }

    // upstream: dispose(ecModel, api) { this.remove(ecModel, api); }
    open override func dispose(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        self.remove(ecModel, api)
    }
}

// export default LinesView;  -> `open class LinesView` above.

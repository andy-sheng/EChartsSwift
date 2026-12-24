// Ported from echarts/src/chart/helper/EffectPolyline.ts — keep in sync with upstream.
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
//   import Polyline from './Polyline';                  -> `PolylineGroup` (chart/helper/PolylineGroup.swift).
//   import EffectLine, {ECSymbolOnEffectLine} from './EffectLine';
//   import * as vec2 from 'zrender/src/core/vector';    -> `effectDist` (EffectLine.swift).

// upstream: class EffectPolyline extends EffectLine
public final class EffectPolyline: EffectLine {
    private var _lastFrame = 0
    private var _lastFramePercent: Double = 0
    private var _length: Double = 0

    private var _points: [[Double]] = []
    private var _offsets: [Double]?

    // Override
    override func createLine(_ lineData: SeriesData, _ idx: Int, _ seriesScope: LineDrawSeriesScope?) -> LineLike {
        return PolylineGroup(lineData, idx, seriesScope)
    }

    override func _linePoints(_ lineData: SeriesData, _ idx: Int, _ toPixel: (([Double]) -> [Double])?) -> [[Double]] {
        return polylineGroupPoints(lineData, idx, toPixel)
    }

    // Override
    override func _updateAnimationPoints(_ points: [[Double]]) {
        self._points = points
        var accLenArr = [0.0]
        var len = 0.0
        for i in 1..<max(points.count, 1) {
            let p1 = points[i - 1]
            let p2 = points[i]
            len += effectDist(p1, p2)
            accLenArr.append(len)
        }
        if len == 0 {
            self._length = 0
            // upstream keeps the offsets of the last points here, which may be a longer list.
            self._offsets = nil
            return
        }

        for i in 0..<accLenArr.count {
            accLenArr[i] /= len
        }
        self._offsets = accLenArr
        self._length = len
    }

    // Override
    override func _getLineLength() -> Double {
        return self._length
    }

    // Override
    override func _updateSymbolPosition(_ symbolEl: Displayable) {
        let t = self.__t <= 1 ? self.__t : 2 - self.__t
        let points = self._points
        let len = points.count

        guard let offsets = self._offsets else {
            // Has length 0
            return
        }

        // An update can leave the line with fewer points.
        let lastFrame = min(self._lastFrame, len - 1)
        var frame: Int

        if t < self._lastFramePercent {
            // Start from the next frame
            // PENDING start from lastFrame ?
            let start = min(lastFrame + 1, len - 1)
            frame = start
            while frame > 0 {
                if offsets[frame] <= t {
                    break
                }
                frame -= 1
            }
            // PENDING really need to do this ?
            frame = min(frame, len - 2)
        }
        else {
            frame = lastFrame
            while frame < len {
                if offsets[frame] > t {
                    break
                }
                frame += 1
            }
            frame = max(min(frame - 1, len - 2), 0)
        }

        let p = (t - offsets[frame]) / (offsets[frame + 1] - offsets[frame])
        let p0 = points[frame]
        let p1 = points[frame + 1]
        symbolEl.x = p0[0] * (1 - p) + p * p1[0]
        symbolEl.y = p0[1] * (1 - p) + p * p1[1]

        let tx = self.__t <= 1 ? p1[0] - p0[0] : p0[0] - p1[0]
        let ty = self.__t <= 1 ? p1[1] - p0[1] : p0[1] - p1[1]
        symbolEl.rotation = -atan2(ty, tx) - Double.pi / 2

        self._lastFrame = frame
        self._lastFramePercent = t

        symbolEl.ignore = false
    }

}

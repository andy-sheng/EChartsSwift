// Ported from echarts/src/chart/helper/EffectLine.ts — keep in sync with upstream.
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

/**
 * Provide effect for line
 */

import Foundation
import ZRenderKit

// upstream imports:
//   import Line from './Line';                          -> `ECLine` (chart/helper/ECLine.swift).
//   import {createSymbol} from '../../util/symbol';     -> `symbol.createSymbol`.
//   import * as vec2 from 'zrender/src/core/vector';    -> `effectDist` below.
//   import * as curveUtil from 'zrender/src/core/curve'; -> `curve`.

// upstream: class EffectLine extends graphic.Group
//   the fields that upstream puts on the symbol (`__t`, `__lastT`, `__p1`, `__p2`, `__cp1`) are
//   here. A group has one symbol.
open class EffectLine: Group, LineLike {

    private var _symbolType: String?

    private var _period: Double?

    private var _loop: Bool?

    private var _roundTrip: Bool?

    private var _symbolScale: (Double, Double) = (1, 1)

    fileprivate(set) var __t: Double = 0
    private var __lastT: Double?
    private var __p1: [Double] = [0, 0]
    private var __p2: [Double] = [0, 0]
    private var __cp1: [Double] = [0, 0]

    public init(_ lineData: SeriesData, _ idx: Int, _ seriesScope: LineDrawSeriesScope?) {
        super.init()
        _ = self.add(self.createLine(lineData, idx, seriesScope))

        self._updateEffectSymbol(lineData, idx, seriesScope?.toPixel)
    }

    func createLine(_ lineData: SeriesData, _ idx: Int, _ seriesScope: LineDrawSeriesScope?) -> LineLike {
        return ECLine(lineData, idx, seriesScope)
    }

    private func _updateEffectSymbol(_ lineData: SeriesData, _ idx: Int, _ toPixel: (([Double]) -> [Double])?) {
        let itemModel = lineData.getItemModel(idx)
        let effectModel = itemModel.getModel("effect")
        let size = symbol.normalizeSymbolSize(effectModel.get("symbolSize") ?? 0)
        let symbolType = effectModel.get("symbol") as? String

        let lineStyle = lineData.getItemVisual(idx, "style") as? [String: Any]
        let effectColor = effectModel.get("color")
        let color = zrPaintFromStyleValue(number.jsTruthy(effectColor) ? effectColor : lineStyle?["stroke"])
        var symbolEl = self.childAt(1) as? Displayable

        if self._symbolType != symbolType {
            // Remove previous
            if let symbolEl = symbolEl { _ = self.remove(symbolEl) }

            symbolEl = symbolType.flatMap { symbol.createSymbol($0, -0.5, -0.5, 1, 1, color) as? Displayable }
            symbolEl?.z2 = 100
            symbolEl?.culling = true
            symbolEl?.name = "effectSymbol"

            _ = self.add(symbolEl)
        }

        // Symbol may be removed if loop is false
        guard let symbolEl = symbolEl else {
            return
        }

        // Shadow color is same with color in default
        if case .string(let shadowColor)? = color { _ = symbolEl.setStyle("shadowColor", shadowColor) }
        let itemStyle = effectModel.getItemStyle(["color"])
        if let path = symbolEl as? Path {
            path.setStyle(barStyleFromDict(itemStyle))
        } else {
            _ = symbolEl.attr(["style": itemStyle])
        }

        symbolEl.scaleX = size.0
        symbolEl.scaleY = size.1

        if let color = color { (symbolEl as? ECSymbol)?.setColor(color, nil) }

        self._symbolType = symbolType
        self._symbolScale = size

        self._updateEffectAnimation(lineData, effectModel, idx, toPixel)
    }

    private func _updateEffectAnimation(
        _ lineData: SeriesData,
        _ effectModel: Model,
        _ idx: Int,
        _ toPixel: (([Double]) -> [Double])?
    ) {
        guard let symbolEl = self.childAt(1) as? Displayable else {
            return
        }

        let points = self._linePoints(lineData, idx, toPixel)

        var period = (number.optionNumber(effectModel.get("period")) ?? 0) * 1000
        let loop = number.jsTruthy(effectModel.get("loop"))
        let roundTrip = number.jsTruthy(effectModel.get("roundTrip"))
        let constantSpeed = number.optionNumber(effectModel.get("constantSpeed")) ?? 0

        // Ignore when updating
        symbolEl.ignore = true

        self._updateAnimationPoints(points)

        if constantSpeed > 0 {
            period = self._getLineLength() / constantSpeed * 1000
        }

        if period != self._period || loop != self._loop || roundTrip != self._roundTrip {
            _ = symbolEl.stopAnimation()
            var delayNum: Double
            if let delay = effectModel.get("delay") as? AnimationDelayCallback {
                delayNum = delay(Double(idx), nil)
            }
            else {
                delayNum = number.optionNumber(effectModel.get("delay"))
                    ?? (Double(idx) / Double(lineData.count()) * period / 3)
            }
            if self.__t > 0 {
                delayNum = -period * self.__t
            }

            self._animateSymbol(symbolEl, period, delayNum, loop, roundTrip)
        }

        self._period = period
        self._loop = loop
        self._roundTrip = roundTrip
    }

    private func _animateSymbol(
        _ symbolEl: Displayable, _ period: Double, _ delayNum: Double, _ loop: Bool, _ roundTrip: Bool
    ) {
        guard period > 0, period.isFinite, delayNum.isFinite else { return }
        self.__t = 0
        // `__t` is not a property that an animator can set in Swift. The clip has no track, and its
        //   progress is `__t` of upstream divided by the last value.
        let animator = symbolEl.animate("", loop)
            .duration(roundTrip ? period * 2 : period)
            .delay(delayNum)
            .during { [weak self, weak symbolEl] _, percent in
                guard let self = self, let symbolEl = symbolEl else { return }
                self.__t = percent * (roundTrip ? 2 : 1)
                self._updateSymbolPosition(symbolEl)
            }
        if !loop {
            animator.done { [weak self, weak symbolEl] in
                if let symbolEl = symbolEl { _ = self?.remove(symbolEl) }
            }
        }
        animator.start()
    }

    func _linePoints(_ lineData: SeriesData, _ idx: Int, _ toPixel: (([Double]) -> [Double])?) -> [[Double]] {
        return eclinePoints(lineData, idx, toPixel)
    }

    func _getLineLength() -> Double {
        // Not so accurate
        return effectDist(self.__p1, self.__cp1)
            + effectDist(self.__cp1, self.__p2)
    }

    func _updateAnimationPoints(_ points: [[Double]]) {
        self.__p1 = points[0]
        self.__p2 = points[1]
        self.__cp1 = points.count > 2 ? points[2] : [
            (points[0][0] + points[1][0]) / 2,
            (points[0][1] + points[1][1]) / 2
        ]
    }

    public func updateData(_ lineData: SeriesData, _ idx: Int, _ seriesScope: LineDrawSeriesScope?) {
        (self.childAt(0) as? LineLike)?.updateData(lineData, idx, seriesScope)
        self._updateEffectSymbol(lineData, idx, seriesScope?.toPixel)
    }

    func _updateSymbolPosition(_ symbolEl: Displayable) {
        let p1 = self.__p1
        let p2 = self.__p2
        let cp1 = self.__cp1
        let t = self.__t <= 1 ? self.__t : 2 - self.__t
        let lastPos = [symbolEl.x, symbolEl.y]
        var pos = [
            curve.quadraticAt(p1[0], cp1[0], p2[0], t),
            curve.quadraticAt(p1[1], cp1[1], p2[1], t)
        ]

        // Tangent
        let tx = self.__t <= 1 ? curve.quadraticDerivativeAt(p1[0], cp1[0], p2[0], t)
            : curve.quadraticDerivativeAt(p2[0], cp1[0], p1[0], 1 - t)
        let ty = self.__t <= 1 ? curve.quadraticDerivativeAt(p1[1], cp1[1], p2[1], t)
            : curve.quadraticDerivativeAt(p2[1], cp1[1], p1[1], 1 - t)


        symbolEl.rotation = -atan2(ty, tx) - Double.pi / 2
        // enable continuity trail for 'line', 'rect', 'roundRect' symbolType
        if self._symbolType == "line" || self._symbolType == "rect" || self._symbolType == "roundRect" {
            if let lastT = self.__lastT, lastT < self.__t {
                symbolEl.scaleY = effectDist(lastPos, pos) * 1.05
                // make sure the last segment render within endPoint
                if t == 1 {
                    pos[0] = lastPos[0] + (pos[0] - lastPos[0]) / 2
                    pos[1] = lastPos[1] + (pos[1] - lastPos[1]) / 2
                }
            }
            else if self.__lastT == 1 {
                // After first loop, symbol.__t does NOT start with 0, so connect p1 to pos directly.
                symbolEl.scaleY = 2 * effectDist(p1, pos)
            }
            else {
                symbolEl.scaleY = self._symbolScale.1
            }
        }
        self.__lastT = self.__t
        symbolEl.ignore = false
        symbolEl.x = pos[0]
        symbolEl.y = pos[1]
    }


    public func updateLayout(_ lineData: SeriesData, _ idx: Int, _ toPixel: (([Double]) -> [Double])?) {
        (self.childAt(0) as? LineLike)?.updateLayout(lineData, idx, toPixel)

        let effectModel = lineData.getItemModel(idx).getModel("effect")
        self._updateEffectAnimation(lineData, effectModel, idx, toPixel)
    }
}

// vec2.dist
func effectDist(_ a: [Double], _ b: [Double]) -> Double {
    return hypot(a[0] - b[0], a[1] - b[1])
}

// Ported from echarts/src/chart/helper/LineDraw.ts — keep in sync with upstream.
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
//   import * as graphic from '../../util/graphic';   -> `Group`.
//   import LineGroup from './Line';                   -> `ECLine` (chart/helper/ECLine.swift).
//   import { getLabelStatesModels } from '../../label/labelStyle';   -> `labelStyle.getLabelStatesModels`.
//   import { ILineDraw, ListForLineDraw } from './baseDraw';         -> note: `baseDraw` NOT ported;
//       `ListForLineDraw` is just `SeriesData` here, and `ILineDraw` collapses onto the concrete class.

// upstream: interface LineLike extends graphic.Group
//   for `toPixel` see `LineDrawSeriesScope`.
public protocol LineLike: Group {
    func updateData(_ lineData: SeriesData, _ idx: Int, _ seriesScope: LineDrawSeriesScope?)
    func updateLayout(_ lineData: SeriesData, _ idx: Int, _ toPixel: (([Double]) -> [Double])?)
}

/// upstream `LineLikeCtor` — the per-edge element factory (default `ECLine`).
public typealias LineLikeCtor = (SeriesData, Int, LineDrawSeriesScope?) -> LineLike

// upstream: class LineDraw implements ILineDraw
//   Conforms to `MarkerDraw` (component/marker/MarkerView.swift) so MarkLineView can host it in the
//   inherited `markerGroupMap: HashMap<MarkerDraw>` (it only needs `var group: Group`).
public final class LineDraw: MarkerDraw {

    // group = new graphic.Group();
    public let group = Group()

    private let _LineCtor: LineLikeCtor
    private var _lineData: SeriesData?
    private var _seriesScope: LineDrawSeriesScope?
    private var _toPixel: (([Double]) -> [Double])?
    private var _progressiveEls: [LineLike]?

    // upstream: constructor(LineCtor?) { this._LineCtor = LineCtor || LineGroup; }
    public init(_ lineCtor: LineLikeCtor? = nil) {
        self._LineCtor = lineCtor ?? { data, idx, scope in ECLine(data, idx, scope) }
    }

    // upstream: updateData(lineData)
    //   for `toPixel` see `LineDrawSeriesScope`.
    public func updateData(_ lineData: SeriesData, _ toPixel: (([Double]) -> [Double])? = nil) {
        // Remove progressive els.
        self._progressiveEls = nil

        let group = self.group

        let oldLineData = self._lineData
        self._lineData = lineData

        // There is no oldLineData only when first rendering (or switching stream→normal), where
        //   previous elements should be removed.
        if oldLineData == nil {
            _ = group.removeAll()
        }

        var seriesScope = makeLineDrawSeriesScope(lineData)
        seriesScope.toPixel = toPixel
        self._toPixel = toPixel

        lineData.diff(oldLineData)
            .add({ [weak self] idx in
                self?._doAdd(lineData, idx, seriesScope)
            })
            .update({ [weak self] newIdx, oldIdx in
                self?._doUpdate(oldLineData, lineData, oldIdx, newIdx, seriesScope)
            })
            .remove({ oldIdx in
                if let el = oldLineData?.getItemGraphicEl(oldIdx) {
                    _ = group.remove(el)
                }
            })
            .execute()
    }

    // upstream: updateLayout()
    public func updateLayout() {
        guard let lineData = self._lineData else { return }
        lineData.eachItemGraphicEl({ el, idx in
            (el as? LineLike)?.updateLayout(lineData, idx, self._toPixel)
        })
    }

    // upstream: incrementalPrepareUpdate(lineData)
    public func incrementalPrepareUpdate(_ lineData: SeriesData) {
        self._seriesScope = makeLineDrawSeriesScope(lineData)
        self._lineData = nil
        _ = self.group.removeAll()
    }

    // upstream: incrementalUpdate(taskParams, lineData, incrementalId)
    public func incrementalUpdate(
        _ taskParams: StageHandlerProgressParams, _ lineData: SeriesData,
        _ incrementalId: Double
    ) {
        self._progressiveEls = []

        // upstream: function updateIncrementalAndHover(el)
        // HOVER_LAYER_FOR_INCREMENTAL === 2 (util/graphic.ts) is not ported as a named
        //   constant; inlined here (same substitute as SymbolDraw).
        func updateIncrementalAndHover(_ el: Element) -> Bool {
            if !el.isGroup && !isEffectObject(el) {
                (el as? Displayable)?.incremental = incrementalId
                el.ensureState("emphasis").hoverLayer = 2
            }
            return false
        }

        let start = Int(taskParams.start)
        let end = Int(taskParams.end)
        for idx in start..<end {
            let itemLayout = lineData.getItemLayout(idx)
            if lineNeedsDraw(itemLayout) {
                let el = self._LineCtor(lineData, idx, self._seriesScope)
                _ = el.traverse(updateIncrementalAndHover)
                _ = self.group.add(el)
                lineData.setItemGraphicEl(idx, el)
                self._progressiveEls?.append(el)
            }
        }
    }

    // upstream: remove() { this.group.removeAll(); }
    public func remove() {
        _ = self.group.removeAll()
    }

    // upstream: eachRendered(cb)
    public func eachRendered(_ cb: (_ el: Element) -> Bool) {
        traverseElements(self._progressiveEls ?? [self.group], cb)
    }

    // upstream: _doAdd(lineData, idx, seriesScope)
    private func _doAdd(_ lineData: SeriesData, _ idx: Int, _ seriesScope: LineDrawSeriesScope) {
        if !lineNeedsDraw(eclinePoints(lineData, idx, seriesScope.toPixel)) {
            return
        }
        let el = self._LineCtor(lineData, idx, seriesScope)
        lineData.setItemGraphicEl(idx, el)
        _ = self.group.add(el)
    }

    // upstream: _doUpdate(oldLineData, newLineData, oldIdx, newIdx, seriesScope)
    private func _doUpdate(
        _ oldLineData: SeriesData?, _ newLineData: SeriesData,
        _ oldIdx: Int, _ newIdx: Int, _ seriesScope: LineDrawSeriesScope
    ) {
        var itemEl = oldLineData?.getItemGraphicEl(oldIdx) as? LineLike

        if !lineNeedsDraw(eclinePoints(newLineData, newIdx, seriesScope.toPixel)) {
            if let itemEl = itemEl { _ = self.group.remove(itemEl) }
            return
        }

        if itemEl == nil {
            itemEl = self._LineCtor(newLineData, newIdx, seriesScope)
        } else {
            itemEl!.updateData(newLineData, newIdx, seriesScope)
        }

        newLineData.setItemGraphicEl(newIdx, itemEl)
        _ = self.group.add(itemEl)
    }
}

private func isEffectObject(_ el: Element) -> Bool {
    return !el.animators.isEmpty
}

// upstream: function makeSeriesScope(lineData): LineDrawSeriesScope
//   Renamed (SymbolDraw already owns a file-scope `makeSeriesScope(SeriesData) -> SymbolDrawSeriesScope`
//   in the same module; overloading a free function by return type alone is ambiguous in Swift).
func makeLineDrawSeriesScope(_ lineData: SeriesData) -> LineDrawSeriesScope {
    var scope = LineDrawSeriesScope()
    guard let hostModel = lineData.hostModel else { return scope }
    let emphasisModel = hostModel.getModel("emphasis")
    scope.lineStyle = hostModel.getModel("lineStyle").getLineStyle()
    scope.emphasisLineStyle = emphasisModel.getModel(["lineStyle"]).getLineStyle()
    scope.blurLineStyle = hostModel.getModel(["blur", "lineStyle"]).getLineStyle()
    scope.selectLineStyle = hostModel.getModel(["select", "lineStyle"]).getLineStyle()
    scope.emphasisDisabled = number.jsTruthy(emphasisModel.get("disabled"))
    scope.blurScope = (emphasisModel.get("blurScope") as? String).flatMap { BlurScope(rawValue: $0) }
    scope.focus = emphasisModel.get("focus")
    scope.labelStatesModels = labelStyle.getLabelStatesModels(hostModel)
    return scope
}

// upstream: function isPointNaN(pt) / function lineNeedsDraw(pts) — a line is drawable iff its first two
//   endpoints are finite (a curved line's third control point may be absent/NaN).
func lineNeedsDraw(_ ptsIn: Any?) -> Bool {
    guard let outer = ptsIn as? [Any], outer.count >= 2 else {
        if let dd = ptsIn as? [[Double]], dd.count >= 2 {
            return isFinitePoint(dd[0]) && isFinitePoint(dd[1])
        }
        return false
    }
    return isFinitePoint(lineDrawNumArray(outer[0])) && isFinitePoint(lineDrawNumArray(outer[1]))
}

private func isFinitePoint(_ p: [Double]) -> Bool {
    return p.count >= 2 && p[0].isFinite && p[1].isFinite
}

private func lineDrawNumArray(_ v: Any?) -> [Double] {
    if let d = v as? [Double] { return d }
    if let arr = v as? [Any] {
        return arr.map {
            if let d = $0 as? Double { return d }
            if let i = $0 as? Int { return Double(i) }
            if let n = $0 as? NSNumber { return n.doubleValue }
            return Double.nan
        }
    }
    return []
}

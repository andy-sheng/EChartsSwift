// PORT-ADDITION (minimal): axis value-break marker glyph.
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

// Not in upstream: a small zigzag glyph at each break on the axis line. Upstream breaks the axis line
//   itself (`buildAxisBreakLine`, see the TODO in AxisBuilder.swift). The break area is
//   drawn by `rectCoordBuildBreakAxis` in CartesianAxisView.swift.

// Geometry of one zigzag glyph, in axis-local space (x = coord along the axis, y = perpendicular).
private let AXIS_BREAK_MARKER_HALF_WIDTH: Double = 5
let AXIS_BREAK_MARKER_AMPLITUDE: Double = 4

/// The breaks inside the extent of the scale, cut off at its ends, as `axisBreakHelperImpl.ts` retrieves them.
func getVisibleBreaks(_ scale: Scale) -> [ParsedAxisBreak] {
    // A category scale has no breaks, and a tick for each of its categories.
    guard let scaleBreakHelper = getScaleBreakHelper(), !helper.isOrdinalScale(scale), !scale.isBlank() else { return [] }
    var opt = ScaleGetTicksOpt()
    opt.breakTicks = "only_break"
    let breakPairs = scaleBreakHelper.retrieveAxisBreakPairs(
        scale.getTicks(opt), { (tick: ScaleTick) in tick.break }, false
    )
    return breakPairs.compactMap { ($0[0] as? ScaleTick)?.break?.parsedBreak }
}

/// Build a zigzag break-marker glyph for every parsed break of `axis.scale`, positioned at the
/// mid-point (in pixel coord) between the break's `vmin`/`vmax`. Each glyph is added to `group` and
/// also returned (for tests / callers). Returns an empty array when the axis has no breaks.
///
/// - `transformMatrix`: the axis transform (same one `createTicks` applies to tick endpoints); when
///   present the local zigzag points are mapped through it so the glyph aligns with the axis line.
/// - `lineStyle`: the axis-line style; the marker reuses its stroke (fill is cleared — a stroke-only
///   open polyline must NOT inherit the default black fill).
@discardableResult
func buildAxisBreakMarker(
    _ axis: Axis,
    _ group: Group,
    _ transformMatrix: MatrixArray?,
    _ lineStyle: PathStyleProps,
    _ amplitude: Double = AXIS_BREAK_MARKER_AMPLITUDE
) -> [Polyline] {
    let scale = axis.scale
    // `zigzagAmplitude: 0` is the public way to request a flat break edge. In that mode ECharts
    // does not leave a separate zigzag glyph on the axis line either (intraday-breaks-2).
    let breaks = amplitude > 0 ? getVisibleBreaks(scale) : []
    if breaks.isEmpty {
        return []
    }

    // A stroke-only glyph: copy the axis-line stroke/lineWidth, clear the fill.
    var markerStyle = lineStyle
    markerStyle.fill = .string("none")

    var result: [Polyline] = []
    util.each(breaks) { brk, _ in
        // `brk.vmin`/`vmax` are in the outermost (business) value space; `dataToCoord` runs them
        // through `scale.normalize` (which applies the break transform) → the compressed pixel position.
        let cMin = axis.dataToCoord(brk.vmin)
        let cMax = axis.dataToCoord(brk.vmax)
        let mid = (cMin + cMax) / 2

        let hw = AXIS_BREAK_MARKER_HALF_WIDTH
        let amp = amplitude
        // Zigzag centered on the axis line (perpendicular oscillation), in axis-local coords.
        var localPoints: [VectorArray] = [
            VectorArray(mid - hw, 0),
            VectorArray(mid - hw / 2, -amp),
            VectorArray(mid + hw / 2, amp),
            VectorArray(mid + hw, 0),
        ]
        if let m = transformMatrix {
            localPoints = localPoints.map { vector.applyTransform($0, m) }
        }

        var shape = PolylineShape()
        shape.points = localPoints
        let marker = Polyline()
        marker.setShape(shape)
        marker.useStyle(markerStyle)
        // Stroke-only: ensure the default #000 fill does not survive `useStyle`.
        marker.pathStyle.fill = nil
        marker.z2 = 2
        marker.silent = true
        marker.anid = "break_marker_" + String(brk.vmin) + "_" + String(brk.vmax)

        _ = group.add(marker)
        result.append(marker)
    }
    return result
}

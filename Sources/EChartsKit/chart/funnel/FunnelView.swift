// Ported from echarts/src/chart/funnel/FunnelView.ts — keep in sync with upstream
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
//   import * as graphic from '../../util/graphic';
//       -> `Polygon` / `Polyline` / `Text` (== ZRText) are the ZRenderKit shapes; initProps/updateProps/
//          removeElementWithFadeOut are in animation/basicTransition.swift.
//   import { setStatesStylesFromModel, toggleHoverEmphasis } from '../../util/states';  -> util/states.swift.
//   import ChartView from '../../view/Chart';                      -> ChartView (view/Chart.swift).
//   import FunnelSeriesModel, {FunnelDataItemOption, SERIES_TYPE_FUNNEL} from './FunnelSeries';
//       -> FunnelSeries.swift.
//   import GlobalModel from '../../model/Global';                  -> GlobalModel.
//   import ExtensionAPI from '../../core/ExtensionAPI';            -> ExtensionAPI.
//   import SeriesData from '../../data/SeriesData';                -> SeriesData.
//   import { ColorString } from '../../util/types';                -> util/types.swift.
//   import { setLabelLineStyle, getLabelLineStatesModels } from '../../label/labelGuideHelper';
//       -> `labelGuideHelper` (label/labelGuideHelper.swift).
//   import { setLabelStyle, getLabelStatesModels } from '../../label/labelStyle';
//       -> label/labelStyle.swift.
//   import { saveOldStyle } from '../../animation/basicTransition';  -> animation/basicTransition.swift.

// const opacityAccessPath = ['itemStyle', 'opacity'] as const;
private let opacityAccessPath = ["itemStyle", "opacity"]

// ================================================================================================
// upstream: class FunnelPiece extends graphic.Polygon { constructor(...); updateData(...); _updateLabel(...) }
//
// ZRenderKit's `Polygon` is `final` (it cannot be subclassed), so the upstream `FunnelPiece` (a Polygon
// carrying a Text child + a labelLine Polyline) is collapsed into a plain `Polygon` built directly in
// `FunnelView.render`, with `_updateLabel` reproduced as a free function below.
// ================================================================================================

// upstream: class FunnelView extends ChartView
open class FunnelView: ChartView {

    // upstream: static readonly type = SERIES_TYPE_FUNNEL;  /  readonly type = SERIES_TYPE_FUNNEL;
    public static let funnelType = SERIES_TYPE_FUNNEL
    open override var type: String {
        get { SERIES_TYPE_FUNNEL }
        set { /* readonly upstream */ }
    }

    // upstream: private _data: SeriesData;
    private var _data: SeriesData?

    public override init() {
        super.init()
        // upstream: ignoreLabelLineUpdate = true;  (class-field default; label line handled in-chart)
        self.ignoreLabelLineUpdate = true
    }

    // upstream: render(seriesModel: FunnelSeriesModel, ecModel: GlobalModel, api: ExtensionAPI)
    open override func render(
        _ seriesModelBase: SeriesModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        // upstream typed `seriesModel: FunnelSeriesModel`; the base override is typed `SeriesModel`.
        let seriesModel = seriesModelBase as! FunnelSeriesModel
        let data = seriesModel.getData()
        // const oldData = this._data;
        let oldData = self._data

        let group = self.group

        // upstream: data.diff(oldData).add(...).update(...).remove(...).execute();
        data.diff(oldData)
            // .add(idx => { const funnelPiece = new FunnelPiece(data, idx); ... group.add(funnelPiece); })
            .add { newIdx in
                if let piece = self.funnelPieceUpdateData(nil, data, seriesModel, newIdx) {
                    data.setItemGraphicEl(newIdx, piece)
                    _ = group.add(piece)
                }
            }
            // .update((newIdx, oldIdx) => { const piece = oldData.getItemGraphicEl(oldIdx);
            //     piece.updateData(data, newIdx); group.add(piece); data.setItemGraphicEl(newIdx, piece); })
            .update { newIdx, oldIdx in
                let existing = oldData?.getItemGraphicEl(oldIdx) as? Polygon
                if let piece = self.funnelPieceUpdateData(existing, data, seriesModel, newIdx) {
                    _ = group.add(piece)
                    data.setItemGraphicEl(newIdx, piece)
                }
            }
            // .remove(idx => { const piece = oldData.getItemGraphicEl(idx);
            //     graphic.removeElementWithFadeOut(piece, seriesModel, idx); })
            .remove { oldIdx in
                if let piece = oldData?.getItemGraphicEl(oldIdx) {
                    removeElementWithFadeOut(piece, seriesModel, oldIdx)
                }
            }
            .execute()

        self._data = data
    }

    // upstream: FunnelPiece.constructor(data, idx) + FunnelPiece.updateData(data, idx, firstCreate?)
    //   ZRenderKit's `Polygon` is `final`, so the upstream FunnelPiece (a Polygon carrying a Text child +
    //   a labelLine Polyline guide line) is reproduced here as a free function that REUSES `polygonIn`
    //   or BUILDS a plain Polygon if there is none (`firstCreate`). Returns nil when the datum has no layout.
    @discardableResult
    private func funnelPieceUpdateData(
        _ polygonIn: Polygon?, _ data: SeriesData, _ seriesModel: FunnelSeriesModel, _ idx: Int
    ) -> Polygon? {
        // const layout = data.getItemLayout(idx);
        guard let layout = data.getItemLayout(idx) as? [String: Any],
              let points = layout["points"] as? [[Double]] else {
            return nil
        }

        let itemModel = data.getItemModel(idx)
        let emphasisModel = itemModel.getModel(["emphasis"])
        // let opacity = itemModel.get(opacityAccessPath); opacity = opacity == null ? 1 : opacity;
        let opacityOpt = itemModel.get(opacityAccessPath)
        let opacity: Double = (opacityOpt == nil || opacityOpt is NSNull)
            ? 1
            : ((opacityOpt as? Double) ?? ((opacityOpt as? Int).map { Double($0) } ?? 1))

        let ptsVec: [VectorArray] = points.map { VectorArray($0.count > 0 ? $0[0] : 0, $0.count > 1 ? $0[1] : 0) }
        let finalPoints: [[Double]] = points.map { [$0.count > 0 ? $0[0] : 0, $0.count > 1 ? $0[1] : 0] }

        let firstCreate = polygonIn == nil
        let polygon: Polygon
        if let polygonIn = polygonIn {
            // upstream: `if (!firstCreate) { saveOldStyle(polygon); }` — snapshot the pre-update style so a
            //   merge-mode color change can tween through the style transition.
            polygon = polygonIn
            saveOldStyle(polygon)
        }
        else {
            // upstream FunnelPiece ctor: new Polygon; setTextContent(new Text); setTextGuideLine(new Polyline).
            var polygonShape = PolygonShape()
            polygonShape.points = ptsVec
            polygon = Polygon(["shape": polygonShape as PathShape])
            polygon.setTextContent(ZRText())
            polygon.setTextGuideLine(Polyline())
            // Name the piece 'item' (matches PieView/BarView per-datum element name; upstream leaves it
            //   unset — a harmless, non-load-bearing addition for hit-testing/debug parity).
            polygon.name = "item"
        }

        // polygon.useStyle(data.getItemVisual(idx, 'style'));  +  polygon.style.lineJoin = 'round';
        //   The item visual 'style' bag is bridged to a typed `PathStyleProps` (palette fill etc.)
        //   via `barStyleFromDict` (BarView.swift) — the shared visual-style → PathStyleProps bridge.
        var style = barStyleFromDict(data.getItemVisual(idx, "style"))
        style.lineJoin = "round"

        if firstCreate {
            // upstream: polygon.setShape({ points }); polygon.style.opacity = 0;
            //   initProps(polygon, { style: { opacity } }, seriesModel, idx);
            //   Pieces fade in from invisible to their final opacity. Set the CONSTRUCTION-time opacity to 0,
            //   then animate (or, with animation off, instantly `attr`) toward the final `opacity` via
            //   `initProps`. The animation-off path relies on `Path.attrKV`'s partial-"style"-dict merge to
            //   actually land the final opacity — without it the piece would stay invisible.
            style.opacity = 0
            polygon.useStyle(style)
            initProps(polygon, ["style": ["opacity": opacity] as [String: Any]], seriesModel, idx)
        }
        else {
            // upstream: polygon.useStyle(...); graphic.updateProps(polygon,
            //     { style: { opacity }, shape: { points } }, seriesModel, idx);
            //   Target points as `[[Double]]` — the shape the Animator's 2D-array interpolation
            //   consumes; a `[VectorArray]` target is not recognised and SNAPS instead.
            polygon.useStyle(style)
            updateProps(polygon, [
                "style": ["opacity": opacity] as [String: Any],
                "shape": ["points": finalPoints] as [String: Any]
            ], seriesModel, idx)
        }

        // upstream (FunnelPiece.updateData):
        //   setStatesStylesFromModel(polygon, itemModel);
        //   this._updateLabel(data, idx);
        //   toggleHoverEmphasis(this, emphasisModel.get('focus'), emphasisModel.get('blurScope'),
        //       emphasisModel.get('disabled'));
        //   Marks each piece a highDown dispatcher carrying its emphasis-state itemStyle so a hover
        //   (enterEmphasisWhenMouseOver) restyles it.
        states.setStatesStylesFromModel(polygon, itemModel)

        // this._updateLabel(data, idx);  — draws the label (via the shared label core) attached to the polygon.
        funnelUpdateLabel(polygon, seriesModel, data, idx, layout, firstCreate)

        let focus: InnerFocus? = emphasisModel.get("focus")
        let blurScope = (emphasisModel.get("blurScope") as? String).flatMap { BlurScope(rawValue: $0) }
        let isDisabled = number.jsTruthy(emphasisModel.get("disabled"))
        states.toggleHoverEmphasis(polygon, focus, blurScope, isDisabled)

        return polygon
    }

    // upstream: remove() { this.group.removeAll(); this._data = null; }
    //   The base `ChartView.remove(ecModel, api)` carries the two args upstream's zero-arg override omits.
    open override func remove(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        _ = self.group.removeAll()
        self._data = nil
    }

    open override func dispose(_ ecModel: GlobalModel, _ api: ExtensionAPI) {}
}

// upstream: FunnelPiece._updateLabel(data: SeriesData, idx: number)
//   upstream calls `setLabelStyle` on the ATTACHED `labelText` (a ZRText), i.e. the `isSetOnText`
//   overload: "position will not be used in setLabelStyle" (funnel places the label by absolute x/y from
//   the layout, below).
private func funnelUpdateLabel(
    _ polygon: Polygon, _ seriesModel: FunnelSeriesModel, _ data: SeriesData, _ idx: Int,
    _ layout: [String: Any], _ firstCreate: Bool
) {
    let itemModel = data.getItemModel(idx)
    // const labelLine = this.getTextGuideLine();  const labelText = polygon.getTextContent();
    //   (both were created + attached in funnelPieceUpdateData's firstCreate branch.)
    //   Upstream dereferences `this.getTextGuideLine()` unguarded (FunnelPiece's constructor always
    //   creates the Polyline; funnelPieceUpdateData's firstCreate branch does the same). Materialise it
    //   on demand so the invariant holds unconditionally — otherwise `setLabelLineStyle` (below) would
    //   create it AFTER the `setShape({points})` below and leave it point-less for a frame.
    let labelLine: Polyline = polygon.getTextGuideLine() ?? {
        let line = Polyline()
        polygon.setTextGuideLine(line)
        return line
    }()
    let labelText = polygon.getTextContent() ?? ZRText()
    if polygon.getTextContent() == nil { polygon.setTextContent(labelText) }

    // const labelLayout = layout.label;
    let labelLayout = (layout["label"] as? [String: Any]) ?? [:]
    // const style = data.getItemVisual(idx, 'style'); const visualColor = style.fill as ColorString;
    let visualStyle = data.getItemVisual(idx, "style")
    let visualColor = (visualStyle as? [String: Any])?["fill"]
    // `style.opacity` (upstream `defaultOpacity`) read off the item visual 'style' bag.
    let styleOpacity: Double? = {
        guard let d = visualStyle as? [String: Any] else { return nil }
        if let o = d["opacity"] as? Double { return o }
        if let o = d["opacity"] as? Int { return Double(o) }
        return nil
    }()

    // setLabelStyle(labelText, getLabelStatesModels(itemModel), { ... }, { normal: { align, verticalAlign } }).
    var opt = SetLabelStyleOpt()
    opt.labelFetcher = seriesModel
    opt.labelDataIndex = Double(idx)
    opt.defaultOpacity = styleOpacity
    // defaultText: data.getName(idx) — upstream uses the datum NAME (not getDefaultLabel).
    opt.defaultText = data.getName(idx)

    var normalSpecified = TextStyleProps()
    normalSpecified.align = (labelLayout["textAlign"] as? String).flatMap { TextAlign(rawValue: $0) }
    normalSpecified.verticalAlign = (labelLayout["verticalAlign"] as? String).flatMap { TextVerticalAlign(rawValue: $0) }

    labelStyle.setLabelStyle(
        labelText,
        labelStyle.getLabelStatesModels(itemModel),
        opt,
        [.normal: normalSpecified]
    )

    let labelModel = itemModel.getModel("label")
    // const labelColor = labelModel.get('color');
    // const overrideColor = labelColor === 'inherit' ? visualColor : null;
    let labelColor = labelModel.get("color")
    let overrideColor: String? = (labelColor as? String) == "inherit" ? labelStyle.textColorOf(visualColor) : nil

    // polygon.setTextConfig({ local: true, inside: !!labelLayout.inside, insideStroke: overrideColor,
    //   outsideFill: overrideColor });
    var textConfig = polygon.textConfig ?? ElementTextConfig()
    textConfig.local = true
    textConfig.inside = (labelLayout["inside"] as? Bool) ?? false
    textConfig.insideStroke = overrideColor
    textConfig.outsideFill = overrideColor
    polygon.textConfig = textConfig

    // labelLine (leader) — funnelLayout already computed `linePoints`.
    //   upstream: labelLine.setShape({ points: linePoints });
    //   Only the POINTS are set here; the ignore/smooth/lineStyle/fill of the leader line belong to
    //   `setLabelLineStyle` (called at the end of this function, exactly as upstream). `linePoints` is
    //   undefined for an INSIDE label — upstream then writes `points: undefined`, which clears any
    //   points a reused piece still carried, so the Optional is assigned through rather than skipped.
    //   (`setShape(key:value:)` routes through `animationSet`, which cannot store nil — so mutate the
    //   live PolylineShape and re-set it, preserving `smooth`/`percent`.)
    let linePoints = labelLayout["linePoints"] as? [[Double]]
    var lineShape = (labelLine.shape as? PolylineShape) ?? PolylineShape()
    lineShape.points = linePoints.map { pts in
        pts.map { VectorArray($0.count > 0 ? $0[0] : 0, $0.count > 1 ? $0[1] : 0) }
    }
    _ = labelLine.setShape(lineShape)

    // polygon.textGuideLineConfig = { anchor: linePoints ? new graphic.Point(linePoints[0][0],
    //   linePoints[0][1]) : null };
    //   Upstream sets the guide-line anchor UNCONDITIONALLY (regardless of inside / labelLine.show) — it is
    //   the label-guide machinery's turn point (the sector/pyramid midpoint the leader connects to). Matches
    //   pie's labelLayout.swift, which stamps the same anchor from linePoints[0].
    var guideConfig = ElementTextGuideLineConfig()
    if let lp = linePoints, let first = lp.first, first.count >= 2 {
        guideConfig.anchor = Point(first[0], first[1])
    }
    polygon.textGuideLineConfig = guideConfig

    // "Make sure update style on labelText after setLabelStyle. Because setLabelStyle will replace a
    //   new style on it." graphic.updateProps(labelText, { style: { x, y } }, seriesModel, idx) —
    //   on a REUSE (update) the label TWEENS to its new x/y; on firstCreate there is no previous position.
    if firstCreate {
        labelText.textStyle.x = labelLayout["x"] as? Double
        labelText.textStyle.y = labelLayout["y"] as? Double
    }
    else {
        var target: [String: Any] = [:]
        if let x = labelLayout["x"] as? Double { target["x"] = x }
        if let y = labelLayout["y"] as? Double { target["y"] = y }
        updateProps(labelText, ["style": target], seriesModel, idx)
    }

    // labelText.attr({ rotation: labelLayout.rotation, originX: labelLayout.x, originY: labelLayout.y, z2: 10 });
    //   `labelLayout.rotation` is never set by funnelLayout (undefined) → left at the default 0.
    if let rotation = labelLayout["rotation"] as? Double {
        labelText.rotation = rotation
    }
    if let ox = labelLayout["x"] as? Double { labelText.originX = ox }
    if let oy = labelLayout["y"] as? Double { labelText.originY = oy }
    labelText.z2 = 10

    // upstream:
    //   setLabelLineStyle(polygon, getLabelLineStatesModels(itemModel), {
    //       // Default use item visual color
    //       stroke: visualColor
    //   });
    var labelLineDefaultStyle = PathStyleProps()
    // Default use item visual color.
    if let stroke = zrPaintFromStyleValue(visualColor) {
        labelLineDefaultStyle.stroke = stroke
    }
    labelGuideHelper.setLabelLineStyle(
        polygon,
        labelGuideHelper.getLabelLineStatesModels(itemModel),
        labelLineDefaultStyle
    )
}

// export default FunnelView;  -> `open class FunnelView` above.

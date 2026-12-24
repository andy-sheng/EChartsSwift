// Ported from echarts/src/chart/chord/ChordPiece.ts — keep in sync with upstream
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
//   import { extend, retrieve3 } from 'zrender/src/core/util';
//       -> `extend` == building a SectorShape from the layout dict + merging cornerRadius (see below);
//          `retrieve3` == the `??` chain of the label formatter.
//   import * as graphic from '../../util/graphic';                 -> ZRenderKit `Sector` / `ZRText`;
//       `graphic.updateProps` is the update animation helper. Chord entrance is intentionally NOT a
//       per-sector sweep: upstream installs the final sector shape immediately and ChordView scales the
//       whole group from its center.
//   import SeriesData from '../../data/SeriesData';                -> `SeriesData`.
//   import { getSectorCornerRadius } from '../helper/sectorHelper';-> `getSectorCornerRadius` (chart/helper/sectorHelper.swift).
//   import ChordSeriesModel, { ChordNodeItemOption } from './ChordSeries';
//       -> sibling `ChordSeriesModel` (ChordSeries.swift).
//   import type Model from '../../model/Model';                    -> `Model`.
//   import type { GraphNode } from '../../data/Graph';             -> data/Graph.swift `GraphNode`.
//   import { getLabelStatesModels, setLabelStyle } from '../../label/labelStyle';
//       -> `labelStyle.*` (label/labelStyle.swift).
//   import type { BuiltinTextPosition } from 'zrender/src/core/types'; -> String.
//   import { setStatesStylesFromModel, toggleHoverEmphasis } from '../../util/states';
//       -> `states.*` (util/states.swift).
//   import { getECData } from '../../util/innerStore';             -> `innerStore.getECData`.

// upstream: export default class ChordPiece extends graphic.Sector
open class ChordPiece: Sector {

    // upstream: constructor(data: SeriesData, idx: number, startAngle: number)
    public init(_ data: SeriesData, _ idx: Int, _ startAngle: Double) {
        super.init()

        // getECData(this).dataType = 'node';
        innerStore.getECData(self).dataType = .node
        // this.z2 = 2;
        self.z2 = 2

        // const text = new graphic.Text();
        let text = ZRText()
        // this.setTextContent(text);
        self.setTextContent(text)

        // this.updateData(data, idx, startAngle, true);
        self.updateData(data, idx, startAngle, true)
    }

    // upstream: updateData(data, idx, startAngle?, firstCreate?): void
    public func updateData(
        _ data: SeriesData,
        _ idx: Int,
        _ startAngle: Double? = nil,
        _ firstCreate: Bool = false
    ) {
        // upstream `startAngle` is declared but never read in the body (kept for signature parity).
        _ = startAngle

        // const sector = this;
        let sector = self
        // const node = data.graph.getNodeByIndex(idx);
        //   `data.graph` is `Graph?` and `getNodeByIndex` is `GraphNode?`; upstream assumes
        //   both non-null. Guard defensively (no node → nothing to draw) — semantically equivalent.
        guard let node = data.graph?.getNodeByIndex(idx) else { return }

        // const seriesModel = data.hostModel as ChordSeriesModel;
        //   `hostModel` is `Model?`; force-cast mirrors the upstream `as ChordSeriesModel`.
        let seriesModel = data.hostModel as! ChordSeriesModel
        // const itemModel = node.getModel<ChordNodeItemOption>();
        //   `GraphNode.getModel()` is `Model?` (nil for dataIndex < 0); guard.
        guard let itemModel = node.getModel() else { return }
        // const emphasisModel = itemModel.getModel('emphasis');
        let emphasisModel = itemModel.getModel("emphasis")

        // layout position is the center of the sector
        // const layout = data.getItemLayout(idx) as graphic.Sector['shape'];
        let layout = chordLayoutDict(data.getItemLayout(idx))
        // const shape = extend(getSectorCornerRadius(itemModel.getModel('itemStyle'), layout, true), layout);
        //   `extend(cornerRadius, layout)` → the SectorShape carried by `layout`, with the cornerRadius
        //   merged on. Build the SectorShape from the layout dict, then apply the corner radius.
        var shape = sectorShapeFromChordLayout(layout)
        if let cornerRadius = getSectorCornerRadius(itemModel.getModel("itemStyle"), shape, true) {
            shape.cornerRadius = cornerRadius
        }

        // const el = this;
        let el = self

        // Ignore NaN data.
        // if (isNaN(shape.startAngle)) { el.setShape(shape); return; }
        if shape.startAngle.isNaN {
            // Use NaN shape to avoid drawing shape.
            _ = el.setShape(shape)
            return
        }

        if firstCreate {
            // Upstream first-create semantics: install the final sector directly. The only chord
            // entrance transition is ChordView's whole-group scale animation. Animating endAngle here
            // adds a non-Web outline/sweep effect around every node arc.
            _ = el.setShape(shape)
        }
        else {
            // graphic.updateProps(el, { shape: shape }, seriesModel, idx);
            //   Tween the whole shape from the element's current shape toward `shape`. `updateProps`
            //   captures the current shape as the animator source, sets the element to the final state
            //   immediately (setToFinal — so the shape-dependent label layout below is correct), then
            //   plays the tween; the unconditional `sector.setShape(sectorShape)` just below re-applies
            //   the identical final shape (upstream does the same). Shape props MUST be a DICT of the
            //   animatable numeric fields — a full SectorShape struct is opaque to the animator
            //   (the struct->dict rule). Instant (no animator) when the series' animation is disabled.
            updateProps(el, ["shape": chordShapeProps(shape)], seriesModel, idx)
        }

        // const sectorShape = extend(getSectorCornerRadius(itemModel.getModel('itemStyle'), layout, true), layout);
        //   (upstream rebuilds the identical shape a second time; mirror it faithfully.)
        var sectorShape = sectorShapeFromChordLayout(layout)
        if let cornerRadius = getSectorCornerRadius(itemModel.getModel("itemStyle"), sectorShape, true) {
            sectorShape.cornerRadius = cornerRadius
        }
        // sector.setShape(sectorShape);
        _ = sector.setShape(sectorShape)
        // sector.useStyle(data.getItemVisual(idx, 'style'));
        sector.useStyle(barStyleFromDict(data.getItemVisual(idx, "style")))
        // setStatesStylesFromModel(sector, itemModel);
        //   done below, after `toggleHoverEmphasis`.

        // this._updateLabel(seriesModel, itemModel, node);
        self._updateLabel(seriesModel, itemModel, node)

        // data.setItemGraphicEl(idx, el);
        data.setItemGraphicEl(idx, el)
        // Also tag the element's ecData dataIndex (needed for blurSeries's getData(dataType) lookup).
        innerStore.getECData(el).dataIndex = Double(idx)

        // setStatesStylesFromModel(el, itemModel, 'itemStyle') + the emphasis focus handling
        //   (upstream ChordPiece.updateData). The node sector is a highDown dispatcher; `focus:'adjacency'`
        //   resolves to the node's adjacency index set (bridged to the `{node,edge}` dict blurSeries reads).
        let focusRaw: InnerFocus? = emphasisModel.get("focus")
        let focus: InnerFocus? = (focusRaw as? String) == "adjacency"
            ? chordFocusDict(node.getAdjacentDataIndices())
            : focusRaw
        let blurScope = (emphasisModel.get("blurScope") as? String).flatMap { BlurScope(rawValue: $0) }
        let isDisabled = number.jsTruthy(emphasisModel.get("disabled"))
        // Qualify the `states` enum — inside a Sector subclass the bare name resolves to `self.states`.
        EChartsKit.states.toggleHoverEmphasis(el, focus, blurScope, isDisabled)
        EChartsKit.states.setStatesStylesFromModel(el, itemModel)
    }

    // upstream: protected _updateLabel(seriesModel, itemModel, node)
    open func _updateLabel(
        _ seriesModel: ChordSeriesModel,
        _ itemModel: Model,
        _ node: GraphNode
    ) {
        // const label = this.getTextContent();
        guard let label = self.getTextContent() else { return }
        // const layout = node.getLayout();
        let layout = chordLayoutDict(node.getLayout())
        let startAngle = number.optionNumber(layout["startAngle"]) ?? 0
        let endAngle = number.optionNumber(layout["endAngle"]) ?? 0
        let cx = number.optionNumber(layout["cx"]) ?? 0
        let cy = number.optionNumber(layout["cy"]) ?? 0
        let rLayout = number.optionNumber(layout["r"]) ?? 0
        let r0Layout = number.optionNumber(layout["r0"]) ?? 0
        // const midAngle = (layout.startAngle + layout.endAngle) / 2;
        let midAngle = (startAngle + endAngle) / 2
        // const dx = Math.cos(midAngle); const dy = Math.sin(midAngle);
        let dx = cos(midAngle)
        let dy = sin(midAngle)

        // const normalLabelModel = itemModel.getModel('label');
        let normalLabelModel = itemModel.getModel("label")
        // label.ignore = !normalLabelModel.get('show');
        label.ignore = !(number.jsTruthy(normalLabelModel.get("show")))

        // Set label style
        // const labelStateModels = getLabelStatesModels(itemModel);
        let labelStateModels = labelStyle.getLabelStatesModels(itemModel)
        // const style = node.getVisual('style');
        let style = node.getVisual("style") as? [String: Any] ?? [:]
        // setLabelStyle(label, labelStateModels, { labelFetcher: {...}, labelDataIndex,
        //     defaultText: node.dataIndex + '', inheritColor: style.fill, defaultOpacity: style.opacity,
        //     defaultOutsidePosition: 'startArc' });
        //   (`defaultOutsidePosition: 'startArc'` is inert on a ZRText target: setLabelStyle's `isSetOnText`
        //   branch skips createTextConfig, and the outside position is given by the explicit x/y below.)
        var opt = SetLabelStyleOpt()
        opt.labelFetcher = LabelFetcherFn { [weak seriesModel] dataIndex, stateName, _, labelDimIndex, formatter, extendParams in
            seriesModel?.getFormattedLabel(
                dataIndex, stateName, .node,
                labelDimIndex,
                // ensure edgeLabel formatter is provided
                // to prevent the inheritance from `label.formatter` of the series
                formatter ?? labelStateModels[.normal]?.get("formatter") ?? itemModel.get("name"),
                extendParams
            )
        }
        opt.labelDataIndex = Double(node.dataIndex)
        opt.defaultText = String(node.dataIndex)
        opt.inheritColor = style["fill"]
        opt.defaultOpacity = number.optionNumber(style["opacity"])
        opt.defaultOutsidePosition = "startArc"
        labelStyle.setLabelStyle(label, labelStateModels, opt)

        // Set label position
        // const labelPosition = normalLabelModel.get('position') || 'outside';
        let labelPosition = (number.jsTruthy(normalLabelModel.get("position"))
            ? (normalLabelModel.get("position") as? String) : nil) ?? "outside"
        // const labelPadding = normalLabelModel.get('distance') || 0;
        let labelPadding = number.jsTruthy(normalLabelModel.get("distance"))
            ? (number.optionNumber(normalLabelModel.get("distance")) ?? 0) : 0

        // let r; if (labelPosition === 'outside') { r = layout.r + labelPadding; } else { r = (layout.r + layout.r0) / 2; }
        let r: Double
        if labelPosition == "outside" {
            r = rLayout + labelPadding
        }
        else {
            r = (rLayout + r0Layout) / 2
        }

        // this.textConfig = { inside: labelPosition !== 'outside' };
        var textConfig = ElementTextConfig()
        textConfig.inside = (labelPosition != "outside")
        self.textConfig = textConfig

        // const align = labelPosition !== 'outside' ? (normalLabelModel.get('align') || 'center') : (dx > 0 ? 'left' : 'right');
        let align: TextAlign
        if labelPosition != "outside" {
            align = TextAlign(rawValue: (normalLabelModel.get("align") as? String) ?? "center") ?? .center
        }
        else {
            align = dx > 0 ? .left : .right
        }
        // const verticalAlign = labelPosition !== 'outside' ? (normalLabelModel.get('verticalAlign') || 'middle') : (dy > 0 ? 'top' : 'bottom');
        let verticalAlign: TextVerticalAlign
        if labelPosition != "outside" {
            verticalAlign = TextVerticalAlign(rawValue: (normalLabelModel.get("verticalAlign") as? String) ?? "middle") ?? .middle
        }
        else {
            verticalAlign = dy > 0 ? .top : .bottom
        }

        // label.attr({ x: dx * r + layout.cx, y: dy * r + layout.cy, rotation: 0, style: { align, verticalAlign } });
        //   `style: { align, verticalAlign }` is a MERGE-set onto the style `setLabelStyle` just built —
        //   the style stays the same object, so an animation of it goes on.
        label.textStyle.align = align
        label.textStyle.verticalAlign = verticalAlign
        label.x = dx * r + cx
        label.y = dy * r + cy
        label.rotation = 0
        label.dirtyStyle()
    }
}

// ---- helpers (not upstream functions) --------------------------------------------------------------

// Node layouts are stored by the chord layout as a `[String: Any]` Sector shape
//   (cx/cy/r0/r/startAngle/endAngle/clockwise). `getItemLayout`/`getLayout` return `Any?`.
func chordLayoutDict(_ v: Any?) -> [String: Any] {
    return (v as? [String: Any]) ?? [:]
}

// Bridge the chord node/edge `GraphDataIndices` → the `{node:[…], edge:[…]}` dict form that
//   `states.blurSeries`'s object-focus branch consumes (chord uses the shared Graph like sankey).
func chordFocusDict(_ ix: GraphDataIndices) -> [String: Any] {
    return ["node": ix.node, "edge": ix.edge]
}

// The raw solid-color string of a visual color (used to bridge `style.fill` — a ZRColor `.color(String)`
//   OR a raw `String` — to a plain color string).
func chordColorString(_ v: Any?) -> String? {
    if let str = v as? String { return str }
    if let zr = v as? EChartsKit.ZRColor, case let .color(str) = zr { return str }
    if let zr = v as? ZRenderKit.ZRColor, case let .string(str) = zr { return str }
    return nil
}

// Build a `SectorShape` from the per-node chord layout dict. A missing `startAngle` coerces to NaN so
//   the upstream `isNaN(shape.startAngle)` NaN-data guard fires (mirrors JS reading an absent field).
private func sectorShapeFromChordLayout(_ layout: [String: Any]) -> SectorShape {
    var shape = SectorShape()
    shape.cx = number.optionNumber(layout["cx"]) ?? 0
    shape.cy = number.optionNumber(layout["cy"]) ?? 0
    shape.r0 = number.optionNumber(layout["r0"]) ?? 0
    shape.r = number.optionNumber(layout["r"]) ?? 0
    shape.startAngle = number.optionNumber(layout["startAngle"]) ?? Double.nan
    shape.endAngle = number.optionNumber(layout["endAngle"]) ?? Double.nan
    shape.clockwise = (layout["clockwise"] as? Bool) ?? true
    return shape
}

// The animatable numeric fields of a `SectorShape` as a `[String: Any]` dict — the form
//   `updateProps(el, { shape: … })` requires (the animator tweens keyed numeric fields; a full
//   SectorShape struct is opaque to it). `clockwise` never changes.
private func chordShapeProps(_ shape: SectorShape) -> [String: Any] {
    return [
        "cx": shape.cx,
        "cy": shape.cy,
        "r0": shape.r0,
        "r": shape.r,
        "startAngle": shape.startAngle,
        "endAngle": shape.endAngle,
        "cornerRadius": shape.cornerRadius
    ]
}

// export default ChordPiece;  -> `open class ChordPiece` above.

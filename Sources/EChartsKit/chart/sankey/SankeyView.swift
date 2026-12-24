// Ported from echarts/src/chart/sankey/SankeyView.ts — keep in sync with upstream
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
//       -> `Group` / `Rect` / `LinearGradient` (ZRenderKit); `initProps` / `updateProps` (animation/basicTransition.swift).
//   import { enterEmphasis, leaveEmphasis, toggleHoverEmphasis, setStatesStylesFromModel } from '../../util/states';
//       -> util/states.swift
//   import { LayoutOrient, ECElement, RoamHostView, RoamPayload } from '../../util/types';
//       -> util/types.swift (type-only). `LayoutOrient` ('horizontal' | 'vertical') is a `String` here.
//   import type { PathProps, PathStyleProps } from 'zrender/src/graphic/Path';  -> ZRenderKit `PathProps` / `PathStyleProps`.
//   import SankeySeriesModel, { SankeyEdgeItemOption, SankeyNodeItemOption, SERIES_TYPE_SANKEY } from './SankeySeries';
//       -> sibling SankeySeries.swift
//   import ChartView from '../../view/Chart';                      -> ChartView (view/Chart.swift).
//   import GlobalModel from '../../model/Global';                  -> GlobalModel.
//   import ExtensionAPI from '../../core/ExtensionAPI';            -> ExtensionAPI.
//   import SeriesData from '../../data/SeriesData';                -> SeriesData.
//   import { RectLike } from 'zrender/src/core/BoundingRect';      -> `RectLike`
//   import { setLabelStyle, getLabelStatesModels } from '../../label/labelStyle';
//       -> label/labelStyle.swift (`labelStyle.setLabelStyle` / `labelStyle.getLabelStatesModels`).
//   import { getECData } from '../../util/innerStore';             -> `innerStore.getECData`
//   import { isString, retrieve3 } from 'zrender/src/core/util';   -> `util.retrieve3`
//   import type { GraphEdge } from '../../data/Graph';             -> data/Graph.swift `GraphEdge`.
//   import RoamController from '../../component/helper/RoamController';   -> component/helper/RoamController.swift
//   import { applyViewCoordSysTransToElement, VIEW_COORD_SYS_TRANS_OVERALL } from '../../coord/View';
//       -> coord/View.swift.
//   import { createIsInSelfByPointerCheckerEl, createViewCoordSysSimply, updateRoamControllerSimply }
//       from '../../component/helper/roamHelper';   -> component/helper/roamHelper.swift.

// ================================================================================================
// upstream: class SankeyPathShape { x1..y2, cpx1..cpy2, extent, orient }
//   A plain parameter bag (no identity) → `struct` conforming to the `PathShape` marker (CONVENTIONS §4;
//   see PointerShape / NormalBoxPathShape). `orient` is upstream's `LayoutOrient` string.
// ================================================================================================
public struct SankeyPathShape: PathShape {
    public var x1: Double = 0
    public var y1: Double = 0

    public var x2: Double = 0
    public var y2: Double = 0

    public var cpx1: Double = 0
    public var cpy1: Double = 0

    public var cpx2: Double = 0
    public var cpy2: Double = 0

    public var extent: Double = 0
    // upstream: orient: LayoutOrient;  ('horizontal' | 'vertical') — declared but not defaulted upstream.
    public var orient: String = ""

    public init() {}

    // Keyed access for animateTo({shape: {...}}). Exposes the animatable numeric fields (the two cubic
    //   endpoints + control points + extent). `orient` is a mode flag, not tweened.
    public func animationGet(_ key: String) -> Any? {
        switch key {
        case "x1": return x1
        case "y1": return y1
        case "x2": return x2
        case "y2": return y2
        case "cpx1": return cpx1
        case "cpy1": return cpy1
        case "cpx2": return cpx2
        case "cpy2": return cpy2
        case "extent": return extent
        default: return nil
        }
    }

    public mutating func animationSet(_ key: String, _ value: Any?) {
        guard let v = value as? Double else { return }
        switch key {
        case "x1": x1 = v
        case "y1": y1 = v
        case "x2": x2 = v
        case "y2": y2 = v
        case "cpx1": cpx1 = v
        case "cpy1": cpy1 = v
        case "cpx2": cpx2 = v
        case "cpy2": cpy2 = v
        case "extent": extent = v
        default: break
        }
    }
}

// upstream: interface SankeyPathProps extends PathProps { shape?: Partial<SankeyPathShape> }
// typed-interface fidelity dropped — PathProps is the dynamic `[String: Any]` prop bag
//   (== DisplayableProps); the `shape?` field is set via the `"shape"` key (see Path._init).
public typealias SankeyPathProps = PathProps

// upstream: class SankeyPath extends graphic.Path<SankeyPathProps>
//   The edge RIBBON: a FILLED closed path tracing the top edge (cubic bezier), across by `extent`, then
//   the bottom edge (cubic bezier) back, and closed. `extent` == the edge value (band thickness).
public final class SankeyPath: Path {

    // upstream: shape: SankeyPathShape — narrows the inherited `shape: PathShape!`.

    // upstream: constructor(opts?: SankeyPathProps) { super(opts); }
    public override init(_ opts: ElementProps? = nil) {
        super.init(opts)
    }

    // upstream: getDefaultShape() { return new SankeyPathShape(); }
    public override func getDefaultShape() -> PathShape {
        return SankeyPathShape()
    }

    // upstream: buildPath(ctx: CanvasRenderingContext2D, shape: SankeyPathShape)
    public override func buildPath(_ ctx: PathProxy, _ shapeIn: PathShape, _ inBatch: Bool) {
        let shape = shapeIn as! SankeyPathShape
        let extent = shape.extent
        _ = ctx.moveTo(shape.x1, shape.y1)
        _ = ctx.bezierCurveTo(
            shape.cpx1, shape.cpy1,
            shape.cpx2, shape.cpy2,
            shape.x2, shape.y2
        )
        if shape.orient == "vertical" {
            _ = ctx.lineTo(shape.x2 + extent, shape.y2)
            _ = ctx.bezierCurveTo(
                shape.cpx2 + extent, shape.cpy2,
                shape.cpx1 + extent, shape.cpy1,
                shape.x1 + extent, shape.y1
            )
        }
        else {
            _ = ctx.lineTo(shape.x2, shape.y2 + extent)
            _ = ctx.bezierCurveTo(
                shape.cpx2, shape.cpy2 + extent,
                shape.cpx1, shape.cpy1 + extent,
                shape.x1, shape.y1 + extent
            )
        }
        _ = ctx.closePath()
    }

    // upstream: highlight() { enterEmphasis(this); }  /  downplay() { leaveEmphasis(this); }
    // TODO: not ported; upstream does not call them for a SankeyPath either.
}

// ================================================================================================
// upstream: class SankeyView extends ChartView implements RoamHostView
// ================================================================================================
open class SankeyView: ChartView, RoamHostView {

    // upstream: static readonly type = SERIES_TYPE_SANKEY;  /  readonly type = SERIES_TYPE_SANKEY;
    public static let sankeyType = SERIES_TYPE_SANKEY
    open override var type: String {
        get { SERIES_TYPE_SANKEY }
        set { /* readonly upstream */ }
    }

    // upstream: private _mainGroup = new graphic.Group();
    private let _mainGroup = Group()

    // upstream: private _data: SeriesData;
    private var _data: SeriesData?

    // upstream: private _controller: RoamController;
    // nil without a zr, that is, for a chart that is rendered without a view.
    private var _controller: RoamController?
    // upstream: private _firstRender: boolean;
    private var _firstRender: Bool = true

    // View REUSE: PERSIST the node rects (keyed by node dataIndex) and link ribbons (keyed by edge
    //   dataIndex) across renders, so a merge-mode setOption value change (same node+edge count, same
    //   orient; the sankey layout only re-placed the node boxes / re-sized the ribbon bands) MORPHS each
    //   shape in place instead of rebuild-and-snap. `_prevNodeCount`/`_prevEdgeCount`/`_prevOrient` gate
    //   morph-vs-rebuild.
    private var _nodeEls: [Int: Rect] = [:]
    private var _linkEls: [Int: SankeyPath] = [:]
    private var _prevNodeCount: Int = -1
    private var _prevEdgeCount: Int = -1
    private var _prevOrient: String = ""

    // upstream: init(ecModel: GlobalModel, api: ExtensionAPI): void {
    //     this._controller = new RoamController(api.getZr());
    //     this.group.add(this._mainGroup);
    //     this._firstRender = true;
    // }
    open override func init_(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        self._controller = api.getZr().map { RoamController($0) }
        _ = self.group.add(self._mainGroup)
        self._firstRender = true
    }

    // upstream: render(seriesModel: SankeySeriesModel, ecModel: GlobalModel, api: ExtensionAPI)
    open override func render(
        _ seriesModelBase: SeriesModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        // upstream typed `seriesModel: SankeySeriesModel`; the base override is typed `SeriesModel`.
        let seriesModel = seriesModelBase as! SankeySeriesModel

        // const graph = seriesModel.getGraph();
        let graph = seriesModel.getGraph()
        let mainGroup = self._mainGroup
        // const layoutInfo = seriesModel.layoutInfo;
        //   there is none when the links form a cycle, see sankeyLayout.
        guard let layoutInfo = seriesModel.layoutInfo else {
            _ = mainGroup.removeAll()
            _nodeEls.removeAll()
            _linkEls.removeAll()
            return
        }
        // view width / height
        let width = layoutInfo.width
        let height = layoutInfo.height
        let nodeData = seriesModel.getData()
        // const edgeData = seriesModel.getData('edge');
        let edgeData = seriesModel.getData(.edge)
        // const orient = seriesModel.get('orient');
        let orient: String = (seriesModel.get("orient", false) as? String) ?? "horizontal"

        // Morph iff we already drew the same number of nodes + edges in the same orient (only the layout
        //   geometry changed). A node/edge add/remove or an orient flip (or a first render) rebuilds fresh
        //   with the per-node entrance fade; a same-count/same-orient change morphs each rect + ribbon via
        //   `updateProps`. dragNode re-renders through this same path — moving one node is a same-count
        //   geometry change, so it morphs too.
        let nodeCount = nodeData.count()
        let edgeCount = edgeData.count()
        let canMorph = !_nodeEls.isEmpty && _prevNodeCount == nodeCount
            && _prevEdgeCount == edgeCount && _prevOrient == orient
        if !canMorph {
            _ = mainGroup.removeAll()
            _nodeEls.removeAll()
            _linkEls.removeAll()
        }

        mainGroup.x = layoutInfo.x
        mainGroup.y = layoutInfo.y

        self._updateViewCoordSys(seriesModel, api)

        if let controller = self._controller {
            updateRoamControllerSimply(
                seriesModel,
                api,
                controller,
                createIsInSelfByPointerCheckerEl(mainGroup),
                nil
            )
        }

        // generate a bezier curve (ribbon) for each edge
        graph.eachEdge({ edge, _ in
            // const ecData = getECData(curve); ecData.dataIndex/seriesIndex/dataType = ...
            //   set below, where the ribbon is added.
            guard let edgeModel = edge.getModel() else { return }
            let lineStyleModel = edgeModel.getModel("lineStyle")
            // const curvature = lineStyleModel.get('curveness');
            let curvature = number.optionNumber(lineStyleModel.get("curveness")) ?? 0
            let n1Layout = sankeyLayoutDict(edge.node1.getLayout())
            guard let node1Model = edge.node1.getModel() else { return }
            // const dragX1 = node1Model.get('localX'); const dragY1 = node1Model.get('localY');
            let dragX1 = number.optionNumber(node1Model.get("localX"))
            let dragY1 = number.optionNumber(node1Model.get("localY"))
            let n2Layout = sankeyLayoutDict(edge.node2.getLayout())
            guard let node2Model = edge.node2.getModel() else { return }
            let dragX2 = number.optionNumber(node2Model.get("localX"))
            let dragY2 = number.optionNumber(node2Model.get("localY"))
            let edgeLayout = sankeyLayoutDict(edge.getLayout())

            // node layout fields {x, y, dx, dy}; edge layout fields {sy, ty, dy}.
            let n1x = number.optionNumber(n1Layout["x"]) ?? 0
            let n1y = number.optionNumber(n1Layout["y"]) ?? 0
            let n1dx = number.optionNumber(n1Layout["dx"]) ?? 0
            let n1dy = number.optionNumber(n1Layout["dy"]) ?? 0
            let n2x = number.optionNumber(n2Layout["x"]) ?? 0
            let n2y = number.optionNumber(n2Layout["y"]) ?? 0
            let edgeSy = number.optionNumber(edgeLayout["sy"]) ?? 0
            let edgeTy = number.optionNumber(edgeLayout["ty"]) ?? 0
            let edgeDy = number.optionNumber(edgeLayout["dy"]) ?? 0

            let x1: Double
            let y1: Double
            let x2: Double
            let y2: Double
            let cpx1: Double
            let cpy1: Double
            let cpx2: Double
            let cpy2: Double

            var shape = SankeyPathShape()
            // curve.shape.extent = Math.max(1, edgeLayout.dy);
            shape.extent = Swift.max(1, edgeDy)
            // curve.shape.orient = orient;
            shape.orient = orient

            if orient == "vertical" {
                x1 = (dragX1 != nil ? dragX1! * width : n1x) + edgeSy
                y1 = (dragY1 != nil ? dragY1! * height : n1y) + n1dy
                x2 = (dragX2 != nil ? dragX2! * width : n2x) + edgeTy
                y2 = dragY2 != nil ? dragY2! * height : n2y
                cpx1 = x1
                cpy1 = y1 * (1 - curvature) + y2 * curvature
                cpx2 = x2
                cpy2 = y1 * curvature + y2 * (1 - curvature)
            }
            else {
                x1 = (dragX1 != nil ? dragX1! * width : n1x) + n1dx
                y1 = (dragY1 != nil ? dragY1! * height : n1y) + edgeSy
                x2 = dragX2 != nil ? dragX2! * width : n2x
                y2 = (dragY2 != nil ? dragY2! * height : n2y) + edgeTy
                cpx1 = x1 * (1 - curvature) + x2 * curvature
                cpy1 = y1
                cpx2 = x1 * curvature + x2 * (1 - curvature)
                cpy2 = y2
            }

            // curve.setShape({ x1, y1, x2, y2, cpx1, cpy1, cpx2, cpy2 });
            shape.x1 = x1
            shape.y1 = y1
            shape.x2 = x2
            shape.y2 = y2
            shape.cpx1 = cpx1
            shape.cpy1 = cpy1
            shape.cpx2 = cpx2
            shape.cpy2 = cpy2

            // Reuse the persisted ribbon (same count/orient) → MORPH its shape; else build fresh.
            let reuseCurve = canMorph ? self._linkEls[edge.dataIndex] : nil
            let curve: SankeyPath
            if let c = reuseCurve {
                curve = c
                states.resetKeptElement(curve)
                // Animate the two cubic endpoints + control points + band `extent` to the new layout.
                //   SankeyPathShape.animationGet/Set expose exactly these numeric keys; `orient` is a mode
                //   flag (part of the morph gate, so unchanged) and need not be tweened. Targets are bare
                //   Doubles (not a VectorArray/[[Double]]), matching animationGet's scalar returns.
                updateProps(curve, ["shape": [
                    "x1": x1, "y1": y1, "x2": x2, "y2": y2,
                    "cpx1": cpx1, "cpy1": cpy1, "cpx2": cpx2, "cpy2": cpy2,
                    "extent": Swift.max(1, edgeDy)
                ]], seriesModel)
            } else {
                curve = SankeyPath()
                // curve.setShape({ x1, y1, x2, y2, cpx1, cpy1, cpx2, cpy2 });
                _ = curve.setShape(shape)
            }

            // curve.useStyle(lineStyleModel.getItemStyle());
            //   getItemStyle maps the lineStyle `color` option → `fill`; for sankey edges that option is a
            //   SENTINEL ('source' | 'target' | 'gradient'), resolved to a real paint by applyCurveStyle.
            curve.useStyle(barStyleFromDict(lineStyleModel.getItemStyle()))
            // Special color, use source node color or target node color
            applyCurveStyle(curve, orient, edge)

            // Edge label. Upstream (SankeyView.ts:223-249):
            //     const defaultEdgeLabelText = `${edgeModel.get('value')}`;
            //     setLabelStyle(curve, getLabelStatesModels(edgeModel, 'edgeLabel'),
            //       { labelFetcher: { getFormattedLabel(dataIndex, stateName, dataType, labelDimIndex,
            //             formatter, extendParams) {
            //           return seriesModel.getFormattedLabel(dataIndex, stateName, 'edge', labelDimIndex,
            //             // ensure edgeLabel formatter is provided
            //             // to prevent the inheritance from `label.formatter` of the series
            //             retrieve3(formatter,
            //               edgeLabelStateModels.normal && edgeLabelStateModels.normal.get('formatter'),
            //               defaultEdgeLabelText),
            //             extendParams); } },
            //         labelDataIndex: edge.dataIndex, defaultText: defaultEdgeLabelText });
            //     curve.setTextConfig({ position: 'inside' });
            // The upstream object-literal fetcher FORCES `dataType: 'edge'`, which is what keeps an
            //   `edgeLabel.formatter` resolving against the EDGE data (a bare model fetcher would pass
            //   `dataType == nil` and format the NODE at this index). It is expressed here with the
            //   closure-backed `LabelFetcherFn` (label/labelStyle.swift) — captures the MODEL only, never
            //   the view (see the LabelFetcherFn lifetime warning).
            let defaultEdgeLabelText = number.jsToString(edgeModel.get("value"))
            let edgeLabelModels = labelStyle.getLabelStatesModels(edgeModel, "edgeLabel")
            var edgeLabelOpt = SetLabelStyleOpt()
            // `Model.get` returns `ModelOption?` (= Any?), so the optional-chained read is flattened
            //   with `?? nil` before it feeds retrieve3 (whose T then infers as Any).
            let edgeLabelNormalFormatter: Any? = edgeLabelModels[.normal]?.get("formatter") ?? nil
            edgeLabelOpt.labelFetcher = LabelFetcherFn { dataIndex, status, _, labelDimIndex, formatter, extendParams in
                return seriesModel.getFormattedLabel(
                    dataIndex, status, .edge, labelDimIndex,
                    // ensure edgeLabel formatter is provided
                    // to prevent the inheritance from `label.formatter` of the series
                    util.retrieve3(formatter, edgeLabelNormalFormatter, defaultEdgeLabelText as Any?),
                    extendParams
                )
            }
            edgeLabelOpt.labelDataIndex = Double(edge.dataIndex)
            edgeLabelOpt.defaultText = defaultEdgeLabelText
            labelStyle.setLabelStyle(curve, edgeLabelModels, edgeLabelOpt)
            var edgeTextConfig = ElementTextConfig()
            edgeTextConfig.position = "inside"
            curve.setTextConfig(edgeTextConfig)

            // Edge emphasis + topology focus (upstream SankeyView.ts:158-161 + 265-273). The curve
            //   is a highDown dispatcher carrying its emphasis-state lineStyle; `focus:'adjacency'`/
            //   `'trajectory'` resolve to the edge's index set (its own edge + the two endpoint nodes, or the
            //   whole up/downstream trajectory) so a hover keeps that subgraph bright and blurs the rest.
            //   The `ecData.dataType = 'edge'` tag is REQUIRED so `blurSeries`'s object-focus branch resolves
            //   this element against `getData(.edge)`.
            let edgeEmphasis = edgeModel.getModel(["emphasis"])
            let edgeFocusRaw: InnerFocus? = edgeEmphasis.get("focus")
            let edgeFocus: InnerFocus? = sankeyResolveEdgeFocus(edgeFocusRaw, edge)
            let edgeBlurScope = (edgeEmphasis.get("blurScope") as? String).flatMap { BlurScope(rawValue: $0) }
            let edgeDisabled = number.jsTruthy(edgeEmphasis.get("disabled"))
            states.toggleHoverEmphasis(curve, edgeFocus, edgeBlurScope, edgeDisabled)
            // upstream (SankeyView.ts:253-259):
            //   setStatesStylesFromModel(curve, edgeModel, 'lineStyle', (model) => {
            //     const style = model.getItemStyle();
            //     applyCurveStyle(style, orient, edge);
            //     return style;
            //   });
            //   The getter resolves each emphasis/blur/select-state lineStyle `color` SENTINEL
            //   ('source'/'target'/'gradient') to a real paint (applyCurveStyleToDict), so a hovered
            //   ribbon keeps a valid fill instead of the literal sentinel string.
            states.setStatesStylesFromModel(curve, edgeModel, "lineStyle", { model in
                var style = model.getItemStyle()
                applyCurveStyleToDict(&style, orient, edge)
                return style
            })

            if reuseCurve == nil {
                _ = mainGroup.add(curve)
                self._linkEls[edge.dataIndex] = curve
            }
            edgeData.setItemGraphicEl(edge.dataIndex, curve)
            let ecEdge = innerStore.getECData(curve)
            ecEdge.dataType = .edge
            ecEdge.dataIndex = Double(edge.dataIndex)
        })

        // Generate a rect for each node
        graph.eachNode({ node, _ in
            let layout = sankeyLayoutDict(node.getLayout())
            guard let itemModel = node.getModel() else { return }
            // const dragX = itemModel.get('localX'); const dragY = itemModel.get('localY');
            let dragX = number.optionNumber(itemModel.get("localX"))
            let dragY = number.optionNumber(itemModel.get("localY"))
            // const emphasisModel = itemModel.getModel('emphasis');  — read below at the emphasis wiring.
            // const borderRadius = itemModel.get(['itemStyle', 'borderRadius']) as number | number[] || 0;
            let borderRadius = barRectRadiusFromOption(itemModel.get(["itemStyle", "borderRadius"]))

            let lx = number.optionNumber(layout["x"]) ?? 0
            let ly = number.optionNumber(layout["y"]) ?? 0
            let ldx = number.optionNumber(layout["dx"]) ?? 0
            let ldy = number.optionNumber(layout["dy"]) ?? 0

            // const rect = new graphic.Rect({ shape: { x, y, width: dx, height: dy, r: borderRadius },
            //     style: itemModel.getModel('itemStyle').getItemStyle(), z2: 10 });
            var rectShape = RectShape()
            let rx = dragX != nil ? dragX! * width : lx
            let ry = dragY != nil ? dragY! * height : ly
            rectShape.x = rx
            rectShape.y = ry
            rectShape.width = ldx
            rectShape.height = ldy
            rectShape.r = borderRadius

            // Reuse the persisted node rect (same count/orient) → MORPH its box; else build fresh.
            let reuseRect = canMorph ? self._nodeEls[node.dataIndex] : nil
            let rect: Rect
            if let r = reuseRect {
                rect = r
                states.resetKeptElement(rect)
                // Set again below if the node is `draggable`.
                rect.draggable = .false
                rect.driftHandler = nil
                rect.cursor = "pointer"
                // The corner radius takes its new value now, the box goes to its new layout.
                if var currentShape = rect.shape as? RectShape {
                    currentShape.r = borderRadius
                    _ = rect.setShape(currentShape)
                }
                updateProps(rect, ["shape": [
                    "x": rx, "y": ry, "width": ldx, "height": ldy
                ]], seriesModel, node.dataIndex)
            } else {
                rect = Rect([
                    "shape": rectShape as PathShape,
                    "z2": Double(10)
                ])
            }
            rect.useStyle(barStyleFromDict(itemModel.getModel("itemStyle").getItemStyle()))

            // Node label. Upstream:
            //   setLabelStyle(rect, getLabelStatesModels(itemModel), {
            //     labelFetcher: { getFormattedLabel(dataIndex, stateName) {
            //       return seriesModel.getFormattedLabel(dataIndex, stateName, 'node'); } },
            //     labelDataIndex: node.dataIndex, defaultText: node.id });
            //   (rect as ECElement).disableLabelAnimation = true;
            // `setLabelStyle` ATTACHES the label as the rect's textContent (setTextContent + textConfig
            //   position — sankey node default 'right') across normal/emphasis/blur/select states.
            // The upstream object-literal fetcher FORCES `dataType: 'node'` (a bare model fetcher passes
            //   `dataType == nil`, which resolves a `label.formatter` against the wrong data), expressed
            //   here with the closure-backed `LabelFetcherFn` (label/labelStyle.swift) — captures the MODEL
            //   only, never the view (see the LabelFetcherFn lifetime warning).
            let nodeLabelModels = labelStyle.getLabelStatesModels(itemModel)
            var nodeLabelOpt = SetLabelStyleOpt()
            // Upstream's NODE literal takes only `(dataIndex, stateName)` and passes just three arguments —
            //   labelDimIndex/formatter/extendParams are deliberately left undefined so `getFormattedLabel`
            //   re-resolves the formatter from the node item model. Mirrored here by dropping (not
            //   forwarding) those three arguments; forwarding them would be an invented divergence.
            nodeLabelOpt.labelFetcher = LabelFetcherFn { dataIndex, status, _, _, _, _ in
                return seriesModel.getFormattedLabel(dataIndex, status, .node, nil, nil, nil)
            }
            nodeLabelOpt.labelDataIndex = Double(node.dataIndex)
            nodeLabelOpt.defaultText = node.id
            labelStyle.setLabelStyle(rect, nodeLabelModels, nodeLabelOpt)
            innerStore.getECElementProps(rect).disableLabelAnimation = true

            // rect.setStyle('fill', node.getVisual('color'));
            if let fill = sankeyColor(node.getVisual("color")) {
                rect.pathStyle.fill = fill
            }

            // rect.setStyle('decal', node.getVisual('style').decal);
            //   The generic Displayable.setStyle('decal', …) is a no-op for the Path-specific `decal`
            //   field, so set it directly on the Path style (mirroring the `fill` assignment above).
            if let decal = sankeyDecal(node) {
                rect.pathStyle.decal = decal
            }

            // upstream (SankeyView.ts:315): setStatesStylesFromModel(rect, itemModel); + (323-332)
            //   toggleHoverEmphasis. The node rect is marked a highDown dispatcher carrying its
            //   emphasis-state itemStyle, so a hover restyles it. Mirror ScatterView.render's block.
            //   `focus === 'adjacency'|'trajectory'` (the graph-topology focus that also blurs unrelated
            //   nodes/edges): `sankeyResolveNodeFocus` maps it to the adjacent/trajectory data
            //   index set via GraphNode.getAdjacentDataIndices / getTrajectoryDataIndices (data/Graph.swift).
            let emphasisModel = itemModel.getModel(["emphasis"])
            let focusRaw: InnerFocus? = emphasisModel.get("focus")
            let focus: InnerFocus? = sankeyResolveNodeFocus(focusRaw, node)
            let blurScope = (emphasisModel.get("blurScope") as? String).flatMap { BlurScope(rawValue: $0) }
            let isDisabled = number.jsTruthy(emphasisModel.get("disabled"))
            states.toggleHoverEmphasis(rect, focus, blurScope, isDisabled)
            states.setStatesStylesFromModel(rect, itemModel)

            rect.name = "node"
            if reuseRect == nil {
                _ = mainGroup.add(rect)
                self._nodeEls[node.dataIndex] = rect
            }

            nodeData.setItemGraphicEl(node.dataIndex, rect)
            let ecNode = innerStore.getECData(rect)     // dataType tag → blurSeries getData(.node)
            ecNode.dataType = .node
            ecNode.dataIndex = Double(node.dataIndex)
        })

        // Node dragging. upstream:
        //   nodeData.eachItemGraphicEl(function (el: graphic.Rect, dataIndex) {
        //     const itemModel = nodeData.getItemModel(dataIndex);
        //     if (itemModel.get('draggable')) {
        //       el.drift = function (dx, dy) {
        //         this.shape.x += dx; this.shape.y += dy; this.dirty();
        //         api.dispatchAction({ type: 'dragNode', seriesId: seriesModel.id,
        //           dataIndex: nodeData.getRawIndex(dataIndex),
        //           localX: this.shape.x / width, localY: this.shape.y / height });
        //       };
        //       el.draggable = true; el.cursor = 'move';
        //     }
        //   });
        // The assignable upstream `el.drift = fn` is the ported `Element.driftHandler` seam (Draggable's
        //   `_drag` calls `draggingTarget.drift(dx,dy,e)`, which delegates to `driftHandler` when set —
        //   fully replacing the default translate). The closure mutates the node rect's shape, then
        //   dispatches `dragNode` (update:'update' → full update re-reads the persisted localX/localY and
        //   re-routes the incident edge ribbons). `[weak el]` breaks the el → driftHandler → el cycle,
        //   `[weak seriesModel]` the cycle over the node data, which holds the node elements.
        nodeData.eachItemGraphicEl({ el, dataIndex in
            let itemModel = nodeData.getItemModel(dataIndex)
            if number.jsTruthy(itemModel.get("draggable")) {
                guard el is Rect else { return }
                let rawIndex = nodeData.getRawIndex(dataIndex)
                el.driftHandler = { [weak el, weak seriesModel] dx, dy, _ in
                    guard let seriesModel = seriesModel,
                          let rect = el as? Rect, var shape = rect.shape as? RectShape else { return }
                    // this.shape.x += dx; this.shape.y += dy;
                    shape.x += dx
                    shape.y += dy
                    _ = rect.setShape(shape)
                    // this.dirty();
                    rect.dirty()
                    // api.dispatchAction({ type: 'dragNode', ... });
                    var p = Payload(type: "dragNode")
                    p.other["seriesId"] = seriesModel.id
                    p.other["dataIndex"] = rawIndex
                    p.other["localX"] = shape.x / width
                    p.other["localY"] = shape.y / height
                    api.dispatchAction(p)
                }
                el.draggable = .true
                // el.cursor = 'move';  — cursor lives on Displayable (Rect is one).
                (el as? Displayable)?.cursor = "move"
            }
        }, nil)

        // if (!this._data && seriesModel.isAnimationEnabled()) {
        //     mainGroup.setClipPath(createGridClipShape(mainGroup.getBoundingRect(), seriesModel, function () {
        //         mainGroup.removeClipPath();
        //     }));
        // }
        //   First-render grow-in clip: a zero-width clip Rect over the diagram whose width tweens open,
        //   revealing the ribbons/nodes left-to-right; the tween's completion callback removes the clip.
        //   Only on the very first render (`!this._data`) with animation enabled. `[weak mainGroup]`
        //   breaks the clip → cb → mainGroup → clip retain cycle.
        if self._data == nil && (seriesModel.isAnimationEnabled() ?? false) {
            if let bounds = mainGroup.getBoundingRect() {
                mainGroup.setClipPath(createGridClipShape(bounds, seriesModel, { [weak mainGroup] in
                    mainGroup?.removeClipPath()
                }))
            }
        }

        self._data = seriesModel.getData()

        // Record the morph gate for the next render.
        _prevNodeCount = nodeCount
        _prevEdgeCount = edgeCount
        _prevOrient = orient

        self._firstRender = false
    }

    // upstream: __updateOnOwnRoam(payload: RoamPayload, seriesModel: SankeySeriesModel, api: ExtensionAPI): void
    public func __updateOnOwnRoam(
        _ payload: RoamPayload, _ componentOrSeries: ComponentModel, _ api: ExtensionAPI
    ) {
        guard let ownCoordSys = (componentOrSeries as? SankeySeriesModel)?.__ownRoamView() else { return }
        applyViewCoordSysTransToElement(
            self.group,
            VIEW_COORD_SYS_TRANS_OVERALL,
            ownCoordSys,
            nil
        )
    }

    // upstream: dispose() { this._controller && this._controller.dispose(); }
    open override func dispose(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        self._controller?.dispose()
    }

    // upstream: private _updateViewCoordSys(seriesModel: SankeySeriesModel, api: ExtensionAPI)
    private func _updateViewCoordSys(_ seriesModel: SankeySeriesModel, _ api: ExtensionAPI) {
        guard let layoutInfo = seriesModel.layoutInfo else { return }

        let ownCoordSys = createViewCoordSysSimply(
            seriesModel,
            api,
            layoutInfo.x, layoutInfo.y, layoutInfo.width, layoutInfo.height
            // 0, 0, layoutInfo.width, layoutInfo.height
        )
        seriesModel.coordinateSystem = ownCoordSys

        applyViewCoordSysTransToElement(
            self.group,
            VIEW_COORD_SYS_TRANS_OVERALL,
            ownCoordSys,
            self._firstRender ? nil : seriesModel
        )
    }

    // The base `ChartView.remove(ecModel, api)` clears the group; sankey has no bespoke remove upstream,
    //   but the mainGroup is a child of `group`, so removeAll cascades. Kept for _data reset symmetry.
    open override func remove(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        // not in upstream, where a series that the legend hides still takes the gestures.
        self._controller?.disable()
        _ = self._mainGroup.removeAll()
        // The persisted node/link elements were just detached by removeAll — clear the bookkeeping so a
        //   subsequent render rebuilds fresh rather than reusing orphaned elements.
        self._nodeEls.removeAll()
        self._linkEls.removeAll()
        self._prevNodeCount = -1
        self._prevEdgeCount = -1
        self._prevOrient = ""
        self._data = nil
    }
}

// ================================================================================================
// upstream: function applyCurveStyle(curveProps: PathStyleProps, orient, edge: GraphEdge)
//   Special color, use source node color or target node color.
//   upstream takes the `PathStyleProps` bag; this one works on `curve.pathStyle` (a settable IUO var) for
//   the normal state, `applyCurveStyleToDict` below on the bag of the other states.
//   The `fill` currently holds the lineStyle sentinel string ('source' | 'target' | 'gradient').
// ================================================================================================
private func applyCurveStyle(_ curve: SankeyPath, _ orient: String, _ edge: GraphEdge) {
    switch curve.pathStyle.fill {
    case .some(.string("source")):
        // curveProps.fill = edge.node1.getVisual('color');
        curve.pathStyle.fill = sankeyColor(edge.node1.getVisual("color"))
        // curveProps.decal = edge.node1.getVisual('style').decal;
        curve.pathStyle.decal = sankeyDecal(edge.node1)
    case .some(.string("target")):
        curve.pathStyle.fill = sankeyColor(edge.node2.getVisual("color"))
        // curveProps.decal = edge.node2.getVisual('style').decal;
        curve.pathStyle.decal = sankeyDecal(edge.node2)
    case .some(.string("gradient")):
        let sourceColor = sankeyColorString(edge.node1.getVisual("color"))
        let targetColor = sankeyColorString(edge.node2.getVisual("color"))
        // if (isString(sourceColor) && isString(targetColor)) { ... }
        if let sourceColor = sourceColor, let targetColor = targetColor {
            // new graphic.LinearGradient(0, 0, +(orient === 'horizontal'), +(orient === 'vertical'), [...])
            let x2: Double = (orient == "horizontal") ? 1 : 0
            let y2: Double = (orient == "vertical") ? 1 : 0
            let gradient = LinearGradient(0, 0, x2, y2, [
                GradientColorStop(offset: 0, color: sourceColor),
                GradientColorStop(offset: 1, color: targetColor)
            ])
            curve.pathStyle.fill = .linearGradient(gradient)
        }
    default:
        // Any other fill (a real color already, or nil) is left as-is.
        break
    }
}

// ================================================================================================
// upstream: function createGridClipShape(rect: RectLike, seriesModel, cb)
//   Add animation to the view: build a clip Rect starting 10px outside the diagram's top-left with
//   width 0 and full (padded) height, then `initProps` tweens its width open to `rect.width + 20`,
//   revealing the diagram left-to-right; `cb` (removeClipPath) fires on completion. The shape props
//   are passed to initProps as a DICT (matching createClipPathFromCoordSys) so the animation infra
//   diffs against the current Rect shape and writes the tweened width back.
// ================================================================================================
private func createGridClipShape(_ rect: BoundingRect, _ seriesModel: SankeySeriesModel, _ cb: @escaping () -> Void) -> Rect {
    var initialShape = RectShape()
    initialShape.x = rect.x - 10
    initialShape.y = rect.y - 10
    initialShape.width = 0
    initialShape.height = rect.height + 20
    let rectEl = Rect(["shape": initialShape as PathShape])
    // graphic.initProps(rectEl, { shape: { width: rect.width + 20 } }, seriesModel, cb);
    initProps(rectEl, ["shape": ["width": rect.width + 20] as [String: Any]], seriesModel, nil, cb)
    return rectEl
}

// export default SankeyView;  -> `open class SankeyView` above.

// ---- Helpers (not upstream functions) --------------------------------------------------------------

// Node/edge layouts are stored by sankeyLayout as a `[String: Any]` dict ({x,y,dx,dy} / {sy,ty,dy}).
//   `getLayout()` returns `Any?`; coerce to the dict (empty when absent, matching JS `undefined` reads → NaN-safe defaults).
// Resolve a sankey node/edge `emphasis.focus` string to the topology index set, bridged to the
//   `{node:[…], edge:[…]}` dict form `states.blurSeries`'s object branch consumes. Non-topology focus
//   values ('self'/'series'/indices/nil) pass through unchanged.
private func sankeyFocusDict(_ ix: GraphDataIndices) -> [String: Any] {
    return ["node": ix.node, "edge": ix.edge]
}
private func sankeyResolveNodeFocus(_ focus: InnerFocus?, _ node: GraphNode) -> InnerFocus? {
    switch focus as? String {
    case "adjacency":  return sankeyFocusDict(node.getAdjacentDataIndices())
    case "trajectory": return sankeyFocusDict(node.getTrajectoryDataIndices())
    default:           return focus
    }
}
private func sankeyResolveEdgeFocus(_ focus: InnerFocus?, _ edge: GraphEdge) -> InnerFocus? {
    switch focus as? String {
    case "adjacency":  return sankeyFocusDict(edge.getAdjacentDataIndices())
    case "trajectory": return sankeyFocusDict(edge.getTrajectoryDataIndices())
    default:           return focus
    }
}

private func sankeyLayoutDict(_ v: Any?) -> [String: Any] {
    return (v as? [String: Any]) ?? [:]
}

// Bridge a node visual color (`getVisual('color')` — an EChartsKit `ZRColor` (solid OR gradient), a raw
//   `String`, or a gradient dict) to a ZRenderKit paint via the shared `zrPaintFromStyleValue`, so a
//   gradient node `itemStyle.color` renders as a gradient fill.
private func sankeyColor(_ v: Any?) -> ZRenderKit.ZRColor? {
    return zrPaintFromStyleValue(v)
}

// The raw solid-color string of a visual color (used by the 'gradient' branch, which needs both node
//   colors to be plain strings — upstream `isString(sourceColor) && isString(targetColor)`).
private func sankeyColorString(_ v: Any?) -> String? {
    if let str = v as? String { return str }
    if let zr = v as? EChartsKit.ZRColor, case let .color(str) = zr { return str }
    return nil
}

// `node.getVisual('style').decal` bridge. The `decalVisual` stage (visual/decalVisual.swift) writes the
//   `createOrUpdatePatternFromDecal` result (a ZRenderKit `Pattern`) into the item visual `style` bag
//   under `decal`; surface it for `rect.setStyle('decal', …)` / `applyCurveStyle`'s decal branches. Nil
//   when no decal was configured (the visual bag has no `decal`), matching upstream's `undefined` set.
private func sankeyDecal(_ node: GraphNode) -> ZRenderKit.Pattern? {
    return (node.getVisual("style") as? [String: Any])?["decal"] as? ZRenderKit.Pattern
}

// Dict-form of `applyCurveStyle` for the emphasis-state `lineStyle` bag (upstream's
//   `setStatesStylesFromModel(curve, edgeModel, 'lineStyle', model => { const style = model.getItemStyle();
//   applyCurveStyle(style, orient, edge); return style; })`). The state style is the dynamic `[String: Any]`
//   bag `getItemStyle` produces (its `fill` is the lineStyle `color` sentinel 'source'/'target'/'gradient');
//   resolve it in place to a real ZRColor so an emphasis-state ribbon keeps a valid paint instead of the
//   literal sentinel string.
private func applyCurveStyleToDict(_ style: inout [String: Any], _ orient: String, _ edge: GraphEdge) {
    switch sankeyColorString(style["fill"]) {
    case "source":
        style["fill"] = sankeyColor(edge.node1.getVisual("color")).map { $0 as Any }
        style["decal"] = sankeyDecal(edge.node1).map { $0 as Any }
    case "target":
        style["fill"] = sankeyColor(edge.node2.getVisual("color")).map { $0 as Any }
        style["decal"] = sankeyDecal(edge.node2).map { $0 as Any }
    case "gradient":
        let sourceColor = sankeyColorString(edge.node1.getVisual("color"))
        let targetColor = sankeyColorString(edge.node2.getVisual("color"))
        if let sourceColor = sourceColor, let targetColor = targetColor {
            let x2: Double = (orient == "horizontal") ? 1 : 0
            let y2: Double = (orient == "vertical") ? 1 : 0
            let gradient = LinearGradient(0, 0, x2, y2, [
                GradientColorStop(offset: 0, color: sourceColor),
                GradientColorStop(offset: 1, color: targetColor)
            ])
            style["fill"] = ZRenderKit.ZRColor.linearGradient(gradient)
        }
    default:
        // Any other fill (a real color already, or absent) is left as-is.
        break
    }
}

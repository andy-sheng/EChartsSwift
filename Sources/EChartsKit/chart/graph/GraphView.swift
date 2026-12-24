// Ported from echarts/src/chart/graph/GraphView.ts — keep in sync with upstream.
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
//   import SymbolDraw from '../helper/SymbolDraw';                 -> SymbolDraw (chart/helper/SymbolDraw.swift).
//   import LineDraw from '../helper/LineDraw';                     -> LineDraw (chart/helper/LineDraw.swift).
//   import RoamController from '../../component/helper/RoamController';   -> RoamController (component/helper/RoamController.swift).
//   import { isRoamPayloadHasZoom, updateRoamControllerSimply } from '../../component/helper/roamHelper';
//       -> component/helper/roamHelper.swift.
//   import * as graphic from '../../util/graphic';                 -> `Group` / `Line` / `BezierCurve` (ZRenderKit).
//   import adjustEdge from './adjustEdge';                         -> adjustEdge (chart/graph/adjustEdge.swift).
//   import {getNodeGlobalScale} from './graphHelper';             -> getNodeGlobalScale (chart/graph/graphHelper.swift).
//   import ChartView from '../../view/Chart';                      -> ChartView (view/Chart.swift).
//   import GlobalModel from '../../model/Global';                  -> GlobalModel.
//   import ExtensionAPI from '../../core/ExtensionAPI';            -> ExtensionAPI.
//   import GraphSeriesModel, { GraphNodeItemOption, GraphEdgeItemOption, SERIES_TYPE_GRAPH } from './GraphSeries';
//       -> sibling GraphSeries.swift.
//   import View, { applyViewCoordSysTransToElement, getOwnRoamViewCoordSys,
//            VIEW_COORD_SYS_TRANS_OVERALL, viewCoordSysCopyOverallMatrix } from '../../coord/View';
//       -> coord/View.swift.
//   import Symbol from '../helper/Symbol';                         -> SymbolElement (chart/helper/SymbolElement.swift).
//   import SeriesData from '../../data/SeriesData';                -> SeriesData.
//   import Line from '../helper/Line';                             -> ECLine (chart/helper/ECLine.swift).
//   import { getECData } from '../../util/innerStore';             -> getECData (util/innerStore.swift).
//   import { simpleLayoutEdge } from './simpleLayoutHelper';       -> sibling simpleLayoutHelper.swift (not used here, see the node drag TODO).
//   import { circularLayout, rotateNodeLabel } from './circularLayoutHelper';  -> sibling circularLayoutHelper.swift.
//   import { clone, extend } from 'zrender/src/core/util';         -> only used by the thumbnail.
//   import ECLinePath from '../helper/LinePath';                   -> only used by the thumbnail.
//   import { NullUndefined, RoamHostView, RoamPayload } from '../../util/types';  -> util/types.swift (type-only).
//   import { getThumbnailBridge, ThumbnailBridge } from '../../component/helper/thumbnailBridge';
//       -> TODO: component/helper/thumbnailBridge is not ported, so there is no thumbnail.
//   import { ListForSymbolDraw } from '../helper/baseDraw';        -> no baseDraw file here, see SymbolDraw.swift.

// upstream: class GraphView extends ChartView implements RoamHostView
//   RoamHostView (`__updateOnOwnRoam`) NOT implemented, the `graphRoam` action renders the view.
open class GraphView: ChartView {

    // upstream: static readonly type = SERIES_TYPE_GRAPH;  /  readonly type = SERIES_TYPE_GRAPH;
    public static let graphType = SERIES_TYPE_GRAPH
    open override var type: String {
        get { SERIES_TYPE_GRAPH }
        set { /* readonly upstream */ }
    }

    // upstream: private _symbolDraw: SymbolDraw;  private _lineDraw: LineDraw;
    private let _symbolDraw = SymbolDraw()
    private let _lineDraw = LineDraw()

    // upstream: private _controller: RoamController;
    // nil without a zr, that is, for a chart that is rendered without a view.
    private var _controller: RoamController?
    // TODO: private _firstRender — only used by the transform of `_mainGroup`, see `render`.
    // upstream: private _layoutTimeout: number;  private _layouting: boolean;
    //   `setTimeout(step, 16)` → a main-queue `DispatchWorkItem` (this port's established `setTimeout`
    //   idiom — see util/throttle.swift and component/timeline/SliderTimelineView.swift), so
    //   `clearTimeout(this._layoutTimeout)` becomes `_layoutTimeout?.cancel()`.
    private var _layoutTimeout: DispatchWorkItem?
    private var _layouting: Bool = false

    // upstream: private _model: GraphSeriesModel;  private _api: ExtensionAPI;
    private var _model: GraphSeriesModel?
    private var _api: ExtensionAPI?

    // upstream: private _mainGroup: graphic.Group;
    private let _mainGroup = Group()

    // upstream: private _active: boolean;  — set true by render(), false by remove(); `updateLayout`
    //   early-returns when it is false, so a late force-layout step after a teardown does not
    //   re-materialize elements into an emptied group.
    private var _active: Bool = false

    // The box holding the self-referencing force-layout `step` closure (upstream's named function
    //   expression). OWNED by the view so every abandonment path (re-render / remove) can break the
    //   closure cycle, not just the settled path.
    private var _forceStepBox: _GraphForceStepBox?

    // upstream: init(ecModel, api) {
    //     const symbolDraw = new SymbolDraw();  const lineDraw = new LineDraw();
    //     const group = this.group;  const mainGroup = new graphic.Group();
    //     this._controller = new RoamController(api.getZr());
    //     mainGroup.add(symbolDraw.group);  mainGroup.add(lineDraw.group);  group.add(mainGroup);
    //     this._symbolDraw = symbolDraw;  this._lineDraw = lineDraw;  this._mainGroup = mainGroup;
    //     this._firstRender = true;
    // }
    open override func init_(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        _ = self._mainGroup.add(self._symbolDraw.group)
        _ = self._mainGroup.add(self._lineDraw.group)
        _ = self.group.add(self._mainGroup)
        self._controller = api.getZr().map { RoamController($0) }
    }

    // upstream: render(seriesModel: GraphSeriesModel, ecModel: GlobalModel, api: ExtensionAPI)
    open override func render(
        _ seriesModelBase: SeriesModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        // upstream typed `seriesModel: GraphSeriesModel`; the base override is typed `SeriesModel`.
        let seriesModel = seriesModelBase as! GraphSeriesModel

        // const ownCoordSys = getOwnRoamViewCoordSys(seriesModel);
        //   `_mainGroup` stays at the origin, where upstream gives it the transform of the coordinate
        //   system (`applyViewCoordSysTransToElement`). Here `_fitPoint` transforms each point.

        self._model = seriesModel
        self._api = api
        // upstream: `this._active = true;` (render entry) — the guard `updateLayout` checks.
        self._active = true

        // Fix edge contact point with node
        adjustEdge(seriesModel.getGraph(), graphHelper.getNodeGlobalScale(seriesModel))

        let data: SeriesData = seriesModel.getData()
        // const edgeData = seriesModel.getEdgeData();
        let edgeData: SeriesData = seriesModel.getEdgeData()

        // clearTimeout(this._layoutTimeout);  const forceLayout = seriesModel.forceLayout; ...
        //   Placed further down, at upstream's own position (GraphView.ts:147-153, AFTER
        //   symbolDraw.updateData / lineDraw.updateData), because `updateLayout` repositions the
        //   elements those two calls create.

        // --- Nodes: symbolDraw.updateData(data) --------------------------------------------------
        // The node/edge layouts are in the graph's DATA space; the View coord maps them onto the pixel
        //   view rect (fit-to-fill). Apply it here so `layout:'none'` graphs (raw x/y) fill the view like
        //   upstream, instead of rendering at their raw coordinates. `_fitPoint` is identity when there is
        //   no view coord.
        let viewCoord = seriesModel.coordinateSystem as? GraphViewCoordSys

        // upstream: `symbolDraw.updateData(data)`. Each node → a Symbol (Group) whose child path carries
        //   the node colour (item visual style.fill), the node label, emphasis hover-scale and the
        //   entrance scale-in. Node layouts are in DATA space → `_fitPoint` maps them to the pixel view.
        var nodeOpt = SymbolDrawUpdateOpt()
        // note (ownership, PORTING §17): weak self. `_symbolDraw` stores this closure for `updateLayout`.
        nodeOpt.getSymbolPoint = { [weak self] i in
            guard let self = self, let raw = graphPointFromLayout(data.getItemLayout(i)) else { return nil }
            let p = self._fitPoint(raw, viewCoord)
            return (p.x.isFinite && p.y.isFinite) ? [p.x, p.y] : nil
        }
        self._symbolDraw.updateData(data, nodeOpt)

        // lineDraw.updateData(edgeData as SeriesData);
        self._lineDraw.updateData(edgeData, { [weak self] point in
            guard let self = self, point.count >= 2 else { return point }
            let p = self._fitPoint(GraphPoint(x: point[0], y: point[1]), viewCoord)
            return [p.x, p.y]
        })

        // upstream GraphView.ts:147-153 (runs here, right after symbolDraw.updateData + lineDraw.updateData):
        //   clearTimeout(this._layoutTimeout);
        //   const forceLayout = seriesModel.forceLayout;
        //   const layoutAnimation = seriesModel.get(['force', 'layoutAnimation']);
        //   if (forceLayout) { isForceLayout = true; this._startForceLayoutIteration(forceLayout, api, layoutAnimation); }
        // `seriesModel.forceLayout` is typed `Any?` — downcast to the concrete
        //   instance chart/graph/forceLayout.swift stores there.
        self._layoutTimeout?.cancel()
        self._layoutTimeout = nil
        // Abandoning a pending iteration must also break its self-referencing closure (ARC; JS just
        //   drops the step function on the floor).
        self._forceStepBox?.step = nil
        self._forceStepBox = nil
        var isForceLayout = false
        if let forceLayout = seriesModel.forceLayout as? ForceLayoutInstance {
            isForceLayout = true
            // `layoutAnimation` is consumed for JS TRUTHINESS upstream (`layoutAnimation ? … : …`), so
            //   read it the same way GraphSeries.isAnimationEnabled reads this very option
            //   (`jsTruthy(get(['force','layoutAnimation']))`) — `as? Bool` would drop `layoutAnimation: 1`
            //   and make the two readers disagree (Int-vs-Double option-read trap, PORTING.md §8).
            let layoutAnimation = number.jsTruthy(seriesModel.get(["force", "layoutAnimation"]))
            self._startForceLayoutIteration(forceLayout, api, layoutAnimation)
        }

        // `emphasis.focus:'adjacency'` — after all node/edge elements exist, overwrite each
        //   dispatcher's `ecData.focus` with the ADJACENCY index set (nodes + their edges), so hovering a
        //   node/edge keeps its neighbourhood bright and blurs the rest (upstream GraphView.ts:204-225).
        //   The focus is stored as a `{node:[…], edge:[…]}` dict — the object form `states.blurSeries`
        //   consumes (its dataType keys resolve `getData(.node)` / `getData(.edge)`).
        let graph = seriesModel.getGraph()
        graph.eachNode({ node, _ in
            guard node.dataIndex >= 0, let el = node.getGraphicEl() else { return }
            let f = data.getItemModel(node.dataIndex).getModel(["emphasis"]).get("focus")
            if (f as? String) == "adjacency" {
                innerStore.getECData(el).focus = graphFocusDict(node.getAdjacentDataIndices())
            }
        })
        graph.eachEdge({ edge, _ in
            guard edge.dataIndex >= 0, let el = edge.getGraphicEl() else { return }
            let f = edgeData.getItemModel(edge.dataIndex).getModel(["emphasis"]).get("focus")
            if (f as? String) == "adjacency" {
                // Upstream uses the inline {edge:[self], node:[n1,n2]} (NOT getAdjacentDataIndices).
                innerStore.getECData(el).focus = [
                    "edge": [edge.dataIndex],
                    "node": [edge.node1.dataIndex, edge.node2.dataIndex]
                ] as [String: Any]
            }
        })

        self._updateNodeAndLinkScale()

        // `if (ownCoordSys)` upstream, which leaves the controller enabled for a graph that moves to another
        //   coordinate system. `updateRoamControllerSimply` disables it.
        if let controller = self._controller {
            updateRoamControllerSimply(
                seriesModel,
                api,
                controller,
                { [weak seriesModel] _, x, y in
                    return (seriesModel?.coordinateSystem as? GraphViewCoordSys)?.containPoint([x, y]) ?? false
                },
                nil
            )
        }

        // TODO: node drag (`draggable`, GraphView.ts:166-203) is not wired: a node can not be dragged in any layout.

        // upstream GraphView.ts:227-233 — node label rotation. `rotateNodeLabel`
        //   (circularLayoutHelper.swift) sets each node symbol's text config rotation: in a `circular`
        //   layout with `circular.rotateLabel` it rotates the label to the radial tangent (position
        //   left/right per hemisphere); otherwise it applies the node's `label.rotate` (degrees → rad)
        //   for every layout. Runs after symbolDraw.updateData so the symbol paths exist.
        let circularRotateLabel = ((seriesModel.get("layout") as? String) == "circular")
            && number.jsTruthy(seriesModel.get(["circular", "rotateLabel"]))
        let cx = number.numberOrNaN(data.getLayout("cx"))
        let cy = number.numberOrNaN(data.getLayout("cy"))
        graph.eachNode({ node, _ in
            rotateNodeLabel(node, circularRotateLabel, cx, cy)
        })

        // TODO: if (!isForceLayout) this._renderThumbnail(seriesModel, api, this._symbolDraw,
        //   this._lineDraw) — needs component/helper/thumbnailBridge.
        _ = isForceLayout

    }

    // upstream: dispose() { this.remove(); this._controller && this._controller.dispose(); }
    open override func dispose(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        self.remove(ecModel, api)
        self._controller?.dispose()
    }

    // upstream: __updateOnOwnRoam(payload, seriesModel, api)  — note: the `graphRoam` action renders the view, because
    //   the transform is written into the points (see `_fitPoint`).

    // upstream: private _updateNodeAndLinkScale()
    private func _updateNodeAndLinkScale() {
        guard let seriesModel = self._model,
              let view = (seriesModel.coordinateSystem as? GraphViewCoordSys)?.view else { return }
        let data: SeriesData = seriesModel.getData()

        // in pixels, upstream `_mainGroup` has the scale of the coordinate system.
        let nodeScale = graphHelper.getNodeGlobalScale(seriesModel)
            * viewCoordSysCopyTrans(nil, view, VIEW_COORD_SYS_TRANS_OVERALL).scaleX

        data.eachItemGraphicEl { el, _ in
            (el as? Symbol)?.setSymbolScale(nodeScale)
        }
    }

    // upstream:
    //   updateLayout(seriesModel: GraphSeriesModel) {
    //       if (!this._active) { return; }
    //       adjustEdge(seriesModel.getGraph(), getNodeGlobalScale(seriesModel));
    //       this._symbolDraw.updateLayout();
    //       this._lineDraw.updateLayout();
    //   }
    // Repositions the EXISTING node symbols / edge shapes against the (mutated) layouts, without
    //   re-running the visual + style pass — this is what each force-layout iteration calls per frame.
    open func updateLayout(_ seriesModel: GraphSeriesModel) {
        // upstream: `if (!this._active) { return; }` — a step that lands after remove()/dispose() must
        //   NOT re-materialize symbols into the group remove() just emptied.
        guard self._active else {
            return
        }

        adjustEdge(seriesModel.getGraph(), graphHelper.getNodeGlobalScale(seriesModel))

        self._symbolDraw.updateLayout()
        self._lineDraw.updateLayout()
    }

    // Shared graph-layout → pixel mapping: the node/edge layouts are in the graph's DATA space and the
    //   View coord maps them onto the pixel view rect (identity when there is no view coord). Used by
    //   the nodes and the edges.
    fileprivate func _fitPoint(_ p: GraphPoint, _ viewCoord: GraphViewCoordSys?) -> GraphPoint {
        guard let vc = viewCoord else { return p }
        let m = vc.dataToPoint([p.x, p.y], nil)
        return GraphPoint(x: m[0], y: m[1])
    }

    // upstream: remove() {
    //     this._active = false;  clearTimeout(this._layoutTimeout);  this._layouting = false;
    //     this._layoutTimeout = null;
    //     this._symbolDraw && this._symbolDraw.remove();  this._lineDraw && this._lineDraw.remove();
    //     this._controller && this._controller.disable();
    // }
    open override func remove(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        // upstream: `clearTimeout(this._layoutTimeout); this._layouting = false; this._layoutTimeout = null;`
        //   — the pending force-layout step is cancelled so a removed view stops iterating.
        self._active = false
        self._layoutTimeout?.cancel()
        self._layouting = false
        self._layoutTimeout = nil
        // Break the abandoned step closure's self-reference (ARC).
        self._forceStepBox?.step = nil
        self._forceStepBox = nil
        self._controller?.disable()
        //   upstream `this._symbolDraw.remove(); this._lineDraw.remove();` — CLEAR the sub-draws' contents
        //   but keep their groups attached to `_mainGroup` (init_ runs only once, so a later render must
        //   still find them wired). Do NOT `_mainGroup.removeAll()` (that would orphan them permanently).
        self._symbolDraw.remove()
        self._lineDraw.remove()
    }

    // upstream: _getThumbnailInfo / _updateThumbnailWindow / _renderThumbnail
    //   -> TODO: thumbnail requires component/helper/thumbnailBridge (not ported).
}

// export default GraphView;  -> `open class GraphView` above.

// MARK: - force layout iteration (upstream GraphView.ts:247-268)

extension GraphView {

    // upstream:
    //   private _startForceLayoutIteration(
    //       forceLayout: GraphSeriesModel['forceLayout'], api: ExtensionAPI, layoutAnimation?: boolean
    //   ) {
    //       const self = this;
    //       let firstRendered = false;
    //       (function step() {
    //           forceLayout.step(function (stopped) {
    //               self.updateLayout(self._model);
    //               if (stopped || !firstRendered) {
    //                   firstRendered = true;
    //                   self._renderThumbnail(self._model, api, self._symbolDraw, self._lineDraw);
    //               }
    //               (self._layouting = !stopped) && (
    //                   layoutAnimation
    //                       ? (self._layoutTimeout = setTimeout(step, 16) as any)
    //                       : step()
    //               );
    //           });
    //       })();
    //   }
    //
    // `forceLayout` is the concrete `ForceLayoutInstance` (forceHelper.swift) the layout stage stored on
    //   the series (`GraphSeriesModel.forceLayout`, typed `Any?`); the caller does the downcast.
    // The IIFE `function step()` recursion → a boxed self-referencing closure (`_GraphForceStepBox`),
    //   Swift's equivalent of a named function expression that an escaping callback re-enters.
    private func _startForceLayoutIteration(
        _ forceLayout: ForceLayoutInstance,
        _ api: ExtensionAPI,
        _ layoutAnimation: Bool?
    ) {
        // Without a zr there is no host that shows the steps, so the layout settles at once.
        let animated = (layoutAnimation ?? false) && api.getZr() != nil

        let box = _GraphForceStepBox()
        self._forceStepBox = box
        var firstRendered = false

        box.step = { [weak self, weak box] in
            guard let self = self else { return }
            // Upstream's non-animated branch is `step()` RE-ENTERED from inside the callback; ~510 steps
            //   of that would nest ~510 closure frames (each also running a full `updateLayout`), so the
            //   synchronous branch is driven ITERATIVELY here. The scheduled branch still re-enters via
            //   the work item, exactly like `setTimeout(step, 16)`.
            var again = true
            while again {
                again = false
                forceLayout.step({ stopped in
                    // Reposition on every frame when something can observe it; in the still-frame
                    //   (synchronous settle) branch only the LAST frame is ever painted, so skip the
                    //   ~510 redundant full element repositions and place elements once, at the end.
                    if (stopped || animated), let model = self._model {
                        self.updateLayout(model)
                    }
                    if stopped || !firstRendered {
                        firstRendered = true
                        // self._renderThumbnail(self._model, api, self._symbolDraw, self._lineDraw)
                        //   TODO: thumbnail requires component/helper/thumbnailBridge.
                    }
                    self._layouting = !stopped
                    if self._layouting {
                        if animated {
                            // this._layoutTimeout = setTimeout(step, 16)
                            let work = DispatchWorkItem { box?.step?() }
                            self._layoutTimeout = work
                            DispatchQueue.main.asyncAfter(deadline: .now() + 0.016, execute: work)
                        }
                        else {
                            again = true
                        }
                    }
                    else {
                        // The simulation is settled: drop the self-referencing closure (JS would just let
                        //   the step function become garbage; ARC needs the cycle broken explicitly).
                        box?.step = nil
                        self._forceStepBox = nil
                    }
                })
            }
        }

        box.step?()
    }
}

// Box holding the self-referencing `step` closure (upstream's named function expression `function step()`,
//   which the escaping `forceLayout.step` callback re-enters). Not an upstream symbol.
private final class _GraphForceStepBox {
    var step: (() -> Void)?
}

// ---- STATIC-port helpers (not upstream functions) --------------------------------------------------

// A node layout point. `node.setLayout([x, y])` stores the position as a 2-element numeric array; read
//   it back into a struct. Returns nil when there is no layout (upstream `getLayout() == null`).
private struct GraphPoint {
    var x: Double
    var y: Double
}

private func graphPointFromLayout(_ v: Any?) -> GraphPoint? {
    guard let arr = graphNumberArray(v), arr.count >= 2 else { return nil }
    return GraphPoint(x: arr[0], y: arr[1])
}

// Bridge the data-layer `GraphDataIndices` struct → the `{node:[…], edge:[…]}` dict form that
//   `states.blurSeries`'s object-focus branch consumes (its keys map to `getData(.node)`/`getData(.edge)`).
private func graphFocusDict(_ ix: GraphDataIndices) -> [String: Any] {
    return ["node": ix.node, "edge": ix.edge]
}

// Coerce a dynamic `[x, y]`-ish array (stored as `[Double]`, `[Any]`, or `[NSNumber]`) to `[Double]`.
private func graphNumberArray(_ v: Any?) -> [Double]? {
    if let d = v as? [Double] { return d }
    if let arr = v as? [Any] { return arr.map { number.numberOrNaN($0) } }
    return nil
}

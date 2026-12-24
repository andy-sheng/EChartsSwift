// Ported from echarts/src/chart/themeRiver/ThemeRiverView.ts — keep in sync with upstream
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
//   import {ECPolygon} from '../line/poly';
//       -> chart/line/poly.swift.
//   import * as graphic from '../../util/graphic';
//       -> ZRenderKit `Polygon` / `Group` / `Rect`; `updateProps` / `initProps` (animation/basicTransition.swift).
//   import { setStatesStylesFromModel, toggleHoverEmphasis } from '../../util/states';
//       -> util/states.swift.
//   import {setLabelStyle, getLabelStatesModels} from '../../label/labelStyle';
//       -> `labelStyle.setLabelStyle` / `labelStyle.getLabelStatesModels`.
//   import {bind} from 'zrender/src/core/util';                    -> Swift closures.
//   import DataDiffer from '../../data/DataDiffer';
//       -> data/DataDiffer.swift.
//   import ChartView from '../../view/Chart';                      -> ChartView (view/Chart.swift).
//   import ThemeRiverSeriesModel, { SERIES_TYPE_THEME_RIVER } from './ThemeRiverSeries';
//       -> sibling ThemeRiverSeries.swift.
//   import GlobalModel from '../../model/Global';                  -> GlobalModel.
//   import ExtensionAPI from '../../core/ExtensionAPI';            -> ExtensionAPI.
//   import { RectLike } from 'zrender/src/core/BoundingRect';      -> ZRenderKit.RectLike.
//   import { ColorString } from '../../util/types';                -> `String`.
//   import { saveOldStyle } from '../../animation/basicTransition'; -> animation/basicTransition.swift.

// upstream: type LayerSeries = ReturnType<ThemeRiverSeriesModel['getLayerSeries']>;
//   Here `[[String: Any]]`, one dictionary per layer with keys:
//     - "name":    String   (the layer / series name — the diff key)
//     - "indices": [Int]    (data indices of that layer, sorted by the `single` (time) dimension)

// upstream: class ThemeRiverView extends ChartView
open class ThemeRiverView: ChartView {

    // upstream: static readonly type = SERIES_TYPE_THEME_RIVER;  /  readonly type = SERIES_TYPE_THEME_RIVER;
    public static let themeRiverType = SERIES_TYPE_THEME_RIVER
    open override var type: String {
        get { SERIES_TYPE_THEME_RIVER }
        set { /* readonly upstream */ }
    }

    // upstream: private _layersSeries: LayerSeries;
    //   The old layer-series array, keyed by layer `name`, feeding the DataDiffer's `oldArr`.
    private var _layersSeries: [[String: Any]]?
    // upstream: private _layers: graphic.Group[] = [];
    //   Each layer group holds one ECPolygon as `childAt(0)`.
    //   Index-aligned with `_layersSeries` (the diff's `remove` reads `_layers[oldIdx]`).
    private var _layers: [Group] = []

    // upstream: render(seriesModel: ThemeRiverSeriesModel, ecModel: GlobalModel, api: ExtensionAPI)
    open override func render(
        _ seriesModelBase: SeriesModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        // upstream typed `seriesModel: ThemeRiverSeriesModel`; the base override is typed `SeriesModel`.
        let seriesModel = seriesModelBase as! ThemeRiverSeriesModel
        // const data = seriesModel.getData();
        let data = seriesModel.getData()

        // const group = this.group;
        let group = self.group

        // const layersSeries = seriesModel.getLayerSeries();
        let layersSeries = seriesModel.getLayerSeries()

        // const layoutInfo = data.getLayout('layoutInfo');
        //   layoutInfo == { rect: RectLike, boundaryGap: (string|number)[] } (set by themeRiverLayout).
        //   Stored as a `[String: Any]` bag (SeriesData layout convention).
        guard let layoutInfo = data.getLayout("layoutInfo") as? [String: Any],
              // const rect = layoutInfo.rect;
              let rect = layoutInfo["rect"] as? RectLike,
              // const boundaryGap = layoutInfo.boundaryGap;
              let boundaryGap = layoutInfo["boundaryGap"] as? [Any]
        else {
            // Without a singleAxis there is no layout; render nothing.
            _ = group.removeAll()
            self._layersSeries = nil
            self._layers = []
            return
        }

        // group.x = 0;
        group.x = 0
        // group.y = rect.y + boundaryGap[0];
        //   boundaryGap[0] was resolved to a Double by themeRiverLayout (parsePercent). Read via number.optionNumber
        //   so a bare Int does not silently drop (INT-vs-DOUBLE option-read trap).
        group.y = rect.y + (number.optionNumber(boundaryGap.first) ?? 0)

        // upstream (ThemeRiverView.ts:102): the SERIES-level emphasis model, read once (themeRiver has no
        //   per-item loop model) — feeds the per-band hover wiring in `process`.
        let emphasisModel = seriesModel.getModel(["emphasis"])
        let focus: InnerFocus? = emphasisModel.get("focus")
        let blurScope = (emphasisModel.get("blurScope") as? String).flatMap { BlurScope(rawValue: $0) }
        let isDisabled = number.jsTruthy(emphasisModel.get("disabled"))

        // upstream: function keyGetter(item) { return item.name; }  — the layer name is the diff key.
        let keyGetter: DiffKeyGetter = { item, _ in
            ((item as? [String: Any])?["name"] as? String) ?? ""
        }
        // upstream: new DataDiffer(this._layersSeries || [], layersSeries, keyGetter, keyGetter)
        let dataDiffer = DataDiffer<Any>(
            (self._layersSeries ?? []).map { $0 as Any },
            layersSeries.map { $0 as Any },
            keyGetter, keyGetter
        )

        // upstream: const oldLayersGroups = self._layers;  (read inside process)
        let oldLayersGroups = self._layers
        // upstream: const newLayersGroups: graphic.Group[] = [];  (index-aligned with layersSeries)
        var newLayersGroups = [Group?](repeating: nil, count: layersSeries.count)

        // upstream: function process(status, idx, oldIdx?) { ... }
        //   status ∈ {add, update, remove}; idx = new index (add/update) or old index (remove).
        let process: (String, Int, Int?) -> Void = { status, idx, oldIdx in
            // upstream: if (status === 'remove') { group.remove(oldLayersGroups[idx]); return; }
            if status == "remove" {
                if idx >= 0 && idx < oldLayersGroups.count {
                    _ = group.remove(oldLayersGroups[idx])
                }
                return
            }

            // const indices = layersSeries[idx].indices;
            let indices = (layersSeries[idx]["indices"] as? [Int]) ?? []

            // const points0: number[] = [];  (top edge)  /  const points1: number[] = [];  (bottom edge)
            var points0: [Double] = []
            var points1: [Double] = []
            // let style;
            var styleBag: Any? = nil

            // for (; j < indices.length; j++) { ... }
            for i in indices {
                // const layout = data.getItemLayout(indices[j]);  == { layerIndex, x, y0, y }
                guard let layout = data.getItemLayout(i) as? [String: Any] else {
                    continue
                }
                // const x = layout.x;  const y0 = layout.y0;  const y = layout.y;
                let x = number.optionNumber(layout["x"]) ?? 0
                let y0 = number.optionNumber(layout["y0"]) ?? 0
                let y = number.optionNumber(layout["y"]) ?? 0

                // points0.push(x, y0);
                points0.append(contentsOf: [x, y0])
                // points1.push(x, y0 + y);
                points1.append(contentsOf: [x, y0 + y])

                // style = data.getItemVisual(indices[j], 'style');
                styleBag = data.getItemVisual(i, "style")
            }

            //   The item visual 'style' bag → typed `PathStyleProps` via the shared bridge (BarView).
            let bandStyle = barStyleFromDict(styleBag)

            let polygon: ECPolygon
            if status == "add" {
                // upstream 'add' branch: new graphic.Group() holding a new ECPolygon.
                //   const layerGroup = newLayersGroups[idx] = new graphic.Group();
                let layerGroup = Group()

                var shape = ECPolygonShape()
                shape.points = points0
                shape.stackedOnPoints = points1
                shape.smooth = 0.4
                shape.stackedOnSmooth = 0.4
                shape.smoothConstraint = false
                polygon = ECPolygon(["shape": shape as PathShape])
                polygon.z2 = 0

                polygon.useStyle(bandStyle)

                // Name the band 'item' (per-datum element name, matching FunnelView/PieView).
                polygon.name = "item"

                // layerGroup.add(polygon);  group.add(layerGroup);
                _ = layerGroup.add(polygon)
                _ = group.add(layerGroup)
                newLayersGroups[idx] = layerGroup

                // Upstream reveals each new band with a left-to-right clip rectangle, not an opacity
                // fade. The clip owns the animator and removes itself when the reveal completes.
                if seriesModel.isAnimationEnabled() == true, let bounds = polygon.getBoundingRect() {
                    polygon.setClipPath(themeRiverGridClip(bounds, seriesModel) { [weak polygon] in
                        polygon?.removeClipPath()
                    })
                }
            }
            else {
                // upstream 'update' branch: reuse the matched old layer group and MORPH its band's edges.
                //   const layerGroup = oldLayersGroups[oldIdx];
                //   polygon = layerGroup.childAt(0) as ECPolygon;
                //   group.add(layerGroup);  newLayersGroups[idx] = layerGroup;
                let layerGroup = oldLayersGroups[oldIdx!]
                polygon = layerGroup.childAt(0) as! ECPolygon
                _ = group.add(layerGroup)   // re-add is a no-op if already a child (preserves order)
                newLayersGroups[idx] = layerGroup

                // upstream (ThemeRiverView.ts:139): saveOldStyle(polygon) on the update/morph path —
                //   capture the PREVIOUS render's style BEFORE the new `useStyle` overwrites it, so a
                //   merge-mode style transition (universalTransition's animateElementStyles) can tween
                //   old→new. Upstream calls it after `updateProps` (which does not touch style) but before
                //   the final `useStyle`; here `useStyle` runs first in the branch, so capture just ahead.
                saveOldStyle(polygon)
                polygon.useStyle(bandStyle)

                updateProps(
                    polygon,
                    ["shape": ["points": points0, "stackedOnPoints": points1] as [String: Any]],
                    seriesModel
                )
            }

            //   const textLayout = data.getItemLayout(indices[0]);
            let textLayout = indices.first.flatMap { data.getItemLayout($0) as? [String: Any] }
            //   const labelModel = seriesModel.getModel('label');  const margin = labelModel.get('margin');
            let labelModel = seriesModel.getModel("label")
            let margin = number.optionNumber(labelModel.get("margin")) ?? 0

            // upstream keys/labels the band by indices[j - 1] (the layer's LAST data index after the loop);
            //   the layer name is identical across the layer's indices, so this is the band's series name.
            if let last = indices.last {
                // setLabelStyle(polygon, getLabelStatesModels(seriesModel), { labelDataIndex, defaultText,
                //   inheritColor }, { normal: { verticalAlign: 'middle' } });
                var opt = SetLabelStyleOpt()
                opt.labelDataIndex = Double(last)
                // defaultText: data.getName(indices[j - 1]) — the layer/series name. Without a `labelFetcher` a
                //   `label.formatter` has no effect, as upstream.
                opt.defaultText = data.getName(last)
                opt.inheritColor = (styleBag as? [String: Any])?["fill"]

                var normalSpec = TextStyleProps()
                normalSpec.verticalAlign = .middle

                labelStyle.setLabelStyle(
                    polygon,
                    labelStyle.getLabelStatesModels(seriesModel),
                    opt,
                    [.normal: normalSpec]
                )

                // polygon.setTextConfig({ position: null, local: true });
                //   Drop the position so the band positions its label manually, and apply the host transform.
                var tc = polygon.textConfig ?? ElementTextConfig()
                tc.position = nil
                tc.local = true
                polygon.textConfig = tc

                // const labelEl = polygon.getTextContent();
                //   labelEl.x = textLayout.x - margin;  labelEl.y = textLayout.y0 + textLayout.y / 2;
                if let labelEl = polygon.getTextContent(), let tl = textLayout {
                    labelEl.x = (number.optionNumber(tl["x"]) ?? 0) - margin
                    labelEl.y = (number.optionNumber(tl["y0"]) ?? 0) + (number.optionNumber(tl["y"]) ?? 0) / 2
                }
            }

            // upstream: data.setItemGraphicEl(idx, polygon). ThemeRiver's interactive item index is
            // the LAYER index (0...layerCount-1), not the last raw datum index in that layer. Keeping
            // this mapping exact is load-bearing for highlight/downplay and deterministic hover actions.
            data.setItemGraphicEl(idx, polygon)

            // upstream (ThemeRiverView.ts:168-171): the band's hover wiring — state styles + the
            //   highDown-dispatcher mark. Runs on both the add and update paths.
            states.setStatesStylesFromModel(polygon, seriesModel)
            states.toggleHoverEmphasis(polygon, focus, blurScope, isDisabled)
        }

        // upstream: dataDiffer.add(bind(process,this,'add')).update(...).remove(...).execute();
        dataDiffer
            .add { newIdx in process("add", newIdx, nil) }
            .update { newIdx, oldIdx in process("update", newIdx, oldIdx) }
            .remove { oldIdx in process("remove", oldIdx, nil) }
            .execute()

        // this._layersSeries = layersSeries;  this._layers = newLayersGroups;
        //   Every new-array index is visited by add or update (DataDiffer oneToOne), so `newLayersGroups`
        //   is fully populated and index-aligned with `layersSeries` — compactMap just drops the Optional.
        self._layersSeries = layersSeries
        self._layers = newLayersGroups.compactMap { $0 }
    }

    // The base `ChartView.remove`/`dispose` carry (ecModel, api); upstream ThemeRiverView does not
    //   override them (default ChartView.remove clears the group), so neither is overridden here.
}

// upstream createGridClipShape(rect, seriesModel, cb): reveal a new band from left to right.
private func themeRiverGridClip(
    _ rect: BoundingRect, _ seriesModel: ThemeRiverSeriesModel, _ cb: @escaping () -> Void
) -> Rect {
    var initial = RectShape()
    initial.x = rect.x - 10
    initial.y = rect.y - 10
    initial.width = 0
    initial.height = rect.height + 20
    let clip = Rect(["shape": initial as PathShape])
    initProps(
        clip,
        ["shape": [
            "x": rect.x - 50,
            "width": rect.width + 100,
            "height": rect.height + 20
        ] as [String: Any]],
        seriesModel, nil, cb
    )
    return clip
}

// export default ThemeRiverView;  -> `open class ThemeRiverView` above.

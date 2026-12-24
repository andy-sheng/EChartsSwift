// Ported from echarts/src/chart/helper/whiskerBoxCommon.ts — keep in sync with upstream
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

// upstream:
//   interface CommonOption extends SeriesOption, SeriesOnCartesianOptionMixin {
//       // - 'horizontal': Multiple whisker boxes (each drawn vertically)
//       //      are arranged side by side horizontally.
//       // - 'vertical': The opposite.
//       layout?: LayoutOrient
//       // data?: (DataItemOption | number[])[]
//   }
//   type WhiskerBoxCommonData = (DataItemOption | number[])[];
//   interface DataItemOption { value?: number[] }
// The option tree is the dynamic `[String: Any]` bag (CONVENTIONS §2).

// upstream: class WhiskerBoxCommonMixin, applied with `mixin(SeriesModel, WhiskerBoxCommonMixin, true)`.
// a protocol with an extension stands for the mixin. The class that conforms stores
//   `_baseAxisDim` and `_layout`, and its overrides of `getInitialData` and `getBaseAxis` call
//   `whiskerBoxGetInitialData` and `whiskerBoxGetBaseAxis`: a member of an extension cannot override.
public protocol WhiskerBoxCommonMixin: SeriesModel {

    // upstream: private _baseAxisDim: string;
    var _baseAxisDim: String { get set }

    var defaultValueDimensions: [CoordDimensionDimsDefItem] { get }

    /**
     * Computed layout.
     */
    // upstream: private _layout: CommonOption['layout'];
    var _layout: String? { get set }
}

extension WhiskerBoxCommonMixin {

    /**
     * @private
     */
    func _hasEncodeRule(_ key: String) -> Bool {
        let encodeRules = self.getEncode()
        return encodeRules != nil && encodeRules!.get(key) != nil
    }

    /**
     * @override
     */
    // upstream: getInitialData(option: Opts, ecModel: GlobalModel): SeriesData
    func whiskerBoxGetInitialData(_ option: ModelOption?, _ ecModel: GlobalModel?) -> SeriesData? {
        // When both types of xAxis and yAxis are 'value', layout is
        // needed to be specified by user. Otherwise, layout can be
        // judged by which axis is category.

        var ordinalMeta: OrdinalMeta?

        // upstream throws when an axis is missing. Here the series gets its data without an
        //   axis type, and the driver leaves the series out, because it has no coordinate system.
        let xAxisModel = ecModel?.getComponent("xAxis", number.optionNumber(self.get("xAxisIndex"))) as? CartesianAxisModel
        let yAxisModel = ecModel?.getComponent("yAxis", number.optionNumber(self.get("yAxisIndex"))) as? CartesianAxisModel
        let xAxisType = xAxisModel?.get("type") as? String
        let yAxisType = yAxisModel?.get("type") as? String
        var addOrdinal = false

        // Theoretically, if `encode` and/or `layout` are not specified, they can be derived from
        // the specified one (also according to axis types). However, only the logic for deriving
        // `encode` from `layout` is implemented; the reverse direction is not implemented yet,
        // due to its complexity and low priority.
        // let layout = option.layout;
        var layout = (option as? [String: Any])?["layout"] as? String
        // 'category' axis has historically been enforcing `layout` regardless of its presence.
        // This behavior is preserved until it causes problems.
        if xAxisType == "category" {
            layout = "horizontal"
            ordinalMeta = (xAxisModel as? AxisModelExtendedInCreator)?.getOrdinalMeta()
            addOrdinal = !self._hasEncodeRule("x")
        }
        else if yAxisType == "category" {
            layout = "vertical"
            ordinalMeta = (yAxisModel as? AxisModelExtendedInCreator)?.getOrdinalMeta()
            addOrdinal = !self._hasEncodeRule("y")
        }
        // if (!layout) { ... }
        if layout == nil || layout!.isEmpty {
            layout = yAxisType == "time" ? "vertical" : "horizontal"
            // It is theoretically possible for an axis with type "time" to serve as the "value axis".
            // `layout` can be explicitly specified for that case.
        }
        // Do not assign the computed `layout` to `option.layout`, otherwise the idempotent may be broken.
        self._layout = layout

        let coordDims = ["x", "y"]
        let baseAxisDimIndex = layout == "horizontal" ? 0 : 1
        let baseAxisDim = coordDims[baseAxisDimIndex]
        self._baseAxisDim = baseAxisDim
        let otherAxisDim = coordDims[1 - baseAxisDimIndex]
        let axisTypes = [xAxisType, yAxisType]
        let baseAxisType = axisTypes[baseAxisDimIndex]
        let otherAxisType = axisTypes[1 - baseAxisDimIndex]
        // const data = option.data as WhiskerBoxCommonData;
        let data = (option as? [String: Any])?["data"] as? [Any]

        // Clone a new data for next setOption({}) usage.
        // Avoid modifying current data will affect further update.
        // upstream adds the index to the items that the source refers to and puts copies
        //   without the index into the option. The source holds a value copy here, so it is prepared
        //   again from the items with the index, and then the option gets its own items back. Without
        //   that, every later merge would add one more index.
        if let data = data, addOrdinal {
            var newSourceData: [Any] = []
            util.each(data) { item, index in
                if let row = item as? [Double] {
                    // Keep the type of the row, see `DefaultDataProvider.NumericRawData`.
                    newSourceData.append([Double(index)] + row)
                }
                else if util.isArray(item) {
                    // item.unshift(index);
                    var arr = (item as? [Any]) ?? []
                    arr.insert(Double(index), at: 0)
                    newSourceData.append(arr)
                }
                else if var itemObj = item as? [String: Any], util.isArray(itemObj["value"]) {
                    // item.value.unshift(index);
                    var valueArr = (itemObj["value"] as? [Any]) ?? []
                    valueArr.insert(Double(index), at: 0)
                    itemObj["value"] = valueArr
                    newSourceData.append(itemObj)
                }
                else {
                    newSourceData.append(item)
                }
            }
            if var opt = self.option as? [String: Any] {
                opt["data"] = newSourceData
                self.option = opt
            }
            let sourceManager = self.getSourceManager()
            sourceManager.dirty()
            sourceManager.prepareSource()
            // option.data = newOptionData;
            if var opt = self.option as? [String: Any] {
                opt["data"] = data
                self.option = opt
            }
        }

        let defaultValueDimensions = self.defaultValueDimensions
        // const coordDimensions: CoordDimensionDefinition[] = [{...}, {...}];
        var baseDimDef = CoordDimensionDefinition()
        baseDimDef.name = baseAxisDim
        baseDimDef.type = getDimensionTypeByAxis(baseAxisType ?? "")
        baseDimDef.ordinalMeta = ordinalMeta
        var baseOtherDims = DataVisualDimensions()
        baseOtherDims.tooltip = false
        baseOtherDims.itemName = 0
        baseDimDef.otherDims = baseOtherDims
        baseDimDef.dimsDef = ["base"]

        var otherDimDef = CoordDimensionDefinition()
        otherDimDef.name = otherAxisDim
        otherDimDef.type = getDimensionTypeByAxis(otherAxisType ?? "")
        otherDimDef.dimsDef = defaultValueDimensions.map { $0 as Any }   // defaultValueDimensions.slice()

        let coordDimensions: [CoordDimensionDefinitionLoose] = [baseDimDef, otherDimDef]

        return createSeriesDataSimply(
            self,
            PrepareSeriesDataSchemaParams(
                coordDimensions: coordDimensions,
                dimensionsCount: Double(defaultValueDimensions.count + 1),
                // zrUtil.curry(makeSeriesEncodeForAxisCoordSys, coordDimensions, this as any)
                encodeDefaulter: { (src: Source, _: Double) -> OptionEncode in
                    let internalEncode = sourceHelper.makeSeriesEncodeForAxisCoordSys(coordDimensions, self, src)
                    return internalEncode.mapValues { $0 as Any } as OptionEncode
                }
            )
        )
    }

    /**
     * If horizontal, base axis is x, otherwise y.
     * @override
     */
    // upstream: getBaseAxis(): Axis2D
    func whiskerBoxGetBaseAxis() -> Axis2D? {
        let dim = self._baseAxisDim
        let axisModel = self.ecModel?.getComponent(
            dim + "Axis", number.optionNumber(self.get(dim + "AxisIndex"))
        ) as? CartesianAxisModel
        return axisModel?.axis as? Axis2D
    }

    public func getWhiskerBoxesLayout() -> String? {
        return self._layout
    }

}

/**
 * PENDING: We do not use zr Element clipPath due to performance consideration,
 * although it may be further optimized.
 */
// only `itemLayout.ends` is read, so the item layout of either series can be passed.
func resolveNormalBoxClipping(_ clipArea: CoordinateSystemClipArea, _ ends: [[Double]]) -> ShapeClipKind {
    let count = ends.count
    var containCount = 0
    for i in 0..<count {
        // clip if any points is out of the area, otherwise the shape may partially
        // out of the coord sys area and overlap with axis labels.
        if clipArea.contain(ends[i][0], ends[i][1]) {
            containCount += 1
        }
    }
    return containCount == 0 ? SHAPE_CLIP_KIND_FULLY_CLIPPED
        : containCount < count ? SHAPE_CLIP_KIND_PARTIALLY_CLIPPED
        : SHAPE_CLIP_KIND_NOT_CLIPPED
}

// Ported from echarts/src/component/visualMap/helper.ts — keep in sync with upstream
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

// import * as zrUtil from 'zrender/src/core/util';        -> `util.each` (ZRenderKit).
// import {getLayoutRect} from '../../util/layout';        -> `layout.getLayoutRect` (util/layout.swift).
// import VisualMapModel from './VisualMapModel';          -> component/visualMap/VisualMapModel.swift.
// import ExtensionAPI from '../../core/ExtensionAPI';      -> `ExtensionAPI` (core/ExtensionAPI.swift).
// import { Payload } from '../../util/types';              -> `Payload` (util/types.swift).

// const paramsSet = [
//     ['left', 'right', 'width'],
//     ['top', 'bottom', 'height']
// ] as const;
let visualMapParamsSet: [[String]] = [
    ["left", "right", "width"],
    ["top", "bottom", "height"]
]
// export type ItemHorizontalAlign = typeof paramsSet[0][number];  -> 'left' | 'right' | 'width'
public typealias ItemHorizontalAlign = String
// export type ItemVerticalAlign = typeof paramsSet[1][number];    -> 'top' | 'bottom' | 'height'
public typealias ItemVerticalAlign = String
// export type ItemAlign = ItemVerticalAlign | ItemHorizontalAlign;
public typealias ItemAlign = String

/**
 * @param visualMapModel
 * @param api
 * @param itemSize always [short, long]
 * @return {string} 'left' or 'right' or 'top' or 'bottom'
 */
// export function getItemAlign(visualMapModel, api, itemSize): ItemAlign
func getItemAlign(_ visualMapModel: VisualMapModel, _ api: ExtensionAPI, _ itemSize: [Double]) -> ItemAlign {
    let itemAlign = visualMapModel.get("align") as? String

    // if (itemAlign != null && itemAlign !== 'auto') { return itemAlign as ItemAlign; }
    if let itemAlign = itemAlign, itemAlign != "auto" {
        return itemAlign
    }

    // Auto decision align.
    let ecSize = BoundingRect(0, 0, api.getWidth(), api.getHeight())
    let realIndex = (visualMapModel.get("orient") as? String) == "horizontal" ? 1 : 0

    let reals = visualMapParamsSet[realIndex]
    let fakeValue: [Any?] = [0.0, nil, 10.0]

    var layoutInput: [String: Any] = [:]
    for i in 0..<3 {
        layoutInput[visualMapParamsSet[1 - realIndex][i]] = fakeValue[i]
        layoutInput[reals[i]] = i == 2 ? itemSize[0] : visualMapModel.get(reals[i])
    }

    let margin = normalizeVisualMapPadding(visualMapModel.get("padding"))
    let rect = layout.getLayoutRect(layoutInput as Any?, ecSize, margin)

    // const rParam = ([['x', 'width', 3], ['y', 'height', 0]] as const)[realIndex];
    // (rect.margin[rParam[2]] || 0) + rect[rParam[0]] + rect[rParam[1]] * 0.5 < ecSize[rParam[1]] * 0.5
    //   (`getLayoutRect` returns no margin, so it is taken from the padding.)
    let isBefore = realIndex == 0
        ? margin[3] + rect.x + rect.width * 0.5 < ecSize.width * 0.5
        : margin[0] + rect.y + rect.height * 0.5 < ecSize.height * 0.5
    return reals[isBefore ? 0 : 1]
}

/**
 * Prepare dataIndex for outside usage, where dataIndex means rawIndex, and
 * dataIndexInside means filtered index.
 */
// export function makeHighDownBatch(batch: Payload['batch'], visualMapModel: VisualMapModel): Payload['batch']
//   Upstream changes the items in place, here a `BatchItem` becomes a `PayloadItem`.
func makeHighDownBatch(_ batch: [BatchItem], _ visualMapModel: VisualMapModel) -> [PayloadItem] {
    var out: [PayloadItem] = []
    for item in batch {
        var p = PayloadItem()
        p.other["seriesId"] = item.seriesId
        // batchItem.dataIndexInside = batchItem.dataIndex; batchItem.dataIndex = null;
        p.other["dataIndexInside"] = item.dataIndex
        p.other["highlightKey"] = "visualMap" + String(Int(visualMapModel.componentIndex))
        out.append(p)
    }
    return out
}

// The result of `findTargetDataIndices` ([{seriesId, dataIndex: number[]}]) as `BatchItem`s.
func targetDataIndicesToBatchItems(_ list: [[String: Any]]) -> [BatchItem] {
    return list.compactMap { dict in
        guard let seriesId = dict["seriesId"] else { return nil }
        let dataIndex = dict["dataIndex"] ?? ([] as [Double])
        return BatchItem(seriesId: seriesId, dataIndex: dataIndex)
    }
}

/// `formatUtil.normalizeCssArray(padding || 0)` on the dynamic `number | number[]` option value.
func normalizeVisualMapPadding(_ v: Any?) -> [Double] {
    if let arr = v as? [Double] {
        return format.normalizeCssArray(arr)
    }
    if let arr = v as? [Any] {
        return format.normalizeCssArray(arr.map { number.optionNumber($0) ?? 0 })
    }
    if let d = number.optionNumber(v) {
        return format.normalizeCssArray(d)
    }
    return format.normalizeCssArray(0.0)
}

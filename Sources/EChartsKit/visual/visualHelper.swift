// Ported from echarts/src/visual/helper.ts — keep in sync with upstream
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
 * A mapping of visual provided to developer and visual stored in the List module.
 * To developer:
 *  'color', 'opacity', 'symbol', 'symbolSize'...
 * In the List module storage:
 *  'style', 'symbol', 'symbolSize'...
 */
// The name `helper.swift` is taken by scale/helper.swift of the same target.

import Foundation
import ZRenderKit
// import SeriesData from '../data/SeriesData';   -> data/SeriesData.swift

// export function getItemVisualFromData(data, dataIndex, key)
func getItemVisualFromData(_ data: SeriesData, _ dataIndex: Int, _ key: String) -> Any? {
    switch key {
    case "color":
        // const style = data.getItemVisual(dataIndex, 'style'); return style[data.getVisual('drawType')];
        let style = data.getItemVisual(dataIndex, "style") as? [String: Any]
        let drawType = (data.getVisual("drawType") as? String) ?? "fill"
        return style?[drawType]
    case "opacity":
        return (data.getItemVisual(dataIndex, "style") as? [String: Any])?["opacity"]
    case "symbol", "symbolSize", "liftZ":
        return data.getItemVisual(dataIndex, key)
    default:
        if __DEV__ {
            // console.warn(`Unknown visual type ${key}`);
            log.warn("Unknown visual type \(key)")
        }
        return nil
    }
}

// export function getVisualFromData(data, key)
func getVisualFromData(_ data: SeriesData, _ key: String) -> Any? {
    switch key {
    case "color":
        // const style = data.getVisual('style'); return style[data.getVisual('drawType')];
        let style = data.getVisual("style") as? [String: Any]
        let drawType = (data.getVisual("drawType") as? String) ?? "fill"
        return style?[drawType]
    case "opacity":
        return (data.getVisual("style") as? [String: Any])?["opacity"]
    case "symbol", "symbolSize", "liftZ":
        return data.getVisual(key)
    default:
        if __DEV__ {
            // console.warn(`Unknown visual type ${key}`);
            log.warn("Unknown visual type \(key)")
        }
        return nil
    }
}

// export function setItemVisualFromData(data, dataIndex, key, value)
func setItemVisualFromData(_ data: SeriesData, _ dataIndex: Int, _ key: String, _ value: Any?) {
    switch key {
    case "color":
        // Make sure not sharing style object.
        _ = data.ensureUniqueItemVisual(dataIndex, "style")
        var style = (data.getItemVisual(dataIndex, "style") as? [String: Any]) ?? [:]
        let drawType = (data.getVisual("drawType") as? String) ?? "fill"
        // A value without a colour must not get the default colour of a path. NSNull says so to `barStyleFromDict`.
        style[drawType] = value ?? NSNull()
        data.setItemVisual(dataIndex, "style", style)
        // Mark the color has been changed, not from palette anymore
        data.setItemVisual(dataIndex, "colorFromPalette", false)
    case "opacity":
        _ = data.ensureUniqueItemVisual(dataIndex, "style")
        var style = (data.getItemVisual(dataIndex, "style") as? [String: Any]) ?? [:]
        style["opacity"] = value
        data.setItemVisual(dataIndex, "style", style)
    case "symbol", "symbolSize", "liftZ":
        data.setItemVisual(dataIndex, key, value)
    default:
        if __DEV__ {
            // console.warn(`Unknown visual type ${key}`);
            log.warn("Unknown visual type \(key)")
        }
    }
}

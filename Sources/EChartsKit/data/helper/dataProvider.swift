// Ported from echarts/src/data/helper/dataProvider.ts — keep in sync with upstream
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

// TODO
// ??? refactor? check the outer usage of data provider.
// merge with defaultDimValueGetter?

import Foundation
import ZRenderKit
// import {isTypedArray, extend, assert, each, isObject, bind, isArray} from 'zrender/src/core/util';
// import {getDataItemValue} from '../../util/model';      -> model.getDataItemValue (EChartsKit)
// import { createSourceFromSeriesDataOption, Source, isSourceInstance } from '../Source';
//   `Source`, `createSourceFromSeriesDataOption`, `isSourceInstance` live in
//   data/Source.swift.
// import {ArrayLike, Dictionary} from 'zrender/src/core/types';   -> ZRenderKit
// import SeriesData from '../SeriesData';
//   -> `SeriesData` (data/SeriesData.swift).
// import { error } from '../../util/log';                          -> log.error (EChartsKit)

public protocol DataProvider: AnyObject {
    /**
     * true: all of the value are in primitive type (in type `OptionDataValue`).
     * false: Not sure whether any of them is non primitive type (in type `OptionDataItemObject`).
     *     Like `data: [ { value: xx, itemStyle: {...} }, ...]`
     *     At present it only happen in `SOURCE_FORMAT_ORIGINAL`.
     */
    var pure: Bool { get }   // upstream: pure?: boolean
    /**
     * If data is persistent and will not be released after use.
     */
    var persistent: Bool { get }   // upstream: persistent?: boolean

    func getSource() -> Source
    func count() -> Double
    func getItem(_ idx: Double, _ out: ArrayLike<OptionDataValue>?) -> OptionDataItem
    // upstream optional methods (`fillStorage?`, `appendData?`, `clean?`):
    func fillStorage(
        _ start: Double,
        _ end: Double,
        _ out: inout [ArrayLike<ParsedValue>],
        _ extent: inout [[Double]]
    )
    func appendData(_ newData: OptionSourceData)
    func clean()
}

// model the upstream optional interface members with default no-op impls so
// conformers need not implement them (TS `fillStorage?`/`appendData?`/`clean?`).
extension DataProvider {
    public func fillStorage(
        _ start: Double, _ end: Double,
        _ out: inout [ArrayLike<ParsedValue>], _ extent: inout [[Double]]
    ) {}
    public func appendData(_ newData: OptionSourceData) {}
    public func clean() {}
}

/**
 * If normal array used, mutable chunk size is supported.
 * If typed array used, chunk size must be fixed.
 */
public final class DefaultDataProvider: DataProvider {

    private var _source: Source

    fileprivate var _data: OptionSourceData?

    /// Series data in the "original" format that consists of numbers only, in the type that a Swift caller
    /// gives it: `[a, b]` or `[[a, b], [c, d]]`. It is kept as it is, `_data` is nil then.
    /// Such data has no item options and no names, and `DataStore` can fill its columns without looking at
    /// each value through `Any`.
    enum NumericRawData {
        case items([Double])
        case rows([[Double]])

        var count: Int {
            switch self {
            case .items(let items): return items.count
            case .rows(let rows): return rows.count
            }
        }

        subscript(_ idx: Int) -> Any {
            switch self {
            case .items(let items): return items[idx]
            case .rows(let rows): return rows[idx]
            }
        }

        /// - Returns: false when `newData` is not of the same kind.
        mutating func append(_ newData: NumericRawData) -> Bool {
            switch (self, newData) {
            case (.items(var items), .items(let newItems)):
                self = .items([])   // or `items` would be copied
                items.append(contentsOf: newItems)
                self = .items(items)
                return true
            case (.rows(var rows), .rows(let newRows)):
                self = .rows([])
                rows.append(contentsOf: newRows)
                self = .rows(rows)
                return true
            default:
                return false
            }
        }
    }

    fileprivate(set) var numericRawData: NumericRawData?

    fileprivate var _offset: Double = 0

    fileprivate var _dimSize: Double = 0

    public var pure: Bool = false       // static protoInitialize: proto.pure = false

    public var persistent: Bool = true  // static protoInitialize: proto.persistent = true

    // upstream replaces `getItem`/`count`/`fillStorage`/`appendData`/`clean`
    // on the instance at runtime (via `extend(provider, methods)` + `bind(...)`). Swift cannot
    // re-bind methods, so the mounted implementations are stored as closures here and the
    // instance methods below forward to them.
    fileprivate var _getItem: ((Double, ArrayLike<OptionDataValue>?) -> OptionDataItem)!
    fileprivate var _count: (() -> Double)!
    fileprivate var _appendData: ((OptionSourceData) -> Void)?
    fileprivate var _fillStorage: ((Double, Double, inout [ArrayLike<ParsedValue>], inout [[Double]]) -> Void)?
    fileprivate var _clean: (() -> Void)?

    public init(_ sourceParam: Any, _ dimSize: Double? = nil) {
        // let source: Source;
        let source: Source = !isSourceInstance(sourceParam)
            ? createSourceFromSeriesDataOption(sourceParam as OptionSourceData)
            : (sourceParam as! Source)

        // declare source is Source;
        self._source = source
        let data = source.data
        self._data = data
        let sourceFormat = source.sourceFormat
        let seriesLayoutBy = source.seriesLayoutBy

        // Typed array. TODO IE10+?
        if sourceFormat == SOURCE_FORMAT_TYPED_ARRAY {
            if __DEV__ {
                // throw new Error('Typed array data must specify dimension size');
                util.assert(dimSize != nil, "Typed array data must specify dimension size")
            }
            self._offset = 0
            self._dimSize = dimSize ?? 0
            self._data = typedArrayToDoubles(data)
        }

        if __DEV__ {
            let validator = rawSourceDataValidatorMap[getMethodMapKey(sourceFormat, seriesLayoutBy)]
            validator?(data, source.dimensionsDefine ?? [])
        }

        mountMethods(self, data, source)
    }

    public func getSource() -> Source {
        return self._source
    }

    public func count() -> Double {
        return self._count()
    }

    public func getItem(_ idx: Double, _ out: ArrayLike<OptionDataValue>? = nil) -> OptionDataItem {
        return self._getItem(idx, out)
    }

    // PORT bridge (not upstream): upstream mutates a raw option data item BY REFERENCE — e.g.
    //   `SankeySeriesModel.setNodePosition` sets `option.data[i].localX/localY` — and because this
    //   provider's `_data` IS that same array reference, the mutation is immediately visible through
    //   `getItem`. Swift arrays/dicts are VALUE types, so a write to the series option never reaches this
    //   provider's `_data` copy. This setter writes the field back into `_data` so `getItem(idx)[key]`
    //   reflects it — reproducing the shared-reference semantics (same spirit as the `appendData` note
    //   above, which reassigns `_data` because Swift arrays are value types). Object/original source only
    //   (each raw item is a `[String: Any]` dict); a no-op otherwise.
    public func setRawItemField(_ idx: Int, _ key: String, _ value: Any?) {
        if var arr = self._data as? [Any?], idx >= 0, idx < arr.count {
            if var dict = arr[idx] as? [String: Any] {
                dict[key] = value
                arr[idx] = dict
                self._data = arr
            }
        }
        else if var arr = self._data as? [Any], idx >= 0, idx < arr.count {
            if var dict = arr[idx] as? [String: Any] {
                dict[key] = value
                arr[idx] = dict
                self._data = arr
            }
        }
    }

    public func fillStorage(
        _ start: Double, _ end: Double,
        _ out: inout [ArrayLike<ParsedValue>], _ extent: inout [[Double]]
    ) {
        self._fillStorage?(start, end, &out, &extent)
    }

    // Internal typed-column entry point; the public ArrayLike provider API remains compatible.
    func fillStorage(_ start: Double, _ end: Double, _ out: inout [DataValueChunk], _ extent: inout [[Double]]) {
        fillStorageForTypedArray(self, start, end, &out, &extent)
    }

    public func appendData(_ newData: OptionSourceData) {
        self._appendData?(newData)
    }

    public func clean() {
        self._clean?()
    }
}


// ---------------------------------------------------------------------------
// upstream: `DefaultDataProvider.internalField` IIFE — `mountMethods` + the per-format
// method tables. Kept as file-scope helpers; structure preserved.
// ---------------------------------------------------------------------------

private func mountMethods(_ provider: DefaultDataProvider, _ data: OptionSourceData, _ source: Source) {
    let sourceFormat = source.sourceFormat
    let seriesLayoutBy = source.seriesLayoutBy
    let startIndex = source.startIndex
    let dimsDef = source.dimensionsDefine ?? []

    let methods = providerMethods[getMethodMapKey(sourceFormat, seriesLayoutBy)]
    if __DEV__ {
        // upstream asserts. The format is unknown when the user gives a `source` of an
        //   unsupported shape or none at all, which must not stop the app: the data is empty then.
        if methods == nil {
            log.error("Invalide sourceFormat: " + sourceFormat)
        }
    }

    // extend(provider, methods) — copy the per-format fields onto the provider.
    if let methods = methods {
        if let pure = methods.pure { provider.pure = pure }
        if let persistent = methods.persistent { provider.persistent = persistent }
        if let appendData = methods.appendData {
            provider._appendData = { [unowned provider] newData in appendData(provider, newData) }
        }
        if let clean = methods.clean {
            provider._clean = { [unowned provider] in clean(provider) }
        }
    }

    if sourceFormat == SOURCE_FORMAT_TYPED_ARRAY {
        provider._getItem = { [unowned provider] idx, out in getItemForTypedArray(provider, idx, out) }
        provider._count = { [unowned provider] in countForTypedArray(provider) }
        provider._fillStorage = { [unowned provider] start, end, storage, extent in
            fillStorageForTypedArray(provider, start, end, &storage, &extent)
        }
    }
    else if sourceFormat == SOURCE_FORMAT_ORIGINAL, let numericRawData = getNumericRawData(data) {
        provider.numericRawData = numericRawData
        provider._data = nil
        // No item is an object with a name, an id or options.
        provider.pure = true
        provider._getItem = { [unowned provider] idx, _ in
            let i = Int(idx)
            guard let rawData = provider.numericRawData else {
                // After an `appendData` with something else.
                return getItemSimply(provider._data ?? [], startIndex, dimsDef, idx, nil)
            }
            return i >= 0 && i < rawData.count ? rawData[i] : NSNull()
        }
        provider._count = { [unowned provider] in
            provider.numericRawData.map { Double($0.count) }
                ?? countSimply(provider._data ?? [], startIndex, dimsDef)
        }
    }
    else {
        let rawItemGetter = getRawSourceItemGetter(sourceFormat, seriesLayoutBy)
        provider._data = bridgeRawData(data, sourceFormat)
        // upstream binds the `data` reference; we read `provider._data` live so that
        // `appendData` (which reassigns `_data`, since Swift arrays are value types) is visible.
        provider._getItem = { [unowned provider] idx, out in
            rawItemGetter(provider._data ?? [], startIndex, dimsDef, idx, out)
        }
        let rawCounter = getRawSourceDataCounter(sourceFormat, seriesLayoutBy)
        provider._count = { [unowned provider] in
            rawCounter(provider._data ?? [], startIndex, dimsDef)
        }
    }
}

/// See `DefaultDataProvider.NumericRawData`. Asks for the exact type of the array, or of each item when it is an
/// `[Any]`: a cast would also accept (and convert) boxed booleans and integers.
private func getNumericRawData(_ data: OptionSourceData) -> DefaultDataProvider.NumericRawData? {
    let type = Swift.type(of: data)
    if type == [Double].self, let items = data as? [Double] { return .items(items) }
    if type == [[Double]].self, let rows = data as? [[Double]] { return .rows(rows) }
    if type == [Any].self, let arr = data as? [Any], let first = arr.first {
        let itemType = Swift.type(of: first)
        guard itemType == Double.self || itemType == [Double].self,
              arr.allSatisfy({ Swift.type(of: $0) == itemType }) else { return nil }
        if itemType == Double.self { return (data as? [Double]).map { .items($0) } }
        return (data as? [[Double]]).map { .rows($0) }
    }
    return nil
}

// PORT PERF (no upstream analogue — JS is untyped): the getters and counters below cast the whole
//   `rawData` to one container type (`[Any?]`, `[[Any]]`, `[String: [Any?]]`) on every call. When the
//   value has exactly this type already, that is a cheap check. Otherwise (`[[Double]]` series data,
//   a `[Any]` of rows, ...) every element is converted again, and since `getItem` runs once per datum,
//   reading n items takes O(n²). So everything that calls a getter converts the data once, up front.
func bridgeRawData(_ data: OptionSourceData, _ sourceFormat: SourceFormat) -> OptionSourceData {
    switch sourceFormat {
    case SOURCE_FORMAT_ORIGINAL, SOURCE_FORMAT_OBJECT_ROWS:
        if let bridged = data as? [Any?] { return bridged }
    case SOURCE_FORMAT_ARRAY_ROWS:
        if let bridged = data as? [[Any]] { return bridged }
    case SOURCE_FORMAT_KEYED_COLUMNS:
        if let bridged = data as? [String: [OptionDataValue]] { return bridged }
        // Upstream reads `undefined` from a column that is null or a single value.
        if let columns = data as? [String: Any] {
            return columns.compactMapValues { $0 as? [OptionDataValue] }
        }
    default:
        break
    }
    return data
}

// The typed array methods read a `[Double]`, as `ContiguousArray<Float>` etc. have no common type.
private func typedArrayToDoubles(_ data: OptionSourceData) -> OptionSourceData {
    switch data {
    case let data as ContiguousArray<Double>: return Array(data)
    case let data as ContiguousArray<Float>: return data.map { Double($0) }
    case let data as ContiguousArray<Int8>: return data.map { Double($0) }
    case let data as ContiguousArray<UInt8>: return data.map { Double($0) }
    case let data as ContiguousArray<Int16>: return data.map { Double($0) }
    case let data as ContiguousArray<UInt16>: return data.map { Double($0) }
    case let data as ContiguousArray<Int32>: return data.map { Double($0) }
    case let data as ContiguousArray<UInt32>: return data.map { Double($0) }
    default: return data
    }
}

private let getItemForTypedArray: (DefaultDataProvider, Double, ArrayLike<OptionDataValue>?) -> OptionDataItem = {
    provider, idxIn, outIn in
    let idx = idxIn - provider._offset
    var out: ArrayLike<OptionDataValue> = outIn ?? []
    let data = (provider._data as? [Double]) ?? []
    let dimSize = provider._dimSize
    let offset = dimSize * idx
    var i = 0.0
    while i < dimSize {
        let dst = Int(offset + i)
        ensureSize(&out, dst + 1)
        out[dst] = (dst >= 0 && dst < data.count) ? data[dst] : nil
        i += 1
    }
    return out
}

// Swift-only buffer constraint: share the upstream loop between the public ArrayLike API and
// internal contiguous numeric columns, avoiding a per-element closure or existential dispatch.
private protocol ParsedValueBuffer {
    var count: Int { get }
    subscript(index: Int) -> ParsedValue { get set }
    mutating func append(_ value: ParsedValue)
}
extension Array: ParsedValueBuffer where Element == ParsedValue {}
extension DataValueChunk: ParsedValueBuffer {}

private func fillStorageForTypedArray<Buffer: ParsedValueBuffer>(
    _ provider: DefaultDataProvider, _ start: Double, _ end: Double,
    _ storage: inout [Buffer], _ extent: inout [[Double]]
) {
    let data = (provider._data as? [Double]) ?? []
    let dimSize = provider._dimSize

    var dim = 0.0
    while dim < dimSize {
        var dimExtent = extent[Int(dim)]
        var min = (dimExtent.count > 0 && !dimExtent[0].isNaN) ? dimExtent[0] : Double.infinity
        var max = (dimExtent.count > 1 && !dimExtent[1].isNaN) ? dimExtent[1] : -Double.infinity
        let count = end - start
        var arr = storage[Int(dim)]
        var i = 0.0
        while i < count {
            // appendData with TypedArray will always do replace in provider.
            let srcIdx = Int(i * dimSize + dim)
            let val = (srcIdx >= 0 && srcIdx < data.count) ? data[srcIdx] : Double.nan
            let dstIdx = Int(start + i)
            ensureSizeParsed(&arr, dstIdx + 1)
            arr[dstIdx] = val
            if val < min { min = val }
            if val > max { max = val }
            i += 1
        }
        storage[Int(dim)] = arr
        dimExtent[0] = min
        dimExtent[1] = max
        extent[Int(dim)] = dimExtent
        dim += 1
    }
}

private let countForTypedArray: (DefaultDataProvider) -> Double = { provider in
    if let data = provider._data as? [Double], provider._dimSize > 0 {
        return Double(data.count) / provider._dimSize
    }
    return 0
}

// Per-format method tables (upstream `providerMethods`).
private struct ProviderMethods {
    var pure: Bool? = nil
    var persistent: Bool? = nil
    var appendData: ((DefaultDataProvider, OptionSourceData) -> Void)? = nil
    var clean: ((DefaultDataProvider) -> Void)? = nil
}

private let providerMethods: [String: ProviderMethods] = [

    SOURCE_FORMAT_ARRAY_ROWS + "_" + SERIES_LAYOUT_BY_COLUMN: ProviderMethods(
        pure: true,
        appendData: appendDataSimply
    ),

    SOURCE_FORMAT_ARRAY_ROWS + "_" + SERIES_LAYOUT_BY_ROW: ProviderMethods(
        pure: true,
        appendData: { _, _ in
            // throw new Error('Do not support appendData when set seriesLayoutBy: "row".');
            log.error("Do not support appendData when set seriesLayoutBy: \"row\".")
        }
    ),

    SOURCE_FORMAT_OBJECT_ROWS: ProviderMethods(
        pure: true,
        appendData: appendDataSimply
    ),

    SOURCE_FORMAT_KEYED_COLUMNS: ProviderMethods(
        pure: true,
        appendData: { provider, newDataAny in
            var data = (provider._data as? [String: [OptionDataValue]]) ?? [:]
            let newData = (newDataAny as? [String: [OptionDataValue]]) ?? [:]
            // each(newData, function (newCol, key) { ... })
            for (key, newCol) in newData {
                var oldCol = data[key] ?? []
                let nc = newCol  // (newCol || [])
                for i in 0..<nc.count {
                    oldCol.append(nc[i])
                }
                data[key] = oldCol
            }
            provider._data = data
        }
    ),

    SOURCE_FORMAT_ORIGINAL: ProviderMethods(
        appendData: appendDataSimply
    ),

    SOURCE_FORMAT_TYPED_ARRAY: ProviderMethods(
        pure: true,
        persistent: false,
        appendData: { provider, newData in
            if __DEV__ {
                // upstream asserts `isTypedArray(newData)`; a `[Double]` is as good here, and
                // `util.isTypedArray` does not detect it.
                // assert(isTypedArray(newData),
                //     'Added data must be TypedArray if data in initialization is TypedArray');
            }
            provider._data = typedArrayToDoubles(newData)
        },

        // Clean self if data is already used.
        clean: { provider in
            // PENDING
            provider._offset += provider.count()
            provider._data = nil
        }
    )
]

private func appendDataSimply(_ provider: DefaultDataProvider, _ newDataAny: OptionSourceData) {
    if provider.numericRawData != nil {
        if let newData = getNumericRawData(newDataAny), provider.numericRawData!.append(newData) { return }
        // From now on it is data like any other: the new items can have a name or options.
        let rawData = provider.numericRawData!
        provider._data = (0..<rawData.count).map { rawData[$0] as Any? }
        provider.numericRawData = nil
        provider.pure = false
    }
    var data = (provider._data as? [Any?]) ?? []
    let newData = (newDataAny as? [Any?]) ?? []
    for i in 0..<newData.count {
        data.append(newData[i])
    }
    provider._data = bridgeRawData(data, provider.getSource().sourceFormat)
}


// upstream module-level types/maps below ----------------------------------

// type RawSourceDataValidator
// dimsDef typed `{ name?: DimensionName }[]` -> `[DimensionDefinition]`.
private typealias RawSourceDataValidator = (_ rawData: OptionSourceData, _ dimsDef: [DimensionDefinition]) -> Void

private let validateSimply: RawSourceDataValidator = { rawData, _ in
    if !util.isArray(rawData) {
        log.error("series.data or dataset.source must be an array.")
    }
}

/**
 * Only run in dev mode - hint users for debug.
 */
private let rawSourceDataValidatorMap: [String: RawSourceDataValidator] = [
    SOURCE_FORMAT_ARRAY_ROWS + "_" + SERIES_LAYOUT_BY_COLUMN: validateSimply,
    SOURCE_FORMAT_ARRAY_ROWS + "_" + SERIES_LAYOUT_BY_ROW: validateSimply,
    SOURCE_FORMAT_OBJECT_ROWS: validateSimply,
    SOURCE_FORMAT_KEYED_COLUMNS: { rawData, dimsDef in
        for i in 0..<dimsDef.count {
            let dimName = dimsDef[i].name
            if dimName == nil {
                log.error("dimension name must not be null/undefined.")
            }
        }
    },
    SOURCE_FORMAT_ORIGINAL: validateSimply
]


// type RawSourceItemGetter — last param `out` only used by ARRAY_ROWS+ROW and KEYED_COLUMNS.
public typealias RawSourceItemGetter = (
    _ rawData: OptionSourceData,
    _ startIndex: Double,
    _ dimsDef: [DimensionDefinition],
    _ idx: Double,
    _ out: ArrayLike<OptionDataValue>?
) -> OptionDataItem

// `out` parameter added to unify the closure arity (upstream `getItemSimply`
// omits it). Callers that pass `out` must read the returned value — Swift arrays are value
// types, so in-place buffer reuse is not preserved.
private let getItemSimply: RawSourceItemGetter = { rawData, _, _, idx, _ in
    // upstream is `return rawData[idx]`, which yields `undefined` for an
    //   out-of-range (or negative) index — JS never traps. Swift's array subscript DOES trap,
    //   and callers legitimately pass stale indices: e.g. a graph node's `dataIndex` can outlive
    //   a filtered/shrunk DataStore (`getRawIndex` may even return -1), so a legend toggle that
    //   re-renders chord/graph reaches here with `idx` past `count`. Bounds-check and return
    //   `NSNull()` (this map's established "no item" sentinel, cf. the ARRAY_ROWS getters) so it
    //   flows into `Model(nil-ish)` harmlessly — the faithful analogue of JS `undefined`.
    guard let arr = rawData as? [Any?] else { return NSNull() }
    let i = Int(idx)
    guard i >= 0 && i < arr.count else { return NSNull() }
    // Give the item itself, not an Optional that holds it, so that the readers can test its type.
    return arr[i] ?? (arr[i] as Any)
}

private let rawSourceItemGetterMap: [String: RawSourceItemGetter] = [
    SOURCE_FORMAT_ARRAY_ROWS + "_" + SERIES_LAYOUT_BY_COLUMN: { rawData, startIndex, _, idx, _ in
        // PERF (port-specific): cast the OUTER container to `[[Any]]`, NOT `[[OptionDataValue]]`
        //   (= `[[Any?]]`). This getter is called once per row inside `filterTransform`'s loop, and
        //   `rawData` (the whole source table) is re-cast on every call. `[[Any]] as? [[Any]]` is an
        //   O(1) identity cast, whereas `[[Any]] as? [[Any?]]` is a DEEP `_arrayConditionalCast` that
        //   re-boxes every scalar (`Any` -> `Any?`) of every row — O(rows·cols) per call, i.e. O(n²)
        //   over a filter, which made `official-line-race` (1539-row table × 8 filters) take ~8s.
        //   The returned row (`[Any]`) is value-identical; the small per-row `as? [OptionDataValue]`
        //   in the value getter still normalizes elements downstream.
        let data = (rawData as? [[Any]]) ?? []
        let i = Int(idx + startIndex)
        return (i >= 0 && i < data.count) ? data[i] : NSNull()
    },
    SOURCE_FORMAT_ARRAY_ROWS + "_" + SERIES_LAYOUT_BY_ROW: { rawData, startIndex, _, idxIn, out in
        let idx = idxIn + startIndex
        var item: ArrayLike<OptionDataValue> = out ?? []
        // PERF: `[[Any]]` (identity) instead of `[[Any?]]` (deep re-box) — see the COLUMN getter above.
        let data = (rawData as? [[Any]]) ?? []
        for i in 0..<data.count {
            let row = data[i]   // row may be empty in upstream (`row ? row[idx] : null`)
            ensureSize(&item, i + 1)
            let j = Int(idx)
            item[i] = (j >= 0 && j < row.count) ? row[j] : nil
        }
        return item
    },
    SOURCE_FORMAT_OBJECT_ROWS: getItemSimply,
    SOURCE_FORMAT_KEYED_COLUMNS: { rawData, _, dimsDef, idx, out in
        var item: ArrayLike<OptionDataValue> = out ?? []
        let dict = (rawData as? [String: [OptionDataValue]]) ?? [:]
        for i in 0..<dimsDef.count {
            let dimName = dimsDef[i].name
            let col = dimName != nil ? dict[dimName!] : nil
            ensureSize(&item, i + 1)
            let j = Int(idx)
            item[i] = (col != nil && j >= 0 && j < col!.count) ? col![j] : nil
        }
        return item
    },
    SOURCE_FORMAT_ORIGINAL: getItemSimply
]

public func getRawSourceItemGetter(
    _ sourceFormat: SourceFormat, _ seriesLayoutBy: SeriesLayoutBy
) -> RawSourceItemGetter {
    let method = rawSourceItemGetterMap[getMethodMapKey(sourceFormat, seriesLayoutBy)]
    if __DEV__ {
        if method == nil {
            log.error("Do not support get item on \"" + sourceFormat + "\", \"" + seriesLayoutBy + "\".")
        }
    }
    return method ?? { _, _, _, _, _ in NSNull() }
}


// type RawSourceDataCounter
public typealias RawSourceDataCounter = (
    _ rawData: OptionSourceData,
    _ startIndex: Double,
    _ dimsDef: [DimensionDefinition]
) -> Double

private let countSimply: RawSourceDataCounter = { rawData, _, _ in
    return Double((rawData as? [Any?])?.count ?? 0)
}

private let rawSourceDataCounterMap: [String: RawSourceDataCounter] = [
    SOURCE_FORMAT_ARRAY_ROWS + "_" + SERIES_LAYOUT_BY_COLUMN: { rawData, startIndex, _ in
        let len = Double((rawData as? [[Any]])?.count ?? 0)
        return Swift.max(0, len - startIndex)
    },
    SOURCE_FORMAT_ARRAY_ROWS + "_" + SERIES_LAYOUT_BY_ROW: { rawData, startIndex, _ in
        let row = (rawData as? [[Any]])?.first
        if let row = row {
            return Swift.max(0, Double(row.count) - startIndex)
        }
        return 0
    },
    SOURCE_FORMAT_OBJECT_ROWS: countSimply,
    SOURCE_FORMAT_KEYED_COLUMNS: { rawData, _, dimsDef in
        let dimName = dimsDef.first?.name
        let col = dimName != nil ? (rawData as? [String: [OptionDataValue]])?[dimName!] : nil
        return col != nil ? Double(col!.count) : 0
    },
    SOURCE_FORMAT_ORIGINAL: countSimply
]

public func getRawSourceDataCounter(
    _ sourceFormat: SourceFormat, _ seriesLayoutBy: SeriesLayoutBy
) -> RawSourceDataCounter {
    let method = rawSourceDataCounterMap[getMethodMapKey(sourceFormat, seriesLayoutBy)]
    if __DEV__ {
        if method == nil {
            log.error("Do not support count on \"" + sourceFormat + "\", \"" + seriesLayoutBy + "\".")
        }
    }
    return method ?? { _, _, _ in 0 }
}


// type RawSourceValueGetter
public typealias RawSourceValueGetter = (
    _ dataItem: OptionDataItem,
    _ dimIndex: DimensionIndex,
    _ property: DimensionName
) -> OptionDataValue

private let getRawValueSimply: RawSourceValueGetter = { dataItem, dimIndex, _ in
    let arr = (dataItem as? [OptionDataValue]) ?? []
    let i = Int(dimIndex)
    return (i >= 0 && i < arr.count) ? arr[i] : nil
}

private let rawSourceValueGetterMap: [SourceFormat: RawSourceValueGetter] = [

    SOURCE_FORMAT_ARRAY_ROWS: getRawValueSimply,

    SOURCE_FORMAT_OBJECT_ROWS: { dataItem, _, property in
        return (dataItem as? [String: OptionDataValue])?[property] ?? nil
    },

    SOURCE_FORMAT_KEYED_COLUMNS: getRawValueSimply,

    SOURCE_FORMAT_ORIGINAL: { dataItem, dimIndex, _ in
        // FIXME: In some case (markpoint in geo (geo-map.html)),
        // dataItem is {coord: [...]}
        let value = model.getDataItemValue(dataItem)
        // !(value instanceof Array) ? value : value[dimIndex]
        if let arr = value as? [Any] {
            let i = Int(dimIndex)
            return (i >= 0 && i < arr.count) ? arr[i] : nil
        }
        return value
    },

    SOURCE_FORMAT_TYPED_ARRAY: getRawValueSimply
]

public func getRawSourceValueGetter(_ sourceFormat: SourceFormat) -> RawSourceValueGetter {
    let method = rawSourceValueGetterMap[sourceFormat]
    if __DEV__ {
        if method == nil {
            log.error("Do not support get value on \"" + sourceFormat + "\".")
        }
    }
    return method ?? { _, _, _ in nil }
}


private func getMethodMapKey(_ sourceFormat: SourceFormat, _ seriesLayoutBy: SeriesLayoutBy) -> String {
    return sourceFormat == SOURCE_FORMAT_ARRAY_ROWS
        ? sourceFormat + "_" + seriesLayoutBy
        : sourceFormat
}


// ??? FIXME can these logic be more neat: getRawValue, getRawDataItem,
// Consider persistent.
// Caution: why use raw value to display on label or tooltip?
// A reason is to avoid format. For example time value we do not know
// how to format is expected. More over, if stack is used, calculated
// value may be 0.91000000001, which have brings trouble to display.
// TODO: consider how to treat null/undefined/NaN when display?
public func retrieveRawValue(
    _ data: SeriesData?, _ dataIndex: Double,
    // If dimIndex is null/undefined, return OptionDataItem.
    // Otherwise, return OptionDataValue.
    _ dim: DimensionLoose? = nil
) -> Any? {   // upstream: OptionDataValue | OptionDataItem
    guard let data = data else {
        return nil
    }

    // Consider data may be not persistent.
    let dataItem = data.getRawDataItem(Int(dataIndex))

    // upstream: `if (dataItem == null) { return; }` — `getRawDataItem` returns `OptionDataItem`
    //   (= Any); an out-of-range/absent item comes back nullish (nil or NSNull).
    if util.isNull(dataItem) {
        return nil
    }

    let store = data.getStore()
    let sourceFormat = store.getSource().sourceFormat

    if dim != nil {
        let dimIndex = data.getDimensionIndex(dim!)
        // upstream `getDimensionProperty` returns a `string`; the Swift port returns `String?`
        //   (only the object-rows getter reads it, keyed by property name). Coerce nil to "".
        let property = store.getDimensionProperty(dimIndex) ?? ""

        return getRawSourceValueGetter(sourceFormat)(dataItem, dimIndex, property)
    }
    else {
        var result: Any? = dataItem
        if sourceFormat == SOURCE_FORMAT_ORIGINAL {
            result = model.getDataItemValue(dataItem)
        }
        return result
    }
}

/**
 * Compatible with some cases (in pie, map) like:
 * data: [{name: 'xx', value: 5, selected: true}, ...]
 * where only sourceFormat is 'original' and 'objectRows' supported.
 *
 * // TODO
 * Supported detail options in data item when using 'arrayRows'.
 *
 * @param data
 * @param dataIndex
 * @param attr like 'selected'
 */
public func retrieveRawAttr(_ data: SeriesData?, _ dataIndex: Double, _ attr: String) -> Any? {
    guard let data = data else {
        return nil
    }

    let sourceFormat = data.getStore().getSource().sourceFormat

    if sourceFormat != SOURCE_FORMAT_ORIGINAL
        && sourceFormat != SOURCE_FORMAT_OBJECT_ROWS {
        return nil
    }

    var dataItem: Any? = data.getRawDataItem(Int(dataIndex))
    if sourceFormat == SOURCE_FORMAT_ORIGINAL && !util.isObject(dataItem) {
        dataItem = nil
    }
    if let dataItem = dataItem {
        return (dataItem as? [String: OptionDataValue])?[attr] ?? nil
    }
    return nil
}


// helpers — JS arrays auto-extend on out-of-range assignment; Swift arrays do not.
// `ensureSize`/`ensureSizeParsed` grow a buffer (with `nil`/`NaN`) to match JS `undefined` holes.
private func ensureSize(_ arr: inout ArrayLike<OptionDataValue>, _ size: Int) {
    while arr.count < size {
        arr.append(nil)
    }
}
private func ensureSizeParsed<Buffer: ParsedValueBuffer>(_ arr: inout Buffer, _ size: Int) {
    while arr.count < size {
        arr.append(Double.nan)
    }
}

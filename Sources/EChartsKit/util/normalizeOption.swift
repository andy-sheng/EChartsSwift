// Native-only: this file has no upstream counterpart.
//
// JavaScript has one number type. An option written in Swift or parsed from JSON does not: a literal
// `45` is an `Int`, a value taken from UIKit is a `CGFloat`, `JSONSerialization` returns `NSNumber` for
// numbers as well as for booleans, and nested containers arrive as `NSArray`/`NSDictionary`. The
// translated code reads a number with `as? Double`, which misses all of those, and a boolean with
// `as? Bool`, which also accepts a JSON 0 or 1.
//
// So every option is converted once, where it enters the library, to the types the translated code
// expects: `Double`, `Bool`, `String`, Swift arrays and `[String: Any]`. Strings, `NSNull`, closures and
// class instances (colors, gradients, images, ...) pass through untouched.
//
// Raw data is the exception. Values under `data` and `source` keep the type the caller gave them,
// because callbacks (`formatter`, `renderItem`, ...) hand them back and because converting a million
// points would cost more than drawing them. Of a data item that is a dictionary only the options are
// converted (`dataItemOptionKeys`), so its `value`, its `id` and the fields that the app added for itself
// stay as they are. Code that reads raw data has to accept every number type: use `number.optionNumber`,
// `number.numberCoerce`, `number.jsString` and `number.isJSBoolean`.

import Foundation
import ZRenderKit

/// Converts an option bag (`setOption`, a theme, an element returned by `renderItem`, ...).
/// Containers in which nothing changes are returned as they are, without a copy.
func normalizeOption(_ option: [String: Any]) -> [String: Any] {
    return normalizeDictionary(option, .option) ?? option
}

/// Converts one option value that does not have to be a dictionary.
func normalizeOption(_ value: Any?) -> Any? {
    guard let value = value else { return nil }
    return normalizedValue(value, .option) ?? value
}

/// Converts what the caller passes as series `data`: only the option parts of its dictionary items change.
func normalizeOptionData(_ data: [Any]) -> [Any] {
    return normalizeArray(data, .data) ?? data
}

/// Converts the numbers that the built-in actions read (`payloadOptionKeys`). The event of an action is a copy of
/// its payload, so an event handler gets everything else, for example `dataIndex`, as the caller wrote it.
func normalizePayload(_ payload: Payload) -> Payload {
    func normalize(_ other: [String: Any]) -> [String: Any] {
        return normalizeDictionary(other, .payload) ?? other
    }
    var payload = payload
    payload.excludeSeriesId = normalizeOption(payload.excludeSeriesId)
    payload.other = normalize(payload.other)
    if let batch = payload.batch {
        payload.batch = batch.map { item in
            var item = item
            item.excludeSeriesId = normalizeOption(item.excludeSeriesId)
            item.other = normalize(item.other)
            return item
        }
    }
    return payload
}

private enum OptionContext {
    /// Every number is an option.
    case option
    /// The top level of an action payload.
    case payload
    /// An item, or a (nested) list of items, of a `data` array.
    case data
}

/// The options of a data item: what the `...DataItemOption`, `...NodeItemOption` and `...EdgeItemOption` types
/// of upstream declare, without `id`, `groupId`, `childGroupId`, `name`, `source`, `target` and `value`. An id
/// can be an integer that a Double can not hold.
private let dataItemOptionKeys: Set<String> = [
    "angleAxis", "animation", "animationDelay", "animationDelayUpdate", "animationDuration",
    "animationDurationUpdate", "animationEasing", "animationEasingUpdate", "animationThreshold", "areaStyle",
    "axisLabel", "axisLine", "axisTick", "blur", "borderColor", "category", "collapsed", "color",
    "colorAlpha", "colorMappingBy", "colorSaturation", "coord", "coordClamp", "coords", "cursor", "decal", "depth",
    "detail", "draggable", "edgeLabel", "effect", "emphasis", "endLabel", "fixed", "focusNodeAdjacency",
    "formatter", "icon", "ignoreForceLayout", "inactiveBorderColor", "inactiveBorderWidth", "inactiveColor",
    "itemStyle", "label", "labelLine", "length", "levelSize", "levels", "lineStyle", "link", "localX", "localY",
    "mergeCells", "nodeClick", "pointer", "progress", "radiusAxis", "relativeTo", "rippleEffect", "select",
    "selected", "show", "silent", "size", "splitArea", "splitLine", "status", "symbol", "symbolBoundingData",
    "symbolClip", "symbolKeepAspect", "symbolMargin", "symbolOffset", "symbolPatternSize", "symbolPosition",
    "symbolRepeat", "symbolRepeatDirection", "symbolRotate", "symbolSize", "textStyle", "title", "tooltip", "type",
    "upperLabel", "valueDim", "valueIndex", "visibleMin", "childrenVisibleMin", "visualDimension", "visualMax",
    "visualMin", "x", "xAxis", "y", "yAxis", "z", "z2", "zlevel",
]

private let payloadOptionKeys: Set<String> = [
    "animation", "areas", "axesInfo", "batchItems", "breaks", "brushOption", "center", "currentIndex",
    "dataByCoordSys", "direction", "dx", "dy", "end", "endValue", "intervals", "localX", "localY", "newOption",
    "originX", "originY", "position", "rootRect", "selected", "sortInfo", "start", "startValue", "tooltip",
    "tooltipOption", "x", "y", "zoom",
]

// Every function below returns nil for "nothing to change", so that an unchanged container, above all a
// large one, is neither copied nor boxed again.

private func normalizedValue(_ value: Any, _ context: OptionContext) -> Any? {
    let type = Swift.type(of: value)
    if type == Double.self || type == String.self || type == Bool.self {
        return nil
    }
    if type == [String: Any].self {
        return normalizeDictionary(value as! [String: Any], context)
    }
    if type == [Any].self {
        return normalizeArray(value as! [Any], context)
    }
    // Any other statically typed Swift container, e.g. the `[String: Int]` that `["x": 0, "y": 1]` is.
    if let container = value as? OptionContainer {
        return container.normalized(context)
    }
    if type is AnyObject.Type {
        if let number = value as? NSNumber {
            if util.isBooleanNumber(number) { return number.boolValue }
            return context != .data ? number.doubleValue : nil
        }
        if value is NSArray {
            let array = value as! [Any]
            return normalizeArray(array, context) ?? array
        }
        if value is NSDictionary, let dictionary = value as? [String: Any] {
            return normalizeDictionary(dictionary, context) ?? dictionary
        }
        return nil
    }
    return context != .data ? number.optionNumber(value) : nil
}

private func normalizeDictionary(_ dictionary: [String: Any], _ context: OptionContext) -> [String: Any]? {
    var result: [String: Any]?
    for (key, value) in dictionary {
        // These never need a change, see `normalizedValue`.
        let type = Swift.type(of: value)
        if type == Double.self || type == String.self || type == Bool.self { continue }
        guard let valueContext = contextOfValue(key, context, value),
              let normalized = normalizedValue(value, valueContext) else { continue }
        if result == nil { result = dictionary }
        result![key] = normalized
    }
    return result
}

/// nil: the value is raw data of the caller, leave it alone.
private func contextOfValue(_ key: String, _ context: OptionContext, _ value: Any) -> OptionContext? {
    switch key {
    case "value":
        return context == .option ? .option : nil
    case "data", "nodes", "links", "edges":
        return .data
    case "children":
        return context
    case "source":
        // The rows or columns of a dataset, or the name or index of a node.
        return value is [Any] || value is [String: Any] ? nil : (context == .option ? .option : nil)
    default:
        switch context {
        case .option: return .option
        case .payload: return payloadOptionKeys.contains(key) ? .option : nil
        case .data: return dataItemOptionKeys.contains(key) ? .option : nil
        }
    }
}

private func normalizeArray(_ array: [Any], _ context: OptionContext) -> [Any]? {
    var result: [Any]?
    var rawType: Any.Type = Never.self
    for index in array.indices {
        let item = array[index]
        if context == .data {
            // Data is usually one long list of one type. Remember a type that never needs a change.
            let type = Swift.type(of: item)
            if type == rawType { continue }
            if !isDataItemToNormalize(item, type) {
                if !(type == [Any].self || item is NSArray) { rawType = type }
                continue
            }
        }
        if let normalized = normalizedValue(item, context) {
            if result == nil { result = array }
            result![index] = normalized
        }
    }
    return result
}

/// A data item is converted when it is a dictionary, or a list of dictionaries (the two ends of a
/// marker line). A list that starts with anything else is a row of raw values.
private func isDataItemToNormalize(_ item: Any, _ type: Any.Type) -> Bool {
    if type == [String: Any].self { return true }
    if type == [Any].self {
        guard let first = (item as! [Any]).first else { return false }
        return first is [String: Any]
    }
    if type is AnyObject.Type {
        // The rows of a JSON data set. Ask the object: `firstObject is NSDictionary` takes five times as long.
        let object = item as AnyObject
        guard object.isKind(of: NSArray.self) else { return object.isKind(of: NSDictionary.self) }
        guard let first = (item as? NSArray)?.firstObject else { return false }
        return (first as AnyObject).isKind(of: NSDictionary.self)
    }
    guard mayNeedNormalizing(type, .data) else { return false }
    // Such as the `[Any?]` that a row with a gap is.
    guard let list = item as? OptionList else { return true }
    guard let first = list.firstOption else { return false }
    return first is [String: Any] || first is OptionList
}

/// Whether a value of this static type can contain anything to convert. It keeps typed bulk data
/// (`[Double]`, `[[Int]]` under `data`, ...) from being visited at all.
private func mayNeedNormalizing(_ type: Any.Type, _ context: OptionContext) -> Bool {
    if type == Double.self || type == String.self || type == Bool.self { return false }
    if type == Any.self || type is AnyObject.Type { return true }
    if let container = type as? OptionContainerType.Type { return container.mayNeedNormalizing(context) }
    // A plain Swift value. Only a number needs a conversion, and not as raw data.
    return context != .data
}

/// The static half of `OptionContainer`. `Optional` has only this one, for the elements of `[Int?]`.
private protocol OptionContainerType {
    static func mayNeedNormalizing(_ context: OptionContext) -> Bool
}

private protocol OptionContainer: OptionContainerType {
    func normalized(_ context: OptionContext) -> Any?
}

private protocol OptionOptional {
    var wrappedOption: Any? { get }
}

extension Optional: OptionContainerType, OptionOptional {
    fileprivate static func mayNeedNormalizing(_ context: OptionContext) -> Bool {
        return EChartsKit.mayNeedNormalizing(Wrapped.self, context)
    }

    fileprivate var wrappedOption: Any? {
        return self.flatMap { flattened($0) }
    }
}

private protocol OptionList {
    var firstOption: Any? { get }
}

extension Array: OptionContainerType, OptionContainer, OptionList {
    fileprivate var firstOption: Any? {
        return self.first.flatMap { flattened($0) }
    }

    fileprivate static func mayNeedNormalizing(_ context: OptionContext) -> Bool {
        return EChartsKit.mayNeedNormalizing(Element.self, context)
    }

    fileprivate func normalized(_ context: OptionContext) -> Any? {
        guard Self.mayNeedNormalizing(context) else { return nil }
        if Element.self == [String: Any].self {
            var result = self as! [[String: Any]]
            var isChanged = false
            for index in result.indices {
                guard let normalized = normalizeDictionary(result[index], context) else { continue }
                result[index] = normalized
                isChanged = true
            }
            return isChanged ? result : nil
        }
        // `[1, 2]` becomes what `[1.0, 2.0]` would have been.
        if context != .data, let numbers = asNumbers() { return numbers }

        var result = self
        var untyped: [Any]?   // Once a converted element does not fit `Element` any more.
        var isChanged = false
        for index in indices {
            guard let item = flattened(self[index]),
                  context != .data || isDataItemToNormalize(item, Swift.type(of: item)),
                  let normalized = normalizedValue(item, context) else { continue }
            isChanged = true
            if untyped == nil {
                // An `NSNumber` element would accept the converted number, and box it again.
                if !(Element.self is AnyObject.Type), let element = normalized as? Element {
                    result[index] = element
                    continue
                }
                untyped = result.map { $0 as Any }
            }
            untyped![index] = normalized
        }
        if let untyped = untyped { return untyped }
        return isChanged ? result : nil
    }

    private func asNumbers() -> [Double]? {
        guard Element.self != Any.self else { return nil }
        var numbers: [Double] = []
        for element in self {
            guard let value = number.optionNumber(element) else { return nil }
            numbers.append(value)
        }
        return numbers
    }
}

extension Dictionary: OptionContainerType, OptionContainer where Key == String {
    fileprivate static func mayNeedNormalizing(_ context: OptionContext) -> Bool {
        // The entries of a data item are options, whatever the context of the item is.
        return EChartsKit.mayNeedNormalizing(Value.self, context == .data ? .option : context)
    }

    fileprivate func normalized(_ context: OptionContext) -> Any? {
        guard Self.mayNeedNormalizing(context) else { return nil }
        return normalizeDictionary(mapValues { flattened($0) ?? NSNull() }, context)
    }
}

/// The value inside an Optional that was boxed in `Any`, however deep.
func flattened(_ value: Any) -> Any? {
    let type = Swift.type(of: value)
    if type == Double.self || type == String.self || type == [Any].self || type == [String: Any].self { return value }
    guard type is OptionOptional.Type else { return value }
    return (value as! OptionOptional).wrappedOption
}

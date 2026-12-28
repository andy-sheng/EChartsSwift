// ScriptCallbacks.swift — the functions of an option. Hand-written, not a translation.
//
// JavaScript calls a function with any arguments. EChartsKit reads each callback of an option with `as?`, which
// needs the exact Swift type, so the type is chosen by the place of the function in the option.

import Foundation
import JavaScriptCore
import EChartsKit
import ZRenderKit

extension ScriptBridge {

    /// The closure that EChartsKit expects at `path`, or nil if there is no callback at this place.
    func callback(_ function: ScriptFunction, at path: ScriptPath) -> Any? {
        let parent = path.parent?.key ?? ""

        // The config of a data transform belongs to the transform, which may be JavaScript itself.
        if path.contains("config") && path.contains("transform") {
            guard path.key == "itemNameFormatter" else { return function }
            let formatter: (Double) -> String = { function.callString([["value": $0] as [String: Any]]) }
            return formatter
        }

        switch path.key {
        case "formatter": return formatter(function, at: path)
        case "renderItem": return renderItem(function)

        case "valueFormatter":
            let callback: (Any, Double) -> String = { function.callString([$0, $1]) }
            return callback
        case "labelFormatter":
            let callback: (Double, String) -> String = { function.callString([$0, $1]) }
            return callback
        case "pageFormatter":
            let callback: ([String: Any]) -> String = { function.callString([$0]) }
            return callback

        case "position" where parent == "tooltip":
            let callback: TooltipPositionCallback = { point, params, _, rect, size in
                function.callValue([
                    [point.0, point.1], params, nil, rect,
                    [
                        "contentSize": [size.contentSize.0, size.contentSize.1],
                        "viewSize": [size.viewSize.0, size.viewSize.1],
                    ] as [String: Any],
                ]) ?? [point.0, point.1]
            }
            return callback

        case "symbol", "symbolSize", "symbolRotate", "symbolOffset":
            if path.contains("markPoint") {
                let callback: (Any?, CallbackDataParams) -> Any? = { function.callValue([$0, $1]) }
                return callback
            }
            if path.key == "symbol" {
                let callback: SymbolCallback<CallbackDataParams> = { function.callString([$0, $1]) }
                return callback
            }
            if path.key == "symbolRotate" {
                let callback: SymbolRotateCallback<CallbackDataParams> = { function.callNumber([$0, $1]) }
                return callback
            }
            // `symbolSize` and `symbolOffset` have the same type.
            let callback: SymbolSizeCallback<CallbackDataParams> = { function.callValue([$0, $1]) ?? 0.0 }
            return callback

        case "color":
            if parent == "axisLabel" {
                let callback: AxisLabelCategoryFormatter = { value, index, _ in function.callString([value, index]) }
                return callback
            }
            return scriptColorCallback { function.callValue([$0]) }

        case "interval":
            let callback: CategoryTickLabelSplitIntervalCb = { self.bool(function.call([$0, $1])) }
            return callback
        case "min", "max":
            let callback: ([String: Double]) -> ScaleDataValue? = { function.callValue([$0]) }
            return callback

        case "animationDelay", "animationDelayUpdate":
            return delay(function)
        case "animationDuration", "animationDurationUpdate":
            let callback: AnimationDurationCallback = { function.callNumber([$0]) }
            return callback
        case "delay":
            if parent == "universalTransition" {
                let callback: UniversalTransitionDelayFn = { function.callNumber([$0, $1]) }
                return callback
            }
            return delay(function)

        case "labelLayout": return labelLayout(function)
        case "sort":
            if stringProperty(path.owner, "type") == "funnel" {
                // Upstream sorts the data indices with it.
                let callback: (Int, Int) -> Int = {
                    let order = function.callNumber([$0, $1])
                    return order < 0 ? -1 : order > 0 ? 1 : 0  // NaN if the function returns nothing
                }
                return callback
            }
            let callback: (SortParam, SortParam) -> Double = { a, b in
                self.scope { function.callNumber([self.js(sortParam: a), self.js(sortParam: b)]) }
            }
            return callback
        case "sampling":
            let callback: SamplingFunc = { function.callNumber([$0]) }
            return callback
        case "mapper":
            let callback: (Any?, [String: Any], [String: Any]) -> Any? = { function.callValue([$0, $1, $2]) }
            return callback

        case "during":
            let callback: (TransitionDuringAPI) -> Void = { api in
                let outer = self.duringAPI
                self.duringAPI = api
                defer { self.duringAPI = outer }
                _ = function.call([self.duringAPIObject])
            }
            return callback

        case "onclick" where path.contains("toolbox"):
            let callback: UserDefinedToolboxFeatureOnclick = { feature, _, _, iconName, event in self.scope {
                let model = self.object([
                    ("setIconStatus", self.nativeFunction { [unowned self] arguments in
                        guard arguments.count > 1 else { return nil }
                        toolboxSetIconStatus(feature.model, self.string(arguments[0]), self.string(arguments[1]))
                        return nil
                    }),
                ])
                _ = function.call(
                    [nil, nil, iconName, self.js(elementEvent: event)], this: self.object([("model", model)]))
            } }
            return callback

        case let key where key.hasPrefix("on") && path.contains("graphic"):
            let callback: GraphicElementEventCallback = { element, event in
                self.scope {
                    _ = function.call([self.js(elementEvent: event)], this: self.js(element: element))
                }
            }
            return callback

        default:
            onWarning?("\(path.description) 是函数，原生引擎没有对应的回调，已忽略")
            return nil
        }
    }

    // MARK: formatter

    private func formatter(_ function: ScriptFunction, at path: ScriptPath) -> Any? {
        let parent = path.parent?.key ?? ""
        let grandparent = path.parent?.parent?.key ?? ""

        let onNumber: (Double) -> String = { function.callString([$0]) }
        let onObject: ([String: Any]) -> String = { function.callString([$0]) }

        switch parent {
        case "axisLabel" where path.contains("series"), "detail":   // of a gauge
            return onNumber
        case "axisLabel":
            return axisLabelFormatter(function, isTime: stringProperty(path.parent?.owner, "type") == "time")
        case "label" where grandparent == "timeline":
            return axisLabelFormatter(function, isTime: false)
        case "label" where grandparent == "axisPointer":
            return onObject
        case "label" where !path.contains("series") && (path.contains("geo") || path.contains("matrix")):
            return onObject
        case "dayLabel", "monthLabel", "yearLabel":
            return onObject

        case "tooltip":
            // One type for `trigger: 'item'`, which passes one params object, and for 'axis', which passes many.
            let callback: TooltipFormatterCallback<Any> = { params, ticket, asyncCallback in self.scope {
                let done = self.nativeFunction { [unowned self] arguments in
                    guard arguments.count > 1 else { return nil }
                    asyncCallback(self.string(arguments[0]), self.string(arguments[1]))
                    return nil
                }
                return function.callString([params, ticket, done])
            } }
            return callback
        case "legend":
            let callback: (String) -> String = { function.callString([$0]) }
            return callback
        case "axisName", "name", "radar":
            let callback: RadarAxisNameFormatter = { function.callString([$0, $1]) }
            return callback
        case "visualMap":
            // A range of a piecewise visualMap has two ends. With `categories` there is one value.
            if let owner = path.owner, isPiecewise(owner), isNullish(property(owner, "categories")) {
                let callback: (Double, Double) -> String = { function.callString([$0, $1]) }
                return callback
            }
            return onNumber

        default:
            let callback: (CallbackDataParams) -> String = { function.callString([$0]) }
            return callback
        }
    }

    private func isPiecewise(_ visualMap: JSObjectRef) -> Bool {
        if let type = stringProperty(visualMap, "type") { return type == "piecewise" }
        return bool(property(visualMap, "pieces")) || number(property(visualMap, "splitNumber")) > 0
    }

    private func axisLabelFormatter(_ function: ScriptFunction, isTime: Bool) -> Any {
        if isTime {
            let callback: AxisLabelTimeFormatter = { value, index, extra in
                self.scope {
                    let time = extra.time.map { time in
                        self.object([
                            ("level", time.level), ("lowerTimeUnit", time.lowerTimeUnit),
                            ("upperTimeUnit", time.upperTimeUnit),
                        ])
                    }
                    return function.callString([
                        value, index, self.object([("time", time), ("level", extra.level), ("break", extra.break)]),
                    ])
                }
            }
            return callback
        }
        let callback: AxisLabelCategoryFormatter = { value, index, extra in
            let axisBreak = (extra as? AxisLabelFormatterExtraParams)?.break
            return self.scope { function.callString([value, index, self.object([("break", axisBreak)])]) }
        }
        return callback
    }

    // MARK: Animation and labels

    private func delay(_ function: ScriptFunction) -> Any {
        let callback: AnimationDelayCallback = { index, params in
            function.callNumber([index, params.map { ["count": $0.count, "index": $0.index] }])
        }
        return callback
    }

    private func labelLayout(_ function: ScriptFunction) -> Any {
        let callback: LabelLayoutOptionCallback = { params in
            let result = self.scope {
                function.callValue([self.object([
                    ("dataIndex", params.dataIndex), ("dataType", params.dataType),
                    ("seriesIndex", params.seriesIndex), ("text", params.text), ("align", params.align?.rawValue),
                    ("verticalAlign", params.verticalAlign?.rawValue), ("rect", params.rect),
                    ("labelRect", params.labelRect), ("labelLinePoints", params.labelLinePoints),
                ])])
            }
            let bag = result as? [String: Any] ?? [:]
            func number(_ key: String) -> Double? { bag[key] as? Double }
            var layout = LabelLayoutOption()
            layout.moveOverlap = bag["moveOverlap"] as? String
            layout.hideOverlap = bag["hideOverlap"] as? Bool
            layout.draggable = bag["draggable"] as? Bool
            layout.x = bag["x"].flatMap { $0 is NSNull ? nil : $0 }
            layout.y = bag["y"].flatMap { $0 is NSNull ? nil : $0 }
            layout.dx = number("dx")
            layout.dy = number("dy")
            layout.rotate = number("rotate")
            layout.align = (bag["align"] as? String).flatMap(ZRTextAlign.init(rawValue:))
            layout.verticalAlign = (bag["verticalAlign"] as? String).flatMap(ZRTextVerticalAlign.init(rawValue:))
            layout.width = number("width")
            layout.height = number("height")
            layout.fontSize = number("fontSize")
            layout.labelLinePoints = (bag["labelLinePoints"] as? [Any])?.compactMap { $0 as? [Double] }
            return layout
        }
        return callback
    }

    private func js(sortParam param: SortParam) -> JSObjectRef {
        return object([
            ("dataIndex", param.dataIndex), ("depth", param.depth), ("height", param.height),
            ("getValue", nativeFunction { _ in param.getValue() }),
        ])
    }

    // MARK: Custom series

    private func renderItem(_ function: ScriptFunction) -> Any {
        let callback: CustomSeriesRenderItem = { params, api in self.scope {
            // The part of `params` that all items of a render round share. `context` has to be the same object.
            let shared: JSObjectRef
            if let kept = params.context["script"] as? ScriptReference { shared = kept.ref }
            else {
                var coordSys = params.coordSys.extra
                coordSys["type"] = params.coordSys.type
                shared = self.object([
                    ("context", [:] as [String: Any]), ("coordSys", coordSys), ("encode", params.encode),
                    ("itemPayload", params.itemPayload),
                ])
                params.context["script"] = ScriptReference(shared, self)
            }
            let outer = self.renderItemAPI
            self.renderItemAPI = api
            defer { self.renderItemAPI = outer }
            let result = function.call([
                self.object([
                    ("context", self.property(shared, "context")), ("coordSys", self.property(shared, "coordSys")),
                    ("encode", self.property(shared, "encode")),
                    ("itemPayload", self.property(shared, "itemPayload")),
                    ("seriesId", params.seriesId), ("seriesName", params.seriesName),
                    ("seriesIndex", params.seriesIndex), ("dataIndex", params.dataIndex),
                    ("dataIndexInside", params.dataIndexInside), ("dataInsideLength", params.dataInsideLength),
                    ("actionType", params.actionType),
                ]),
                self.renderItemAPIObject,
            ])
            return self.swift(result, at: ScriptPath("renderItem"))
        } }
        return callback
    }

    /// `api` of `renderItem`: one object for all series, that asks the api of the item that is being rendered.
    func makeRenderItemAPIObject() -> JSValueRef? {
        func method(_ body: @escaping (CustomSeriesRenderItemAPI, [Any?]) -> Any?) -> JSObjectRef {
            return nativeFunction { [unowned self] arguments in
                guard let api = self.renderItemAPI else {
                    throw ScriptError("renderItem 的 api 只能在 renderItem 执行期间使用")
                }
                var values = arguments.map { self.swift($0) }
                while values.count < 2 { values.append(nil) }
                return body(api, values)
            }
        }
        let api = object([
            ("value", method { $0.value($1[0] ?? 0.0, $1[1] as? Double) }),
            ("ordinalRawValue", method { $0.ordinalRawValue($1[0] ?? 0.0, $1[1] as? Double) }),
            ("coord", method { $0.coord($1[0], $1[1]) }),
            ("size", method { $0.size($1[0], $1[1]) }),
            ("layout", method { [unowned self] api, arguments in
                api.layout(arguments[0], arguments[1]).map { layout in
                    self.object([("rect", layout.rect), ("contentRect", layout.contentRect)])
                }
            }),
            ("style", method { $0.style($1[0] as? [String: Any], $1[1] as? Double) }),
            ("styleEmphasis", method { $0.styleEmphasis($1[0] as? [String: Any], $1[1] as? Double) }),
            ("visual", method { $0.visual($1[0] as? String ?? "color", $1[1] as? Double) }),
            ("barLayout", method { $0.barLayout($1[0]) }),
            ("currentSeriesIndices", method { api, _ in api.currentSeriesIndices() }),
            ("font", method { $0.font($1[0] as? [String: Any]) }),
            ("getWidth", method { api, _ in api.getWidth() }),
            ("getHeight", method { api, _ in api.getHeight() }),
            ("getDevicePixelRatio", method { api, _ in api.getDevicePixelRatio() }),
        ])
        JSValueProtect(ctx, api)
        return api
    }

    func makeDuringAPIObject() -> JSValueRef? {
        let object = JSObjectMake(ctx, nil, nil)!
        JSValueProtect(ctx, object)
        func getter(_ body: @escaping (TransitionDuringAPI, String) -> Any?) -> JSObjectRef {
            return nativeFunction { [unowned self] arguments in
                guard let api = self.duringAPI, let key = arguments.first else { return nil }
                return body(api, self.string(key))
            }
        }
        func setter(_ body: @escaping (TransitionDuringAPI, String, Any?) -> Void) -> JSObjectRef {
            return nativeFunction { [unowned self] arguments in
                guard let api = self.duringAPI, arguments.count > 1 else { return nil }
                body(api, self.string(arguments[0]), self.swift(arguments[1]))
                return object   // the setters can be chained
            }
        }
        let methods: [(String, JSObjectRef)] = [
            ("getTransform", getter { $0.getTransform($1) }), ("getShape", getter { $0.getShape($1) }),
            ("getStyle", getter { $0.getStyle($1) }), ("getExtra", getter { $0.getExtra($1) }),
            ("setTransform", setter { _ = $0.setTransform($1, $2 as? Double ?? 0) }),
            ("setShape", setter { _ = $0.setShape($1, $2) }), ("setStyle", setter { _ = $0.setStyle($1, $2) }),
            ("setExtra", setter { _ = $0.setExtra($1, $2) }),
        ]
        for (name, method) in methods { JSObjectSetProperty(ctx, object, key(name), method, 0, nil) }
        return object
    }
}

/// `projection: { project, unproject }` of a geo component or a map series.
final class ScriptProjection: GeoProjection {
    private let projectFunction: ScriptFunction
    private let unprojectFunction: ScriptFunction?

    init?(_ object: JSObjectRef, _ bridge: ScriptBridge) {
        guard let project = bridge.function(bridge.property(object, "project")) else { return nil }
        projectFunction = project
        unprojectFunction = bridge.function(bridge.property(object, "unproject"))
    }

    func project(_ point: [Double]) -> [Double]? { projectFunction.callValue([point]) as? [Double] }
    func unproject(_ point: [Double]) -> [Double]? { unprojectFunction?.callValue([point]) as? [Double] }
    // TODO: `stream` (a d3-geo projection stream, for the clipping at the antimeridian) is ignored.
    var stream: ((ProjectionStream) -> ProjectionStream)? { nil }
}

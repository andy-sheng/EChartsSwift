// ECharts — the global functions of ECharts that a callback needs. Hand-written, not a translation.
//
// `echarts.format.addCommas` is `EChartsFormat.addCommas` here, and so on. The core runs them, so a text of the app looks
// exactly like one of the chart. Call them on the main thread, like everything of a chart. A date in an argument is a
// `Date`, the milliseconds since 1970, or a text that ECharts can parse.

import Foundation

#if canImport(QuartzCore)
import CECharts

private func call(_ name: String, _ arguments: Any?...) -> Any? {
    EChartsPlatform.install()
    return ValueWriter.with(arguments.map { $0 ?? NSNull() } as [Any]) { ValueReader.read(ech_call(name, $0)) }
}

private func text(_ value: Any?) -> String {
    return value as? String ?? ""
}

private func number(_ value: Any?) -> Double {
    return value as? Double ?? .nan
}

/// 0 for what is not a number, as `Int` cannot say it
private func integer(_ value: Any?) -> Int {
    return Int(exactly: number(value)) ?? 0
}

private func date(_ value: Any?) -> Date? {
    let milliseconds = number(value)
    return milliseconds.isNaN ? nil : Date(timeIntervalSince1970: milliseconds / 1000)
}

// MARK: - echarts.format

/// `echarts.format`
public enum EChartsFormat {

    /// `12345.6` becomes `"12,345.6"`. A text that is not a number stays as it is.
    public static func addCommas(_ x: Any?) -> String {
        return text(call("format.addCommas", x))
    }

    public static func toCamelCase(_ str: String, upperCaseFirst: Bool = false) -> String {
        return text(call("format.toCamelCase", str, upperCaseFirst))
    }

    /// The four values of a `padding` like `5` or `[5, 10]`: top, right, bottom, left
    public static func normalizeCssArray(_ val: Any) -> [Any] {
        return call("format.normalizeCssArray", val) as? [Any] ?? []
    }

    public static func encodeHTML(_ source: String) -> String {
        return text(call("format.encodeHTML", source))
    }

    /// Replaces `{a}`, `{b}`, `{c}` … in `tpl`, or `{a0}`, `{a1}` … for a list. `params` is the argument of a `formatter`,
    /// whose `$vars` names the members.
    public static func formatTpl(_ tpl: String, _ params: Any, encode: Bool = false) -> String {
        return text(call("format.formatTpl", tpl, params, encode))
    }

    /// The point in front of a line of a tooltip, as HTML
    public static func getTooltipMarker(_ color: String, extraCssText: String? = nil) -> String {
        return text(call("format.getTooltipMarker", color, extraCssText))
    }

    /// The same with the options `color`, `extraCssText`, `type`, `renderMode` and `markerId`: a text, or for the
    /// `renderMode` `"richText"` a dictionary with `content` and `style`.
    public static func getTooltipMarker(_ opt: [String: Any]) -> Any {
        return call("format.getTooltipMarker", opt) ?? ""
    }

    /// Deprecated in ECharts in favour of `EChartsTime.format`: `"yyyy-MM-dd hh:mm:ss"`
    public static func formatTime(_ tpl: String, _ value: Any, isUTC: Bool = false) -> String {
        return text(call("format.formatTime", tpl, value, isUTC))
    }

    public static func capitalFirst(_ str: String) -> String {
        return text(call("format.capitalFirst", str))
    }

    /// Cuts each line that is wider than `containerWidth` and puts an ellipsis there, `"..."` by default. `options` has
    /// `minChar` and `placeholder`.
    public static func truncateText(
        _ text: String, containerWidth: Double, font: String, ellipsis: String? = nil, options: [String: Any]? = nil
    ) -> String {
        return ECharts.text(call("format.truncateText", text, containerWidth, font, ellipsis, options))
    }

    /// The `x`, `y`, `width` and `height` of a text at the origin
    public static func getTextRect(
        _ text: String, font: String? = nil, align: String? = nil, verticalAlign: String? = nil, padding: Any? = nil,
        rich: [String: Any]? = nil, truncate: Bool = false, lineHeight: Double? = nil
    ) -> [String: Double] {
        let rect = call("format.getTextRect", text, font, align, verticalAlign, padding, rich, truncate, lineHeight)
        return (rect as? [String: Any])?.compactMapValues { $0 as? Double } ?? [:]
    }
}

// MARK: - echarts.time

/// `echarts.time`
public enum EChartsTime {

    /// `nil` if `value` is not a date
    public static func parse(_ value: Any) -> Date? {
        return date(call("time.parse", value))
    }

    /// `template` is like `"{yyyy}-{MM}-{dd} {HH}:{mm}:{ss}"`. `lang` names a locale, for the names of the months and days;
    /// the default is the one of the system.
    public static func format(_ time: Any, _ template: String, isUTC: Bool = false, lang: String? = nil) -> String {
        return text(call("time.format", time, template, isUTC, lang))
    }

    /// The beginning of the `"year"`, `"month"`, `"day"`, `"hour"`, `"minute"` or `"second"`
    public static func roundTime(_ date: Any, _ timeUnit: String, isUTC: Bool = false) -> Date? {
        return ECharts.date(call("time.roundTime", date, timeUnit, isUTC))
    }
}

// MARK: - echarts.number

/// `echarts.number`
public enum EChartsNumber {

    /// From `domain` to `range`; with `clamp`, not beyond its ends
    public static func linearMap(_ val: Double, _ domain: [Double], _ range: [Double], clamp: Bool = false) -> Double {
        return number(call("number.linearMap", val, domain, range, clamp))
    }

    public static func round(_ x: Double, _ precision: Int = 10) -> Double {
        return number(call("number.round", x, precision))
    }

    /// The same as a text that keeps the zeros at the end. (`returnStr` in ECharts)
    public static func roundToString(_ x: Double, _ precision: Int = 10) -> String {
        return text(call("number.round", x, precision, true))
    }

    /// In ascending order
    public static func asc(_ arr: [Double]) -> [Double] {
        return call("number.asc", arr) as? [Double] ?? []
    }

    /// How many digits are after the point
    public static func getPrecision(_ val: Double) -> Int {
        return integer(call("number.getPrecision", val))
    }

    public static func getPrecisionSafe(_ val: Double) -> Int {
        return integer(call("number.getPrecisionSafe", val))
    }

    /// How many digits after the point make a difference of less than a pixel
    public static func getPixelPrecision(_ dataExtent: [Double], _ pixelExtent: [Double]) -> Int {
        return integer(call("number.getPixelPrecision", dataExtent, pixelExtent))
    }

    /// The percentage of an item, rounded so that all of them together are 100
    public static func getPercentWithPrecision(_ valueList: [Double], _ idx: Int, _ precision: Int) -> Double {
        return number(call("number.getPercentWithPrecision", valueList, idx, precision))
    }

    /// A number, or a text like `"20%"`, `"center"` or `"left"`
    public static func parsePercent(_ option: Any, _ all: Double) -> Double {
        return number(call("number.parsePercent", option, all))
    }

    /// From 0 to 2π
    public static func remRadian(_ radian: Double) -> Double {
        return number(call("number.remRadian", radian))
    }

    public static func isRadianAroundZero(_ val: Double) -> Bool {
        return call("number.isRadianAroundZero", val) as? Bool ?? false
    }

    /// `EChartsTime.parse`
    public static func parseDate(_ value: Any) -> Date? {
        return EChartsTime.parse(value)
    }

    /// 0.1, 1, 10, 100 and so on
    public static func quantity(_ val: Double) -> Double {
        return number(call("number.quantity", val))
    }

    public static func quantityExponent(_ val: Double) -> Int {
        return integer(call("number.quantityExponent", val))
    }

    /// A "nice" number near `val`: 1, 2, 3, 5 or 10 times a power of ten
    public static func nice(_ val: Double, round: Bool = false) -> Double {
        return number(call("number.nice", val, round))
    }

    /// `ascArr` is in ascending order, and `p` is from 0 to 1.
    public static func quantile(_ ascArr: [Double], _ p: Double) -> Double {
        return number(call("number.quantile", ascArr, p))
    }

    /// Whether it is a number or a text that is one
    public static func isNumeric(_ val: Any?) -> Bool {
        return call("number.isNumeric", val) as? Bool ?? false
    }

    /// `nan` if it is not numeric
    public static func numericToNumber(_ val: Any?) -> Double {
        return number(call("number.numericToNumber", val))
    }
}

// MARK: - echarts.color

/// `echarts.color`
public enum EChartsColor {

    /// Red, green and blue from 0 to 255 and the alpha from 0 to 1
    public static func parse(_ colorStr: String) -> [Double]? {
        return call("color.parse", colorStr) as? [Double]
    }

    /// Lighter: nearer to white by `level` from 0 to 1, or for a negative one by the factor `1 - level`
    public static func lift(_ color: String, _ level: Double) -> String? {
        return call("color.lift", color, level) as? String
    }

    /// Without `#`
    public static func toHex(_ color: String) -> String? {
        return call("color.toHex", color) as? String
    }

    /// The color at `normalizedValue` from 0 to 1 between `colors`, which are lists like those of `parse`
    public static func fastLerp(_ normalizedValue: Double, _ colors: [[Double]]) -> [Double]? {
        return call("color.fastLerp", normalizedValue, colors) as? [Double]
    }

    /// The color at `normalizedValue` from 0 to 1 between `colors`
    public static func lerp(_ normalizedValue: Double, _ colors: [String]) -> String? {
        return call("color.lerp", normalizedValue, colors) as? String
    }

    /// Changes the hue (0 to 360), the saturation and the lightness (0 to 1). Each is a number, a text like `"50%"` or a
    /// function of the old value; `nil` changes nothing.
    public static func modifyHSL(_ color: String, h: Any? = nil, s: Any? = nil, l: Any? = nil) -> String? {
        return call("color.modifyHSL", color, h, s, l) as? String
    }

    public static func modifyAlpha(_ color: String, _ alpha: Double) -> String? {
        return call("color.modifyAlpha", color, alpha) as? String
    }

    /// `type` is `"rgba"`, `"rgb"`, `"hsla"` and so on.
    public static func stringify(_ arrColor: [Double], _ type: String) -> String {
        return text(call("color.stringify", arrColor, type))
    }

    /// The luminance from 0 to 1 on a background with `backgroundLum`
    public static func lum(_ color: String, _ backgroundLum: Double) -> Double {
        return number(call("color.lum", color, backgroundLum))
    }

    public static func random() -> String {
        return text(call("color.random"))
    }

    /// Lighter by a tenth: a color or a gradient
    public static func liftColor(_ color: Any) -> Any {
        return call("color.liftColor", color) ?? color
    }
}

// MARK: - echarts.graphic

/// `echarts.graphic`. The elements are not here: a `renderItem` and the component `graphic` describe them as dictionaries.
public enum EChartsGraphic {

    /// A color for an option, from the point (`x`, `y`) to (`x2`, `y2`). They are parts of the shape, from 0 to 1, or
    /// points of the chart if `global` is true.
    public static func linearGradient(
        _ x: Double, _ y: Double, _ x2: Double, _ y2: Double, _ colorStops: [(offset: Double, color: String)],
        global: Bool = false
    ) -> [String: Any] {
        return ["type": "linear", "x": x, "y": y, "x2": x2, "y2": y2, "colorStops": stops(colorStops), "global": global]
    }

    /// The same from the center (`x`, `y`) to the radius `r`
    public static func radialGradient(
        _ x: Double, _ y: Double, _ r: Double, _ colorStops: [(offset: Double, color: String)], global: Bool = false
    ) -> [String: Any] {
        return ["type": "radial", "x": x, "y": y, "r": r, "colorStops": stops(colorStops), "global": global]
    }

    private static func stops(_ colorStops: [(offset: Double, color: String)]) -> [[String: Any]] {
        return colorStops.map { ["offset": $0.offset, "color": $0.color] }
    }

    /// Moves the points that are outside of `rect`, like `params["coordSys"]`, to its edge.
    public static func clipPointsByRect(_ points: [[Double]], _ rect: [String: Any]) -> [[Double]] {
        return call("graphic.clipPointsByRect", points, rect) as? [[Double]] ?? points
    }

    /// The part of `targetRect` that is in `rect`, like `params["coordSys"]`, or `nil` if there is none
    public static func clipRectByRect(_ targetRect: [String: Any], _ rect: [String: Any]) -> [String: Double]? {
        let clipped = call("graphic.clipRectByRect", targetRect, rect) as? [String: Any]
        return clipped?.compactMapValues { $0 as? Double }
    }

    /// Registers a shape, to be used as `["type": name, "shape": […]]` in a `renderItem` and in the component `graphic`.
    /// `shape` has the members with their defaults, and `buildPath` draws the shape with the ones of an element. It must
    /// depend on nothing else.
    ///
    /// (`extendShape` and `registerShape` of ECharts)
    public static func registerShape(
        _ name: String, shape: [String: Any], buildPath: @escaping (EChartsPath, [String: Any]) -> Void
    ) {
        EChartsPlatform.install()
        let id = CallbackRegistry.register { arguments in
            let path = EChartsPath()
            buildPath(path, arguments.first as? [String: Any] ?? [:])
            return path.commands
        }
        ValueWriter.with(shape) { ech_register_shape(name, $0, id) }
    }
}

/// What the `buildPath` of a shape draws into, like the context of a canvas
public final class EChartsPath {

    /// See `ech_register_shape`
    fileprivate var commands: [Double] = []

    public func moveTo(_ x: Double, _ y: Double) {
        commands += [1, x, y]
    }

    public func lineTo(_ x: Double, _ y: Double) {
        commands += [2, x, y]
    }

    public func bezierCurveTo(_ x1: Double, _ y1: Double, _ x2: Double, _ y2: Double, _ x: Double, _ y: Double) {
        commands += [3, x1, y1, x2, y2, x, y]
    }

    public func quadraticCurveTo(_ x1: Double, _ y1: Double, _ x: Double, _ y: Double) {
        commands += [4, x1, y1, x, y]
    }

    public func arc(
        _ cx: Double, _ cy: Double, _ r: Double, _ startAngle: Double, _ endAngle: Double, anticlockwise: Bool = false
    ) {
        commands += [5, cx, cy, r, startAngle, endAngle, anticlockwise ? 1 : 0]
    }

    public func closePath() {
        commands += [6]
    }

    public func rect(_ x: Double, _ y: Double, _ width: Double, _ height: Double) {
        commands += [7, x, y, width, height]
    }
}

#endif

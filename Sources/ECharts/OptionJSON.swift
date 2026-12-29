// ECharts — between Swift values and the JSON of the border. Hand-written, not a translation.
//
// An option is an ordinary Swift dictionary. Functions inside it (`EChartsFunction`) cannot cross as
// JSON, so each one is registered and replaced with `{"$callback": id}`; the core calls it back through
// the platform. Dates become milliseconds. What JSON cannot say is dropped with a log.

import Foundation

#if canImport(QuartzCore)

/// The numbers of a series as the typed array of JavaScript: the values of the first item, then the ones of the second
/// and so on, with the `dimensions` of the items next to `data`. It takes less memory than a list of items.
public struct EChartsTypedArray {
    public var numbers: [Double]

    public init(_ numbers: [Double] = []) {
        self.numbers = numbers
    }
}

enum OptionJSON {

    /// The JSON of a dictionary or an array. `registered` collects the ids of the functions inside.
    static func encode(_ value: Any, registered: inout [Double]) -> String? {
        let safe = sanitize(value, registered: &registered)
        guard JSONSerialization.isValidJSONObject(safe),
              let data = try? JSONSerialization.data(withJSONObject: safe, options: [.sortedKeys]) else {
            EChartsPlatform.log("The option cannot be written as JSON.")
            return nil
        }
        return String(data: data, encoding: .utf8)
    }

    /// The JSON of any value, also a bare number or string.
    static func encodeFragment(_ value: Any) -> String? {
        var none: [Double] = []
        let safe = sanitize(value, registered: &none)
        guard let data = try? JSONSerialization.data(withJSONObject: safe, options: [.fragmentsAllowed]) else {
            return nil
        }
        return String(data: data, encoding: .utf8)
    }

    /// The value of a JSON text: dictionaries, arrays, strings, numbers, `NSNull`.
    static func decode(_ json: String) -> Any? {
        guard let data = json.data(using: .utf8) else { return nil }
        return try? JSONSerialization.jsonObject(with: data, options: [.fragmentsAllowed])
    }

    /// A tree `JSONSerialization` can write: functions become `{"$callback": id}`, dates milliseconds.
    private static func sanitize(_ value: Any, registered: inout [Double]) -> Any {
        switch value {
        case let function as EChartsFunction:
            let id = CallbackRegistry.register(function)
            registered.append(id)
            return ["$callback": id]
        case let typed as EChartsTypedArray:
            return ["$typed": typed.numbers.map { $0.isFinite ? $0 as Any : NSNull() }]
        case let dictionary as [String: Any]:
            return dictionary.mapValues { sanitize($0, registered: &registered) }
        case let array as [Any]:
            return array.map { sanitize($0, registered: &registered) }
        case let date as Date:
            return date.timeIntervalSince1970 * 1000
        case is String, is NSNumber, is NSNull:
            return value
        case Optional<Any>.none:
            return NSNull()
        default:
            EChartsPlatform.log("\(type(of: value)) cannot go into an option; it was left out.")
            return NSNull()
        }
    }
}

#endif

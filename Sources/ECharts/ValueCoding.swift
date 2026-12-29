// ECharts — between Swift values and the binary form of the border. Hand-written, not a translation.
//
// rust/crates/ffi/include/echarts.h describes the form at `ech_value`, and rust/crates/ffi/src/value.rs is the other side.
// An option is an ordinary Swift dictionary. Functions inside it (`EChartsFunction`) stay here under a number. Dates become
// milliseconds. What the core cannot use is left out with a log.

import Foundation

#if canImport(QuartzCore)
import CECharts

/// A function between the app and ECharts, in both directions: a `formatter` or a `renderItem` in an option, and what
/// ECharts gives to them, like `api["coord"]`. The arguments and the result are ordinary values: dictionaries, arrays,
/// strings, numbers, `NSNull` for `null` and other functions. `nil` is `undefined`.
///
/// A function of ECharts works while it makes sense there: until the function of the app that got it returns, or a little
/// longer. After that it returns `nil` and logs a message. The `callback` of the `formatter` of a tooltip works until the
/// `formatter` is called again.
public typealias EChartsFunction = ([Any]) -> Any?

/// The numbers of a series as the typed array of JavaScript: the values of the first item, then the ones of the second
/// and so on, with the `dimensions` of the items next to `data`. It takes less memory than a list of items.
public struct EChartsTypedArray: Equatable {
    public var numbers: [Double]

    public init(_ numbers: [Double] = []) {
        self.numbers = numbers
    }
}

/// The `undefined` of JavaScript inside a value, where it is not the same as `null`: `[1, 2, EChartsUndefined()]`. `nil` and
/// `NSNull` in a list or a dictionary are `null`.
public struct EChartsUndefined: Equatable {
    public init() {}
}

/// An object whose keys have an order, like the columns in the rows of a dataset. A dictionary of Swift has none, so its
/// keys go to ECharts in alphabetical order.
public struct EChartsObject: ExpressibleByDictionaryLiteral {
    public var members: [(key: String, value: Any)]

    public init(_ members: [(String, Any)] = []) {
        self.members = members.map { (key: $0.0, value: $0.1) }
    }

    public init(dictionaryLiteral elements: (String, Any)...) {
        self.init(elements)
    }

    /// A new key comes last.
    public subscript(key: String) -> Any? {
        get { members.last { $0.key == key }?.value }
        set {
            guard let newValue else { return members.removeAll { $0.key == key } }
            if let at = members.firstIndex(where: { $0.key == key }) {
                members[at].value = newValue
            } else {
                members.append((key: key, value: newValue))
            }
        }
    }
}

extension Dictionary where Key == String, Value == Any {

    /// Calls a function of an object that ECharts has given to a function of the app:
    /// `api.call("coord", [api.call("value", 0), api.call("value", 1)])`.
    @discardableResult
    public func call(_ name: String) -> Any? {
        return call(name, arguments: [])
    }

    // (These are not one function with `Any?...`, because Swift takes a list that is the only argument, like the one of
    // `coord`, as the list of the arguments.)

    @discardableResult
    public func call(_ name: String, _ argument: Any?) -> Any? {
        return call(name, arguments: [argument])
    }

    @discardableResult
    public func call(_ name: String, _ first: Any?, _ second: Any?) -> Any? {
        return call(name, arguments: [first, second])
    }

    @discardableResult
    public func call(_ name: String, _ first: Any?, _ second: Any?, _ third: Any?) -> Any? {
        return call(name, arguments: [first, second, third])
    }

    /// The same with a list of arguments
    @discardableResult
    public func call(_ name: String, arguments: [Any?]) -> Any? {
        guard let function = self[name] as? EChartsFunction else {
            EChartsPlatform.log("There is no function \(name) here.")
            return nil
        }
        return function(arguments.map { $0 ?? NSNull() })
    }
}

// MARK: - The functions of the app

/// The functions of the app that the core knows, under the ids that went over the border.
enum CallbackRegistry {

    private static var functions: [Double: EChartsFunction] = [:]
    private static var lastId: Double = 0

    static var count: Int { functions.count }

    /// Keeps the function until the core has no use for it, and returns the id to send instead of it.
    static func register(_ function: @escaping EChartsFunction) -> Double {
        lastId += 1
        functions[lastId] = function
        return lastId
    }

    static func function(_ id: Double) -> EChartsFunction? {
        return functions[id]
    }

    static func remove(_ id: Double) {
        // (Outside of the change, because the end of a closure can run code of the app.)
        let removed = functions.removeValue(forKey: id)
        _ = removed
    }
}

// MARK: - The tags

private enum Tag {
    static let undefined: UInt8 = 0x80
    static let null: UInt8 = 0x81
    static let no: UInt8 = 0x82
    static let yes: UInt8 = 0x83
    static let number: UInt8 = 0x84
    static let string: UInt8 = 0x85
    static let array: UInt8 = 0x86
    static let object: UInt8 = 0x87
    static let numbers: UInt8 = 0x88
    static let typedArray: UInt8 = 0x89
    static let functionOfCore: UInt8 = 0x8a
    static let functionOfHost: UInt8 = 0x8b
    static let objectToKeep: UInt8 = 0x8c
    static let objectAgain: UInt8 = 0x8d
    static let store: UInt8 = 0x8e
}

// MARK: - To the core

final class ValueWriter {

    private var base: UnsafeMutableRawPointer
    private var capacity = 1024
    private var length = 0

    /// The writers that are not in use. There are more than one, because a function of the app can call the core while the
    /// core reads the value of another writer.
    private static var free: [ValueWriter] = []

    private init() {
        base = .allocate(byteCount: capacity, alignment: 8)
    }

    deinit {
        base.deallocate()
    }

    /// The value for the core during `body`. `nil` is `undefined`.
    static func with<T>(_ value: Any?, _ body: (ech_value) -> T) -> T {
        guard let value else { return body(ech_value(bytes: nil, length: 0)) }
        let writer = free.popLast() ?? ValueWriter()
        writer.length = 0
        writer.write(value)
        // (An option with much data must not keep its memory.)
        defer { if writer.capacity <= 1 << 20 { free.append(writer) } }
        return body(ech_value(bytes: writer.base.assumingMemoryBound(to: UInt8.self), length: writer.length))
    }

    private func reserve(_ count: Int) {
        guard length + count > capacity else { return }
        capacity = max(capacity * 2, length + count)
        let larger = UnsafeMutableRawPointer.allocate(byteCount: capacity, alignment: 8)
        larger.copyMemory(from: base, byteCount: length)
        base.deallocate()
        base = larger
    }

    private func tag(_ tag: UInt8) {
        reserve(1)
        base.storeBytes(of: tag, toByteOffset: length, as: UInt8.self)
        length += 1
    }

    private func tag(_ tag: UInt8, count: Int) {
        reserve(5)
        base.storeBytes(of: tag, toByteOffset: length, as: UInt8.self)
        base.storeBytes(of: UInt32(count), toByteOffset: length + 1, as: UInt32.self)
        length += 5
    }

    private func tag(_ tag: UInt8, number: Double) {
        reserve(9)
        base.storeBytes(of: tag, toByteOffset: length, as: UInt8.self)
        base.storeBytes(of: number, toByteOffset: length + 1, as: Double.self)
        length += 9
    }

    private func numbers(_ tag: UInt8, _ numbers: [Double]) {
        self.tag(tag, count: numbers.count)
        numbers.withUnsafeBytes { bytes in
            guard let from = bytes.baseAddress else { return }
            reserve(bytes.count)
            (base + length).copyMemory(from: from, byteCount: bytes.count)
            length += bytes.count
        }
    }

    /// The count of bytes and the UTF-8
    private func text(_ text: String) {
        var text = text
        text.withUTF8 { bytes in
            reserve(4 + bytes.count)
            base.storeBytes(of: UInt32(bytes.count), toByteOffset: length, as: UInt32.self)
            if let from = bytes.baseAddress {
                (base + length + 4).copyMemory(from: from, byteCount: bytes.count)
            }
            length += 4 + bytes.count
        }
    }

    private func string(_ string: String) {
        tag(Tag.string)
        text(string)
    }

    private func members<Item>(_ dictionary: [String: Item]) {
        tag(Tag.object, count: dictionary.count)
        // The order of the keys of a dictionary is another one in each run of the app. ECharts goes by it in some places,
        // like the columns of a dataset, so it must not be random.
        for (key, item) in dictionary.sorted(by: { $0.key < $1.key }) {
            text(key)
            write(item)
        }
    }

    private func function(_ function: @escaping EChartsFunction) {
        tag(Tag.functionOfHost, number: CallbackRegistry.register(function))
    }

    func write(_ value: Any) {
        // A cast of a number of Swift to another type fails, but one of an `NSNumber` works, also from `true` to `1.0`. So
        // the exact types come first, which is also the fast way.
        let type = Swift.type(of: value)
        if type == Double.self {
            tag(Tag.number, number: value as! Double)
        } else if type == String.self {
            string(value as! String)
        } else if type == Int.self {
            tag(Tag.number, number: Double(value as! Int))
        } else if type == [String: Any].self {
            members(value as! [String: Any])
        } else if type == [Any].self {
            let items = value as! [Any]
            tag(Tag.array, count: items.count)
            items.forEach(write)
        } else if type == [Double].self {
            numbers(Tag.numbers, value as! [Double])
        } else if type == Bool.self {
            tag(value as! Bool ? Tag.yes : Tag.no)
        } else if type is AnyClass {
            // (What ECharts gave comes back as an object. The casts to the protocols below are slow when they fail.)
            writeObject(value as AnyObject)
        } else if type == [String: Double].self {
            members(value as! [String: Double])
        } else {
            writeOther(value)
        }
    }

    private func writeObject(_ object: AnyObject) {
        switch object {
        case let number as NSNumber:
            // (`true` of Objective-C is a number that says so.)
            if CFGetTypeID(number) == CFBooleanGetTypeID() {
                tag(number.boolValue ? Tag.yes : Tag.no)
            } else {
                tag(Tag.number, number: number.doubleValue)
            }
        case is NSNull:
            tag(Tag.null)
        case let text as NSString:
            string(text as String)
        case let array as NSArray:
            tag(Tag.array, count: array.count)
            array.forEach(write)
        case let dictionary as NSDictionary:
            var copy: [String: Any] = [:]
            for (key, item) in dictionary { copy[key as? String ?? "\(key)"] = item }
            members(copy)
        case let date as NSDate:
            tag(Tag.number, number: date.timeIntervalSince1970 * 1000)
        default:
            writeOther(object)
        }
    }

    private func writeOther(_ value: Any) {
        switch value {
        case let optional as AnyOptional:
            if let wrapped = optional.wrapped { write(wrapped) } else { tag(Tag.null) }
        case is EChartsUndefined:
            tag(Tag.undefined)
        case let typed as EChartsTypedArray:
            numbers(Tag.typedArray, typed.numbers)
        case let function as EChartsFunction:
            self.function(function)
        case let elements as AnyElements:
            tag(Tag.array, count: elements.count)
            elements.eachElement(write)
        case let members as AnyMembers:
            tag(Tag.object, count: members.count)
            members.eachMember { key, item in
                text(key)
                write(item)
            }
        case let string as String:
            self.string(string)
        case let string as Substring:
            self.string(String(string))
        case let date as Date:
            tag(Tag.number, number: date.timeIntervalSince1970 * 1000)
        case let number as NSNumber:
            // `Float`, `Int32` and the like, which Swift turns into one
            writeObject(number)
        default:
            guard let function = Self.function(of: value) else {
                EChartsPlatform.log("\(type(of: value)) cannot go into an option; it was left out.")
                return tag(Tag.undefined)
            }
            self.function(function)
        }
    }

    /// A closure that says more exactly what it returns than `EChartsFunction`
    private static func function(of value: Any) -> EChartsFunction? {
        switch value {
        case let function as ([Any]) -> Any: return function
        case let function as ([Any]) -> String: return function
        case let function as ([Any]) -> String?: return function
        case let function as ([Any]) -> Double: return function
        case let function as ([Any]) -> Int: return function
        case let function as ([Any]) -> Bool: return function
        case let function as ([Any]) -> [Any]: return function
        case let function as ([Any]) -> [Double]: return function
        case let function as ([Any]) -> [String: Any]: return function
        case let function as ([Any]) -> [String: Any]?: return function
        case let function as ([Any]) -> Void: return { function($0); return nil }
        default: return nil
        }
    }
}

// MARK: The collections of Swift, whatever is in them

private protocol AnyOptional {
    var wrapped: Any? { get }
}

extension Optional: AnyOptional {
    var wrapped: Any? { return self }
}

private protocol AnyElements {
    var count: Int { get }
    func eachElement(_ body: (Any) -> Void)
}

extension AnyElements where Self: Sequence {
    func eachElement(_ body: (Any) -> Void) { for element in self { body(element) } }
}

extension Array: AnyElements {}
extension ArraySlice: AnyElements {}
extension ContiguousArray: AnyElements {}

private protocol AnyMembers {
    var count: Int { get }
    func eachMember(_ body: (String, Any) -> Void)
}

// (Not only with keys that are strings: `[:]` as an `Any`, like in `["yAxis": [:]]`, is an `[AnyHashable: Any]`.)
extension Dictionary: AnyMembers {
    func eachMember(_ body: (String, Any) -> Void) {
        let named = map { (name: $0.key as? String ?? "\($0.key)", item: $0.value) }
        for (name, item) in named.sorted(by: { $0.name < $1.name }) { body(name, item) }
    }
}

extension EChartsObject: AnyMembers {
    var count: Int { members.count }
    func eachMember(_ body: (String, Any) -> Void) {
        for (key, item) in members { body(key, item) }
    }
}

extension KeyValuePairs: AnyMembers where Key == String {
    func eachMember(_ body: (String, Any) -> Void) {
        for (key, item) in self { body(key, item) }
    }
}

// MARK: - From the core

struct ValueReader {

    private let base: UnsafeRawPointer
    private let length: Int
    private var at = 0

    /// What the core does not send again during a turn
    private static var turn: UInt32 = 0
    private static var objects: [UInt32: [String: Any]] = [:]
    private static var stores: [UInt32: NSMutableDictionary] = [:]

    /// The value of the core. `nil` is `undefined`, and `NSNull` is `null`.
    static func read(_ value: ech_value) -> Any? {
        guard let bytes = value.bytes, value.length > 0, bytes.pointee != Tag.undefined else { return nil }
        var reader = ValueReader(base: UnsafeRawPointer(bytes), length: value.length)
        return reader.value()
    }

    private init(base: UnsafeRawPointer, length: Int) {
        self.base = base
        self.length = length
    }

    private mutating func take<T>(_ type: T.Type) -> T {
        let size = MemoryLayout<T>.size
        precondition(at + size <= length, "The Rust core and this package do not fit together. Build both again.")
        defer { at += size }
        return (base + at).loadUnaligned(as: type)
    }

    private mutating func take(bytes count: Int) -> UnsafeRawBufferPointer {
        precondition(at + count <= length, "The Rust core and this package do not fit together. Build both again.")
        defer { at += count }
        return UnsafeRawBufferPointer(start: base + at, count: count)
    }

    private mutating func count() -> Int {
        return Int(take(UInt32.self))
    }

    private mutating func string() -> String {
        return String(decoding: take(bytes: count()), as: UTF8.self)
    }

    private mutating func members() -> [String: Any] {
        let count = count()
        var members = [String: Any](minimumCapacity: count)
        for _ in 0..<count {
            let key = string()
            members[key] = value()
        }
        return members
    }

    /// The number of an object of a turn
    private mutating func number() -> UInt32 {
        let turn = take(UInt32.self)
        if turn != Self.turn {
            Self.turn = turn
            Self.objects = [:]
            Self.stores = [:]
        }
        return take(UInt32.self)
    }

    /// A number is an `NSNumber`, as from `JSONSerialization`, so that `as? Int` and `as? Double` work both.
    private mutating func value() -> Any {
        switch take(UInt8.self) {
        case Tag.undefined, Tag.null:
            return NSNull()
        case Tag.no:
            return false
        case Tag.yes:
            return true
        case Tag.number:
            return Self.number(take(Double.self))
        case Tag.string:
            return string()
        case Tag.array:
            let count = count()
            var items: [Any] = []
            items.reserveCapacity(count)
            for _ in 0..<count { items.append(value()) }
            return items
        case Tag.numbers:
            return numbers().map { Self.number($0) as Any }
        case Tag.typedArray:
            return EChartsTypedArray(numbers())
        case Tag.object:
            return members()
        case Tag.functionOfCore:
            return Self.function(take(Double.self))
        case Tag.functionOfHost:
            return CallbackRegistry.function(take(Double.self)) as Any? ?? NSNull()
        case Tag.objectToKeep:
            let number = number()
            let object = members()
            Self.objects[number] = object
            return object
        case Tag.objectAgain:
            return Self.objects[number()] ?? [:]
        case Tag.store:
            let number = number()
            if let store = Self.stores[number] { return store }
            let store = NSMutableDictionary()
            Self.stores[number] = store
            return store
        case let tag:
            preconditionFailure("The Rust core sends the tag \(tag), which this package does not know. Build both again.")
        }
    }

    private mutating func numbers() -> [Double] {
        let count = count()
        let bytes = take(bytes: count * 8)
        return [Double](unsafeUninitializedCapacity: count) { buffer, initialized in
            UnsafeMutableRawBufferPointer(buffer).copyMemory(from: bytes)
            initialized = count
        }
    }

    private static func number(_ number: Double) -> NSNumber {
        // (An integer is written without `.0` into a text.)
        if let integer = Int(exactly: number) { return integer as NSNumber }
        return number as NSNumber
    }

    /// The function of the core with this number
    private static func function(_ number: Double) -> EChartsFunction {
        return { arguments in
            ValueWriter.with(arguments) { read(ech_function_call(number, $0)) }
        }
    }
}

#endif

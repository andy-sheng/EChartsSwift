// ScriptBridge.swift — values between JavaScriptCore and the chart. Hand-written, not a translation.
//
// An option written in JavaScript becomes the dictionaries that `EChartsChart` takes: numbers as `Double`, `null`
// and `undefined` as `NSNull`, functions as `EChartsFunction`. The C API is used because an example may hold tens of
// thousands of numbers and `JSValue` allocates an object for each.

import ECharts
import Foundation
import JavaScriptCore

/// A JavaScript object that Swift keeps. It protects the object from the garbage collector.
class ScriptReference {
    let bridge: ScriptBridge
    let ref: JSObjectRef

    init(_ ref: JSObjectRef, _ bridge: ScriptBridge) {
        self.ref = ref
        self.bridge = bridge
        JSValueProtect(bridge.ctx, ref)
    }

    deinit { bridge.unprotectLater(ref) }
}

final class ScriptFunction: ScriptReference {
    /// A formatter with an error fails for each of its points, and an exception takes long. So a function that has
    /// failed this often is not called again.
    private var failuresLeft = 20

    /// An exception ends up in the log of the page, and the result is nil, as with a function that returns nothing.
    func call(_ arguments: [Any?], this: JSObjectRef? = nil) -> JSValueRef? {
        guard failuresLeft > 0 else { return nil }
        bridge.drain()
        bridge.clock.restart()
        return bridge.scope {
            var exception: JSValueRef?
            let refs: [JSValueRef?] = arguments.map { bridge.hold(bridge.js($0)) }
            let result = JSObjectCallAsFunction(bridge.ctx, ref, this, refs.count, refs, &exception)
            if let exception {
                failuresLeft -= 1
                bridge.report(exception)
                return nil
            }
            return result
        }
    }

    func callValue(_ arguments: [Any?], this: JSObjectRef? = nil) -> Any? {
        return bridge.swift(call(arguments, this: this))
    }
}

/// An error to be thrown into JavaScript by a native function.
struct ScriptError: Error {
    let message: String
    init(_ message: String) { self.message = message }
}

/// What Swift keeps behind a JavaScript object, for as long as the garbage collector keeps the object.
///
/// The content may lead back to the bridge: a function of an option that comes back from the chart. The bridge keeps
/// the context, and the context keeps the objects. So the bridge knows all boxes and empties them in `close`. Otherwise
/// a page would stay for ever, or the garbage collector would free the last reference to its own context, which is a
/// crash.
private class ScriptBox {
    weak var bridge: ScriptBridge?
    /// The place in `bridge.boxes`.
    fileprivate(set) var index = 0
    init(_ bridge: ScriptBridge) { self.bridge = bridge }
    func empty() {}

    static func finalize(_ object: JSObjectRef?) {
        guard let data = JSObjectGetPrivate(object) else { return }
        let box = Unmanaged<ScriptBox>.fromOpaque(data)
        box.takeUnretainedValue().bridge?.remove(box.takeUnretainedValue())
        box.release()
    }
}

private final class NativeFunctionBox: ScriptBox {
    private(set) var body: (([JSValueRef?]) throws -> Any?)?
    init(_ bridge: ScriptBridge, _ body: @escaping ([JSValueRef?]) throws -> Any?) {
        self.body = body
        super.init(bridge)
    }
    override func empty() { body = nil }
}

private let nativeFunctionClass: JSClassRef = {
    var definition = kJSClassDefinitionEmpty
    definition.finalize = { ScriptBox.finalize($0) }
    definition.callAsFunction = { ctx, function, _, count, arguments, exception in
        guard let data = JSObjectGetPrivate(function) else { return JSValueMakeUndefined(ctx) }
        let box = Unmanaged<ScriptBox>.fromOpaque(data).takeUnretainedValue() as! NativeFunctionBox
        guard let bridge = box.bridge, let body = box.body else { return JSValueMakeUndefined(ctx) }
        // The time that the engine takes to draw is not the script's.
        defer { bridge.clock.restart() }
        do {
            let refs = (0..<count).map { arguments?[$0] }
            return try bridge.scope { bridge.js(try body(refs)) }
        }
        catch {
            let message = (error as? ScriptError)?.message ?? "\(error)"
            var argument: [JSValueRef?] = [bridge.js(message)]
            exception?.pointee = JSObjectMakeError(ctx, 1, &argument, nil)
            return JSValueMakeUndefined(ctx)
        }
    }
    return JSClassCreate(&definition)
}()

/// Stops a script that does not end, such as `while (true)`: the page runs the source while it is being typed, on
/// the main thread.
final class ScriptClock {
    static let limit = 3.0
    private var start = ProcessInfo.processInfo.systemUptime

    func restart() { start = ProcessInfo.processInfo.systemUptime }
    var isOver: Bool { ProcessInfo.processInfo.systemUptime - start > ScriptClock.limit }

    /// JavaScriptCore has this in `JSContextRefPrivate.h`, not in its public headers. That is fine for a gallery that
    /// is not in the App Store. Without it an endless loop hangs the app.
    func watch(_ context: JSContextRef) {
        // Kept for as long as the group may ask.
        ScriptClock.setLimit(context, Unmanaged.passRetained(self).toOpaque())
    }

    private static func setLimit(_ context: JSContextRef?, _ clock: UnsafeMutableRawPointer?) {
        typealias ShouldTerminate = @convention(c) (JSContextRef?, UnsafeMutableRawPointer?) -> Bool
        typealias SetLimit =
            @convention(c) (JSContextGroupRef?, Double, ShouldTerminate?, UnsafeMutableRawPointer?) -> Void
        guard let symbol = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "JSContextGroupSetExecutionTimeLimit")
        else { return }
        unsafeBitCast(symbol, to: SetLimit.self)(JSContextGetGroup(context), 0.5, { context, clock in
            if Unmanaged<ScriptClock>.fromOpaque(clock!).takeUnretainedValue().isOver { return true }
            // It asks once for each limit that is set.
            ScriptClock.setLimit(context, clock)
            return false
        }, clock)
    }
}

/// Converts values for one JavaScript context. Use it on the main thread.
final class ScriptBridge {
    let context: JSContext
    let ctx: JSGlobalContextRef
    let clock = ScriptClock()

    /// Gets the exceptions of the functions that the engine calls, such as a `formatter`.
    var onException: ((_ message: String, _ line: Int?) -> Void)?

    private var keys: [String: JSStringRef] = [:]
    private var functionPrototype: JSValueRef!
    /// The classes of the prelude that stand in for `HTMLImageElement` and `HTMLCanvasElement`.
    private var imageClass: JSObjectRef?
    private var canvasClass: JSObjectRef?
    private var colorParser: ScriptFunction?

    private var released: [JSObjectRef] = []
    private let releasedLock = NSLock()

    /// What a `renderItem` keeps in `params.context`, by the object that the chart gives to all items of a round. Only
    /// the script uses it, so nothing goes back to the chart.
    private var stores: [(ofChart: NSMutableDictionary, ofScript: ScriptReference)] = []

    init(_ context: JSContext) {
        self.context = context
        self.ctx = context.jsGlobalContextRef
        functionPrototype = JSValueToObject(ctx, context.evaluateScript("Function.prototype").jsValueRef, nil)
        JSValueProtect(ctx, functionPrototype)
        clock.watch(ctx)
    }

    deinit {
        keys.values.forEach(JSStringRelease)
    }

    func didLoadPrelude() {
        imageClass = object(at: "Image")
        canvasClass = object(at: "HTMLCanvasElement")
        colorParser = object(at: "echarts.color.parse").map { ScriptFunction($0, self) }
    }

    /// Red, green and blue up to 255, and alpha up to 1.
    func parseColor(_ css: String) -> [Double]? {
        guard let rgba = colorParser?.callValue([css]) as? [Any], rgba.count == 4 else { return nil }
        return rgba.map { $0 as? Double ?? 0 }
    }

    /// A global object that stays as long as the context.
    private func object(at expression: String) -> JSObjectRef? {
        guard let ref = context.evaluateScript(expression)?.jsValueRef, JSValueIsObject(ctx, ref) else { return nil }
        let object = JSValueToObject(ctx, ref, nil)
        JSValueProtect(ctx, object)
        return object
    }

    // MARK: Lifetime

    /// The last reference to a function may go away while the garbage collector runs, when no call into
    /// JavaScriptCore is allowed. So the function is unprotected by the next call.
    func unprotectLater(_ ref: JSObjectRef) {
        releasedLock.lock()
        released.append(ref)
        releasedLock.unlock()
    }

    func drain() {
        releasedLock.lock()
        let refs = released
        released.removeAll()
        releasedLock.unlock()
        for ref in refs { JSValueUnprotect(ctx, ref) }
    }

    private var boxes: [Unmanaged<ScriptBox>?] = []
    private var freeIndices: [Int] = []

    /// The garbage collector may finalize an object on another thread.
    private func add(_ box: ScriptBox) -> UnsafeMutableRawPointer {
        let retained = Unmanaged.passRetained(box)
        releasedLock.lock()
        defer { releasedLock.unlock() }
        if let index = freeIndices.popLast() {
            box.index = index
            boxes[index] = retained
        }
        else {
            box.index = boxes.count
            boxes.append(retained)
        }
        return retained.toOpaque()
    }

    fileprivate func remove(_ box: ScriptBox) {
        releasedLock.lock()
        defer { releasedLock.unlock() }
        boxes[box.index] = nil
        freeIndices.append(box.index)
    }

    /// Nothing is run any more. What the script still has of Swift is let go.
    func close() {
        releasedLock.lock()
        let left = boxes.compactMap { $0?.takeUnretainedValue() }
        releasedLock.unlock()
        for box in left { box.empty() }
        stores = []
        colorParser = nil
    }

    /// The garbage collector finds a value on the stack, but not one that is only in a Swift array or in an `Any`.
    /// Those are held until the end of the innermost `scope`.
    private var held: [JSValueRef] = []

    @discardableResult
    func hold(_ ref: JSValueRef?) -> JSValueRef? {
        guard let ref else { return nil }
        JSValueProtect(ctx, ref)
        held.append(ref)
        return ref
    }

    func scope<Result>(_ body: () throws -> Result) rethrows -> Result {
        let mark = held.count
        defer {
            for ref in held[mark...] { JSValueUnprotect(ctx, ref) }
            held.removeSubrange(mark...)
        }
        return try body()
    }

    // MARK: Errors

    func report(_ exception: JSValueRef) {
        let (message, line) = describe(exception)
        onException?(message, line)
    }

    func describe(_ exception: JSValueRef) -> (message: String, line: Int?) {
        var line: Int?
        if JSValueIsObject(ctx, exception), let object = JSValueToObject(ctx, exception, nil) {
            let ref = property(object, "line")
            if let ref, JSValueIsNumber(ctx, ref) { line = index(ref) }
        }
        return (string(exception), line)
    }

    // MARK: JavaScript -> Swift

    func number(_ ref: JSValueRef?) -> Double {
        guard let ref else { return .nan }
        return JSValueToNumber(ctx, ref, nil)
    }

    /// -1 for a number that is no index: a script may pass anything, and `Int(_:)` stops the app at NaN.
    func index(_ ref: JSValueRef?) -> Int { Int(exactly: number(ref)) ?? -1 }

    func string(_ ref: JSValueRef?) -> String {
        guard let ref, let string = JSValueToStringCopy(ctx, ref, nil) else { return "" }
        defer { JSStringRelease(string) }
        return ScriptBridge.swiftString(string)
    }

    func bool(_ ref: JSValueRef?) -> Bool {
        guard let ref else { return false }
        return JSValueToBoolean(ctx, ref)
    }

    func function(_ ref: JSValueRef?) -> ScriptFunction? {
        guard let ref, JSValueIsObject(ctx, ref), let object = JSValueToObject(ctx, ref, nil),
              JSObjectIsFunction(ctx, object) else { return nil }
        return ScriptFunction(object, self)
    }

    func isNullish(_ ref: JSValueRef?) -> Bool {
        guard let ref else { return true }
        return JSValueIsUndefined(ctx, ref) || JSValueIsNull(ctx, ref)
    }

    func property(_ object: JSObjectRef, _ name: String) -> JSValueRef? {
        return JSObjectGetProperty(ctx, object, key(name), nil)
    }

    func objectProperty(_ object: JSObjectRef, _ name: String) -> JSObjectRef? {
        guard let ref = property(object, name), JSValueIsObject(ctx, ref) else { return nil }
        return JSValueToObject(ctx, ref, nil)
    }

    func stringProperty(_ object: JSObjectRef?, _ name: String) -> String? {
        guard let object, let ref = property(object, name), JSValueIsString(ctx, ref) else { return nil }
        return string(ref)
    }

    private static func swiftString(_ string: JSStringRef) -> String {
        // A native Swift string: one that wraps a CFString is slow to compare and to hash.
        let characters = UnsafeBufferPointer(start: JSStringGetCharactersPtr(string), count: JSStringGetLength(string))
        return String(decoding: characters, as: UTF16.self)
    }

    /// An option, or a part of one. nil stands for `undefined`.
    func swift(_ ref: JSValueRef?, depth: Int = 0) -> Any? {
        guard let ref, depth < 200 else { return nil }
        switch JSValueGetType(ctx, ref) {
        case kJSTypeNumber: return JSValueToNumber(ctx, ref, nil)
        case kJSTypeString: return string(ref)
        case kJSTypeBoolean: return JSValueToBoolean(ctx, ref)
        case kJSTypeNull: return NSNull()
        case kJSTypeObject:
            guard let object = JSValueToObject(ctx, ref, nil) else { return nil }
            return swift(object: object, depth: depth)
        default: return nil
        }
    }

    private func swift(object: JSObjectRef, depth: Int) -> Any? {
        if JSValueIsArray(ctx, object) { return swift(array: object, depth: depth) }
        if JSObjectIsFunction(ctx, object) {
            let function = ScriptFunction(object, self)
            return { function.callValue($0) } as EChartsFunction
        }
        if JSValueIsDate(ctx, object) {
            return Date(timeIntervalSince1970: JSValueToNumber(ctx, object, nil) / 1000)
        }
        let typedArray = JSValueGetTypedArrayType(ctx, object, nil)
        if typedArray != kJSTypedArrayTypeNone && typedArray != kJSTypedArrayTypeArrayBuffer {
            // The type matters: ECharts reads the typed array of a series as one row after the other.
            return EChartsTypedArray(numbers(object, typedArray))
        }
        if let imageClass, JSValueIsInstanceOfConstructor(ctx, object, imageClass, nil) {
            return string(property(object, "src"))
        }
        if let canvasClass, JSValueIsInstanceOfConstructor(ctx, object, canvasClass, nil) {
            return canvasDataURL(object)
        }

        guard let names = JSObjectCopyPropertyNames(ctx, object) else { return EChartsObject() }
        defer { JSPropertyNameArrayRelease(names) }
        let count = JSPropertyNameArrayGetCount(names)
        var members: [(String, Any)] = []
        members.reserveCapacity(count)
        for index in 0..<count {
            guard let name = JSPropertyNameArrayGetNameAtIndex(names, index),
                  let value = JSObjectGetProperty(ctx, object, name, nil) else { continue }
            let key = ScriptBridge.swiftString(name)
            // The methods of a class such as `echarts.graphic.LinearGradient`.
            if key == "constructor" || key == "addColorStop" { continue }
            // A key that is there with `undefined`, such as `sort: undefined`, replaces the default.
            members.append((key, swift(value, depth: depth + 1) ?? EChartsUndefined()))
        }
        return EChartsObject(members)
    }

    /// The members of an object, for what takes a dictionary.
    func dictionary(_ ref: JSValueRef?) -> [String: Any]? {
        guard let object = swift(ref) as? EChartsObject else { return nil }
        return Dictionary(object.members.map { ($0.key, $0.value) }) { $1 }
    }

    private func numbers(_ object: JSObjectRef, _ type: JSTypedArrayType) -> [Double] {
        let count = JSObjectGetTypedArrayLength(ctx, object, nil)
        // (Whether `JSObjectGetTypedArrayBytesPtr` includes the offset in the buffer depends on the version of the system.)
        guard count > 0, let buffer = JSObjectGetTypedArrayBuffer(ctx, object, nil),
              let start = JSObjectGetArrayBufferBytesPtr(ctx, buffer, nil) else { return [] }
        let bytes = start + JSObjectGetTypedArrayByteOffset(ctx, object, nil)
        func read<Number: BinaryInteger>(_: Number.Type) -> [Double] {
            let numbers = bytes.assumingMemoryBound(to: Number.self)
            return [Double]((0..<count).lazy.map { Double(numbers[$0]) })
        }
        switch type {
        case kJSTypedArrayTypeFloat64Array:
            return [Double](UnsafeBufferPointer(start: bytes.assumingMemoryBound(to: Double.self), count: count))
        case kJSTypedArrayTypeFloat32Array:
            let numbers = bytes.assumingMemoryBound(to: Float.self)
            return [Double]((0..<count).lazy.map { Double(numbers[$0]) })
        case kJSTypedArrayTypeInt8Array: return read(Int8.self)
        case kJSTypedArrayTypeInt16Array: return read(Int16.self)
        case kJSTypedArrayTypeInt32Array: return read(Int32.self)
        case kJSTypedArrayTypeUint16Array: return read(UInt16.self)
        case kJSTypedArrayTypeUint32Array: return read(UInt32.self)
        case kJSTypedArrayTypeBigInt64Array: return read(Int64.self)
        case kJSTypedArrayTypeBigUint64Array: return read(UInt64.self)
        default: return read(UInt8.self)
        }
    }

    private func swift(array: JSObjectRef, depth: Int) -> [Any] {
        let count = count(array)
        var result: [Any] = []
        result.reserveCapacity(count)
        for index in 0..<count {
            let value = JSObjectGetPropertyAtIndex(ctx, array, UInt32(index), nil)
            result.append(swift(value, depth: depth + 1) ?? EChartsUndefined())
        }
        return result
    }

    func count(_ array: JSObjectRef) -> Int {
        return max(0, index(property(array, "length")))
    }

    // MARK: Swift -> JavaScript

    func key(_ name: String) -> JSStringRef {
        if let known = keys[name] { return known }
        let created = JSStringCreateWithUTF8CString(name)!
        // The names of data items are unbounded.
        if keys.count < 2000 { keys[name] = created }
        return created
    }

    func object(_ fields: [(String, Any?)]) -> JSObjectRef {
        let object = JSObjectMake(ctx, nil, nil)!
        hold(object)
        for (name, value) in fields {
            guard let value else { continue }
            JSObjectSetProperty(ctx, object, key(name), js(value), 0, nil)
        }
        return object
    }

    private func array<Element>(_ values: [Element], _ convert: (Element) -> JSValueRef?) -> JSObjectRef {
        let array = JSObjectMakeArray(ctx, 0, nil, nil)!
        hold(array)
        for (index, value) in values.enumerated() {
            JSObjectSetPropertyAtIndex(ctx, array, UInt32(index), convert(value), nil)
        }
        return array
    }

    /// A function that JavaScript can call. A thrown `ScriptError` becomes a JavaScript exception.
    func nativeFunction(_ body: @escaping ([JSValueRef?]) throws -> Any?) -> JSObjectRef {
        let object = JSObjectMake(ctx, nativeFunctionClass, add(NativeFunctionBox(self, body)))!
        hold(object)
        JSObjectSetPrototype(ctx, object, functionPrototype)
        return object
    }

    func js(_ value: Any?) -> JSValueRef? {
        guard let value else { return JSValueMakeUndefined(ctx) }
        // The type is compared because `as? Bool` and `as? Double` also convert an NSNumber.
        let type = Swift.type(of: value)
        if type == Double.self { return JSValueMakeNumber(ctx, value as! Double) }
        if type == String.self { return js(string: value as! String) }
        if type == Bool.self { return JSValueMakeBoolean(ctx, value as! Bool) }
        if type == Int.self { return JSValueMakeNumber(ctx, Double(value as! Int)) }
        if type == OpaquePointer.self { return (value as! OpaquePointer) }
        if type == [String: Any].self { return js(members: value as! [String: Any]) }
        if type == [Any].self { return array(value as! [Any]) { js($0) } }

        switch value {
        case is NSNull: return JSValueMakeNull(ctx)
        case is EChartsUndefined: return JSValueMakeUndefined(ctx)
        case let value as NSNumber:
            return CFGetTypeID(value) == CFBooleanGetTypeID()
                ? JSValueMakeBoolean(ctx, value.boolValue) : JSValueMakeNumber(ctx, value.doubleValue)
        case let value as String: return js(string: value)
        case let value as ScriptReference: return value.ref
        case let value as NSMutableDictionary: return store(value)
        case let value as EChartsFunction:
            return nativeFunction { [unowned self] arguments in value(arguments.map { self.swift($0) ?? EChartsUndefined() }) }
        case let value as EChartsTypedArray: return array(value.numbers) { JSValueMakeNumber(ctx, $0) }
        case let value as [Any]: return array(value) { js($0) }
        // Swift gives a literal such as `["show": true]` a type of its own.
        case let value as [String: Any]: return js(members: value)
        default:
            assertionFailure("The chart gives a \(type), which a script cannot get.")
            return JSValueMakeUndefined(ctx)
        }
    }

    private func js(members: [String: Any]) -> JSObjectRef {
        let object = JSObjectMake(ctx, nil, nil)!
        hold(object)
        for (name, value) in members { JSObjectSetProperty(ctx, object, key(name), js(value), 0, nil) }
        return object
    }

    private func store(_ ofChart: NSMutableDictionary) -> JSObjectRef {
        if let known = stores.last(where: { $0.ofChart === ofChart }) { return known.ofScript.ref }
        // The charts of a page render one after the other, or a few inside of each other.
        if stores.count > 8 { stores.removeFirst() }
        let ofScript = ScriptReference(JSObjectMake(ctx, nil, nil)!, self)
        stores.append((ofChart, ofScript))
        return ofScript.ref
    }

    func js(string value: String) -> JSValueRef? {
        let string = Array(value.utf16).withUnsafeBufferPointer {
            JSStringCreateWithCharacters($0.baseAddress, $0.count)
        }
        defer { JSStringRelease(string) }
        return JSValueMakeString(ctx, string)
    }
}

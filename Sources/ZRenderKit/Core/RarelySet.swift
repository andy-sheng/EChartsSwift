// Not in upstream. An unset property of a JS object takes no memory. A stored property of a Swift class takes the
// memory of its value in every instance, whether it is set or not.

/// Storage for an optional property that is large and that most instances never set. An unset property takes the
/// memory of a pointer. Changing the value in place copies it, so it is not for a property that is changed often.
///
///     @RarelySet public var textConfig: ElementTextConfig?
@propertyWrapper
public struct RarelySet<Value> {
    private final class Box {
        let value: Value
        init(_ value: Value) { self.value = value }
    }

    private var box: Box?

    public init(wrappedValue: Value?) {
        self.box = wrappedValue.map { Box($0) }
    }

    public var wrappedValue: Value? {
        get { return self.box?.value }
        set { self.box = newValue.map { Box($0) } }
    }
}

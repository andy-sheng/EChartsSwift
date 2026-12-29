// Ported from zrender/src/core/WeakMap.ts — keep in sync with upstream
//
// Upstream is a browser shim for the native ES `WeakMap`: it stores the value as a
// hidden, non-enumerable property (keyed by a per-instance unique `_id`) directly on the
// key object. A Swift object has no dynamic properties, so a class that can be a key declares the
// place for them: `WeakMapKey.__weakMapValues`. The values die with the key, on every platform.
// do not use a table beside the keys here (NSMapTable, a dictionary by ObjectIdentifier). It keeps the
//            value of a dead key until somebody cleans it up, so what a disposed chart stored stays alive.

import Foundation

/// An object that can be a key of a `WeakMap`.
public protocol WeakMapKey: AnyObject {
    /// Only for `WeakMap`. Declare it as `public var __weakMapValues = WeakMapValues()`.
    var __weakMapValues: WeakMapValues { get set }
}

/// The `K` of a map whose keys have different classes, see `WeakMap.get(anyKey:)`.
public final class AnyWeakMapKey: WeakMapKey {
    public var __weakMapValues = WeakMapValues()
}

/// The hidden properties of a key. A key is in a handful of maps, so a search from the start is the fastest.
public struct WeakMapValues {
    fileprivate var entries: [(id: Int, box: AnyObject)] = []
    public init() {}
}

// upstream: let wmUniqueIndex = Math.round(Math.random() * 9);
//           const supportDefineProperty = typeof Object.defineProperty === 'function';
private var wmUniqueIndex = 0

// upstream: export default class WeakMap<K extends object, V>
// K extends object → a class that has a place for the values.
public final class WeakMap<K: WeakMapKey, V> {

    // upstream: protected _id: string
    private let _id: Int

    public init() {
        // upstream: this._id = '__ec_inner_' + wmUniqueIndex++;
        _id = wmUniqueIndex
        wmUniqueIndex += 1
    }

    public func get(_ key: K) -> V? {
        // upstream: return (this._guard(key) as any)[this._id];
        return _box(key)?.value
    }

    private func _box(_ key: K) -> _WeakMapBox<V>? {
        return _box(anyKey: _guard(key))
    }

    private func _box(anyKey key: any WeakMapKey) -> _WeakMapBox<V>? {
        for entry in key.__weakMapValues.entries where entry.id == _id {
            // Only `set` writes under this id.
            return unsafeDowncast(entry.box, to: _WeakMapBox<V>.self)
        }
        return nil
    }

    @discardableResult
    public func set(_ key: K, _ value: V) -> WeakMap<K, V> {
        // upstream: const target = this._guard(key) as any;
        //           Object.defineProperty(target, this._id, { value, enumerable: false, configurable: true });
        // (the `supportDefineProperty` fallback `target[this._id] = value` is moot here)
        set(anyKey: _guard(key), value)
        return self
    }

    /// `get` and `set` for keys of any class.
    public func get(anyKey key: any WeakMapKey) -> V? {
        return _box(anyKey: key)?.value
    }

    public func set(anyKey key: any WeakMapKey, _ value: V) {
        let box = _WeakMapBox(value)
        if let i = key.__weakMapValues.entries.firstIndex(where: { $0.id == _id }) {
            // The old value is released after the access to the key has ended: its `deinit` may read the map.
            let old = key.__weakMapValues.entries[i].box
            key.__weakMapValues.entries[i].box = box
            withExtendedLifetime(old) {}
        }
        else {
            key.__weakMapValues.entries.append((_id, box))
        }
    }

    @discardableResult
    public func delete(_ key: K) -> Bool {
        // upstream:
        // if (this.has(key)) {
        //     delete (this._guard(key) as any)[this._id];
        //     return true;
        // }
        // return false;
        if has(key), let i = _guard(key).__weakMapValues.entries.firstIndex(where: { $0.id == _id }) {
            let old = key.__weakMapValues.entries.remove(at: i)
            withExtendedLifetime(old) {}
            return true
        }
        return false
    }

    public func has(_ key: K) -> Bool {
        // upstream: return !!(this._guard(key) as any)[this._id];
        // The `!!` coerces the stored value to a JS boolean: a *falsy* stored value
        // (undefined/null, 0, NaN, '', false) yields `has() === false` even though the key
        // is present. Mirror that truthiness test here rather than a bare presence check so a
        // stored 0/''/false/nil reads has()==false exactly as upstream does.
        guard let box = _box(key) else {
            return false
        }
        return WeakMap._isTruthy(box.value)
    }

    // JS `!!value` truthiness for an arbitrary stored `V`. Not a distinct upstream method —
    // it inlines the `!!` coercion in `has()` — but factored out here because Swift lacks the
    // implicit boolean coercion. Falsy: nil/Optional.none, false, 0 (any numeric zero), NaN,
    // "" (empty string). Everything else (non-empty strings, non-zero numbers, objects) is
    // truthy.
    private static func _isTruthy(_ value: V) -> Bool {
        let any: Any = value
        let mirror = Mirror(reflecting: any)
        if mirror.displayStyle == .optional {
            // Optional.none → JS undefined/null → falsy; otherwise test the wrapped value.
            guard let wrapped = mirror.children.first?.value else {
                return false
            }
            return _isTruthyAny(wrapped)
        }
        return _isTruthyAny(any)
    }

    private static func _isTruthyAny(_ any: Any) -> Bool {
        switch any {
        case let b as Bool:
            return b
        case let d as Double:
            return d != 0 && !d.isNaN
        case let f as Float:
            return f != 0 && !f.isNaN
        case let i as Int:
            return i != 0
        case let s as String:
            return !s.isEmpty
        case let ss as Substring:
            return !ss.isEmpty
        default:
            // Other numeric widths coerce to Double via NSNumber; non-numeric objects are
            // truthy in JS (only the primitives above are falsy).
            if let n = any as? NSNumber {
                let d = n.doubleValue
                return d != 0 && !d.isNaN
            }
            return true
        }
    }

    // upstream: protected _guard(key: K): K
    // upstream: protected; Swift has no `protected`.  // upstream: protected
    @discardableResult
    private func _guard(_ key: K) -> K {
        // upstream:
        // if (key !== Object(key)) {
        //     throw TypeError('Value of WeakMap is not a non-null object.');
        // }
        // return key;
        // In Swift `K: WeakMapKey` already guarantees a non-null object reference, so the
        // runtime type/null check is statically enforced; nothing to throw.
        return key
    }
}

// Box so that arbitrary `V` (including value types) has one stored type.
// Not present upstream; an artifact of the storage-mechanism deviation.
private final class _WeakMapBox<V> {
    let value: V
    init(_ value: V) {
        self.value = value
    }
}

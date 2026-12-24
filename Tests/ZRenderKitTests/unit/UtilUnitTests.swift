// Ported from zrender/test/ut/spec/core/util.test.ts — keep in sync with upstream
//
// PORTING NOTES — util.ts is a dynamic-JS helper module; the Swift port operates on
// `[String: Any]` value-type bags. Several upstream assertions exercise JS semantics that are
// not representable in Swift's static type system and are therefore omitted (with an inline note)
// or the whole `it` block is `XCTSkip`-ed:
//   - `undefined`-valued object keys (`{a: undefined}`): a nil value means "absent key" in a
//     Swift dictionary, so an explicit-undefined value cannot be stored. (`null` → `NSNull()`.)
//   - reference identity (`result.a === b`): Swift dictionaries/arrays are value types, so there
//     is no shared-reference identity to assert (clone always yields a separate value).
//   - JS built-in / TypedArray / user-class clone-by-reference: see the notes in those tests.
// `toEqual` deep equality is implemented via NSDictionary/NSArray `isEqual(to:)`.

import XCTest
import Foundation
@testable import ZRenderKit

private func deepEqual(_ a: [String: Any], _ b: [String: Any]) -> Bool {
    return (a as NSDictionary).isEqual(to: b)
}

final class UtilUnitTests: XCTestCase {

    // ----- describe('merge') -----

    // upstream: it('basic')
    func test_merge_basic() throws {
        var t1: [String: Any] = [:]
        XCTAssertTrue(deepEqual(util.merge(&t1, ["a": 121.0]), ["a": 121.0]))

        var t2: [String: Any] = ["a": "zz"]
        XCTAssertTrue(deepEqual(util.merge(&t2, ["a": "121"], true), ["a": "121"]))

        var t3: [String: Any] = ["a": "zz", "b": ["c": 1212.0] as [String: Any]]
        let src3: [String: Any] = ["b": ["c": "zxcv"] as [String: Any]]
        XCTAssertTrue(deepEqual(util.merge(&t3, src3, true),
            ["a": "zz", "b": ["c": "zxcv"] as [String: Any]]))
    }

    // upstream: it('overwrite')
    func test_merge_overwrite() throws {
        var t1: [String: Any] = ["a": ["b": "zz"] as [String: Any]]
        XCTAssertTrue(deepEqual(util.merge(&t1, ["a": "121"], true), ["a": "121"]))

        var t2: [String: Any] = ["a": NSNull()]
        XCTAssertTrue(deepEqual(util.merge(&t2, ["a": "121"], true), ["a": "121"]))

        var t3: [String: Any] = ["a": "12"]
        XCTAssertTrue(deepEqual(util.merge(&t3, ["a": NSNull()], true), ["a": NSNull()]))

        // OMITTED — upstream `merge({a:{a:'asdf'}}, {a: undefined}, true)` → {a: undefined}:
        //   `undefined`-valued object keys are not representable in Swift `[String: Any]`.

        let b: [String: Any] = ["b": "vvv"]   // not same object
        var t5: [String: Any] = ["a": NSNull()]
        let result = util.merge(&t5, ["a": b], true)
        XCTAssertTrue(deepEqual(result, ["a": ["b": "vvv"] as [String: Any]]))
        // OMITTED — upstream `expect(result.a === b).toEqual(false)`: value-type identity is moot.
    }

    // upstream: it('not_overwrite')
    func test_merge_not_overwrite() throws {
        var t1: [String: Any] = ["a": ["b": "zz"] as [String: Any]]
        XCTAssertTrue(deepEqual(util.merge(&t1, ["a": "121"], false),
            ["a": ["b": "zz"] as [String: Any]]))

        var t2: [String: Any] = ["a": NSNull()]
        XCTAssertTrue(deepEqual(util.merge(&t2, ["a": "121"], false), ["a": NSNull()]))

        var t3: [String: Any] = ["a": "12"]
        XCTAssertTrue(deepEqual(util.merge(&t3, ["a": NSNull()], false), ["a": "12"]))

        // OMITTED — upstream `merge({a:{a:'asdf'}}, {a: undefined}, false)` → {a:{a:'asdf'}}:
        //   `undefined`-valued object key — see test_merge_overwrite.
    }

    // upstream: it('array')
    func test_merge_array() throws {
        var t1: [String: Any] = ["a": ["a": "asdf"] as [String: Any]]
        let src1: [String: Any] = ["a": ["asdf", "zxcv"] as [Any]]
        XCTAssertTrue(deepEqual(util.merge(&t1, src1, true), ["a": ["asdf", "zxcv"] as [Any]]))

        var t2: [String: Any] = ["a": ["a": [12.0, 23.0, 34.0] as [Any]] as [String: Any]]
        let src2: [String: Any] = ["a": ["a": [99.0, 88.0] as [Any]] as [String: Any]]
        XCTAssertTrue(deepEqual(util.merge(&t2, src2, false),
            ["a": ["a": [12.0, 23.0, 34.0] as [Any]] as [String: Any]]))

        let b: [Any] = [99.0, 88.0]   // not same object
        var t3: [String: Any] = ["a": ["a": [12.0, 23.0, 34.0] as [Any]] as [String: Any]]
        let src3: [String: Any] = ["a": ["a": b] as [String: Any]]
        let result = util.merge(&t3, src3, true)
        XCTAssertTrue(deepEqual(result, ["a": ["a": b] as [String: Any]]))
        // OMITTED — upstream `expect(result.a.a === b).toEqual(false)`: value-type identity is moot.
    }

    // upstream: it('null_undefined')
    func test_merge_null_undefined() throws {
        // upstream: merge(null, {a: 123}) and its variants, which test the guard
        //   `if (!isObject(source) || !isObject(target)) return overwrite ? clone(source) : target`.
        throw XCTSkip("Not expressible: `target` and `source` are non-optional dictionaries, the "
            + "compiler rejects what upstream guards against at run time.")
    }

    // ----- describe('clone') -----

    // upstream: it('primary')
    func test_clone_primary() throws {
        let null = NSNull()                             // upstream clone(null) → null (same value)
        XCTAssertTrue(util.clone(null) === null)        // NSNull passed through unchanged
        // OMITTED — upstream clone(undefined) → undefined (undefined not representable).
        XCTAssertEqual(util.clone(11.0), 11.0)
        XCTAssertEqual(util.clone("11"), "11")
        XCTAssertEqual(util.clone("aa"), "aa")
    }

    // upstream: it('array')
    func test_clone_array() throws {
        let inner: [Any] = [1.0, "2", "a", 4.0, ["x": "r", "y": [2.0, 3.0] as [Any]] as [String: Any]]
        let expected: [Any] = [1.0, "2", "a", 4.0, ["x": "r", "y": [2.0, 3.0] as [Any]] as [String: Any]]

        XCTAssertTrue((util.clone(inner) as NSArray).isEqual(to: expected))

        let o1: [String: Any] = ["a": inner]
        XCTAssertTrue(((util.clone(o1)["a"] as! [Any]) as NSArray).isEqual(to: expected))

        let o2: [String: Any] = ["a": [1.0, inner] as [Any]]
        let a = util.clone(o2)["a"] as! [Any]
        XCTAssertTrue(((a[1] as! [Any]) as NSArray).isEqual(to: expected))
    }

    // upstream: it('object')
    func test_clone_object() throws {
        let src: [String: Any] = ["x": 1.0, "y": [2.0, 3.0] as [Any], "z": ["a": 3.0] as [String: Any]]
        let expected: [String: Any] = ["x": 1.0, "y": [2.0, 3.0] as [Any], "z": ["a": 3.0] as [String: Any]]

        XCTAssertTrue((util.clone(src) as NSDictionary).isEqual(to: expected))

        let o1: [String: Any] = ["a": src]
        XCTAssertTrue(((util.clone(o1)["a"] as! [String: Any]) as NSDictionary).isEqual(to: expected))

        let o2: [String: Any] = ["a": [1.0, src] as [Any]]
        let a = util.clone(o2)["a"] as! [Any]
        XCTAssertTrue(((a[1] as! [String: Any]) as NSDictionary).isEqual(to: expected))
    }

    // upstream: it('built-in')
    func test_clone_built_in() throws {
        // OMITTED — `new Date()` and `function () {}` have no reference identity in Swift.
        let source: [AnyObject] = [
            try NSRegularExpression(pattern: "asdf"),
            NSError(domain: "test", code: 1)
        ]
        for d in source {
            XCTAssertTrue(util.clone(d) === d)
            XCTAssertTrue((util.clone(["a": d] as [String: Any])["a"] as AnyObject) === d)
            let inArray = util.clone(["a": [1.0, d] as [Any]] as [String: Any])["a"] as! [Any]
            XCTAssertTrue((inArray[1] as AnyObject) === d)
        }
    }

    // upstream: it('TypedArray')
    func test_clone_TypedArray() throws {
        // a typed array is a `ContiguousArray`, a value type. "Another reference with the same
        //   content" means that a write to the original does not reach the clone.
        func check<T: Numeric>(_: T.Type) {
            var d = ContiguousArray<T>(repeating: 0, count: 3)
            d[0] = 1
            d[2] = 2
            let clones: [ContiguousArray<T>?] = [
                util.clone(d),
                util.clone(["a": d] as [String: Any])["a"] as? ContiguousArray<T>,
                (util.clone(["a": [1.0, d] as [Any]] as [String: Any])["a"] as? [Any])?[1] as? ContiguousArray<T>
            ]
            d[1] = 3
            for cloned in clones {
                XCTAssertEqual(cloned, [1, 0, 2], "\(T.self)")
            }
        }
        check(Int8.self)
        check(UInt8.self)
        check(Int16.self)
        check(UInt16.self)
        check(Int32.self)
        check(UInt32.self)
        check(Float.self)
        check(Double.self)
    }

    // upstream: it('user_defined_class')
    func test_clone_user_defined_class() throws {
        // note(deviates): upstream clones an instance to a plain object, `{bb: 2}`. Swift can not
        //   enumerate the properties of a class like that, an instance is passed by reference.
        final class Clz { var bb = 2.0 }
        let d = Clz()
        XCTAssertTrue(util.clone(d) === d)
        XCTAssertTrue((util.clone(["a": d] as [String: Any])["a"] as? Clz) === d)
        XCTAssertTrue((util.clone(["a": [1.0, d] as [Any]] as [String: Any])["a"] as? [Any])?[1] as? Clz === d)
    }

    // MARK: - assert

    // A debug build stops at a failed assertion, which a test can not survive.
    #if !DEBUG
    /// Upstream throws, and the error ends one event handler. A chart in a released app has to go on as well.
    func test_assert_does_not_stop_a_release_build() {
        util.assert(false)
        util.assert(false, "a message")
    }
    #endif
}

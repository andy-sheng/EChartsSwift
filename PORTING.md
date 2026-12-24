# PORTING.md — Hard rulebook for TS → Swift ports (zrender/echarts)

> This page is the **mechanical checklist** you run for every symbol you translate. Overriding goal: **structural fidelity** — a ported `.swift` must diff cleanly against its `.ts` original. When fidelity fights elegance, pick fidelity. Every file starts with `// Ported from <upstream/path>.ts — keep in sync with upstream` and marks gaps with `// TODO:`.

---

## 1. Names = upstream identifiers, verbatim

Every public/shared symbol (type, method, property, function, constant, enum case) keeps its **exact upstream spelling** — same casing, no "Swiftification". This is what makes call sites and diffs line up.

```ts
export function addCommas(x) { … }      // upstream
```
```swift
public static func addCommas(_ x: String) -> String { … }   // NOT addCommasTo / commafy
```

Do **not** rename to satisfy the linter. Lowercase namespace enums (`vector`, `number`, `format`) are intentional (§2).

---

## 2. Grep before you create a shared symbol — reuse if it exists

Before adding any shared type, namespace, or helper, **search first**:

```bash
rg -n 'enum number|func parseDate|struct BoundingRect' Sources/
```

If the upstream symbol is already ported, **reuse it** — never make a second `number`, a parallel `BoundingRect`, or a private copy of a util function. Two definitions of one upstream symbol is a port bug. Cross-module symbols already live in `ZRenderKit` (`util`, `vector`, `matrix`, `Path`, `BoundingRect`) or `EChartsKit/util` (`number`, `format`, `graphic`, `layout`, …).

---

## 3. Free-function module → caseless `enum <FileName>` namespace

A TS module of free functions (`vector.ts`, `number.ts`, `format.ts`) becomes a **caseless `enum` named after the file**, so call sites stay byte-identical to `import * as X`.

```swift
// Ported from echarts/src/util/number.ts — keep in sync with upstream
public enum number {                       // upstream alias: none; file name wins
    public static let RADIAN_EPSILON = 1e-4
    public static func parseDate(_ value: Any?) -> Date? { … }
}
// call: number.parseDate(v)   ← matches upstream `parseDate(v)`
```

Use the **file name** as the enum (`vector`, not `Vector`; even when locally aliased `vec2` — note the alias in a comment). Never instantiate it; it has no cases. `export const length = len` → `public static let length = len`.

---

## 4. `class` → `class`; `interface` → `protocol` (+ extension for defaults)

- TS `class` → Swift **`class`** (reference semantics), `final` unless something extends it. Mandatory for every `Element`-like / scene-graph type (`Element`, `Displayable`, `Path`, `Group`, `Animator`, …). Never `struct` for these — the graph relies on shared mutable identity.
- `extends` → `class Sub: Super`. `implements` / contract `interface` → `protocol`; shared method **bodies** go in a `protocol extension`.
- `interface` used as a plain data bag → `struct` (value data, no identity).

```swift
protocol DataFormatMixin: AnyObject { var seriesIndex: Int? { get } }
extension DataFormatMixin { func getDataParams(_ i: Int) -> …  { … } }   // default impl
```

> ⚠️ **Witness trap:** a method whose signature differs from the protocol requirement (a missing `opt` parameter, `[Double]` for `Any?`, a non-optional result) does NOT witness it. It compiles, because the optional members of `CoordinateSystem` & co. have defaults, and a call through the protocol silently returns nil. Match the requirement exactly, and test with a call through the protocol type.

---

## 5. Adding a method to an existing type → `extension`, not a new type

To port a method onto an already-ported type, **add it in an `extension` of that type** (in a file named for its upstream source). Do not fork the class or wrap it.

```swift
// Ported from echarts/src/chart/helper/labelHelper.ts — keep in sync with upstream
extension SeriesData {
    func getName(_ idx: Int) -> String { … }
}
```

Mixins (`util.inherits` / `applyMixin`) → protocol + protocol-extension replicating the exact upstream method set; leave a `// TODO:` noting the mixin.

---

## 6. Canvas2D → `PathProxy` / seam protocols; never raw Core Graphics in `ZRenderKit`

Anything that would call a `CanvasRenderingContext2D` routes through `PathProxy` (build) and the seam protocols (`PathRebuilder`, `Renderer`/`Painter`). Subclasses emit geometry in `buildPath`:

```swift
override func buildPath(_ ctx: PathProxy, _ shape: PathShape, _ inBatch: Bool) {
    let shape = shape as! CircleShape
    _ = ctx.arc(shape.cx, shape.cy, shape.r, 0, Double.pi * 2)
}
```

Do **not** invent `CGContext`/`CGPath` calls inside `ZRenderKit`. Leave `// TODO: backend wiring` at the paint seam; the native backend (`NativePainter`) is hand-written, not ported.

---

## 7. `number[]` / `Float32Array` → `ContiguousArray`; `number` → `Double`

- `number` → `Double` **always** (indices too; cast to `Int` only at the genuine subscript, math in `Double` first).
- `Float32Array`→`ContiguousArray<Float>`, `Float64Array`→`ContiguousArray<Double>`, `Int32Array`→`ContiguousArray<Int32>`, etc. Plain `T[]`→`[T]`.
- `number[] | Float32Array` buffer → `ContiguousArray<Double>` (+ `// TODO` if the typed/dynamic split is load-bearing).

> ⚠️ **O(n²) trap:** never write `concreteArray as? [Any?]` inside a per-datum loop — it copies all n elements each call. Bridge once.

---

## 8. `null` / `undefined` → `Optional`

`T | null` / `T | undefined` / `x?: T` → `T?`. `x == null` → `x == nil`; `x != null` → `x != nil`. Optional chaining `a?.b?.c()` ports verbatim. Collapse null and undefined to `nil` (they almost never differ; `// TODO` if a file truly depends on the distinction). Object truthy guard `if (x)` → `if let`/`!= nil`; numeric/string truthiness replicated explicitly (`x != 0 && !x.isNaN`, `!s.isEmpty`; on an `Any?` `number.jsTruthy(x)`). An explicit JS `null` in an option is `NSNull()`, not `nil`: `util.isNull(x)`.

> ⚠️ **Int-vs-Double read trap:** `as? Double` returns nil on an Int, Float or CGFloat, and `as? Bool` turns a JSON `0`/`1` into a Bool. (§14.) **Options** are converted once, where they enter the library (`util/normalizeOption.swift`): `get(...) as? Double` and `as? Bool` are safe on them. **Raw data** (`series.data`, `dataset.source`, category names, values handed to callbacks) and the `*Index` keys of an action payload keep the caller's type: read those with the helpers in `util/number.swift` (`number.optionNumber`, `optionInt`, `numberCoerce` for `+v`, `jsToString` for `v + ''`, `isJSBoolean`). Do not add private copies.

---

## 9. `const` object used as an enum → caseless enum of `static let`

A TS `const X = { A: 0, B: 1 }` used as a namespaced constant set → a caseless enum with matching names and values.

```ts
PathProxy.CMD = { M: 1, L: 2, C: 3, Q: 4, A: 5, Z: 6, R: 7 };
```
```swift
enum CMD { static let M = 1; static let L = 2; static let C = 3
           static let Q = 4; static let A = 5; static let Z = 6; static let R = 7 }
```

A genuine numeric/string TS `enum` → Swift `enum` with matching raw values. An untagged union (`string | PatternObject | …`) → a **tagged enum** with a case per arm (`ZRColor`, `LineDash`).

---

## 10. Out-param `out` → value-return (never `inout` for the math modules)

gl-matrix style `f(out, a, b)` mutates+returns `out`, and upstream **self-aliases** (`vec2.min(min, min, min2)`), which Swift exclusivity forbids. **Drop the out-param; return a new value.**

- vectors → `SIMD2<Double>` (`VectorArray`), returned by value.
- matrices → `[Double]` (6 elts, upstream indexing), returned by value.
- two outputs → tuple `(min:, max:)`; single scratch buffer → return the array.

```ts
vec2.add(this._pos, this._pos, delta);   // in-place upstream
```
```swift
self._pos = vector.add(self._pos, delta)  // out = f(a, b)
```

Store vectors/matrices as `var` value-type properties and mutate by **reassignment** — never expect a hidden-pointer mutation. If value-return genuinely can't reproduce upstream (perf hot buffer), stub `// TODO: out-param hazard, needs review`.

---

## 11. Faithful spelling map (quick reference)

`Math.min/max`→`Swift.min/max` · `Math.PI`→`Double.pi` · `Math.floor/ceil`→`floor/ceil` (→`Double`) · `Math.round`→`number.mathRound` · `+x`→`number.numberCoerce(x)` · `x + ''`→`number.jsToString(x)` · `Number.MAX_VALUE`→`Double.greatestFiniteMagnitude` · `Infinity`→`Double.infinity` · `isNaN(x)`→`x.isNaN` · `Double %`→`x.truncatingRemainder(dividingBy:)` · `===`→`==` (value) / `===` (class identity) · `` `${a}-${b}` ``→`"\(a)-\(b)"` · `hasOwnProperty(k)`→`dict[k] != nil` · `delete obj[k]`→`dict[k] = nil` · `instanceof`→`is`/`as?` · `get x()/set x()`→computed property · labeled `break lo:`→Swift labeled loop (same label). JS `switch` fall-through is explicit `break` in Swift; use `fallthrough` only where upstream omits `break`.

---

## 12. The one liability to hunt before debugging

A `// TODO: deferred` sitting where upstream calls 2–5 real lines is the #1 source of user-visible bugs (killed hover, drag, brush). The infra is almost always already ported — **grep the file for `TODO` first**, then wire the dormant call, before writing new code. Force-unwraps that "mirror upstream optimistic typing" are latent `SIGTRAP`s — port them as optionals with a guard, not `!`. A bad option is logged and skipped, it never stops the app (§15).

---

## 13. Numeric and control-flow details

- Keep division and intermediate arithmetic in `Double`; convert only genuine array indices and
  loop counters to `Int`. Preserve mutated-index `while` loops, labels, callback order, and intentional
  switch fallthrough. Variadics or overloads replacing `arguments` must preserve its semantics.
- JS `Math.round` rounds ties toward positive infinity; use the existing JS-compatible helper rather
  than Swift's default rounding. Bitwise operations use `Int`/`UInt32` at explicit boundaries; preserve
  JS truncation, signedness, and exceptional-value handling. Floating remainder uses
  `truncatingRemainder(dividingBy:)`.
- JS logical operators can return operands; reproduce that behavior with branches instead of Swift
  Boolean operators. String-to-number conversion and null/undefined distinctions need explicit
  handling where observable, with `TODO` for unsupported behavior.
- Use precise types where possible; mark unavoidable dynamic/stubbed behavior. Property bags can be
  value types only when shared mutable identity is irrelevant; otherwise use reference semantics.
- Runtime feature checks use the applicable native branch with a note about omitted browser behavior.
- Preserve upstream declaration order and meaningful comments, including Chinese comments. Backend
  graphics remain outside translated ECharts/ZRender logic.

## 14. Option values

JavaScript has one number type. In a Swift option a number may be an `Int`, `Double`, `Float`,
`CGFloat`, or an `NSNumber` from JSON, where a boolean is an `NSNumber` too. So:

- **Options are converted once, where they enter the library** (`util/normalizeOption.swift`): in
  `setOption` and `dispatchAction`, for themes and every `defaultOption`, and for the results of
  callbacks (`renderItem`, `symbolSize`, …). Behind that boundary `get("x") as? Double` and
  `as? Bool` are right. A new entry point, or a new callback, has to call `normalizeOption` too.
- **Raw data is not converted**: `series.data`, `dataset.source`, category names, everything that is
  handed back to callbacks, and the `*Index` keys of a payload keep the type the caller gave them.
- Read raw data, and everything in code that both kinds reach, with the shared helpers of
  `util/number.swift` (`optionNumber`, `optionInt`, `numberOrNaN`, `numberCoerce`, `jsTruthy`,
  `isJSBoolean`, `jsToString`), in ZRenderKit `util.numberValue` and `util.isNull`. Do not write another one.

## 15. Errors

A JS error ends one call and the page lives on. A Swift trap ends the app of the user.

- **A bad option must not stop the app**, whatever upstream does with it. Where upstream throws an error
  that an option can cause (unknown type, missing component, unregistered map), log it with
  `log.error` and skip that series, component, or coordinate system.
- Upstream's optimistic typing (`x!`, `as X`, `arr[i]`) is a trap in Swift. Use a guard, unless code a few
  lines above proves that the value is there. JS reads `undefined` beyond the end of an array.
- `util.assert` is for invariants of the library itself. It stops a debug build and logs in a release
  build, so the code after it has to survive a failed assertion.
- `if __DEV__` is true in debug builds only. Use it for hints and checks, never for something that the
  result depends on.

## 16. Order

A JS object is iterated in insertion order (integer keys first, ascending). A Swift `Dictionary` has
no order at all, and it changes with every launch. Nothing that a user can see or a test can compare
may depend on it: the order of components, series, paint, tooltip lines, legend items, palette colors,
events. Where upstream iterates an object and the order matters, use

- `createHashMap()` / `HashMap` (`util/modelUtil.swift`), which keeps the insertion order,
- an array of the keys, or `KeyValuePairs`, for a constant table (upstream's order),
- `keys.sorted()` for a dictionary that the user passes in, its own order is lost.

A set or a dictionary is fine for lookups, and for loops whose iterations are independent of each other.

## 17. Ownership

Upstream lets objects refer to each other in both directions and leaves cycles to the garbage
collector. Under ARC every reference belongs to one of these kinds:

- **Owner → child is strong**: ECharts → GlobalModel → component model → `SeriesData` → `Tree`/`Graph`,
  coordinate system master (`Grid`, `Polar`, …) → axis → scale, view → group → element.
- **Child → owner is `weak`**, declared `weak var x: T!` where upstream assumes it is there. That
  covers stored closures too: whatever a child stores (event handlers, the `done`/`during` callbacks
  of its animators, `drift`, `getSymbolPoint`) captures the owner weakly. `SeriesData` holds its
  elements, and the zr handler the element under the pointer, so an element must not hold a model.
- **`unowned` only where the child cannot outlive the owner**, for example a closure that an object
  stores on itself. The app may keep any model, data, or coordinate system after its chart is gone,
  so for those use `weak`.
- **A child model that a component keeps in a property** gets `holdParentWeakly()`. A temporary
  child model keeps its parent alive, as upstream.
- **The value of a side table (`makeInner`, `WeakMap`) must not hold its key**, neither directly nor
  through a closure. The key would live forever, and no tool shows this as a cycle.
- **A function that calls itself is a nested `func`**, not a closure stored in the variable it reads.
- **Do not use `ObjectIdentifier` as a key beyond the life of the object.** Models are freed after
  every `notMerge`, and a new one can get the same address.

What outlives an update (a host, a controller, the data of the last update that a view compares with) must
not count on the coordinate systems and models of the last update: each update makes new ones and the
old ones are freed. `ChartOwnershipTests` checks all of this for each series type and coordinate
system; add an option there when you port a component that keeps references.

## 18. Styles, shapes and states

`el.style` and `el.shape` are objects that everybody shares upstream. Here they are values (`pathStyle`,
`textStyle`, `textConfig`, …), and a running animation or a state holds on to the one that it started with. So:

- Where upstream writes into the object (`el.style.x = 10; el.dirtyStyle()`, `extend(el.style, …)`), write
  into the property of the element. Where it replaces the object (`useStyle`, `setTextConfig` with a new one),
  replace it too. Mixing them up shows only when something is animated or highlighted at that moment.
- Do not start from the present value where upstream starts from `{}`: what an earlier update added
  (an offset, a color) would be added again by each one.
- **States are changed once per frame.** Set the flags with `states.enterEmphasis`, `api.enterBlur`, … and
  leave the rest to `ECharts.applyChangedStates()`. The default emphasis is derived from the present z2 and
  opacity of the element, so applying states in the middle of an update gives other values. In a test, a chart
  gets its frames from `view.zr.animation.update()` after `view.zr.animation.onStartLoop = {}`; a chart
  without a frame loop applies its states at the end of each call.

`InteractionGoldenTests` compares highlights, selections and updates with recordings of echarts.js.

## Legacy rule references

Source comments and historical migration workflow snapshots still contain `CONVENTIONS §N`
references. Their rules are consolidated here; use this mapping when reading those comments.
Historical workflow snapshots describe the original migration and are not the current setup guide.

| Old section | Current section |
| --- | --- |
| 0: provenance | Introduction and submit checklist |
| 1: primitive types | 7–9, 13 |
| 2: modules/classes | 1, 3–5, 9 |
| 3: out-parameters | 10 |
| 4: shared identity | 4, 10, 13 |
| 5: numeric operations | 11, 13 |
| 6: null/undefined | 8, 13 |
| 7: control flow | 7, 11, 13, 16 (order) |
| 8: miscellaneous mappings | 9, 11, 13, 14 (option values), 15 (errors), 17 (ownership) |
| 9: renderer boundary | 6 |
| 10: submit checklist | Submit checklist below |

**Submit checklist:** header line 1 · names = upstream · order = upstream · Chinese comments preserved · `number`→`Double`, typed arrays→`ContiguousArray` · no math out-params (all value-return) · `Element`-types are classes, `final` unless extended · grepped-before-creating · no visible `Dictionary` order (§16) · back references `weak` (§17) · every gap has `// TODO:`.

# Porting ECharts to Rust

These rules bind all code in `rust/crates`. The general rules of `../CLAUDE.md` hold as well: `upstream/` is read-only,
names, order and comments (also the Chinese ones) stay as upstream has them, and what is missing gets a precise `// TODO:`.
`../PORTING.md` is about the Swift core, which stays untouched as a second reference until Rust can replace it.

## Files

- A file is named like its source: `chart/bar/BarView.ts` → `crates/echarts/src/chart/bar/BarView.rs`. Its first line is
  `// Ported from echarts/src/chart/bar/BarView.ts — keep in sync with upstream`.
- A module and a type cannot have the same name: `#[path = "BarView.rs"] mod barView;` and `pub use barView::BarView;`.
- A chart or a component has a `mod.rs` with the `install` function of upstream, and a line in `src/all.rs`.
- Look for an existing port before writing a helper. Nearly all of `util/`, `label/`, `data/`, `model/`, `scale/` and
  `animation/` is there.

## Types

| Upstream | Rust |
| --- | --- |
| `number` | `f64`. NaN where upstream has it. `if (value)` is false for 0 *and* NaN. |
| an option, a payload, `any` | `jsvalue::Value`, objects with `obj! { key: value }`. Copy-on-write, so `clone()` is cheap. |
| `string` | `jsvalue::Str` (`"static".into()`, `Str::new(&str)`, `Str::from(String)`), or `&str` for a parameter |
| `field.type` | `type_` |
| typed array in an option | `Value::Native(Rc<Vec<f64>>)` |
| a callback in an option | `Value::Func(f)`, called as `(f.0)(&[args])` |
| `this` in a callback, like `onclick` of an element | one more argument, a copy of its data: `onclick(event, element)` |
| `a \|\| b`, `a ?? b` / `retrieve2(a, b)` | `a.or_falsy(b)`, `a.or(b)` |
| an `out` parameter | the return value |
| `Math.min/max/round` on user values | `zrender::core::jsMath` (they differ from Rust for NaN and halves) |
| `makeInner()` | `el.inner::<T>()`, `model.inner::<T>()`, `view.inner::<T>()` where `T: Default` with `Cell`s |
| a property that a chart hangs on an element, like `el.newline` | `el.setInner(Rc::new(Marker))`, `el.tryInner::<Marker>()` |

### Elements (`zrender`)

There is one type `Element`, passed as `El = Rc<Element>`, for groups, paths, texts and images. Constructors:
`Group::new()`, `Path::new(RectShape { … })`, `ZRText::new(style)`, `ZRImage::new(style)`. A shape of its own is
`zrender::shape! { Name, "type" { field: T = default } { fn buildPath(&self, ctx, _) { … } } }`; see `chart/bar/BarView.rs`.

- What is `new X({style})` upstream is `X::new(…)` and then `el.setStyle(&style)`. `useStyle` drops the defaults.
- Simple properties are `Cell`s: `el.z2.set(10.0)`, `el.silent.set(true)`. Position: `el.setPosition(x, y)`, `el.tfMut().rotation = …`.
- Events: `el.events.on("click", move |event| …)`. A closure on an element must not own that element or its view (a cycle
  is a leak): capture a `Weak`, or only what it needs.

### Models, views, registration (`echarts`)

- `Model` is a cheap handle: `get("a.b")` or `get(["a", "b"])`, `getShallow`, `getModel`, `getIgnoreParent(path)` for
  `get(path, true)`, `updateOption(|option| …)`. Nothing else may be borrowed from the model inside of `updateOption`.
- Components and series are both `ComponentModel` (`SeriesModel` is another name for it). What a subclass overrides is
  `impl ComponentHooks`, `super.x()` is `this.superX()`. Methods that only one model has are functions with the model as
  their first argument, see `component/legend/LegendModel.rs`. Its fields are a struct behind `this.inner::<T>()`.
- A view is `impl ViewHooks`; `this.group` is its group and its fields are `RefCell`s and `Cell`s of the struct.
- `registerClass(ComponentClass { … })`, `registerChartView`, `registerComponentView`, `registerAction(ActionInfo::new(…))`,
  `registerProcessor/Layout/Visual(priority, StageHandler::series(…) or ::overall(…))`.
- Default options are JSON files in `src/defaults`, made by `node Oracle/dump-defaults.js`. All of them exist already.
- An extension installs another one that it needs with `crate::extension::install(&[other::install])`, which runs it only once.

## Tests

The real ECharts is the reference. Never write an expected value by hand.

1. Write cases in `Oracle/charts/<name>.js`: the option types that matter, updates with animation, actions, mouse, resize,
   empty and wrong data (`-`, null, NaN). `bar.js`, `pie.js` and `legend.js` show how.
   A step can also be `['registerMap', name, geoJSONOrSVG]`, `['convert', 'convertToPixel', finder, value]` (its result is
   recorded with the next frame) and others, see the head of `dump-charts.js`. The maps for the cases are in `Oracle/maps.js`.
   A callback that gets functions, like the `stream` of a projection, is written twice: a cases file exports a function
   `({native}) => cases`, and `native(name, callback)` is `tests/common/natives.rs` in the test.
   Where upstream ends with an exception, the case has `throws: true`: then this core must not end the app, has to go on
   painting what is not broken, and has to show the next option. `incomplete.js` has many of them.
2. `node Oracle/dump-charts.js <name>` runs them in the pinned upstream and writes `tests/fixtures/charts/<name>.jsonl`:
   every element of every frame, and the events. Keep a file below about 3 MB: small data, few frames.
3. `ONLY=<name>/ SHOW=20 cargo test -p echarts --test charts` compares. `CASES=file.jsonl` reads another file.
4. Compare the examples of the gallery, `assets/examples`, as well: `DEMOS='^official-scatter' OUT=/tmp/x.jsonl node
   Oracle/dump-charts.js`, then `TZ=America/New_York CASES=/tmp/x.jsonl SHOW=50 cargo test -p echarts --test charts`.
   These recordings are large and are not committed. `INTERVALS=4` calls what an example has given to `setInterval` four
   times, for those that change their option again and again. `scripts/compare-examples.sh` does it for all examples at once.
5. Functions without a view: `Oracle/internals.js` gives access to every internal function of upstream
   (`load('echarts')('linearMap')`), `Oracle/dump-echarts.js` shows how to record them.

A difference is a bug of the port until upstream's code proves otherwise. If a case needs a part that is not ported yet, it
goes to `PENDING` in `tests/charts.rs` with the name of that part; remove it there when the part arrives. A deviation that
is intended has a comment in the code that says why, a test of its own, and a line in `docs/DIFFERENCES.md`.

One kind of difference is neither: the morphing of shapes compares sums that are equal for symmetric shapes, and then the last
bit of a sine or `atan2` decides, which is not the same in V8 and in the library of the system. Upstream itself changes its
result if this bit is varied. Use shapes without a symmetry in the cases.

Before a commit: `cargo test --workspace` and `cargo clippy --workspace --all-targets` without errors or new warnings.
`cargo fmt` is not used; keep the layout of the neighbouring code (lines up to 125 columns).

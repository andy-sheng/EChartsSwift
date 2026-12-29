// Ported from echarts/src/model/Model.ts — keep in sync with upstream
/*
* Licensed to the Apache Software Foundation (ASF) under one
* or more contributor license agreements.  See the NOTICE file
* distributed with this work for additional information
* regarding copyright ownership.  The ASF licenses this file
* to you under the Apache License, Version 2.0 (the
* "License"); you may not use this file except in compliance
* with the License.  You may obtain a copy of the License at
*
*   http://www.apache.org/licenses/LICENSE-2.0
*
* Unless required by applicable law or agreed to in writing,
* software distributed under the License is distributed on an
* "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
* KIND, either express or implied.  See the License for the
* specific language governing permissions and limitations
* under the License.
*/

import ZRenderKit
// import env from 'zrender/src/core/env';                      -> ZRenderKit `env` (module-internal; see isAnimationEnabled note)
// import {
//     enableClassExtend, ExtendableConstructor,
//     enableClassCheck, CheckableConstructor
// } from '../util/clazz';                                       -> clazz.enableClassExtend / clazz.enableClassCheck (EChartsKit util/clazz.swift)
// import {AreaStyleMixin} from './mixin/areaStyle';             -> AreaStyleMixin  (sibling model/mixin/areaStyle.swift)
// import TextStyleMixin from './mixin/textStyle';               -> TextStyleMixin  (sibling model/mixin/textStyle.swift)
// import {LineStyleMixin} from './mixin/lineStyle';             -> LineStyleMixin: ported as a direct `extension Model` (sibling model/mixin/lineStyle.swift)
// import {ItemStyleMixin} from './mixin/itemStyle';             -> ItemStyleMixin  (sibling model/mixin/itemStyle.swift)
// import GlobalModel from './Global';                           -> GlobalModel     (sibling model/Global.swift)
// import { AnimationOptionMixin, ModelOption } from '../util/types'; -> AnimationOptionMixin / ModelOption (EChartsKit util/types.swift)
// import { Dictionary } from 'zrender/src/core/types';          -> Dictionary<T> = [String: T] (ZRenderKit core/types)
// import { mixin, clone, merge } from 'zrender/src/core/util';  -> util.mixin / util.clone / util.merge (ZRenderKit)

// Since model.option can be not only `Dictionary` but also primary types,
// we do this conditional type to avoid getting type 'never';
// type Key<Opt> = Opt extends Dictionary<any>
//     ? keyof Opt : string;
// type Value<Opt, R> = Opt extends Dictionary<any>
//     ? (R extends keyof Opt ? Opt[R] : ModelOption)
//     : ModelOption;

// upstream is generic `Model<Opt = ModelOption>` and uses declaration merging
//   (`interface Model extends LineStyleMixin, ItemStyleMixin, TextStyleMixin, AreaStyleMixin {}`)
//   plus runtime `mixin(Model, ...)` to graft the four style mixins onto the class. Per
//   CONVENTIONS §2 the generic is dropped (`Opt` -> the dynamic `ModelOption` = `Any` bag) and
//   the mixins are expressed as protocol conformances:
//     - ItemStyleMixin / TextStyleMixin / AreaStyleMixin are ported as protocols with
//       `where Self: Model` extensions (see the sibling mixin files); `Model` conforms to them
//       here, which is exactly what `mixin(Model, ...)` did.
//     - LineStyleMixin is ported as a direct `extension Model` (no protocol), so `getLineStyle`
//       is already available without a conformance declaration.

// eslint-disable-next-line @typescript-eslint/no-unused-vars
// interface Model<Opt = ModelOption>
//     extends LineStyleMixin, ItemStyleMixin, TextStyleMixin, AreaStyleMixin {}
open class Model: ItemStyleMixin, TextStyleMixin, AreaStyleMixin, WeakMapKey {    // TODO: TYPE use unknown instead of any?

    public final var __weakMapValues = WeakMapValues()

    // [Caution]: Because this class or desecendants can be used as `XXX.extend(subProto)`,
    // the class members must not be initialized in constructor or declaration place.
    // Otherwise there is bad case:
    //   class A {xxx = 1;}
    //   enableClassExtend(A);
    //   class B extends A {}
    //   var C = B.extend({xxx: 5});
    //   var c = new C();
    //   console.log(c.xxx); // expect 5 but always 1.
    //   (PORT note: Swift uses native subclassing, so this hazard does not apply; the members
    //    are still declared without initializers and assigned in the initializer, faithfully.)

    // `getModel(...)` builds lightweight child models whose inherited parent can itself be a
    // temporary model. The child must retain that chain: item-level options such as
    // `{label: {color: ...}}` inherit `show`/`formatter` from the series through it. Making this
    // reference weak drops the temporary parent before the child is consumed and silently disables
    // inheritance. `ecModel`, in contrast, is a true back-reference to the owning global model.
    //
    // note (ownership, PORTING §17): two kinds of parent own the child and are therefore held weakly: a
    //   GlobalModel (it owns every component) and, after `holdParentWeakly()`, a component that keeps the
    //   child in one of its own properties.
    public var parentModel: Model? {
        get { return self._parentModel ?? self._owningParentModel }
        set {
            if self._parentIsOwner || newValue is GlobalModel {
                self._parentModel = nil
                self._owningParentModel = newValue
            }
            else {
                self._parentModel = newValue
                self._owningParentModel = nil
            }
        }
    }
    private var _parentModel: Model?
    private weak var _owningParentModel: Model?
    private var _parentIsOwner: Bool = false
    public weak var ecModel: GlobalModel?

    /// To be called on a child model that its own parent (or something the parent owns) keeps in a property.
    /// It applies to the present parent and to every parent assigned later.
    @discardableResult
    func holdParentWeakly() -> Self {
        let parentModel = self.parentModel
        self._parentIsOwner = true
        self.parentModel = parentModel
        return self
    }

    // TODO Opt should only be object.
    // upstream `option: Opt` (Opt = ModelOption = Dictionary<any> | any[] | string |
    //   number | boolean | function). The dynamic option tree is modeled as the `Any?` bag
    //   (CONVENTIONS): keyed access casts to `[String: Any]` in `getShallow`/`_doGet`.
    public var option: ModelOption? {
        didSet { self._readOption() }
    }
    // `option` when it is an object. The views read several options for every item, and the cast took most of that time.
    private var _optionDict: [String: Any]? { self._isOptionShared ? self.option as? [String: Any] : self._ownOptionDict }
    private var _ownOptionDict: [String: Any]?
    // An `NSMutableDictionary` changes without an assignment, see `TreemapSeriesModel.designatedVisualItemStyle`.
    private var _isOptionShared = false

    private func _readOption() {
        let dict = self.option as? [String: Any]
        self._isOptionShared = dict != nil && Swift.type(of: self.option!) is AnyClass
        self._ownOptionDict = self._isOptionShared ? nil : dict
    }

    // upstream `type ItemModel = Model<...> & { getAnimationDelayParams?(path): {...} }`
    //   (PictorialBarView.ts): a per-instance method monkeypatched onto the item model in
    //   `getItemModel` and read structurally in basicTransition's `animateOrSetProps`
    //   (`animatableModel.getAnimationDelayParams(el, dataIndex)`). Ported as an OPTIONAL STORED
    //   CLOSURE so a consumer (PictorialBarView) can assign it on a specific item Model; nil on
    //   every other Model, matching the `getAnimationDelayParams?` optional call semantics.
    public var getAnimationDelayParams: ((Element, Int) -> AnimationDelayCallbackParam)?
    /// Optional structural override used by PictorialBar's per-item animation model. Upstream
    /// monkeypatches this method on each item model; a raw numeric datum otherwise can not inherit
    /// animation settings because its own option is not a dictionary.
    public var isAnimationEnabledOverride: (() -> Bool?)?

    // marked `required` so `clone()` can reconstruct the dynamic subclass via
    //   `type(of: self).init(...)` (a Swift metatype can only call a `required` initializer),
    //   faithfully mirroring upstream's `new (this.constructor as any)(...)`. Subclasses that
    //   declare their own designated init already override this as `required` (e.g. ComponentModel);
    //   those without one inherit it.
    public required init(_ option: ModelOption? = nil, _ parentModel: Model? = nil, _ ecModel: GlobalModel? = nil) {
        self.ecModel = ecModel
        self.option = option
        self.parentModel = parentModel
        self._readOption()   // An initializer does not call `didSet`.

        // Simple optimization
        // if (this.init) {
        //     if (arguments.length <= 4) {
        //         this.init(option, parentModel, ecModel, extraOpt);
        //     }
        //     else {
        //         this.init.apply(this, arguments);
        //     }
        // }
    }

    // upstream has an overridable lifecycle method literally named `init` (distinct
    //   from the JS constructor above), which subclasses (ComponentModel/SeriesModel) override.
    //   Swift reserves `init` for initializers, so the method keeps the upstream name via a
    //   backtick-escaped identifier; subclasses override `` `init` ``.
    open func `init`(_ option: ModelOption?, _ parentModel: Model? = nil, _ ecModel: GlobalModel? = nil, _ rest: Any...) {}

    /**
     * Merge the input option to me.
     */
    open func mergeOption(_ option: ModelOption?, _ ecModel: GlobalModel? = nil) {
        // upstream: merge(this.option, option, true);
        // `util.merge` requires both target & source to be `[String: Any]` dicts; the
        //   dynamic option bag is `Any?`. Both are cast; when either is not a dict the merge is a
        //   no-op — semantically equivalent to upstream, whose `merge(target, null)` is likewise a
        //   no-op (post-init `self.option` is always a dict). The null/undefined-guard nuance lives
        //   in `util.merge` itself, not in this delegating call.
        guard var target = self.option as? [String: Any],
              let source = option as? [String: Any] else {
            return
        }
        util.merge(&target, source, true)
        self.option = target
    }

    // FIXME:TS consider there is parentModel,
    // return type have to be ModelOption or can be Option<R>?
    // (Is there any chance that parentModel value type is different?)
    //
    // the upstream `get<R extends keyof Opt>(...)` overload chain (1–3 level keyed
    //   type-narrowing) collapses, with the generic, to the `path: string | readonly string[]`
    //   signature returning `ModelOption`. Modeled as two overloads (String / [String]) plus a
    //   no-arg form for the `path == null` branch, so call sites stay byte-identical.

    // upstream `path == null` branch: `if (path == null) { return this.option; }`
    public func get() -> ModelOption? {
        return self.option
    }

    // `path` can be 'a.b.c', so the return value type have to be `ModelOption`
    // TODO: TYPE strict key check?
    // get(path: string | string[], ignoreParent?: boolean): ModelOption;
    public func get(_ path: String, _ ignoreParent: Bool? = nil) -> ModelOption? {
        return get(parsePath(path), ignoreParent)
    }

    public func get(_ path: [String], _ ignoreParent: Bool? = nil) -> ModelOption? {
        return self._doGet(
            self.parsePath(path),
            // upstream: !ignoreParent && this.parentModel
            !(ignoreParent ?? false) ? self.parentModel : nil
        )
    }

    public func getShallow(_ key: String, _ ignoreParent: Bool? = nil) -> ModelOption? {
        // upstream: let val = option == null ? option : option[key];
        var val: ModelOption? = self._optionDict?[key]
        if util.isNull(val) {
            val = nil
        }
        if val == nil && !(ignoreParent ?? false) {
            let parentModel = self.parentModel
            if let parentModel = parentModel {
                // FIXME:TS do not know how to make it works
                val = parentModel.getShallow(key)
            }
        }
        return val
    }

    // TODO At most 3 depth?
    //
    // the upstream `getModel<R extends keyof Opt>(...)` overload chain collapses, with
    //   the generic dropped, to `getModel(path?: string | readonly string[], parentModel?: Model)`.
    //   Modeled as a String convenience + the `[String]?` core (the latter also covers the
    //   `path == null` form).
    // `path` can be 'a.b.c', so the return value type have to be `Model<ModelOption>`
    // getModel(path: string | string[], parentModel?: Model): Model;
    // TODO 'a.b.c' is deprecated
    public func getModel(_ path: String, _ parentModel: Model? = nil) -> Model {
        return getModel(self.parsePath(path), parentModel)
    }

    public func getModel(_ path: [String]? = nil, _ parentModel: Model? = nil) -> Model {
        let hasPath = path != nil
        let pathFinal: [String]? = hasPath ? self.parsePath(path!) : nil
        let obj: ModelOption? = hasPath
            ? self._doGet(pathFinal)
            : self.option

        let parentModel = parentModel ?? (
            self.parentModel != nil
                ? self.parentModel!.getModel(self.resolveParentPath(pathFinal))
                : nil
        )

        return Model(obj, parentModel, self.ecModel)
    }

    /**
     * If model has option
     */
    public func isEmpty() -> Bool {
        return self.option == nil
    }

    open func restoreData() {}

    // Pending
    public func clone() -> Self {
        // upstream: const Ctor = this.constructor; return new (Ctor as any)(clone(this.option));
        // `type(of: self)` is the dynamic metatype (upstream's `this.constructor`) and the
        //   `required` designated init lets us call it on that metatype, so a `clone()` of a subclass
        //   preserves its concrete type. The `-> Self` return type surfaces that to callers.
        return type(of: self).init(util.clone(self.option))
    }

    // setReadOnly(properties): void {
        // clazzUtil.setReadOnly(this, properties);
    // }

    // If path is null/undefined, return null/undefined.
    public func parsePath(_ path: String) -> [String] {
        // upstream: if (typeof path === 'string') { return path.split('.'); }
        // Nearly every path is one key.
        if !path.utf8.contains(UInt8(ascii: ".")) { return [path] }
        return path
            .split(separator: ".", omittingEmptySubsequences: false)
            .map(String.init)
    }

    public func parsePath(_ path: [String]) -> [String] {
        return path
    }

    // Resolve path for parent. Perhaps useful when parent use a different property.
    // Default to be a identity resolver.
    // Can be modified to a different resolver.
    open func resolveParentPath(_ path: [String]?) -> [String]? {
        return path
    }

    // FIXME:TS check whether put this method here
    open func isAnimationEnabled() -> Bool? {
        if let override = isAnimationEnabledOverride { return override() }
        // upstream: if (!env.node && this.option) { ... }
        // `env` is module-internal to ZRenderKit, and `env.node` is true there (no window), which would
        //   disable every animation. A native client counts as a browser here (`!env.node` == true).
        //   The `this.option` truthiness becomes a dict cast below.
        if let option = self._optionDict {
            // upstream: if ((this.option as AnimationOptionMixin).animation != null)
            if let animation = option["animation"], !util.isNull(animation) {
                // upstream: return !!(this.option as AnimationOptionMixin).animation;
                return number.jsTruthy(animation)
            }
            else if let parentModel = self.parentModel {
                return parentModel.isAnimationEnabled()
            }
        }
        return nil
    }

    private func _doGet(_ pathArr: [String]?, _ parentModel: Model? = nil) -> ModelOption? {
        var obj: ModelOption? = self.option
        if pathArr == nil {
            return obj
        }

        var isOwnOption = true
        for i in 0..<pathArr!.count {
            // Ignore empty
            // upstream: if (!pathArr[i]) { continue; }  (empty string is falsy)
            if pathArr![i].isEmpty {
                continue
            }
            // obj could be number/string/... (like 0)
            // upstream: obj = (obj && typeof obj === 'object') ? obj[pathArr[i]] : null;
            //   In JS an array is an object, so a numeric string key (`obj['0']`) indexes it — both the
            //   dict and the numeric-array-index branches are honored here to match `typeof === 'object'`.
            if let dict = isOwnOption ? self._optionDict : obj as? [String: Any] {
                obj = dict[pathArr![i]]
                isOwnOption = false
            }
            else if let arr = obj as? [Any], let idx = Int(pathArr![i]), idx >= 0, idx < arr.count {
                obj = arr[idx]
                isOwnOption = false
            }
            else {
                obj = nil
            }
            // A JSON null in the option counts as not given, as `== null` in upstream.
            if util.isNull(obj) {
                obj = nil
                break
            }
        }
        if obj == nil, let parentModel = parentModel {
            obj = parentModel._doGet(
                self.resolveParentPath(pathArr),
                parentModel.parentModel
            )
        }

        return obj
    }
}

// type ModelConstructor = typeof Model
//     & ExtendableConstructor
//     & CheckableConstructor;
//
// // Enable Model.extend.
// enableClassExtend(Model as ModelConstructor);
// enableClassCheck(Model as ModelConstructor);
//
// mixin(Model, LineStyleMixin);
// mixin(Model, ItemStyleMixin);
// mixin(Model, AreaStyleMixin);
// mixin(Model, TextStyleMixin);
//
// the module-level `enableClassExtend`/`enableClassCheck`/`mixin` calls run at TS
//   module-load time. Swift library modules have no load-time execution, and:
//     - `clazz.enableClassExtend`/`clazz.enableClassCheck` are no-ops (native subclassing +
//       `is`/`as?` replace the prototype `extend`/`isInstance` machinery — see util/clazz.swift);
//     - `mixin(Model, ...)` is replaced by the protocol conformances on the class declaration
//       above (ItemStyle/TextStyle/AreaStyle) and the direct `extension Model` for LineStyle.
//   So these four calls are intentionally dropped.

// export default Model;

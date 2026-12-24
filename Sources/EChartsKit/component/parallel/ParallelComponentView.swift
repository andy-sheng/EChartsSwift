// Ported from echarts/src/component/parallel/ParallelView.ts — keep in sync with upstream
//   (plus the per-axis backdrop drawer echarts/src/component/axis/ParallelAxisView.ts — see the
//    second class below).
//
// NOTE: file/class renamed ParallelView -> ParallelComponentView (file) to avoid a SwiftPM object-file
//   basename collision with the chart-side `chart/parallel/ParallelView.swift` (SwiftPM requires unique
//   source basenames per module; cf. RadarComponentView.swift's RadarView.ts rename, and
//   ComponentView.swift's Component.swift rename). The upstream identifiers are preserved semantically:
//   the interaction component view's registered `type` is still `'parallel'` and the per-axis view's
//   registered `type` is still `'parallelAxis'`.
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

import Foundation
import ZRenderKit

// ================================================================================================
// upstream file 1 — echarts/src/component/parallel/ParallelView.ts
//
// This component view carries NO axis drawing (see `ParallelAxisView` below, upstream file 2). It only
// wires the whole-coordinate-system pointer interaction (axis-expand on click / mousemove).
//
// upstream imports (mapped to this port; `→` marks the Swift symbol used):
//   import GlobalModel from '../../model/Global';                        → `GlobalModel`.
//   import ParallelModel, { ParallelCoordinateSystemOption }
//       from '../../coord/parallel/ParallelModel';                       → `ParallelModel`.
//   import ExtensionAPI from '../../core/ExtensionAPI';                  → `ExtensionAPI`.
//   import ComponentView from '../../view/Component';                    → `ComponentView`.
//   import { ElementEventName } from 'zrender/src/core/types';           → String event name.
//   import { ElementEvent } from 'zrender/src/Element';                  → `ElementEvent` (offsetX/offsetY).
//   import { ParallelAxisExpandPayload } from '../axis/parallelAxisAction';
//     → the payload is modeled as a `[String: Any]` bag.
//   import { each, bind, extend } from 'zrender/src/core/util';         → `util.*` (ZRenderKit).
//   import { ThrottleController, createOrUpdate, clear } from '../../util/throttle';
//     → `throttleUtil.*` (util/throttle.swift).
// ================================================================================================

// upstream: const CLICK_THRESHOLD = 5; // > 4
private let CLICK_THRESHOLD: Double = 5 // > 4

// upstream: type ElementEventHandler = (this: ParallelView, e: ElementEvent) => void;
//   Named `ParallelElementEventHandler` to avoid clashing with any same-module `ElementEventHandler`.
//   The upstream `this: ParallelView` receiver is passed explicitly as the first param (`view`) — the
//   registered `bind(handler, this)` binds it to the view instance.
typealias ParallelElementEventHandler = (_ view: ParallelComponentView, _ e: ElementEvent) -> Void

// upstream: class ParallelView extends ComponentView
// CONVENTIONS §2/§4: reference type extending the reference `ComponentView` → `final class`.
// NOTE: class renamed ParallelView -> ParallelComponentView to avoid a same-module name collision
//   with the chart-side `chart/parallel/ParallelView.swift` (ChartView). Registered as the
//   'parallel' component view factory.
public final class ParallelComponentView: ComponentView {

    // static type = 'parallel';
    public static let type = "parallel"
    // readonly type = ParallelView.type;
    public let type = "parallel"

    // @internal _model: ParallelModel;
    var _model: Any?   // upstream: ParallelModel

    // private _api: ExtensionAPI;
    private var _api: ExtensionAPI?

    // @internal _mouseDownPoint: number[];
    var _mouseDownPoint: [Double]?

    // private _handlers: Partial<Record<ElementEventName, ElementEventHandler>>;
    private var _handlers = ZrListeners()

    // upstream: the throttled `_throttledDispatchExpand` method. `util/throttle.ts` cannot swap a method
    //   on a live Swift instance, so the throttled wrapper is held in this slot (the closure-slot
    //   adaptation of upstream's `obj[fnAttr]` swap — see throttleUtil.createOrUpdate). Built/updated in
    //   `render` via `createOrUpdate`, cleared in `dispose` via `clear`.
    fileprivate var _throttledDispatch: ThrottledFunction?

    // The opt bag the throttled dispatch will fire with. Upstream's throttle captures the call `args`
    //   (`fn.apply(scope, args)`); this port's `ThrottledFunction` is nullary, so the latest opt is
    //   stashed here and read by the origin closure at exec time (fixRate → latest call wins, matching
    //   the upstream roaming semantics). `nil` = "cancel the last trigger" (behavior === 'none').
    private var _pendingExpandOpt: [String: Any]?

    // upstream: render(parallelModel: ParallelModel, ecModel, api)
    //   The base `ComponentView.render` signature is (model, ecModel, api, payload); the concrete
    //   `ParallelModel` is recovered by downcast at the call site (pattern shared with RadarComponentView).
    public override func render(
        _ parallelModel: ComponentModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        // upstream: this._model = parallelModel;
        self._model = parallelModel
        // upstream: this._api = api;
        self._api = api

        // upstream:
        //   if (!this._handlers) {
        //       this._handlers = {};
        //       each(handlers, function (handler, eventName) {
        //           api.getZr().on(eventName, this._handlers[eventName] = bind(handler, this));
        //       }, this);
        //   }
        if self._handlers.isEmpty {
            for (eventName, handler) in handlers {
                self._handlers.on(api.getZr(), eventName, { [weak self] e in
                    guard let self = self else { return }
                    handler(self, e)
                })
            }
        }

        // upstream: createOrUpdate(this, '_throttledDispatchExpand',
        //     parallelModel.get('axisExpandRate'), 'fixRate');
        //   The closure-slot adaptation returns the throttled wrapper to store back (see throttleUtil).
        //   `axisExpandRate` read with `number.optionNumber` (Int-vs-Double option trap — the default `17` is boxed
        //   Int). The origin closure fires `_dispatchExpand` with the latest stashed opt.
        self._throttledDispatch = throttleUtil.createOrUpdate(
            existing: self._throttledDispatch,
            origin: { [weak self] in self?._dispatchExpand(self?._pendingExpandOpt) },
            rate: number.optionNumber(parallelModel.get("axisExpandRate")),
            throttleType: .fixRate
        )
        _ = payload
    }

    // upstream: dispose(ecModel, api)
    public override func dispose(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        // upstream:
        //   clear(this, '_throttledDispatchExpand');
        //   each(this._handlers, function (handler, eventName) { api.getZr().off(eventName, handler); });
        //   this._handlers = null;
        // `clear` cancels any pending throttle timer and restores the origin (→ nil slot here).
        self._throttledDispatch = throttleUtil.clear(self._throttledDispatch)
        self._handlers.off(api.getZr())
    }

    /**
     * @internal
     * @param {Object} [opt] If null, cancel the last action triggering for debounce.
     */
    // upstream: _throttledDispatchExpand(opt: Omit<ParallelAxisExpandPayload, 'type'>): void
    //   In upstream this method body IS `this._dispatchExpand(opt)`, but `createOrUpdate` REPLACES the
    //   method with a throttled wrapper (whose origin is this body). The closure-slot adaptation keeps
    //   the wrapper in `_throttledDispatch`; here we stash the opt and fire the wrapper (falling back to
    //   the unthrottled body when no wrapper exists — mirroring `createOrUpdate` returning the originFn).
    func _throttledDispatchExpand(_ opt: [String: Any]?) {
        self._pendingExpandOpt = opt
        if let throttled = self._throttledDispatch {
            throttled()
        }
        else {
            self._dispatchExpand(opt)
        }
    }

    /**
     * @internal
     */
    // upstream: _dispatchExpand(opt: Omit<ParallelAxisExpandPayload, 'type'>)
    func _dispatchExpand(_ opt: [String: Any]?) {
        // upstream: opt && this._api.dispatchAction(extend({ type: 'parallelAxisExpand' }, opt));
        //   `extend({ type: 'parallelAxisExpand' }, opt)` → a Payload whose extra keys (`axisExpandWindow`,
        //   `animation`) ride on the dynamic `.other` bag (the `parallelAxisExpand` action reads
        //   `axisExpandWindow` off it via `setAxisExpand`). `nil` opt cancels the trigger (no dispatch).
        guard let opt = opt else { return }
        var action = Payload(type: "parallelAxisExpand")
        for (k, v) in opt {
            action.other[k] = v
        }
        self._api?.dispatchAction(action)
    }
}

// upstream:
//   const handlers: Partial<Record<ElementEventName, ElementEventHandler>> = { mousedown, mouseup, mousemove };
//   The pointer-interaction handler table (mousedown/mouseup/mousemove → axis-expand). Each handler
//   receives the view as the explicit `this` (first param) and the `ElementEvent`. Registered on the
//   zrender event bus in `render` (see there).
private let handlers: [String: ParallelElementEventHandler] = [
    // mousedown(e): if (checkTrigger(this, 'click')) { this._mouseDownPoint = [e.offsetX, e.offsetY]; }
    "mousedown": { view, e in
        if checkTrigger(view, "click") {
            view._mouseDownPoint = [e.offsetX, e.offsetY]
        }
    },
    // mouseup(e): a click (within CLICK_THRESHOLD of the mousedown) triggers an axis-expand dispatch.
    "mouseup": { view, e in
        let mouseDownPoint = view._mouseDownPoint
        if checkTrigger(view, "click"), let mouseDownPoint = mouseDownPoint {
            let point = [e.offsetX, e.offsetY]
            // const dist = Math.pow(dx, 2) + Math.pow(dy, 2);
            let dist = pow(mouseDownPoint[0] - point[0], 2) + pow(mouseDownPoint[1] - point[1], 2)
            // if (dist > CLICK_THRESHOLD) { return; }  — NOTE: returns WITHOUT resetting _mouseDownPoint.
            if dist > CLICK_THRESHOLD {
                return
            }
            // const result = this._model.coordinateSystem.getSlidedAxisExpandWindow([e.offsetX, e.offsetY]);
            if let coordSys = view._coordinateSystem() {
                let result = coordSys.getSlidedAxisExpandWindow([e.offsetX, e.offsetY])
                // result.behavior !== 'none' && this._dispatchExpand({ axisExpandWindow: ... });
                if result.behavior != "none" {
                    view._dispatchExpand(["axisExpandWindow": result.axisExpandWindow])
                }
            }
        }
        view._mouseDownPoint = nil
    },
    // mousemove(e): slide/jump the expand window (throttled; jump debounced). No-op while brushing
    //   (a mousedown is in progress).
    "mousemove": { view, e in
        // Should do nothing when brushing.
        if view._mouseDownPoint != nil || !checkTrigger(view, "mousemove") {
            return
        }
        guard let coordSys = view._coordinateSystem() else { return }
        let result = coordSys.getSlidedAxisExpandWindow([e.offsetX, e.offsetY])
        let behavior = result.behavior
        // behavior === 'jump' && (this._throttledDispatchExpand ...).debounceNextCall(get('axisExpandDebounce'));
        if behavior == "jump" {
            view._throttledDispatch?.debounceNextCall(view._axisExpandDebounce())
        }
        // this._throttledDispatchExpand(behavior === 'none' ? null : { axisExpandWindow, animation });
        if behavior == "none" {
            // Cancel the last trigger, in case that mouse slide out of the area quickly.
            view._throttledDispatchExpand(nil)
        }
        else {
            var opt: [String: Any] = ["axisExpandWindow": result.axisExpandWindow]
            // Jumping uses animation, and sliding suppresses animation ({ duration: 0 }); jump → null (absent).
            if behavior != "jump" {
                opt["animation"] = ["duration": 0.0]
            }
            view._throttledDispatchExpand(opt)
        }
    }
]

// upstream:
//   function checkTrigger(view: ParallelView, triggerOn): boolean {
//       const model = view._model;
//       return model.get('axisExpandable') && model.get('axisExpandTriggerOn') === triggerOn;
//   }
//   Gates the pointer handlers: interaction fires only when `axisExpandable` is truthy AND the configured
//   `axisExpandTriggerOn` ('click' | 'mousemove') matches the handler's trigger.
private func checkTrigger(_ view: ParallelComponentView, _ triggerOn: String) -> Bool {
    guard let model = view._model as? ParallelModel else { return false }
    return number.jsTruthy(model.get("axisExpandable"))
        && (model.get("axisExpandTriggerOn") as? String) == triggerOn
}

// export default ParallelView;  -> `public final class ParallelComponentView` above.

// PARALLEL-VIEW interaction helpers (narrow the `Any?` _model to the concrete coord/model surface).
extension ParallelComponentView {
    // `this._model.coordinateSystem` — the `Parallel` coord system (getSlidedAxisExpandWindow).
    func _coordinateSystem() -> Parallel? {
        return (self._model as? ParallelModel)?.coordinateSystem as? Parallel
    }
    // `model.get('axisExpandDebounce')` — read with number.optionNumber (Int-vs-Double option trap; default `50`).
    func _axisExpandDebounce() -> Double {
        return number.optionNumber((self._model as? ParallelModel)?.get("axisExpandDebounce")) ?? 0
    }
}


// ================================================================================================
// Ported from echarts/src/component/axis/ParallelAxisView.ts — keep in sync with upstream
//
// This is the per-axis backdrop drawer: one `ParallelAxisView` per `parallelAxis` component. It draws a
// single parallel axis (axis line + ticks + labels) via `AxisBuilder`, placed with the
// per-axis `position` / `rotation` supplied by the Parallel coord layout (`coordSys.getAxisLayout(dim)`).
// The N-axis backdrop is the composition of the N registered `parallelAxis` component views.
//
// TODO: brushing an axis (areaSelect) is not wired: no `BrushController` is made here, no covers show the
//   `activeIntervals`, and the `axisAreaSelect` action is never dispatched by a drag.
//
// upstream imports (mapped to this port; `→` marks the Swift symbol used):
//   import * as zrUtil from 'zrender/src/core/util';                    → `util.*` (ZRenderKit).
//   import AxisBuilder from './AxisBuilder';                            → `AxisBuilder` (component/axis).
//   import BrushController, { ... } from '../helper/BrushController';
//     → component/helper/BrushController.swift, not used here yet (see the TODO above).
//   import * as brushHelper from '../helper/brushHelper';
//     → component/helper/brushHelper.swift, not used here yet (see the TODO above).
//   import * as graphic from '../../util/graphic';
//     → `graphic.Group` is the ZRenderKit `Group`; `graphic.groupTransition` is the
//       top-level free func in `util/graphic.swift` (called bare, see `render`).
//   import ComponentView from '../../view/Component';                   → `ComponentView`.
//   import ExtensionAPI from '../../core/ExtensionAPI';                 → `ExtensionAPI`.
//   import GlobalModel from '../../model/Global';                       → `GlobalModel`.
//   import ParallelAxisModel, { ParallelAreaSelectStyleProps }
//       from '../../coord/parallel/AxisModel';
//     → `ParallelAxisModel` (coord/parallel/ParallelAxisModel.swift, NOT the generic `AxisModel.swift`).
//   import { Payload } from '../../util/types';                         → `Payload`.
//   import ParallelModel from '../../coord/parallel/ParallelModel';     → `ParallelModel`.
//   import { ParallelAxisLayoutInfo } from '../../coord/parallel/Parallel';
//     → `ParallelAxisLayoutInfo`.
// ================================================================================================

// upstream: class ParallelAxisView extends ComponentView
// CONVENTIONS §2/§4: reference type extending the reference `ComponentView` → `final class`.
public final class ParallelAxisView: ComponentView {

    // static type = 'parallelAxis';
    public static let type = "parallelAxis"
    // readonly type = ParallelAxisView.type;
    public let type = "parallelAxis"

    // private _brushController: BrushController;
    // TODO: `BrushController` is not wired (see the file-2 header).
    private var _brushController: Any?

    // private _axisGroup: graphic.Group;
    private var _axisGroup: Group!

    // axisModel: ParallelAxisModel;
    var axisModel: Any?   // upstream: ParallelAxisModel

    // api: ExtensionAPI;
    var api: ExtensionAPI?

    // upstream:
    //   init(ecModel, api) {
    //       super.init.apply(this, arguments);
    //       (this._brushController = new BrushController(api.getZr()))
    //           .on('brush', zrUtil.bind(this._onBrush, this));
    //   }
    public override func `init`(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        super.`init`(ecModel, api)
        // TODO: this._brushController = new BrushController(api.getZr()).on('brush', ...);
    }

    // upstream: render(axisModel: ParallelAxisModel, ecModel, api, payload)
    //   The concrete `ParallelAxisModel` is recovered by downcast (pattern shared with CartesianAxisView).
    public override func render(
        _ axisModel: ComponentModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        // upstream: if (fromAxisAreaSelect(axisModel, ecModel, payload)) { return; }
        if fromAxisAreaSelect(axisModel, ecModel, payload) {
            return
        }

        // upstream: this.axisModel = axisModel; this.api = api;
        self.axisModel = axisModel
        self.api = api

        // upstream: this.group.removeAll();
        self.group.removeAll()

        // upstream: const oldAxisGroup = this._axisGroup; this._axisGroup = new graphic.Group();
        let oldAxisGroup = self._axisGroup
        self._axisGroup = Group()
        // upstream: this.group.add(this._axisGroup);
        _ = self.group.add(self._axisGroup)

        // upstream: if (!axisModel.get('show')) { return; }
        if !number.jsTruthy(axisModel.get("show")) {
            return
        }

        // upstream: const coordSysModel = getCoordSysModel(axisModel, ecModel);
        //   Typed `Any` here and narrowed via the file-private shims below.
        let coordSysModel = getCoordSysModel(axisModel, ecModel)
        // upstream: const coordSys = coordSysModel.coordinateSystem;
        //   Read via the shim below.
        //   Unchecked upstream, which throws when the axis's parallel component is not there (a
        //   `parallelIndex` past the parallels): no axis is drawn instead.
        guard let coordSys = coordSysModelCoordinateSystem(coordSysModel) else {
            return
        }

        // upstream: const areaSelectStyle = axisModel.getAreaSelectStyle();
        //   `ParallelAxisModel.getAreaSelectStyle()` returns the makeStyleMapper bag
        //   (`ParallelAreaSelectStyleProps` == fill/lineWidth/stroke/width/opacity) as `[String: Any]`.
        let areaSelectStyle = parallelAxisModelGetAreaSelectStyle(axisModel)
        // upstream: const areaWidth = areaSelectStyle.width;
        //   Read with `number.optionNumber` (NOT a bare `as? Double`) — the Int-vs-Double option-read trap
        //   (CONVENTIONS trap #1): the makeStyleMapper default `width: 20` is a bare Int literal.
        let areaWidth = number.optionNumber(areaSelectStyle["width"])

        // upstream: const dim = axisModel.axis.dim;
        //   `ParallelAxisModel.axis` is a `ParallelAxis` (typed `Any` on AxisBaseModel); `dim`
        //   is the `DimensionName` (String). Read via the conventional accessor.
        let dim = parallelAxisModelAxisDim(axisModel)

        // upstream: const axisLayout = coordSys.getAxisLayout(dim);
        let axisLayout = parallelGetAxisLayout(coordSys, dim)

        // upstream: const builderOpt = zrUtil.extend({strokeContainThreshold: areaWidth}, axisLayout);
        //   `extend(target, source)` copies `axisLayout`'s fields onto `{strokeContainThreshold}`. Mapped
        //   onto the typed `AxisBuilderCfg`: `ParallelAxisLayoutInfo` supplies position/rotation/
        //   tickDirection/labelDirection/axisLabelShow/axisNameAvailableWidth/nameTruncateMaxWidth; the
        //   `transform` field is NOT part of `AxisBuilderCfg` upstream and is dropped (same as
        //   CartesianAxisView dropping `CartesianAxisLayout.z2`).
        var builderOpt = AxisBuilderCfg(
            position: axisLayout.position,
            rotation: axisLayout.rotation,
            tickDirection: axisLayout.tickDirection,
            labelDirection: axisLayout.labelDirection,
            axisLabelShow: axisLayout.axisLabelShow,
            axisNameAvailableWidth: axisLayout.axisNameAvailableWidth,
            strokeContainThreshold: areaWidth,
            nameTruncateMaxWidth: axisLayout.nameTruncateMaxWidth
        )

        // upstream: const axisBuilder = new AxisBuilder(axisModel, api, builderOpt);
        //   `ParallelAxisModel` satisfies `AxisBuilder`'s `AxisBaseModel` parameter (it
        //   mixes in `AxisModelCommonMixin` upstream).
        let axisBuilder = AxisBuilder(parallelAxisModelAsAxisBaseModel(axisModel), api, builderOpt)

        // upstream: axisBuilder.build();
        _ = axisBuilder.build()

        // upstream: this._axisGroup.add(axisBuilder.group);
        _ = self._axisGroup.add(axisBuilder.group)

        // upstream: this._refreshBrushController(builderOpt, areaSelectStyle, axisModel,
        //     coordSysModel, areaWidth, api);
        self._refreshBrushController(&builderOpt, areaSelectStyle, axisModel, coordSysModel, areaWidth, api)

        // upstream: graphic.groupTransition(oldAxisGroup, this._axisGroup, axisModel);
        //   `groupTransition` is a top-level free func in `util/graphic.swift` (the `graphic.`
        //   qualifier is dropped). It matches old/new elements by `anid` and animates
        //   each freshly-built element from its old pose to its new one.
        groupTransition(oldAxisGroup, self._axisGroup, axisModel)
    }

    // upstream:
    //   _refreshBrushController(builderOpt, areaSelectStyle, axisModel, coordSysModel, areaWidth, api) {
    //       const extent = axisModel.axis.getExtent();
    //       const extentLen = extent[1] - extent[0];
    //       const extra = Math.min(30, Math.abs(extentLen) * 0.1);
    //       const rect = graphic.BoundingRect.create({
    //           x: extent[0], y: -areaWidth / 2, width: extentLen, height: areaWidth });
    //       rect.x -= extra; rect.width += 2 * extra;
    //       this._brushController
    //           .mount({ enableGlobalPan: true, rotation: builderOpt.rotation,
    //                    x: builderOpt.position[0], y: builderOpt.position[1] })
    //           .setPanels([{ panelId: 'pl',
    //               clipPath: brushHelper.makeRectPanelClipPath(rect),
    //               isTargetByCursor: brushHelper.makeRectIsTargetByCursor(rect, api, coordSysModel),
    //               getLinearBrushOtherExtent: brushHelper.makeLinearBrushOtherExtent(rect, 0) }])
    //           .enableBrush({ brushType: 'lineX', brushStyle: areaSelectStyle, removeOnClick: true })
    //           .updateCovers(getCoverInfoList(axisModel));
    //   }
    func _refreshBrushController(
        _ builderOpt: inout AxisBuilderCfg,
        _ areaSelectStyle: [String: Any],
        _ axisModel: ComponentModel,
        _ coordSysModel: Any,
        _ areaWidth: Double?,
        _ api: ExtensionAPI
    ) {
        // TODO: brush controller mount/panels/covers (see the file-2 header).
        _ = (builderOpt, areaSelectStyle, axisModel, coordSysModel, areaWidth, api)
    }

    // upstream:
    //   _onBrush(eventParam) {
    //       const coverInfoList = eventParam.areas;
    //       const axisModel = this.axisModel;
    //       const axis = axisModel.axis;
    //       const intervals = zrUtil.map(coverInfoList, coverInfo => [
    //           axis.coordToData(coverInfo.range[0], true), axis.coordToData(coverInfo.range[1], true)]);
    //       if (!axisModel.option.realtime === eventParam.isEnd || eventParam.removeOnClick) {
    //           this.api.dispatchAction({ type: 'axisAreaSelect',
    //               parallelAxisId: axisModel.id, intervals: intervals });
    //       }
    //   }
    func _onBrush(_ eventParam: Any) {
        // TODO: brush→axisAreaSelect action dispatch (see the file-2 header).
        _ = eventParam
    }

    // upstream: dispose() { this._brushController.dispose(); }
    public override func dispose(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        // TODO: this._brushController.dispose() (see the file-2 header).
        _ = (ecModel, api)
    }
}

// upstream:
//   function fromAxisAreaSelect(axisModel, ecModel, payload): boolean {
//       return payload
//           && payload.type === 'axisAreaSelect'
//           && ecModel.findComponents({mainType: 'parallelAxis', query: payload})[0] === axisModel;
//   }
//   Guards `render` against re-running for the axis that originated an `axisAreaSelect` action (the
//   brush realtime path).
private func fromAxisAreaSelect(
    _ axisModel: ComponentModel, _ ecModel: GlobalModel, _ payload: Payload
) -> Bool {
    // `payload &&` — `Payload` is a non-optional struct here; upstream guards a possibly-null payload.
    //   The meaningful gate is the type check.
    if payload.type != "axisAreaSelect" {
        return false
    }
    // upstream: ecModel.findComponents({mainType: 'parallelAxis', query: payload})[0] === axisModel
    //   Upstream passes the whole `payload` as `query`; its component-query fields live in `payload.other`
    //   (cf. TreemapView.getModelStatesFor / findComponents usage).
    let found = ecModel.findComponents(
        QueryConditionKindA(mainType: "parallelAxis", query: payload.other)
    )
    guard let first = found.first else { return false }
    return (first as AnyObject) === (axisModel as AnyObject)
}

// upstream:
//   function getCoverInfoList(axisModel): BrushCoverConfig[] {
//       const axis = axisModel.axis;
//       return zrUtil.map(axisModel.activeIntervals, interval => ({
//           brushType: 'lineX', panelId: 'pl',
//           range: [axis.dataToCoord(interval[0], true), axis.dataToCoord(interval[1], true)] }));
//   }
// TODO: not translated, it feeds the unwired `BrushController.updateCovers` (see the file-2 header).

// upstream:
//   function getCoordSysModel(axisModel, ecModel): ParallelModel {
//       return ecModel.getComponent('parallel', axisModel.get('parallelIndex')) as ParallelModel;
//   }
//   Returned as `Any` here and narrowed via the file-private shims below.
private func getCoordSysModel(_ axisModel: ComponentModel, _ ecModel: GlobalModel) -> Any {
    // upstream: axisModel.get('parallelIndex') — read with `number.optionNumber` (Int-vs-Double option trap #1).
    let parallelIndex = number.optionNumber(axisModel.get("parallelIndex"))
    return ecModel.getComponent("parallel", parallelIndex) as Any
}

// export default ParallelAxisView;  -> `public final class ParallelAxisView` above.


// ================================================================================================
// FILE-PRIVATE SHIMS
// They narrow the loosely typed values above to the concrete coord/parallel types.
// ================================================================================================

// `coordSysModel.coordinateSystem` — the `Parallel` coord system.
private func coordSysModelCoordinateSystem(_ coordSysModel: Any) -> Parallel? {
    return (coordSysModel as? ParallelModel)?.coordinateSystem as? Parallel
}

// `coordSys.getAxisLayout(dim)` — the Parallel coord layout for one dim.
private func parallelGetAxisLayout(_ coordSys: Any, _ dim: String) -> ParallelAxisLayoutInfo {
    return (coordSys as! Parallel).getAxisLayout(dim)
}

// `ParallelAxisModel.getAreaSelectStyle()` — the makeStyleMapper bag.
private func parallelAxisModelGetAreaSelectStyle(_ axisModel: ComponentModel) -> [String: Any] {
    if let pam = axisModel as? ParallelAxisModel {
        return pam.getAreaSelectStyle()
    }
    // Fallback (defensive): the install.ts default areaSelectStyle bag.
    return ["width": 20, "lineWidth": 1, "opacity": 0.3]
}

// `ParallelAxisModel.axis.dim` — the axis `DimensionName`.
private func parallelAxisModelAxisDim(_ axisModel: ComponentModel) -> String {
    if let pam = axisModel as? ParallelAxisModel, let pAxis = pam.axis as? ParallelAxis {
        return pAxis.dim
    }
    return ""
}

// view `ParallelAxisModel` as the `AxisBaseModel` that `AxisBuilder.init` requires
//   (ParallelAxisModel mixes in `AxisModelCommonMixin` upstream, so it IS an AxisBaseModel). Resolved via
//   a force-cast here; upstream passes `axisModel` directly.
private func parallelAxisModelAsAxisBaseModel(_ axisModel: ComponentModel) -> AxisBaseModel {
    // ParallelAxisModel IS an AxisBaseModel (it mixes AxisModelCommonMixin upstream).
    return axisModel as! AxisBaseModel
}

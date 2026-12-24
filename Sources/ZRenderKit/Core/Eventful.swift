// Ported from zrender/src/core/Eventful.ts — keep in sync with upstream

import Foundation

// upstream: import { Dictionary, WithThisType } from './types';
//
// Generic-typing notes (CONVENTIONS §2, §8):
//  - Upstream `Eventful<EvtDef>` is generic purely for TS compile-time event-name /
//    event-param type checking. Swift has no faithful analogue, so the `EvtDef` type
//    parameter is dropped: event names become `String` and event params `[Any?]`.
//    // note: EvtDef compile-time event typing not modeled.
//  - Upstream callbacks are `(...args) => boolean | void`; the bound `this`
//    (introduced by `WithThisType` at the `on` overloads) is modeled here as an
//    explicit leading `thisCtx` parameter so `triggerWithContext`'s receiver binding
//    stays faithful. `boolean | void` → `Bool?` (return `true` to cancel bubble).

// Return true to cancel bubble
public typealias EventCallbackSingleParam = (_ thisCtx: AnyObject?, _ params: Any?) -> Bool?

public typealias EventCallback = (_ thisCtx: AnyObject?, _ args: [Any?]) -> Bool?

public typealias EventQuery = Any

/// Stable identity for a registered Swift closure. JavaScript can compare function objects when
/// `off(event, handler)` runs; Swift closures have no identity/equality operation, so callers that
/// need precise unsubscription keep this token instead.
public struct EventHandlerToken: Hashable {
    fileprivate let id: UUID
    fileprivate init() { self.id = UUID() }
}

// type CbThis<Ctx, Impl> = unknown extends Ctx ? Impl : Ctx;
// (compile-time `this`-type selection; collapses to `AnyObject?` here.)

// type EventHandler<Ctx, Impl, EvtParams> = { h, ctx, query, callAtLast }
private struct EventHandler {
    var h: EventCallback
    // Only an EXPLICITLY passed context is stored (and retained). The default receiver
    // (upstream `ctx: context || this`) is resolved at dispatch time, see `Eventful._owner`.
    var ctx: AnyObject?
    var query: EventQuery?
    var token: EventHandlerToken

    var callAtLast: Bool
}

// type DefaultEventDefinition = Dictionary<EventCallback<any[]>>;

// export interface EventProcessor<EvtDef = DefaultEventDefinition>
//
// Modeled as a struct of optional closures (CONVENTIONS §2): an interface whose three
// methods are all optional (`?`) maps cleanly onto optional stored closures, preserving
// the upstream "is this method defined?" presence checks. The upstream `EvtDef` generic
// is dropped; `eventType` is `String`.
public struct EventProcessor {
    public var normalizeQuery: ((_ query: EventQuery) -> EventQuery)?
    public var filter: ((_ eventType: String, _ query: EventQuery) -> Bool)?
    public var afterTrigger: ((_ eventType: String) -> Void)?

    public init(
        normalizeQuery: ((_ query: EventQuery) -> EventQuery)? = nil,
        filter: ((_ eventType: String, _ query: EventQuery) -> Bool)? = nil,
        afterTrigger: ((_ eventType: String) -> Void)? = nil
    ) {
        self.normalizeQuery = normalizeQuery
        self.filter = filter
        self.afterTrigger = afterTrigger
    }
}

/**
 * Event dispatcher.
 *
 * Event can be defined in EvtDef to enable type check. For example:
 * ```ts
 * interface FooEvents {
 *     // key: event name, value: the first event param in `trigger` and `callback`.
 *     myevent: {
 *        aa: string;
 *        bb: number;
 *     };
 * }
 * class Foo extends Eventful<FooEvents> {
 *     fn() {
 *         // Type check of event name and the first event param is enabled here.
 *         this.trigger('myevent', {aa: 'xx', bb: 3});
 *     }
 * }
 * let foo = new Foo();
 * // Type check of event name and the first event param is enabled here.
 * foo.on('myevent', (eventParam) => { ... });
 * ```
 *
 * @param eventProcessor The object eventProcessor is the scope when
 *        `eventProcessor.xxx` called.
 * @param eventProcessor.normalizeQuery
 *        param: {string|Object} Raw query.
 *        return: {string|Object} Normalized query.
 * @param eventProcessor.filter Event will be dispatched only
 *        if it returns `true`.
 *        param: {string} eventType
 *        param: {string|Object} query
 *        return: {boolean}
 * @param eventProcessor.afterTrigger Called after all handlers called.
 *        param: {string} eventType
 */
// NOTE (CONVENTIONS §2): upstream `Eventful` is applied to `Element` as a MIXIN
// (`applyMixin`), not as a superclass, so it is faithfully a standalone `final class`
// here. Element composes it via forwarding (see `mixin(Element, Eventful)` in Element.swift).
public final class Eventful {

    private var _$handlers: [String: [EventHandler]]?

    internal var _$eventProcessor: EventProcessor?    // upstream: protected

    // note (ownership, PORTING §17): upstream stores `ctx: context || this` on every handler and
    //   leaves the resulting `this -> _$handlers -> ctx -> this` cycle to the GC. Under ARC that cycle would
    //   keep every element with a listener alive forever, so the default receiver is held weakly here and
    //   resolved when a handler is called. `_owner` is the object that mixes Eventful in (Element,
    //   Handler, ...); it is nil for a standalone Eventful, whose `this` is the Eventful itself.
    public weak var _owner: AnyObject?

    public init(_ eventProcessors: EventProcessor? = nil) {
        if let eventProcessors = eventProcessors {
            self._$eventProcessor = eventProcessors
        }
    }

    // Upstream declares three `on` overloads (handler-only / query+handler / the
    // implementation that runtime-dispatches on `typeof query === 'function'`). Swift's
    // static overloading expresses the two public shapes directly, so the runtime
    // `typeof` dispatch is unnecessary and is folded away.

    @discardableResult
    public func on(
        _ event: String,
        _ handler: @escaping EventCallback,
        _ context: AnyObject? = nil,
        callAtLast: Bool = false
    ) -> Eventful {
        _ = self.onWithToken(event, nil, handler, context, callAtLast: callAtLast)
        return self
    }

    /**
     * Bind a handler.
     *
     * @param event The event name.
     * @param Condition used on event filter.
     * @param handler The event handler.
     * @param context
     */
    // `callAtLast` — upstream reads the flag OFF THE FUNCTION OBJECT (`(handler as any).zrEventfulCallAtLast`,
    //   set by echarts `_initEvents` on its generic MOUSE_EVENT_NAMES handler so the public chart-event bus
    //   fires AFTER the inner component handlers — tooltip/brush/… — which may `setOption`/`dispatchAction`).
    //   Swift closures cannot carry properties, so the flag is an explicit (defaulted) parameter instead.
    //   The insertion rule below is upstream's, unchanged.
    @discardableResult
    public func on(
        _ event: String,
        _ query: EventQuery?,
        _ handler: @escaping EventCallback,
        _ context: AnyObject? = nil,
        callAtLast: Bool = false
    ) -> Eventful {
        _ = self.onWithToken(event, query, handler, context, callAtLast: callAtLast)
        return self
    }

    /// Token-returning registration used where a listener must be replaced repeatedly (for example,
    /// realtime-sort's per-render callback). The ordinary `on` API remains source compatible.
    @discardableResult
    public func onWithToken(
        _ event: String,
        _ handler: @escaping EventCallback,
        _ context: AnyObject? = nil,
        callAtLast: Bool = false
    ) -> EventHandlerToken {
        return self.onWithToken(event, nil, handler, context, callAtLast: callAtLast)
    }

    @discardableResult
    public func onWithToken(
        _ event: String,
        _ query: EventQuery?,
        _ handler: @escaping EventCallback,
        _ context: AnyObject? = nil,
        callAtLast: Bool = false
    ) -> EventHandlerToken {
        var query = query
        let context = context
        let token = EventHandlerToken()

        if self._$handlers == nil {
            self._$handlers = [:]
        }

        // const _h = this._$handlers;  (Swift dict is a value type; mutate `_$handlers` directly.)

        // upstream `if (typeof query === 'function')` argument shuffle handled by overloads above.

        // if (!handler || !event) — `handler` is non-optional here; replicate the `!event` guard.
        if event.isEmpty {
            return token
        }

        let eventProcessor = self._$eventProcessor
        if query != nil, let eventProcessor = eventProcessor, let normalizeQuery = eventProcessor.normalizeQuery {
            query = normalizeQuery(query!)
        }

        if self._$handlers![event] == nil {
            self._$handlers![event] = []
        }

        // note (language difference): upstream dedups via `_h[event][i].h === handler`,
        // but Swift closures have no comparable identity (EventCallback is a plain closure
        // typealias), so the dedup loop cannot be ported. Re-binding the same closure will
        // currently register it twice. Permanent until an explicit handler-token scheme exists.
        // for (let i = 0; i < _h[event].length; i++) {
        //     if (_h[event][i].h === handler) { return this; }
        // }

        let wrap = EventHandler(
            h: handler,
            // upstream: `ctx: (context || this) as Ctx` (the `|| this` part happens in `trigger`).
            ctx: context,
            query: query,
            token: token,
            // FIXME
            // Do not publish this feature util it is proved that it makes sense.
            // upstream: `callAtLast: (handler as any).zrEventfulCallAtLast` — the flag JS tacks onto the
            // function object; Swift closures cannot carry properties, so it arrives as a parameter.
            callAtLast: callAtLast
        )

        let lastIndex = self._$handlers![event]!.count - 1
        let lastWrap: EventHandler? = lastIndex >= 0 ? self._$handlers![event]![lastIndex] : nil
        if let lastWrap = lastWrap, lastWrap.callAtLast {
            self._$handlers![event]!.insert(wrap, at: lastIndex)
        }
        else {
            self._$handlers![event]!.append(wrap)
        }

        return token
    }

    /**
     * Whether any handler has bound.
     */
    public func isSilent(_ eventName: String) -> Bool {
        let _h = self._$handlers
        return _h == nil || _h![eventName] == nil || _h![eventName]!.isEmpty
    }

    /**
     * Unbind a event.
     *
     * @param eventType The event name.
     *        If no `event` input, "off" all listeners.
     * @param handler The event handler.
     *        If no `handler` input, "off" all listeners of the `event`.
     */
    @discardableResult
    public func off(_ eventType: String? = nil, _ handler: EventCallback? = nil) -> Eventful {
        // const _h = this._$handlers;  (mutate `_$handlers` directly — Swift value-type dict.)

        if self._$handlers == nil {
            return self
        }

        guard let eventType = eventType else {
            self._$handlers = [:]
            return self
        }

        if let handler = handler {
            _ = handler
            // POTENTIAL-BUG (closure identity): upstream rebuilds the list keeping every
            // `_h[eventType][i].h !== handler`, but Swift closures are not comparable
            // (EventCallback is a plain closure typealias), so a specific handler cannot be
            // filtered out. This is a correctness divergence: off(event, handler) silently
            // fails to unregister that one handler. Left as a no-op pending a handler-token
            // scheme; only the empty-list cleanup below is preserved.
            if let list = self._$handlers![eventType], list.isEmpty {
                self._$handlers![eventType] = nil
            }
        }
        else {
            self._$handlers![eventType] = nil
        }

        return self
    }

    /// Precisely remove one registration. This is the Swift replacement for JavaScript's
    /// `handlerA === handlerB` branch in `off`.
    @discardableResult
    public func off(_ eventType: String, token: EventHandlerToken) -> Eventful {
        guard var list = self._$handlers?[eventType] else { return self }
        list.removeAll { $0.token == token }
        if list.isEmpty {
            self._$handlers?[eventType] = nil
        }
        else {
            self._$handlers?[eventType] = list
        }
        return self
    }

    /**
     * Dispatch a event.
     *
     * @param {string} eventType The event name.
     */
    @discardableResult
    public func trigger(_ eventType: String, _ args: Any?...) -> Eventful {
        if self._$handlers == nil {
            return self
        }

        let _h = self._$handlers![eventType]
        let eventProcessor = self._$eventProcessor

        if let _h = _h {
            let argLen = args.count
            let defaultCtx: AnyObject? = self._owner ?? self

            let len = _h.count
            for i in 0..<len {
                let hItem = _h[i]
                if let eventProcessor = eventProcessor,
                   let filter = eventProcessor.filter,
                   hItem.query != nil,
                   !filter(eventType, hItem.query!)
                {
                    continue
                }

                let ctx = hItem.ctx ?? defaultCtx

                // Optimize advise from backbone
                switch argLen {
                case 0:
                    _ = hItem.h(ctx, [])
                case 1:
                    _ = hItem.h(ctx, [args[0]])
                case 2:
                    _ = hItem.h(ctx, [args[0], args[1]])
                default:
                    // have more than 2 given arguments
                    _ = hItem.h(ctx, args)
                }
            }
        }

        if let eventProcessor = eventProcessor, let afterTrigger = eventProcessor.afterTrigger {
            afterTrigger(eventType)
        }

        return self
    }

    /**
     * Dispatch a event with context, which is specified at the last parameter.
     *
     * @param {string} type The event name.
     */
    @discardableResult
    public func triggerWithContext(_ type: String, _ args: Any?...) -> Eventful {
        if self._$handlers == nil {
            return self
        }

        let _h = self._$handlers![type]
        let eventProcessor = self._$eventProcessor

        if let _h = _h {
            let argLen = args.count
            // upstream: `const ctx = args[argLen - 1]` — JS reads args[-1] as undefined
            // when there are no args. Swift Array traps on a negative index, so guard it.
            let ctx = argLen > 0 ? (args[argLen - 1] as? AnyObject) : nil

            let len = _h.count
            for i in 0..<len {
                let hItem = _h[i]
                if let eventProcessor = eventProcessor,
                   let filter = eventProcessor.filter,
                   hItem.query != nil,
                   !filter(type, hItem.query!)
                {
                    continue
                }

                // Optimize advise from backbone
                switch argLen {
                case 0:
                    _ = hItem.h(ctx, [])
                case 1:
                    _ = hItem.h(ctx, [args[0]])
                case 2:
                    _ = hItem.h(ctx, [args[0], args[1]])
                default:
                    // have more than 2 given arguments
                    _ = hItem.h(ctx, Array(args[1..<(argLen - 1)]))
                }
            }
        }

        if let eventProcessor = eventProcessor, let afterTrigger = eventProcessor.afterTrigger {
            afterTrigger(type)
        }

        return self
    }

}

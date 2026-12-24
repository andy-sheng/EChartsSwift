// Ported (HOST-BINDING SUBSET) from echarts/src/core/echarts.ts `_initEvents` — keep in sync with upstream.
//
// The host binding of `ECharts`. `ECharts` (core/ECharts.swift) is the render driver, which owns
// `dispatchAction` but no `ZRender`, so it can be unit-tested headlessly. This file couples it to a LIVE
// ZRenderKit `ZRender` whose `Handler` hit-tests + dispatches over the echarts display list, and binds
// the highlight / select handlers of `bindMouseEvent` (echarts.ts:2326). The handlers of
// `MOUSE_EVENT_NAMES` are bound by `ECharts._initZrEvents`.
//
// It is NOT a UIView. It is platform-agnostic (EChartsKit depends only on ZRenderKit, never
// NativePainter), so the on-screen painter is INJECTED by the caller. For headless use (tests) a
// minimal no-op `HeadlessPainter` is supplied by default; a real host passes a `CALayerPainter`.

import Foundation
import ZRenderKit

// ============================================================================
// HeadlessPainter — a minimal no-op `PainterBase` for headless hosts (tests).
// EChartsKit cannot depend on NativePainter's `CALayerPainter`, so this satisfies the `ZRender`/
// `Handler` painter requirement (used only for boundary/size reads; it draws nothing). A real host
// passes its own `PainterBase` (e.g. `CALayerPainter`) to `EChartsView.init(painter:)`.
// ============================================================================
public final class HeadlessPainter: PainterBase {
    private var _width: Double
    private var _height: Double
    public init(width: Double, height: Double) {
        self._width = width
        self._height = height
    }
    public func refresh(_ displayList: [Displayable]) {}      // draws nothing (headless)
    public func resize(_ width: Double?, _ height: Double?, _ dpr: Double?) {
        if let w = width { self._width = w }
        if let h = height { self._height = h }
    }
    public func clear() {}
    public func getWidth() -> Double { return _width }
    public func getHeight() -> Double { return _height }
    public func dispose() {}
    // type / ssrOnly / getViewportRoot / configLayer use the PainterBase protocol defaults.
}

// ============================================================================
// EChartsView — the echarts ↔ live ZRender host binding.
// ============================================================================
public final class EChartsView {

    /// The render driver (owns the model → coord → view pipeline + `dispatchAction`).
    public let ec: ECharts

    /// The LIVE zrender instance whose `Handler` hit-tests + dispatches over the echarts display list.
    /// Exposed so a test can drive input directly (`view.zr.handler.mousemove(...)`) — see also
    /// `_injectPointerForTest`.
    public let zr: ZRender

    /// The view of the `tooltip` component, nil if the chart has none.
    public var tooltipView: TooltipView? {
        return ec._componentsViews.lazy.compactMap { $0 as? TooltipView }.first
    }

    /// Last live-pointer high/down dispatcher. `Handler.mouseout` normally carries the old target,
    /// but a canvas-boundary `globalout` intentionally has no target. Keep the dispatcher so that
    /// boundary exit can run the same blur/emphasis teardown as an element mouseout.
    private weak var _lastHighDownDispatcher: Element?

    /// The size that `init` or `resize` was asked for. Like the `_opts` of the upstream painter it stays valid
    /// for every later `resize()`, which otherwise takes the size of the host.
    private var _explicitWidth: Double?
    private var _explicitHeight: Double?

    /// Registry-backed entry point used by echarts.init(dom, theme, opts).
    public init(_ dom: ZRenderHost?, _ theme: Any? = nil,
                _ opts: EChartsInitOpts? = nil) throws {
        let opts = opts ?? EChartsInitOpts()
        let width = opts.width ?? dom?.width
        let height = opts.height ?? dom?.height
        guard let width, let height, width.isFinite, height.isFinite,
              width >= 0, height >= 0 else { throw EChartsInitError.invalidSize }
        self.ec = ECharts(width: width, height: height, theme: theme, locale: opts.locale)
        var zrOpts = ZRenderInitOpt()
        zrOpts.renderer = opts.renderer
        zrOpts.width = width
        zrOpts.height = height
        zrOpts.devicePixelRatio = opts.devicePixelRatio ?? dom?.devicePixelRatio
        zrOpts.useDirtyRect = opts.useDirtyRect
        zrOpts.useCoarsePointer = opts.useCoarsePointer
        zrOpts.pointerSize = opts.pointerSize
        zrOpts.ssr = opts.ssr
        self.zr = try ZRenderKit.`init`(dom, zrOpts)
        self._explicitWidth = opts.width
        self._explicitHeight = opts.height
        // Before the first `setOption`, because the views ask for `api.getZr()` while they render.
        zr.add(ec.getRoot())
        _initEvents()
    }

    public func getZr() -> ZRender { zr }
    public func getWidth() -> Double { ec.getWidth() }
    public func getHeight() -> Double { ec.getHeight() }
    public func getOption() -> ECUnitOption? { ec.getOption() }
    public func isDisposed() -> Bool { zr.isDisposed }

    /// Resize the chart to `opts`, or to the size of its host where neither `opts` nor an earlier call nor the
    /// options of `init` have named a size. Call it when the size of
    /// the host has changed. A call that changes nothing costs nothing, and a size that is not a positive
    /// number (a host that has no size yet) is ignored.
    public func resize(_ opts: ZRenderResizeOpt? = nil) {
        guard !isDisposed() else { return }
        let host = zr.dom as? ZRenderHost
        if let width = opts?.width, width.isFinite, width > 0 { _explicitWidth = width }
        if let height = opts?.height, height.isFinite, height > 0 { _explicitHeight = height }
        resize(
            width: _explicitWidth ?? host?.width,
            height: _explicitHeight ?? host?.height,
            devicePixelRatio: opts?.devicePixelRatio
        )
    }

    public func dispatchAction(_ payload: Payload, _ opt: DispatchActionOpt? = nil) {
        guard !isDisposed() else { return }
        ec.dispatchAction(payload, opt)
        syncAfterAction()
    }

    // ------------------------------------------------------------------------
    // init. Upstream `new ECharts(dom, theme, opts)` builds `this._zr = zrender.init(dom, {...})` then
    //   `this._initEvents()`. Here the `ZRender` is built via the ported `zrender.init(...)` helper with
    //   an INJECTED painter (headless by default), and `ec.getRoot()` is added to the zr so the zr
    //   `storage` hit-tests + paints the echarts elements.
    // ------------------------------------------------------------------------
    public init(width: Double, height: Double,
                painter: PainterBase? = nil,
                proxy: HandlerProxyInterface? = nil,
                useCoarsePointer: Bool? = nil) {
        self.ec = ECharts(width: width, height: height)
        let painter = painter ?? HeadlessPainter(width: width, height: height)
        var zrOpts = ZRenderInitOpt()
        zrOpts.useCoarsePointer = useCoarsePointer
        // Free `zrender.init(...)` helper (ZRender.swift). `proxy: nil` → Handler uses `EmptyProxy`,
        //   so synthetic input is driven directly through `zr.handler` (no native input bridge needed).
        self.zr = ZRenderKit.`init`(nil, zrOpts, painter: painter, proxy: proxy)
        // Before the first `setOption`, because the views ask for `api.getZr()` while they render.
        zr.add(ec.getRoot())
        _initEvents()
    }

    /// Convenience: bind an already-built `ECharts`. (The driver's size is fixed at its own
    /// init; `width`/`height` here only size the injected headless painter / zr surface.)
    public init(ec: ECharts, width: Double, height: Double,
                painter: PainterBase? = nil,
                proxy: HandlerProxyInterface? = nil,
                useCoarsePointer: Bool? = nil) {
        self.ec = ec
        let painter = painter ?? HeadlessPainter(width: width, height: height)
        var zrOpts = ZRenderInitOpt()
        zrOpts.useCoarsePointer = useCoarsePointer
        self.zr = ZRenderKit.`init`(nil, zrOpts, painter: painter, proxy: proxy)
        zr.add(ec.getRoot())
        _initEvents()
        if ec.getModel() != nil {
            // It has been rendered without a zr. Render again, so that the views can bind to the zr.
            ec.resize(width: ec.getWidth(), height: ec.getHeight())
            _afterSetOption()
        }
    }

    // ------------------------------------------------------------------------
    // setOption. Upstream forwards to `ECharts.setOption` (which re-runs `update()` and repaints `zr`).
    //   Here: forward to the driver, then `zr.refresh()`.
    // ------------------------------------------------------------------------
    public func setOption(_ option: [String: Any]) {
        ec.setOption(option)
        _afterSetOption()
    }

    /// `notMerge` — upstream `setOption(option, notMerge)`: REPLACE the option instead of merging into
    /// it. Examples that swap one chart for another over time (map-bar-morph flips a `map` series and a
    /// `bar` series every 2s) pass true; merging would keep the outgoing series' components alive.
    public func setOption(_ option: [String: Any], notMerge: Bool) {
        ec.setOption(option, notMerge: notMerge)
        _afterSetOption()
    }

    /// Repaint after something OTHER than `setOption` mutated the model — a `dispatchAction`
    /// (a brush selection, a highlight). Upstream the driver repaints itself through its update loop.
    public func syncAfterAction() {
        _afterSetOption()
    }

    // ------------------------------------------------------------------------
    // The work of `resize(_ opts:)`. Upstream `ECharts.resize(opts)` resizes `this._zr` and updates the chart;
    //   here the zr belongs to this view, so both halves are done here: the surface of the painter gets the new
    //   size and the chart is laid out again, without animation as upstream. `nil` keeps the current value.
    // ------------------------------------------------------------------------
    func resize(width: Double?, height: Double?, devicePixelRatio: Double? = nil) {
        if isDisposed() || ec.isDisposed() { return }
        let newWidth = width ?? ec.getWidth()
        let newHeight = height ?? ec.getHeight()
        guard newWidth.isFinite, newHeight.isFinite, newWidth > 0, newHeight > 0 else { return }

        let oldDpr = ec.getDevicePixelRatio()
        if newWidth != zr.getWidth() || newHeight != zr.getHeight() || devicePixelRatio != nil {
            var opts = ZRenderResizeOpt()
            opts.width = newWidth
            opts.height = newHeight
            opts.devicePixelRatio = devicePixelRatio
            zr.resize(opts)
            zr.refresh()
        }
        // The device pixel ratio is an input of `sampling` and of the decals.
        if newWidth != ec.getWidth() || newHeight != ec.getHeight() || ec.getDevicePixelRatio() != oldDpr {
            ec.resize(width: newWidth, height: newHeight)
            _afterSetOption()
        }
    }

    private func _afterSetOption() {
        zr.refresh()
        // lines flying-trail effect: per-zlevel motion-blur (upstream LinesView.render `zr.configLayer`).
        _setupLinesEffectLayers()
    }

    // ------------------------------------------------------------------------
    // _setupLinesEffectLayers — lines flying-trail motion blur. For each `lines` series with the effect on
    //   and a positive `trailLength`, configure the painter layer at the series' zlevel to keep a faded
    //   copy of the previous frame (`configLayer(zlevel, {motionBlur, lastFrameAlpha})`), so the moving
    //   dots leave a fading trail on their OWN layer (updateZ propagates series.zlevel to every element),
    //   while the axes/grid/other series on a lower zlevel stay crisp. Faithful to upstream LinesView.render;
    //   done here (not in LinesView) because the zr belongs to this view.
    // ------------------------------------------------------------------------
    private func _setupLinesEffectLayers() {
        guard let ecModel = ec.getModel() else { return }
        ecModel.eachSeriesByType("lines") { s, _ in
            let zlevel = number.optionNumber(s.get("zlevel")) ?? 0
            let show = number.jsTruthy(s.get(["effect", "show"]))
            let trailLength = number.optionNumber(s.get(["effect", "trailLength"])) ?? 0.2
            if show && trailLength > 0 {
                let alpha = Swift.max(Swift.min(trailLength / 10 + 0.9, 1), 0)
                zr.configLayer(zlevel, LayerConfig(motionBlur: true, lastFrameAlpha: alpha))
            }
            else {
                // Effect off → revert that zlevel to normal clear-each-frame (upstream sets motionBlur:false).
                zr.configLayer(zlevel, LayerConfig(motionBlur: false))
            }
        }
    }

    // ------------------------------------------------------------------------
    // _initEvents — upstream `bindMouseEvent` (echarts.ts:2326): mouseover/mouseout → emphasis, click → select;
    //   and the `zr.on` part of `ECharts.prototype._initEvents` (echarts.ts:1290), see `ec._initZrEvents`.
    // ------------------------------------------------------------------------
    private func _initEvents() {
        // mouseover: enter emphasis on the nearest highDown dispatcher (upstream: the ChartView's
        //   `enterEmphasisWhenMouseOver` bound via the emphasis low-level handler).
        // NOTE: ctx is `nil` (NOT `self`). `Handler`'s `Eventful` stores the ctx STRONGLY
        //   (EventHandler.ctx is non-weak), and zr→handler→eventful is strongly owned by this view — so
        //   passing `self` there would form a retain cycle (deinit/dispose would never run, leaking the
        //   whole chart graph). The closures already `[weak self]`; `Handler.on` defaults ctx to the handler.
        _ = zr.on("mouseover", { [weak self] _, args in
            guard let self = self, let e = args.first as? ElementEvent else { return nil }
            // upstream binds `findEventDispatcher(el, isHighDownDispatcher)` WITHOUT returnFirstMatch →
            //   the OUTERMOST matching ancestor is emphasized (matters for nested dispatchers).
            // upstream `handleGlobalMouseOverForHighDown(dispatcher, e, ecIns._api)` (echarts.ts:2331) —
            //   the focus/blur fan-out (blurSeries per `ecData.focus`) + enterEmphasisWhenMouseOver.
            if let dispatcher = self.findDispatcher(e.target, returnFirstMatch: false) {
                self._lastHighDownDispatcher = dispatcher
                states.handleGlobalMouseOverForHighDown(dispatcher, e, self.ec.api)
                self.ec.markStatusToUpdate()
            }
            // Also for the states that a component has set in a handler of its own, e.g. on a toolbox icon.
            self.ec.applyChangedStatesWithoutFrames()
            return nil
        }, nil)

        // mouseout: leave emphasis on the nearest highDown dispatcher.
        _ = zr.on("mouseout", { [weak self] _, args in
            guard let self = self, let e = args.first as? ElementEvent else { return nil }
            // upstream `handleGlobalMouseOutForHighDown(dispatcher, e, ecIns._api)` (echarts.ts:2338) —
            //   `allLeaveBlur` + leaveEmphasisWhenMouseOut.
            if let dispatcher = self.findDispatcher(e.target, returnFirstMatch: false) {
                states.handleGlobalMouseOutForHighDown(dispatcher, e, self.ec.api)
                self.ec.markStatusToUpdate()
                if self._lastHighDownDispatcher === dispatcher {
                    self._lastHighDownDispatcher = nil
                }
            }
            self.ec.applyChangedStatesWithoutFrames()
            return nil
        }, nil)

        // A pointer leaving the entire native canvas can be reported as `globalout` without an
        // element target (`zrEventControl == only_globalout`). Retire the last dispatcher through
        // the same path as an ordinary element mouseout so blur/emphasis cannot remain stranded.
        _ = zr.on("globalout", { [weak self] _, args in
            guard let self = self, let e = args.first as? ElementEvent else { return nil }
            if let dispatcher = self._lastHighDownDispatcher {
                states.handleGlobalMouseOutForHighDown(dispatcher, e, self.ec.api)
                self.ec.markStatusToUpdate()
            }
            self.ec.applyChangedStatesWithoutFrames()
            self._lastHighDownDispatcher = nil
            return nil
        }, nil)

        // click: select or unselect the clicked item (see `_handleClick`).
        _ = zr.on("click", { [weak self] _, args in
            guard let self = self, let e = args.first as? ElementEvent else { return nil }
            self._handleClick(e)
            return nil
        }, nil)   // ctx nil (NOT self) — see the mouseover note: avoids the zr↔handler↔eventful↔self cycle.


        // The generic `MOUSE_EVENT_NAMES` fan-out onto the PUBLIC ECharts event bus (`chart.on('click', …)`):
        //   upstream `ECharts._initEvents` binds it on its own zr; this driver is zr-less, so the binding is
        //   `ec._initZrEvents(zr)` and the host passes its live zr (see the SPLIT note in ECharts.swift).
        //   Bound LAST on purpose — it registers with `callAtLast: true` (upstream's
        //   `handler.zrEventfulCallAtLast`), so the user's handler runs AFTER the inner component handlers
        //   above (tooltip/brush/axisPointer), which is what lets a user handler safely `setOption` /
        //   `dispatchAction` from inside the callback.
        ec._initZrEvents(zr)

        // `globalout` state reset is bound above. The public event is also emitted through
        // `ec._initZrEvents(zr)`.
    }

    // ------------------------------------------------------------------------
    // The public chart event bus, forwarded to the driver: `view.on("click") { params in … }`.
    //   (Upstream there is ONE object — `myChart` — that is both the renderer and the Eventful. Here the
    //   driver owns the bus and the host view owns the zr, so the host forwards.)
    // ------------------------------------------------------------------------
    @discardableResult
    public func on(_ eventName: String, _ handler: @escaping (ECEventParams) -> Void) -> EChartsView {
        ec.on(eventName, handler)
        return self
    }

    /// `on` with an upstream event QUERY ('series', `["seriesIndex": 1]`, …) — see `ECEventProcessor`.
    @discardableResult
    public func on(_ eventName: String, _ query: EventQuery?, _ handler: @escaping (ECEventParams) -> Void) -> EChartsView {
        ec.on(eventName, query, handler)
        return self
    }

    @discardableResult
    public func off(_ eventName: String? = nil) -> EChartsView {
        ec.off(eventName)
        return self
    }

    // ------------------------------------------------------------------------
    // findDispatcher — upstream `findEventDispatcher(el, det, returnFirstMatch)` (util/event.ts:22):
    //   walk `el` up via `__hostTarget ?? parent`, collecting elements that `isHighDownDispatcher`.
    //   `returnFirstMatch=true` → the innermost (first) match (upstream click, echarts.ts:2343);
    //   `returnFirstMatch=false` → keep walking, return the OUTERMOST (last) match (upstream
    //   mouseover/mouseout, echarts.ts:2329/2336 — no returnFirstMatch).
    // ------------------------------------------------------------------------
    private func findDispatcher(_ target: Element?, returnFirstMatch: Bool) -> Element? {
        var found: Element? = nil
        var cur: Element? = target
        while let el = cur {
            if states.isHighDownDispatcher(el) {
                found = el
                if returnFirstMatch { break }
            }
            // upstream: `target = target.__hostTarget || target.parent`.
            cur = el.__hostTarget ?? (el.parent as? Element)
        }
        return found
    }

    // ------------------------------------------------------------------------
    // _handleClick — the 'click' part of upstream `bindMouseEvent` (echarts.ts).
    // ------------------------------------------------------------------------
    private func _handleClick(_ e: ElementEvent) {
        let dispatcher = findEventDispatcher(e.target, { target in
            innerStore.getECData(target).dataIndex != nil
        }, true)
        // An element without a series index belongs to a component, a marker for example. Upstream selects the
        //   datum with this index in every series then.
        guard let dispatcher = dispatcher, let seriesIndex = innerStore.getECData(dispatcher).seriesIndex else { return }
        let ecData = innerStore.getECData(dispatcher)
        var payload = Payload(type: states.getHighDownInner(dispatcher).selected ? "unselect" : "select")
        payload.other["dataType"] = ecData.dataType
        payload.other["dataIndexInside"] = ecData.dataIndex
        payload.other["seriesIndex"] = seriesIndex
        payload.other["isFromClick"] = true
        ec.dispatchAction(payload)
    }

    // ------------------------------------------------------------------------
    // _injectPointerForTest — headless input hook. Forwards a synthetic `ZRRawEvent` through the live
    //   `zr.handler` so a test can drive the emphasis binding without a native input bridge. `type` is a
    //   raw pointer name ('mousemove' / 'mouseout' / 'click'); `mousemove` at a point over a highDown
    //   dispatcher fires the element `mouseover` → `enterEmphasisWhenMouseOver` end-to-end.
    // ------------------------------------------------------------------------
    public func _injectPointerForTest(type: String, zrX: Double, zrY: Double) {
        let raw = ZRRawEvent()
        raw.type = type
        raw.zrX = zrX
        raw.zrY = zrY
        raw.which = 1
        switch type {
        case "mousemove": zr.handler.mousemove(raw)
        case "mouseout":  zr.handler.mouseout(raw)
        case "click":     zr.handler.click(raw)
        case "mousedown": zr.handler.mousedown(raw)
        case "mouseup":   zr.handler.mouseup(raw)
        case "mousewheel", "wheel": zr.handler.mousewheel(raw)
        default:          zr.handler.mousemove(raw)
        }
    }

    /// Resolve the current legend item by its rendered text and click it through the real ZRender
    /// Handler. LegendView rebuilds its item groups after every selection change, so this method
    /// deliberately resolves the item and hit point again on every call. `movePointer: false`
    /// reproduces a second click at the same screen position without an intervening mouse-move.
    ///
    /// This is a headless interaction/visual-test seam; it does not bypass hit testing or dispatch a
    /// `legendToggleSelect` action directly.
    @discardableResult
    public func _injectLegendClickForTest(name: String, movePointer: Bool = true) -> [Double]? {
        _ = zr.storage.getDisplayList(true)
        for legendView in ec._componentsViews.compactMap({ $0 as? LegendView }) {
            guard let item = legendView.getContentGroup().children().compactMap({ $0 as? Group })
                .first(where: { group in
                    var matched = false
                    group.traverse { element in
                        if let text = element as? ZRText, text.textStyle?.text == name {
                            matched = true
                        }
                    }
                    return matched
                }), let hitTarget = item.children().last,
                let rect = hitTarget.getBoundingRect() else { continue }
            let point = hitTarget.transformCoordToGlobal(
                rect.x + rect.width / 2,
                rect.y + rect.height / 2
            )
            var belongsToItem = false
            var current = zr.handler.findHover(point[0], point[1]).target
            while let element = current {
                if element === item {
                    belongsToItem = true
                    break
                }
                current = element.__hostTarget ?? (element.parent as? Element)
            }
            guard belongsToItem else { continue }
            if movePointer {
                _injectPointerForTest(type: "mousemove", zrX: point[0], zrY: point[1])
            }
            _injectPointerForTest(type: "mousedown", zrX: point[0], zrY: point[1])
            _injectPointerForTest(type: "mouseup", zrX: point[0], zrY: point[1])
            _injectPointerForTest(type: "click", zrX: point[0], zrY: point[1])
            return point
        }
        return nil
    }

    /// Click the live pagePrev/pageNext control owned by a scrollable legend.
    @discardableResult
    public func _injectScrollableLegendPageClickForTest(
        name: String,
        movePointer: Bool = true
    ) -> [Double]? {
        guard name == "pagePrev" || name == "pageNext" else { return nil }
        _ = zr.storage.getDisplayList(true)
        for legendView in ec._componentsViews.compactMap({ $0 as? ScrollableLegendView }) {
            var control: Path?
            legendView.group.traverse { element in
                if let path = element as? Path, path.name == name { control = path }
                return false
            }
            guard let control, let rect = control.getBoundingRect() else { continue }
            let point = control.transformCoordToGlobal(
                rect.x + rect.width / 2,
                rect.y + rect.height / 2
            )
            guard zr.handler.findHover(point[0], point[1]).target === control else { continue }
            if movePointer {
                _injectPointerForTest(type: "mousemove", zrX: point[0], zrY: point[1])
            }
            _injectPointerForTest(type: "mousedown", zrX: point[0], zrY: point[1])
            _injectPointerForTest(type: "mouseup", zrX: point[0], zrY: point[1])
            _injectPointerForTest(type: "click", zrX: point[0], zrY: point[1])
            return point
        }
        return nil
    }

    /// Click an item that is actually visible on the current page of a scrollable legend. Off-page
    /// children remain in the content group, so the Handler hit-test is the source of truth here.
    @discardableResult
    public func _injectVisibleScrollableLegendItemClickForTest(
        visibleIndex: Int,
        movePointer: Bool = true
    ) -> [Double]? {
        guard visibleIndex >= 0 else { return nil }
        _ = zr.storage.getDisplayList(true)
        for legendView in ec._componentsViews.compactMap({ $0 as? ScrollableLegendView }) {
            var visible: [(Group, Element, [Double])] = []
            for item in legendView.getContentGroup().children().compactMap({ $0 as? Group }) {
                guard let target = item.children().last,
                      let rect = target.getBoundingRect() else { continue }
                let point = target.transformCoordToGlobal(
                    rect.x + rect.width / 2,
                    rect.y + rect.height / 2
                )
                var belongsToItem = false
                var current = zr.handler.findHover(point[0], point[1]).target
                while let element = current {
                    if element === item {
                        belongsToItem = true
                        break
                    }
                    current = element.__hostTarget ?? (element.parent as? Element)
                }
                if belongsToItem { visible.append((item, target, point)) }
            }
            guard visible.indices.contains(visibleIndex) else { continue }
            let point = visible[visibleIndex].2
            if movePointer {
                _injectPointerForTest(type: "mousemove", zrX: point[0], zrY: point[1])
            }
            _injectPointerForTest(type: "mousedown", zrX: point[0], zrY: point[1])
            _injectPointerForTest(type: "mouseup", zrX: point[0], zrY: point[1])
            _injectPointerForTest(type: "click", zrX: point[0], zrY: point[1])
            return point
        }
        return nil
    }

    /// Emit the global-out form used when a pointer leaves the renderer entirely.
    public func _injectGlobalOutForTest() {
        let raw = ZRRawEvent()
        raw.type = "mouseout"
        raw.zrEventControl = "only_globalout"
        zr.handler.mouseout(raw)
    }

    // ------------------------------------------------------------------------
    // _injectWheelForTest — headless WHEEL input hook. Builds a synthetic zr "mousewheel"
    //   `ZRRawEvent` carrying `zrDelta` (Handler.makeEventPacket maps it to `ElementEvent.wheelDelta`,
    //   which `RoamController` reads) + the cursor pixel, and forwards it through the live
    //   `zr.handler` — so a test can drive the inside-dataZoom wheel-zoom without a native input bridge.
    //   `zrDelta > 0` zooms IN (window shrinks), `< 0` zooms OUT.
    // ------------------------------------------------------------------------
    public func _injectWheelForTest(zrDelta: Double, zrX: Double, zrY: Double) {
        let raw = ZRRawEvent()
        raw.type = "mousewheel"
        raw.zrX = zrX
        raw.zrY = zrY
        raw.zrDelta = zrDelta
        raw.which = 1
        zr.handler.mousewheel(raw)
    }

    /// Headless visual-oracle seam for slider dataZoom. Resolves the draggable from its owning
    /// `SliderZoomView`, so sliders positioned at the top or side of a chart are not missed and a
    /// nearby axisPointer/graphic handle cannot be mistaken for the zoom control.
    @discardableResult
    public func _injectSliderDataZoomDragForTest(
        componentIndex: Int = 0,
        deltaX: Double,
        deltaY: Double,
        deltaPercent: Double? = nil
    ) -> [Double]? {
        let views = ec._componentsViews.compactMap { $0 as? SliderZoomView }
        guard views.indices.contains(componentIndex) else { return nil }
        let zoomView = views[componentIndex]
        let displayables = zoomView._displayables
        let candidates: [Displayable]
        if deltaPercent != nil {
            let dragTarget = number.jsTruthy(zoomView.dataZoomModel.get("brushSelect"))
                ? displayables.moveZone : displayables.filler
            candidates = [dragTarget].compactMap { $0 }
        }
        else {
            // Always resize the start edge. Display-list order is renderer-dependent and can put
            // the end handle first, which makes Native/Web visual-oracle inputs incomparable.
            candidates = [displayables.handles.first ?? nil].compactMap { $0 }
        }
        _ = zr.storage.getDisplayList(true)

        func belongsTo(_ target: Element?, _ owner: Element) -> Bool {
            var current = target
            while let element = current {
                if element === owner { return true }
                current = element.__hostTarget ?? (element.parent as? Element)
            }
            return false
        }
        func hitPoint(_ candidate: Displayable) -> [Double]? {
            guard let bounds = candidate.getBoundingRect() else { return nil }
            for gy in 1..<20 {
                for gx in 1..<20 {
                    let point = candidate.transformCoordToGlobal(
                        bounds.x + bounds.width * Double(gx) / 20,
                        bounds.y + bounds.height * Double(gy) / 20
                    )
                    if candidate.contain(point[0], point[1]),
                       belongsTo(zr.handler.findHover(point[0], point[1]).target, candidate) {
                        return point
                    }
                }
            }
            return nil
        }

        for candidate in candidates {
            guard let start = hitPoint(candidate) else { continue }
            var dx = deltaX
            var dy = deltaY
            if let deltaPercent,
               let bounds = candidate.getBoundingRect(),
               let range = zoomView.dataZoomModel.getPercentRange() {
                let left = candidate.transformCoordToGlobal(bounds.x, bounds.y)
                let right = candidate.transformCoordToGlobal(bounds.x + bounds.width, bounds.y)
                let rangeSpan = abs(range[1] - range[0])
                if rangeSpan > 0 {
                    dx = abs(right[0] - left[0]) * abs(deltaPercent) / rangeSpan
                }
            }
            if dx != 0, start[0] > ec.getWidth() * 0.72 { dx = -abs(dx) }
            if start[0] + dx < 2 || start[0] + dx > ec.getWidth() - 2 { dx = -dx }
            if start[1] + dy < 2 || start[1] + dy > ec.getHeight() - 2 { dy = -dy }

            _injectPointerForTest(type: "mousemove", zrX: start[0], zrY: start[1])
            _injectPointerForTest(type: "mousedown", zrX: start[0], zrY: start[1])
            // A realtime dataZoom rebuild can replace the handle after the first move. Send the
            // requested displacement once so both renderers consume the same complete drag.
            _injectPointerForTest(
                type: "mousemove", zrX: start[0] + dx, zrY: start[1] + dy
            )
            _injectPointerForTest(type: "mouseup", zrX: start[0] + dx, zrY: start[1] + dy)
            return start
        }
        return nil
    }

    /// Headless visual-oracle seam for a calculable continuous visualMap. Targets the requested
    /// component view and handle thumb by ownership, then drives the same Handler/Draggable path as
    /// a user drag. This avoids screen-position heuristics when a chart has multiple visualMaps.
    @discardableResult
    public func _injectVisualMapHandleDragForTest(
        componentIndex: Int,
        handleIndex: Int,
        deltaX: Double,
        deltaY: Double
    ) -> [Double]? {
        let views = ec._componentsViews.compactMap { $0 as? ContinuousView }
        guard views.indices.contains(componentIndex),
              let handle = views[componentIndex]._handleThumbForTest(handleIndex) else { return nil }
        _ = zr.storage.getDisplayList(true)
        let start = handle.transformCoordToGlobal(0, 0)
        _injectPointerForTest(type: "mousemove", zrX: start[0], zrY: start[1])
        _injectPointerForTest(type: "mousedown", zrX: start[0], zrY: start[1])
        for fraction in [0.25, 0.5, 0.75, 1.0] {
            _injectPointerForTest(
                type: "mousemove",
                zrX: start[0] + deltaX * fraction,
                zrY: start[1] + deltaY * fraction
            )
        }
        _injectPointerForTest(
            type: "mouseup", zrX: start[0] + deltaX, zrY: start[1] + deltaY
        )
        return start
    }

    /// Headless visual-oracle seam for a selectable piecewise visualMap. Resolves the requested
    /// component and model-piece index to its live rendered symbol, then clicks it through Handler.
    @discardableResult
    public func _injectPiecewiseVisualMapClickForTest(
        componentIndex: Int,
        pieceIndex: Int,
        movePointer: Bool = true
    ) -> [Double]? {
        let views = ec._componentsViews.compactMap { $0 as? PiecewiseVisualMapView }
        guard views.indices.contains(componentIndex),
              let symbol = views[componentIndex]._viewPieceSymbolsForTest.first(where: {
                  $0.indexInModelPieceList == pieceIndex
              })?.symbol,
              let rect = symbol.getBoundingRect() else { return nil }
        _ = zr.storage.getDisplayList(true)
        let point = symbol.transformCoordToGlobal(
            rect.x + rect.width / 2,
            rect.y + rect.height / 2
        )
        var belongsToSymbol = false
        var current = zr.handler.findHover(point[0], point[1]).target
        while let element = current {
            if element === symbol {
                belongsToSymbol = true
                break
            }
            current = element.__hostTarget ?? (element.parent as? Element)
        }
        guard belongsToSymbol else { return nil }
        if movePointer {
            _injectPointerForTest(type: "mousemove", zrX: point[0], zrY: point[1])
        }
        _injectPointerForTest(type: "mousedown", zrX: point[0], zrY: point[1])
        _injectPointerForTest(type: "mouseup", zrX: point[0], zrY: point[1])
        _injectPointerForTest(type: "click", zrX: point[0], zrY: point[1])
        return point
    }

    /// Drive a real BrushController gesture inside an owned grid or geo panel. The fractions are
    /// resolved against the current coordinate-system rectangle, so the same scenario survives
    /// layout and canvas-size differences without bypassing pointer hit testing.
    @discardableResult
    public func _injectBrushDragForTest(
        targetType: String,
        componentIndex: Int = 0,
        brushType: String = "rect",
        fromXFraction: Double = 0.18,
        fromYFraction: Double = 0.2,
        toXFraction: Double = 0.55,
        toYFraction: Double = 0.72
    ) -> [Double]? {
        let rect: BoundingRect
        if targetType == "geo" {
            let models = ec.getModel()?.findComponents(
                QueryConditionKindA(mainType: "geo")
            ).compactMap { $0 as? GeoModel } ?? []
            guard models.indices.contains(componentIndex),
                  let geo = models[componentIndex].coordinateSystem as? Geo else { return nil }
            rect = geo.getViewRect()
        }
        else if targetType == "grid" {
            let models = ec.getModel()?.findComponents(
                QueryConditionKindA(mainType: "grid")
            ).compactMap { $0 as? GridModel } ?? []
            guard models.indices.contains(componentIndex),
                  let grid = models[componentIndex].coordinateSystem as? Grid else { return nil }
            let gridRect = grid.getRect()
            rect = BoundingRect(gridRect.x, gridRect.y, gridRect.width, gridRect.height)
        }
        else {
            return nil
        }
        guard rect.width > 0, rect.height > 0 else { return nil }
        let start = [
            rect.x + rect.width * fromXFraction,
            rect.y + rect.height * fromYFraction,
        ]
        let end = [
            rect.x + rect.width * toXFraction,
            rect.y + rect.height * toYFraction,
        ]
        _injectPointerForTest(type: "mousemove", zrX: start[0], zrY: start[1])
        _injectPointerForTest(type: "mousedown", zrX: start[0], zrY: start[1])
        let points: [[Double]]
        if brushType == "polygon" {
            points = [
                [end[0], start[1]], [end[0], end[1]], [start[0], end[1]], start,
            ]
        }
        else {
            points = [0.25, 0.5, 0.75, 1.0].map { fraction in
                [
                    start[0] + (end[0] - start[0]) * fraction,
                    start[1] + (end[1] - start[1]) * fraction,
                ]
            }
        }
        for point in points {
            _injectPointerForTest(type: "mousemove", zrX: point[0], zrY: point[1])
        }
        _injectPointerForTest(type: "mouseup", zrX: end[0], zrY: end[1])
        return start + end
    }

    /// Dispose the chart model/views before its live zr. The ordering matters: component disposal can
    /// still consult `api.getZr()`, while `zr.dispose()` removes that connection. Each step does nothing when it
    /// is repeated.
    public func dispose() {
        echarts.removeInstance(zr.dom as? ZRenderHost, self)
        ec.dispose()
        zr.dispose()
    }

    // Auto-dispose the zr when the view deallocs, so the module-global zrender `instances` registry does
    //   not retain the zr (+ its storage/animation clock) after the view is gone. Reachable only once the
    //   zr↔handler↔eventful↔self cycle is broken (all `_initEvents` listeners bind ctx `nil`, not `self`).
    deinit {
        echarts.removeInstance(zr.dom as? ZRenderHost, self)
        ec.dispose()
        zr.dispose()
    }
}

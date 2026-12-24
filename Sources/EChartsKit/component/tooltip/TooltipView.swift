// Ported from echarts/src/component/tooltip/TooltipView.ts
//   + the action registration from echarts/src/component/tooltip/install.ts — keep in sync with upstream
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

// there is no DOM here, so the content is always built as 'richText' and `TooltipHTMLContent` is not ported.
//   The authored `renderMode` still decides about the size of the box and `confine`, see TooltipRichContent:
//   'auto' is 'html' in a browser.
//   Without the CSS transition of the HTML box, the throttled `_updatePosition` is not needed either.
//   Without a live zr (the headless driver) the view does nothing, as upstream without a DOM.

import Foundation
import ZRenderKit

// const proxyRect = new Rect({ shape: { x: -1, y: -1, width: 2, height: 2 } });
private let proxyRect: Rect = {
    var shape = RectShape()
    shape.x = -1
    shape.y = -1
    shape.width = 2
    shape.height = 2
    return Rect().setShape(shape)
}()

// ============================================================================
// TryShowParams — upstream `interface TryShowParams`
// ============================================================================
public struct TryShowParams {
    // upstream: `target?: ECElement`. The one `ECElement` prop that `_tryShow` reads (`tooltipDisabled`)
    //   comes from `innerStore.getECElementProps`.
    public var target: Element?
    public var offsetX: Double?
    public var offsetY: Double?
    /// Used for axis trigger.
    public var dataByCoordSys: [DataByCoordSys]?
    public var tooltipOption: Any?   // ComponentItemTooltipOption<unknown>, as an option bag
    public var position: Any?        // TooltipOption['position']
    /**
     * If `position` is not set in payload nor option, use it.
     */
    // upstream: `positionDefault?: TooltipOption['position']` — only ever 'bottom' (manuallyShowTip).
    public var positionDefault: String?

    public init(
        target: Element? = nil,
        offsetX: Double? = nil,
        offsetY: Double? = nil,
        dataByCoordSys: [DataByCoordSys]? = nil,
        tooltipOption: Any? = nil,
        position: Any? = nil,
        positionDefault: String? = nil
    ) {
        self.target = target
        self.offsetX = offsetX
        self.offsetY = offsetY
        self.dataByCoordSys = dataByCoordSys
        self.tooltipOption = tooltipOption
        self.position = position
        self.positionDefault = positionDefault
    }
}

// ============================================================================
// The `formatter` callback contract (upstream types)
// ============================================================================
//
// upstream `type TooltipCallbackDataParams = CallbackDataParams & { axisDim?, axisIndex?, axisType?,
//   axisId?, axisValue?, axisValueLabel?, marker? }` (TooltipView.ts:127). Swift has no intersection
//   type and a `struct` cannot gain stored properties in an `extension`, so the extra slots were added
//   to `CallbackDataParams` itself (util/types.swift — see the note there) and this alias keeps
//   upstream's spelling at the call sites.
public typealias TooltipCallbackDataParams = CallbackDataParams

// The REST of the `formatter` contract is declared at its UPSTREAM home, not here (PORTING.md §2 —
//   one upstream symbol, one definition):
//   - `TopLevelFormatterParams` (upstream TooltipModel.ts:34) -> component/tooltip/TooltipModel.swift:
//     the tagged enum for `TooltipCallbackDataParams | TooltipCallbackDataParams[]`, i.e. the `params`
//     `_showTooltipContent` threads (ONE for trigger:'item', the LIST for trigger:'axis').
//   - `TooltipFormatterCallback<T>` and its `callback` parameter (`TooltipFormatterAsyncCallback`)
//     (upstream util/types.ts) -> util/types.swift: the callable shape a user `formatter` closure must
//     be spelled with — the one `_callFunctionFormatter` casts to.

// ============================================================================
// upstream: class TooltipView extends ComponentView
// ============================================================================
public final class TooltipView: ComponentView {

    // static type = 'tooltip' as const;
    public static let type = "tooltip"
    // type = TooltipView.type;
    public let type = "tooltip"

    private let _renderMode: TooltipRenderMode = .richText

    // note (ownership): the models belong to the chart, which also owns this view.
    private weak var _tooltipModel: TooltipModel?

    private weak var _ecModel: GlobalModel?

    private var _api: ExtensionAPI?

    // Is nil in a chart without a live zr, and after `dispose`.
    private var _tooltipContent: TooltipRichContent?

    // a `setTimeout` is a cancellable `DispatchWorkItem` on the main queue, as in util/throttle.swift.
    private var _refreshUpdateTimeout: DispatchWorkItem?

    private var _lastX: Double?
    private var _lastY: Double?

    private var _ticket: String = ""

    private var _showTimout: DispatchWorkItem?

    private var _lastDataByCoordSys: [DataByCoordSys]?
    private var _cbParamsList: [TooltipCallbackDataParams]?

    public override init() {
        super.init()
    }

    // init(ecModel: GlobalModel, api: ExtensionAPI)
    public override func `init`(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        // upstream: if (env.node || !api.getDom()) return;
        guard let zr = api.getZr() as? ZRender else {
            return
        }
        self._tooltipContent = TooltipRichContent(zr)
    }

    public override func render(
        _ tooltipModel: ComponentModel,
        _ ecModel: GlobalModel,
        _ api: ExtensionAPI,
        _ payload: Payload
    ) {
        guard let tooltipModel = tooltipModel as? TooltipModel else { return }
        if self._tooltipContent == nil {
            // a host may give the chart its zr after the first render (`EChartsView(ec:)`).
            self.`init`(ecModel, api)
        }
        guard let tooltipContent = self._tooltipContent else {
            return
        }

        // Reset
        self.group.removeAll()

        self._tooltipModel = tooltipModel

        self._ecModel = ecModel

        self._api = api

        tooltipContent.update(tooltipModel)
        tooltipContent.setEnterable(number.jsTruthy(tooltipModel.get("enterable")))

        self._initGlobalListener()

        self._keepShow()
    }

    private func _initGlobalListener() {
        guard let tooltipModel = self._tooltipModel, let api = self._api else { return }
        let triggerOn = tooltipModel.get("triggerOn") as? String ?? "none"

        globalListener.register(
            "itemTooltip",
            api,
            { [weak self] currTrigger, e, dispatchAction in
                guard let self = self else { return }
                // If 'none', it is not controlled by mouse totally.
                if triggerOn != "none" {
                    if triggerOn.contains(currTrigger) {
                        self._tryShow(
                            TryShowParams(target: e?.target, offsetX: e?.offsetX, offsetY: e?.offsetY),
                            dispatchAction
                        )
                    }
                    else if currTrigger == "leave" {
                        self._hide(dispatchAction)
                    }
                }
            }
        )
    }

    private func _keepShow() {
        guard let tooltipModel = self._tooltipModel, let ecModel = self._ecModel, let api = self._api else { return }
        let triggerOn = tooltipModel.get("triggerOn") as? String

        if tooltipModel.get("trigger") as? String != "axis" {
            // _lastDataByCoordSys and _cbParamsList are used for axis tooltip only.
            self._lastDataByCoordSys = nil
            self._cbParamsList = nil
        }

        // Try to keep the tooltip show when refreshing
        if self._lastX != nil
            && self._lastY != nil
            // When user is willing to control tooltip totally using API,
            // self.manuallyShowTip({x, y}) might cause tooltip hide,
            // which is not expected.
            && triggerOn != "none"
            && triggerOn != "click" {
            self._refreshUpdateTimeout?.cancel()
            let work = DispatchWorkItem { [weak self, weak tooltipModel, weak ecModel, weak api] in
                guard let self = self else { return }
                self._refreshUpdateTimeout = nil
                // Show tip next tick after other charts are rendered
                // In case highlight action has wrong result
                // FIXME
                guard let tooltipModel = tooltipModel, let ecModel = ecModel, let api = api,
                      !api.isDisposed() else { return }
                var payload = Payload(type: "showTip")
                payload.other["x"] = self._lastX
                payload.other["y"] = self._lastY
                payload.other["dataByCoordSys"] = self._lastDataByCoordSys
                self.manuallyShowTip(tooltipModel, ecModel, api, payload)
            }
            self._refreshUpdateTimeout = work
            DispatchQueue.main.async(execute: work)
        }
    }

    /**
     * Show tip manually by
     * dispatchAction({
     *     type: 'showTip',
     *     x: 10,
     *     y: 10
     * });
     * Or
     * dispatchAction({
     *      type: 'showTip',
     *      seriesIndex: 0,
     *      dataIndex or dataIndexInside or name
     * });
     *
     *  TODO Batch
     */
    public func manuallyShowTip(
        _ tooltipModel: ComponentModel,
        _ ecModel: GlobalModel,
        _ api: ExtensionAPI,
        _ payload: Payload
    ) {
        if payload.other["from"] as? String == self.uid || self._tooltipContent == nil {
            return
        }

        let dispatchAction = makeDispatchAction(payload, api)

        // Reset ticket
        self._ticket = ""

        // When triggered from axisPointer.
        let dataByCoordSys = payload.other["dataByCoordSys"] as? [DataByCoordSys]
        let payloadX = number.optionNumber(payload.other["x"])
        let payloadY = number.optionNumber(payload.other["y"])
        let position = payload.other["position"]

        let cmptRef = findComponentReference(payload, ecModel, api)

        if let cmptRef = cmptRef, let rect = cmptRef.el.getBoundingRect()?.clone() {
            rect.applyTransform(cmptRef.el.transform)
            self._tryShow(TryShowParams(
                target: cmptRef.el,
                offsetX: rect.x + rect.width / 2,
                offsetY: rect.y + rect.height / 2,
                position: position,
                // When manully trigger, the mouse is not on the el, so we'd better to
                // position tooltip on the bottom of the el and display arrow is possible.
                positionDefault: "bottom"
            ), dispatchAction)
        }
        else if let tooltip = componentItemTooltipOption(payload.other["tooltip"]), let x = payloadX, let y = payloadY {
            let el = proxyRect
            el.x = x
            el.y = y
            el.update()
            innerStore.getECData(el).tooltipConfig = ECData.TooltipConfig(name: "", option: tooltip)
            // Manually show tooltip while view is not using zrender elements.
            self._tryShow(TryShowParams(
                target: el,
                offsetX: x,
                offsetY: y
            ), dispatchAction)
        }
        else if let dataByCoordSys = dataByCoordSys {
            self._tryShow(TryShowParams(
                offsetX: payloadX,
                offsetY: payloadY,
                dataByCoordSys: dataByCoordSys,
                tooltipOption: payload.other["tooltipOption"],
                position: position
            ), dispatchAction)
        }
        else if let seriesIndex = number.optionNumber(payload.other["seriesIndex"]) {

            if self._manuallyAxisShowTip(tooltipModel, ecModel, api, payload) {
                return
            }

            let pointInfo = findPointFromSeries(
                FindPointFinder(
                    seriesIndex: seriesIndex,
                    dataIndex: payload.other["dataIndex"],
                    dataIndexInside: payload.other["dataIndexInside"],
                    name: payload.other["name"],
                    isStacked: payload.other["isStacked"] as? Bool
                ),
                ecModel
            )
            // a point that is not in the view is [NaN, NaN]. Upstream moves the HTML box to `NaNpx`,
            //   which has no effect. Here such a box would not be painted, so it is not shown.
            if pointInfo.point.count >= 2, pointInfo.point[0].isFinite, pointInfo.point[1].isFinite {
                self._tryShow(TryShowParams(
                    target: pointInfo.el,
                    offsetX: pointInfo.point[0],
                    offsetY: pointInfo.point[1],
                    position: position,
                    // When manully trigger, the mouse is not on the el, so we'd better to
                    // position tooltip on the bottom of the el and display arrow is possible.
                    positionDefault: "bottom"
                ), dispatchAction)
            }
        }
        else if let x = payloadX, let y = payloadY {
            // FIXME
            // should wrap dispatchAction like `axisPointer/globalListener` ?
            var updateAxisPointer = Payload(type: "updateAxisPointer")
            updateAxisPointer.other["x"] = x
            updateAxisPointer.other["y"] = y
            api.dispatchAction(updateAxisPointer)

            self._tryShow(TryShowParams(
                target: (api.getZr() as? ZRender)?.findHover(x, y)?.target,
                offsetX: x,
                offsetY: y,
                position: position
            ), dispatchAction)
        }
    }

    public func manuallyHideTip(
        _ tooltipModel: ComponentModel,
        _ ecModel: GlobalModel,
        _ api: ExtensionAPI,
        _ payload: Payload
    ) {
        if let tooltipModel = self._tooltipModel {
            self._tooltipContent?.hideLater(number.optionNumber(tooltipModel.get("hideDelay")))
        }

        self._lastX = nil
        self._lastY = nil
        self._lastDataByCoordSys = nil
        self._cbParamsList = nil

        if payload.other["from"] as? String != self.uid {
            self._hide(makeDispatchAction(payload, api))
        }
    }

    // Be compatible with previous design, that is, when tooltip.type is 'axis' and
    // dispatchAction 'showTip' with seriesIndex and dataIndex will trigger axis pointer
    // and tooltip.
    private func _manuallyAxisShowTip(
        _ tooltipModel: ComponentModel,
        _ ecModel: GlobalModel,
        _ api: ExtensionAPI,
        _ payload: Payload
    ) -> Bool {
        let coordSysAxesInfo = (ecModel.getComponent("axisPointer") as? AxisPointerModel)?.coordSysAxesInfo

        guard let seriesIndex = number.optionNumber(payload.other["seriesIndex"]),
              let dataIndex = number.optionInt(payload.other["dataIndex"]),
              coordSysAxesInfo != nil,
              let globalTooltipModel = self._tooltipModel else {
            return false
        }

        guard let seriesModel = ecModel.getSeriesByIndex(seriesIndex) else {
            return false
        }

        let data = seriesModel.getData()
        let tooltipCascadedModel = buildTooltipModel([
            data.getItemModel(dataIndex),
            seriesModel,
            modelOfCoordinateSystem(seriesModel.coordinateSystem)
        ], globalTooltipModel)

        if tooltipCascadedModel.get("trigger") as? String != "axis" {
            return false
        }

        var updateAxisPointer = Payload(type: "updateAxisPointer")
        updateAxisPointer.other["seriesIndex"] = seriesIndex
        updateAxisPointer.other["dataIndex"] = dataIndex
        updateAxisPointer.other["position"] = payload.other["position"]
        api.dispatchAction(updateAxisPointer)

        return true
    }

    func _tryShow(
        _ e: TryShowParams,
        _ dispatchAction: @escaping (Payload) -> Void
    ) {
        let el = e.target
        if self._tooltipModel == nil {
            return
        }

        // Save mouse x, mouse y. So we can try to keep showing the tip if chart is refreshed
        self._lastX = e.offsetX
        self._lastY = e.offsetY

        let dataByCoordSys = e.dataByCoordSys
        if let dataByCoordSys = dataByCoordSys, !dataByCoordSys.isEmpty {
            self._showAxisTooltip(dataByCoordSys, e)
        }
        else if let el = el {
            let ecData = innerStore.getECData(el)
            if ecData.ssrType == .legend {
                // Don't trigger tooltip for legend tooltip item
                return
            }
            self._lastDataByCoordSys = nil
            self._cbParamsList = nil

            var seriesDispatcher: Element?
            var cmptDispatcher: Element?
            _ = findEventDispatcher(el, { target in
                if innerStore.getECElementProps(target).tooltipDisabled == true {
                    seriesDispatcher = nil
                    cmptDispatcher = nil
                    return true
                }
                if seriesDispatcher != nil || cmptDispatcher != nil {
                    return false
                }
                // Always show item tooltip if mouse is on the element with dataIndex
                if innerStore.getECData(target).dataIndex != nil {
                    seriesDispatcher = target
                }
                // Tooltip provided directly. Like legend.
                else if innerStore.getECData(target).tooltipConfig != nil {
                    cmptDispatcher = target
                }
                return false
            }, true)

            if let seriesDispatcher = seriesDispatcher {
                self._showSeriesItemTooltip(e, seriesDispatcher, dispatchAction)
            }
            else if let cmptDispatcher = cmptDispatcher {
                self._showComponentItemTooltip(e, cmptDispatcher, dispatchAction)
            }
            else {
                self._hide(dispatchAction)
            }
        }
        else {
            self._lastDataByCoordSys = nil
            self._cbParamsList = nil
            self._hide(dispatchAction)
        }
    }

    private func _showOrMove(
        _ tooltipModel: Model,
        _ cb: @escaping () -> Void
    ) {
        // showDelay is used in this case: tooltip.enterable is set
        // as true. User intent to move mouse into tooltip and click
        // something. `showDelay` makes it easier to enter the content
        // but tooltip do not move immediately.
        let delay = number.optionNumber(tooltipModel.get("showDelay")) ?? 0
        self._showTimout?.cancel()
        self._showTimout = nil
        if delay > 0 {
            let work = DispatchWorkItem { [weak self] in
                // Release the slot first: unlike a timer id, the work item keeps the captured models alive.
                self?._showTimout = nil
                cb()
            }
            self._showTimout = work
            DispatchQueue.main.asyncAfter(deadline: .now() + delay / 1000.0, execute: work)
        }
        else {
            cb()
        }
    }

    func _showAxisTooltip(
        _ dataByCoordSys: [DataByCoordSys],
        _ e: TryShowParams
    ) {
        guard let ecModel = self._ecModel, let globalTooltipModel = self._tooltipModel else {
            return
        }
        let point = [e.offsetX ?? 0, e.offsetY ?? 0]
        let singleTooltipModel = buildTooltipModel(
            [e.tooltipOption],
            globalTooltipModel
        )
        let renderMode = self._renderMode
        var cbParamsList: [TooltipCallbackDataParams] = []
        let articleMarkup = createTooltipMarkup("section", TooltipMarkupSection(noHeader: true, blocks: []))
        // Only for legacy: `Serise['formatTooltip']` returns a string.
        var markupTextArrLegacy: [String] = []
        let markupStyleCreator = TooltipMarkupStyleCreator()

        for itemCoordSys in dataByCoordSys {
            for axisItem in itemCoordSys.dataByAxis {
                let axisModel = ecModel.getComponent(axisItem.axisDim + "Axis", axisItem.axisIndex) as? AxisBaseModel
                guard let axisModel = axisModel, let axis = axisModel.axis as? Axis,
                      let axisValue = axisItem.value, !(axisValue is NSNull) else {
                    continue
                }
                let axisValueParsed = axis.scale.parse(axisValue)
                // FIXME: when using `tooltip.trigger: 'axis'`, the precision of the axis value displayed in tooltip
                //  should match the original series values rather than using the default strategy in Interval.ts
                //  (getPrecision(interval) + 2); otherwise it may cause confusion.
                let axisValueLabel = viewHelper.getValueLabel(
                    axisValue, axis, ecModel,
                    axisItem.seriesDataIndices,
                    viewHelper.GetValueLabelOpt(
                        precision: axisItem.valueLabelPrecision, formatter: axisItem.valueLabelFormatter
                    )
                )
                let axisSectionMarkup = createTooltipMarkup("section", TooltipMarkupSection(
                    header: axisValueLabel,
                    noHeader: axisValueLabel.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
                    blocks: [],
                    sortBlocks: true
                ))
                articleMarkup.blocks?.append(axisSectionMarkup)

                for idxItem in axisItem.seriesDataIndices {
                    // the series can be gone, because `_keepShow` shows the last tree after an update.
                    guard let series = ecModel.getSeriesByIndex(idxItem.seriesIndex) else { continue }
                    let dataIndex = idxItem.dataIndexInside
                    guard dataIndex >= 0 else { continue }
                    var cbParams = series.getDataParams(dataIndex)
                    // Can't find data.
                    if cbParams.dataIndex < 0 {
                        continue
                    }

                    cbParams.axisDim = axisItem.axisDim
                    cbParams.axisIndex = axisItem.axisIndex
                    cbParams.axisType = axisItem.axisType
                    cbParams.axisId = axisItem.axisId
                    cbParams.axisValue = axisHelper.getAxisRawValue(
                        axis, ScaleTick(value: axisValueParsed)
                    )
                    cbParams.axisValueLabel = axisValueLabel
                    // Pre-create marker style for makers. Users can assemble richText
                    // text in `formatter` callback and use those markers style.
                    cbParams.marker = .string(markupStyleCreator.makeTooltipMarker(
                        .item, format.convertToColorString(cbParams.color), renderMode
                    ))

                    let seriesTooltipResult = normalizeTooltipFormatResult(
                        series.formatTooltip(dataIndex, true, nil)
                    )
                    if let frag = seriesTooltipResult.frag {
                        let valueFormatter = buildTooltipModel(
                            [series],
                            globalTooltipModel
                        ).get("valueFormatter")
                        axisSectionMarkup.blocks?.append(extendWithValueFormatter(frag, valueFormatter))
                    }
                    if let text = seriesTooltipResult.text, !text.isEmpty {
                        markupTextArrLegacy.append(text)
                    }
                    cbParamsList.append(cbParams)
                }
            }
        }

        // In most cases, the second axis is displays upper on the first one.
        // So we reverse it to look better.
        articleMarkup.blocks?.reverse()
        markupTextArrLegacy.reverse()

        let positionExpr = e.position
        let orderMode = (singleTooltipModel.get("order") as? String).flatMap(TooltipOrderMode.init(rawValue:))

        let builtMarkupText = buildTooltipMarkup(
            articleMarkup, markupStyleCreator, renderMode, orderMode, number.jsTruthy(ecModel.get("useUTC")),
            (singleTooltipModel.get("textStyle") as? TooltipTextStyleOption) ?? [:]
        )
        if let builtMarkupText = builtMarkupText, !builtMarkupText.isEmpty {
            markupTextArrLegacy.insert(builtMarkupText, at: 0)
        }
        let blockBreak = renderMode == .richText ? "\n\n" : "<br/>"
        let allMarkupText = markupTextArrLegacy.joined(separator: blockBreak)

        self._showOrMove(singleTooltipModel, { [weak self] in
            guard let self = self, let tooltipContent = self._tooltipContent else { return }
            // the box does not exist yet if the content was not shown last time (`showContent: false`).
            if self._updateContentNotChangedOnAxis(dataByCoordSys, cbParamsList) && tooltipContent.el != nil {
                self._updatePosition(
                    singleTooltipModel,
                    positionExpr,
                    point[0], point[1],
                    tooltipContent,
                    .multiple(cbParamsList)
                )
            }
            else {
                self._showTooltipContent(
                    singleTooltipModel, allMarkupText, .multiple(cbParamsList),
                    number.jsNumberString(Double.random(in: 0..<1)),
                    point[0], point[1], positionExpr, nil, markupStyleCreator
                )
            }
        })

        // Do not trigger events here, because this branch only be entered
        // from dispatchAction.
    }

    private func _showSeriesItemTooltip(
        _ e: TryShowParams,
        _ dispatcher: Element,
        _ dispatchAction: @escaping (Payload) -> Void
    ) {
        guard let ecModel = self._ecModel, let globalTooltipModel = self._tooltipModel else {
            return
        }
        let ecData = innerStore.getECData(dispatcher)
        // Use dataModel in element if possible
        // Used when mouseover on a element like markPoint or edge
        // In which case, the data is not main data in series.
        let seriesIndex = ecData.seriesIndex
        let seriesModel = seriesIndex.flatMap { ecModel.getSeriesByIndex($0) }

        // For example, graph link.
        guard let dataModel = TooltipDataModel(ecData.dataModel, seriesModel),
              let dataIndex = ecData.dataIndex,
              let dataIndexInt = number.optionInt(dataIndex) else {
            return
        }
        let dataType = ecData.dataType
        let data = dataModel.getData(dataType)
        let renderMode = self._renderMode

        let positionDefault = e.positionDefault
        let tooltipModel = buildTooltipModel(
            [
                data.getItemModel(dataIndexInt),
                dataModel.model,
                modelOfCoordinateSystem(seriesModel?.coordinateSystem)
            ],
            globalTooltipModel,
            positionDefault.map { ["position": $0] }
        )

        let tooltipTrigger = tooltipModel.get("trigger")
        if let tooltipTrigger = tooltipTrigger, !util.isNull(tooltipTrigger), tooltipTrigger as? String != "item" {
            return
        }

        var params = dataModel.getDataParams(dataIndex, dataType)
        let markupStyleCreator = TooltipMarkupStyleCreator()
        // Pre-create marker style for makers. Users can assemble richText
        // text in `formatter` callback and use those markers style.
        params.marker = .string(markupStyleCreator.makeTooltipMarker(
            .item, format.convertToColorString(params.color), renderMode
        ))

        // An element that is being removed can still be hovered while its data is gone. Upstream then
        // throws in the `formatTooltip` of a graph edge.
        guard let formatTooltipResult = dataModel.formatTooltip(dataIndex, false, dataType) else { return }
        let seriesTooltipResult = normalizeTooltipFormatResult(formatTooltipResult)
        let orderMode = (tooltipModel.get("order") as? String).flatMap(TooltipOrderMode.init(rawValue:))
        let valueFormatter = tooltipModel.get("valueFormatter")
        let markupText: String?
        if let frag = seriesTooltipResult.frag {
            markupText = buildTooltipMarkup(
                extendWithValueFormatter(frag, valueFormatter),
                markupStyleCreator,
                renderMode,
                orderMode,
                number.jsTruthy(ecModel.get("useUTC")),
                (tooltipModel.get("textStyle") as? TooltipTextStyleOption) ?? [:]
            )
        }
        else {
            markupText = seriesTooltipResult.text
        }

        let asyncTicket = "item_" + dataModel.name + "_" + number.jsNumberString(dataIndex)

        self._showOrMove(tooltipModel, { [weak self] in
            self?._showTooltipContent(
                tooltipModel, markupText ?? "", .single(params), asyncTicket,
                e.offsetX ?? 0, e.offsetY ?? 0, e.position, e.target,
                markupStyleCreator
            )
        })

        // FIXME
        // duplicated showtip if manuallyShowTip is called from dispatchAction.
        var showTip = Payload(type: "showTip")
        showTip.other["dataIndexInside"] = dataIndex
        showTip.other["dataIndex"] = Double(data.getRawIndex(dataIndexInt))
        showTip.other["seriesIndex"] = seriesIndex
        showTip.other["from"] = self.uid
        dispatchAction(showTip)
    }

    func _showComponentItemTooltip(
        _ e: TryShowParams,
        _ el: Element,
        _ dispatchAction: @escaping (Payload) -> Void
    ) {
        guard let ecModel = self._ecModel, let globalTooltipModel = self._tooltipModel else {
            return
        }
        let isHTMLRenderMode = self._renderMode == .html
        let ecData = innerStore.getECData(el)
        guard let tooltipConfig = ecData.tooltipConfig else {
            return
        }
        // `tooltipConfig.option` is never a string here. `setTooltipConfig` and
        //   `componentItemTooltipOption` convert it to `{content, formatter, encodeHTMLContent: true}`.
        var tooltipOpt = tooltipConfig.option
        let encodeHTMLContent = tooltipOpt.encodeHTMLContent

        if (encodeHTMLContent ?? false) && isHTMLRenderMode, let content = tooltipOpt.content {
            tooltipOpt.content = format.encodeHTML(content)
        }

        var tooltipModelCascade: [TooltipModelOptionCascade?] = [componentItemTooltipOptionBag(tooltipOpt)]
        if let componentMainType = ecData.componentMainType,
           let cmpt = ecModel.getComponent(componentMainType, ecData.componentIndex) {
            tooltipModelCascade.append(cmpt)
        }
        // In most cases, component tooltip formatter has different params with series tooltip formatter,
        // so that they cannot share the same formatter. Since the global tooltip formatter is used for series
        // by convention, we do not use it as the default formatter for component.
        // without content, `{formatter: undefined}` falls through to the global formatter.
        tooltipModelCascade.append(tooltipOpt.content.map { ["formatter": $0] } ?? [String: Any]())

        let positionDefault = e.positionDefault
        let subTooltipModel = buildTooltipModel(
            tooltipModelCascade,
            globalTooltipModel,
            positionDefault.map { ["position": $0] }
        )

        let defaultHtml = (subTooltipModel.get("content") as? String) ?? ""
        let asyncTicket = number.jsNumberString(Double.random(in: 0..<1))
        // PENDING: this case do not support richText style yet.
        let markupStyleCreator = TooltipMarkupStyleCreator()

        // Do not check whether `trigger` is 'none' here, because `trigger`
        // only works on coordinate system. In fact, we have not found case
        // that requires setting `trigger` nothing on component yet.

        self._showOrMove(subTooltipModel, { [weak self] in
            // Use formatterParams from element defined in component
            // Avoid users modify it.
            let formatterParams =
                (subTooltipModel.get("formatterParams") as? ComponentItemTooltipLabelFormatterParams)
                ?? ComponentItemTooltipLabelFormatterParams(componentType: "", name: "", vars: [])
            self?._showTooltipContent(
                subTooltipModel, defaultHtml, .component(formatterParams),
                asyncTicket, e.offsetX ?? 0, e.offsetY ?? 0, e.position, el, markupStyleCreator
            )
        })

        // If not dispatch showTip, tip may be hide triggered by axis.
        var showTip = Payload(type: "showTip")
        showTip.other["from"] = self.uid
        dispatchAction(showTip)
    }

    private func _showTooltipContent(
        // Use Model<TooltipOption> instead of TooltipModel because this model may be from series or other options.
        // Instead of top level tooltip.
        _ tooltipModel: Model,
        _ defaultHtml: String,
        _ params: TopLevelFormatterParams,
        _ asyncTicket: String,
        _ x: Double,
        _ y: Double,
        _ positionExprIn: Any?,
        _ el: Element?,
        _ markupStyleCreator: TooltipMarkupStyleCreator
    ) {
        // Reset ticket
        self._ticket = ""

        if !number.jsTruthy(tooltipModel.get("showContent")) || !number.jsTruthy(tooltipModel.get("show")) {
            return
        }

        guard let tooltipContent = self._tooltipContent else { return }
        tooltipContent.setEnterable(number.jsTruthy(tooltipModel.get("enterable")))

        // upstream wraps the color in an object, `nearPoint.color`.
        let nearPointColor: ColorString? = _getNearestPoint(
            [x, y],
            params,
            tooltipModel.get("trigger") as? String,
            tooltipModel.get("borderColor") as? String,
            tooltipModel.get("defaultBorderColor", true) as? String
        )

        // `html` is always a string here. A `formatter` that is neither a string nor a function (an
        //   HTML element upstream) is ignored.
        let formatter = tooltipModel.get("formatter")
        var html = defaultHtml
        if let formatter = formatter, number.jsTruthy(formatter) {
            if let formatterStr = formatter as? String {
                // upstream:
                //   const useUTC = tooltipModel.ecModel.get('useUTC');
                //   const params0 = isArray(params) ? params[0] : params;
                //   const isTimeAxis = params0 && params0.axisType && params0.axisType.indexOf('time') >= 0;
                //   html = formatter;
                //   if (isTimeAxis) { html = timeFormat(params0.axisValue, html, useUTC); }
                //   html = formatTpl(html, params, true);
                let useUTC = number.jsTruthy(tooltipModel.ecModel?.get("useUTC"))
                let params0: TooltipCallbackDataParams?
                switch params {
                case .single(let one): params0 = one
                case .multiple(let list): params0 = list.first
                case .component: params0 = nil
                }
                let isTimeAxis = params0?.axisType?.contains("time") ?? false
                html = formatterStr
                if isTimeAxis {
                    // `timeFormat` is upstream's alias of `util/time`'s `format` — ported as `time.format`.
                    html = time.format(params0?.axisValue, html, useUTC)
                }
                html = format.formatTpl(html, tplParamFromFormatterParams(params), true)
            }
            else if let formatterResult = _callFunctionFormatter(
                formatter, params, asyncTicket,
                // upstream:
                //   const callback = bind(function (cbTicket, html) {
                //       if (cbTicket === this._ticket) {
                //           tooltipContent.setContent(html, markupStyleCreator, tooltipModel,
                //               nearPointColor, positionExpr);
                //           this._updatePosition(tooltipModel, positionExpr, x, y, tooltipContent, params, el);
                //       }
                //   }, this);
                TooltipFormatterAsyncCallback { [weak self] cbTicket, asyncHtml in
                    guard let self = self else { return }
                    if cbTicket == self._ticket {
                        tooltipContent.setContent(
                            asyncHtml, markupStyleCreator, tooltipModel, nearPointColor, positionExprIn
                        )
                        self._updatePosition(tooltipModel, positionExprIn, x, y, tooltipContent, params, el)
                    }
                }
            ) {
                // upstream: `this._ticket = asyncTicket;` BEFORE the call, so a `callback` invoked
                //   synchronously from inside the formatter already sees the current ticket.
                //   (`_callFunctionFormatter` performs the assignment for the same reason.)
                html = formatterResult
            }
        }

        tooltipContent.setContent(html, markupStyleCreator, tooltipModel, nearPointColor, positionExprIn)
        tooltipContent.show()
        self._updatePosition(tooltipModel, positionExprIn, x, y, tooltipContent, params, el)
    }

    // the `isFunction(formatter)` branch of `_showTooltipContent`. A JS function can be called with any
    //   arguments, whereas a Swift closure in an option has exactly one type and `as?` does not convert it. So
    //   for each kind of params the documented type `TooltipFormatterCallback<T>` is accepted, a closure that only
    //   takes the params, and both of them with `Any` as params. Returns nil if `formatter` is no function.
    private func _callFunctionFormatter(
        _ formatter: Any,
        _ params: TopLevelFormatterParams,
        _ asyncTicket: String,
        _ callback: TooltipFormatterAsyncCallback
    ) -> String? {
        switch params {
        case .single(let params):
            if let formatter = formatter as? TooltipFormatterCallback<TooltipCallbackDataParams> {
                self._ticket = asyncTicket
                return formatter(params, asyncTicket, callback)
            }
            if let formatter = formatter as? (TooltipCallbackDataParams) -> String {
                self._ticket = asyncTicket
                return formatter(params)
            }
        case .multiple(let params):
            if let formatter = formatter as? TooltipFormatterCallback<[TooltipCallbackDataParams]> {
                self._ticket = asyncTicket
                return formatter(params, asyncTicket, callback)
            }
            if let formatter = formatter as? ([TooltipCallbackDataParams]) -> String {
                self._ticket = asyncTicket
                return formatter(params)
            }
        case .component(let params):
            if let formatter = formatter as? TooltipFormatterCallback<ComponentItemTooltipLabelFormatterParams> {
                self._ticket = asyncTicket
                return formatter(params, asyncTicket, callback)
            }
            if let formatter = formatter as? (ComponentItemTooltipLabelFormatterParams) -> String {
                self._ticket = asyncTicket
                return formatter(params)
            }
        }
        if let formatter = formatter as? TooltipFormatterCallback<Any> {
            self._ticket = asyncTicket
            return formatter(positionCallbackParams(params), asyncTicket, callback)
        }
        if let formatter = formatter as? (Any) -> String {
            self._ticket = asyncTicket
            return formatter(positionCallbackParams(params))
        }
        if util.isFunction(formatter) {
            log.error(
                "tooltip.formatter has an unsupported type: \(Swift.type(of: formatter)). "
                    + "Use (TooltipCallbackDataParams) -> String, "
                    + "or ([TooltipCallbackDataParams]) -> String for trigger 'axis'.",
                true
            )
        }
        return nil
    }

    // ------------------------------------------------------------------------
    // _getNearestPoint — upstream (TooltipView.ts:884). The tooltip box's BORDER colour: on the axis
    //   path (or whenever `params` is the LIST) the model's `borderColor` else `defaultBorderColor`;
    //   on the item path the hovered datum's OWN colour, so the border matches the hovered series.
    //   upstream returns the single-field object `{ color }`; a one-field Swift tuple is not
    //     expressible, so the value itself is returned (the sole call site reads `.color`).
    //   upstream's `ZRColor` return narrows to `ColorString` here — `TooltipRichContent.
    //     setContent` takes the border colour as a `String?` (upstream casts it `as string` too), and
    //     `params.borderColor` is already a `String?` on `CallbackDataParams`.
    // ------------------------------------------------------------------------
    private func _getNearestPoint(
        _ point: [Double],
        _ tooltipDataParams: TopLevelFormatterParams,
        _ trigger: String?,
        _ borderColor: ColorString?,
        _ defaultBorderColor: ColorString?
    ) -> ColorString? {
        _ = point   // upstream declares but does not read `point` either.
        // upstream: if (trigger === 'axis' || isArray(tooltipDataParams)) return { color: borderColor || defaultBorderColor };
        if trigger == "axis" {
            return borderColor ?? defaultBorderColor
        }
        switch tooltipDataParams {
        case .multiple:
            return borderColor ?? defaultBorderColor
        case .single(let tooltipDataParams):
            // upstream: return { color: borderColor || tooltipDataParams.color || tooltipDataParams.borderColor };
            //   `.color` is a `ZRColor` (a gradient/pattern is legal), so it goes through
            //   `convertToColorString` — but via `map`, so an ABSENT color still falls through to
            //   `.borderColor` instead of collapsing to the 'transparent' default.
            return borderColor
                ?? tooltipDataParams.color.map { format.convertToColorString($0) }
                ?? tooltipDataParams.borderColor
        case .component:
            // A COMPONENT-item tooltip's params object is not an array, so upstream falls into the SAME
            //   `borderColor || params.color || params.borderColor` return — but a
            //   `ComponentItemTooltipLabelFormatterParams` has neither `color` nor `borderColor`, so the
            //   result is the model's `borderColor` alone (NOT `defaultBorderColor`, which upstream only
            //   reaches on the axis/array branch).
            return borderColor
        }
    }

    // a `position` callback must have exactly the type `TooltipPositionCallback`, see there.
    //   For a string `position`, upstream asks for `el`. Here an element can have no bounding rect (a plain
    //   `Element`), then the box is placed next to the pointer.
    private func _updatePosition(
        _ tooltipModel: Model,
        _ positionExprIn: Any?,
        _ x: Double,   // Mouse x
        _ y: Double,   // Mouse y
        _ content: TooltipRichContent,
        _ params: TopLevelFormatterParams,
        _ el: Element? = nil
    ) {
        let viewWidth = self._api?.getWidth() ?? 0
        let viewHeight = self._api?.getHeight() ?? 0

        // upstream: `positionExpr = positionExpr || tooltipModel.get('position')`.
        var positionExpr = number.jsTruthy(positionExprIn) ? positionExprIn : tooltipModel.get("position")

        let contentSize = content.getSize()
        let width = contentSize.count > 0 ? contentSize[0] : 0
        let height = contentSize.count > 1 ? contentSize[1] : 0
        var align = tooltipModel.get("align") as? String
        var vAlign = tooltipModel.get("verticalAlign") as? String
        // upstream: const rect = el && el.getBoundingRect().clone(); el && rect.applyTransform(el.transform);
        let rect: BoundingRect? = el?.getBoundingRect()?.clone()
        if let el = el { rect?.applyTransform(el.transform) }

        var px = x
        var py = y

        // upstream: if (isFunction(positionExpr)) { positionExpr = positionExpr([x, y], params,
        //     content.el, rect, { viewSize: [...], contentSize: contentSize.slice() }); }
        //   Callback of position can be an array or a string specify the position.
        if let positionCb = positionExpr as? TooltipPositionCallback {
            positionExpr = positionCb(
                (px, py), positionCallbackParams(params), content.el, rect,
                TooltipPositionCallbackSize(
                    contentSize: (width, height),
                    viewSize: (viewWidth, viewHeight)
                )
            )
        }

        if let arr = positionExpr as? [Any] {
            // upstream: x = parsePercent(positionExpr[0], viewWidth); y = parsePercent(positionExpr[1], viewHeight)
            px = number.parsePercent(arr.count > 0 ? arr[0] : nil, viewWidth)
            py = number.parsePercent(arr.count > 1 ? arr[1] : nil, viewHeight)
        }
        else if let obj = boxLayoutOptionBag(positionExpr) {
            // upstream box-layout: seed width/height then `getLayoutRect`. align/vAlign are cleared.
            var boxLayoutPosition = obj
            boxLayoutPosition["width"] = width
            boxLayoutPosition["height"] = height
            let layoutRect = layout.getLayoutRect(
                boxLayoutPosition, LayoutRect(0, 0, viewWidth, viewHeight)
            )
            px = layoutRect.x
            py = layoutRect.y
            align = nil
            // When positionExpr is left/top/right/bottom,
            // align and verticalAlign will not work.
            vAlign = nil
        }
        // Specify tooltip position by string 'top' 'bottom' 'left' 'right' around graphic element
        // upstream: `else if (isString(positionExpr) && el)` — gated on `rect` here, see the note
        //   above (`el.getBoundingRect()` is Optional in this port and nil on the Element base).
        else if let positionStr = positionExpr as? String, let rect = rect {
            let pos = calcTooltipPosition(
                positionStr, rect, contentSize, number.optionNumber(tooltipModel.get("borderWidth")) ?? 0
            )
            px = pos[0]
            py = pos[1]
        }
        else {
            // upstream `refixTooltipPosition(x, y, content, viewW, viewH, align ? null : 20, vAlign ? null : 20)`:
            //   flip to the other side of the pointer when the box would overflow the right/bottom edge.
            //   The horizontal/vertical gap is suppressed when the corresponding align is set.
            if align == nil {
                let gapH: Double = 20
                // Add extra 2 pixels (float:right values wrap when the right edge hugs the viewport).
                if px + width + gapH + 2 > viewWidth {
                    px -= width + gapH
                }
                else {
                    px += gapH
                }
            }
            if vAlign == nil {
                let gapV: Double = 20
                if py + height + gapV > viewHeight {
                    py -= height + gapV
                }
                else {
                    py += gapV
                }
            }
        }

        // upstream: align && (x -= isCenterAlign ? w/2 : align==='right' ? w : 0)
        if let align = align {
            px -= isCenterAlign(align) ? width / 2 : (align == "right" ? width : 0)
        }
        if let vAlign = vAlign {
            py -= isCenterAlign(vAlign) ? height / 2 : (vAlign == "bottom" ? height : 0)
        }

        // upstream `confineTooltipPosition`, gated by `shouldTooltipConfine`: keep the box inside the view.
        if shouldTooltipConfine(tooltipModel) {
            px = min(px + width, viewWidth) - width
            py = min(py + height, viewHeight) - height
            px = max(px, 0)
            py = max(py, 0)
        }

        content.moveTo(px, py)
    }

    // FIXME
    // Should we remove this but leave this to user?
    // an index out of range is `undefined` upstream and nil here. Values are compared with
    //   `tooltipStrictEquals`. The data items are values here, so they are compared by content, not by identity.
    private func _updateContentNotChangedOnAxis(
        _ dataByCoordSys: [DataByCoordSys],
        _ cbParamsList: [TooltipCallbackDataParams]
    ) -> Bool {
        let lastCoordSys = self._lastDataByCoordSys
        let lastCbParamsList = self._cbParamsList
        // upstream: let contentNotChanged = !!lastCoordSys && lastCoordSys.length === dataByCoordSys.length;
        var contentNotChanged = lastCoordSys != nil
            && lastCoordSys?.count == dataByCoordSys.count

        // upstream: contentNotChanged && each(lastCoordSys, (lastItemCoordSys, indexCoordSys) => {
        if contentNotChanged, let lastCoordSys = lastCoordSys {
            for (indexCoordSys, lastItemCoordSys) in lastCoordSys.enumerated() {
                let lastDataByAxis = lastItemCoordSys.dataByAxis
                // upstream: const thisItemCoordSys = dataByCoordSys[indexCoordSys] || {} as DataByCoordSys;
                let thisDataByAxis = indexCoordSys < dataByCoordSys.count
                    ? dataByCoordSys[indexCoordSys].dataByAxis
                    : []
                contentNotChanged = contentNotChanged && lastDataByAxis.count == thisDataByAxis.count

                // upstream: contentNotChanged && each(lastDataByAxis, (lastItem, indexAxis) => {
                if contentNotChanged {
                    for (indexAxis, lastItem) in lastDataByAxis.enumerated() {
                        // upstream: const thisItem = thisDataByAxis[indexAxis] || {} as DataByAxis;
                        let thisItem: DataByAxis? = indexAxis < thisDataByAxis.count
                            ? thisDataByAxis[indexAxis]
                            : nil
                        let lastIndices = lastItem.seriesDataIndices
                        let newIndices = thisItem?.seriesDataIndices ?? []

                        contentNotChanged = contentNotChanged
                            && tooltipStrictEquals(lastItem.value, thisItem?.value)
                            && lastItem.axisType == thisItem?.axisType
                            && lastItem.axisId == thisItem?.axisId
                            && lastIndices.count == newIndices.count

                        // upstream: contentNotChanged && each(lastIndices, (lastIdxItem, j) => {
                        if contentNotChanged {
                            for (j, lastIdxItem) in lastIndices.enumerated() {
                                let newIdxItem = newIndices[j]   // counts are equal here
                                contentNotChanged = contentNotChanged
                                    && lastIdxItem.seriesIndex == newIdxItem.seriesIndex
                                    && lastIdxItem.dataIndex == newIdxItem.dataIndex
                            }
                        }

                        // check is cbParams data value changed
                        //   (upstream indexes BOTH lists by `seriesIndex`, not by push order — kept
                        //   verbatim; an out-of-range read is `undefined` there and nil here, and the
                        //   `if (cbParams && lastCbParams && …)` guard skips it either way.)
                        if let lastCbParamsList = lastCbParamsList {
                            for idxItem in lastItem.seriesDataIndices {
                                // `seriesIndex` is a `Double` (a JS `number`); a plain `Int(_:)` would
                                //   TRAP on NaN/±inf (PORTING.md §12) where JS just reads `undefined`.
                                guard let seriesIdx = asIntOrNil(idxItem.seriesIndex) else { continue }
                                let cbParams = elementAtOrNil(cbParamsList, seriesIdx)
                                let lastCbParams = elementAtOrNil(lastCbParamsList, seriesIdx)
                                if let cbParams = cbParams, let lastCbParams = lastCbParams,
                                   !tooltipStrictEquals(lastCbParams.data, cbParams.data) {
                                    contentNotChanged = false
                                }
                            }
                        }
                    }
                }
            }
        }

        self._lastDataByCoordSys = dataByCoordSys
        self._cbParamsList = cbParamsList

        return contentNotChanged
    }

    private func _hide(_ dispatchAction: (Payload) -> Void) {
        // Do not directly hideLater here, because this behavior may be prevented
        // in dispatchAction when showTip is dispatched.

        // FIXME
        // duplicated hideTip if manuallyHideTip is called from dispatchAction.
        self._lastDataByCoordSys = nil
        self._cbParamsList = nil
        var hideTip = Payload(type: "hideTip")
        hideTip.other["from"] = self.uid
        dispatchAction(hideTip)
    }

    public override func dispose(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        guard let tooltipContent = self._tooltipContent else {
            return
        }
        // upstream lets the timers run, which then find `_tooltipContent` null.
        self._showTimout?.cancel()
        self._showTimout = nil
        self._refreshUpdateTimeout?.cancel()
        self._refreshUpdateTimeout = nil
        tooltipContent.dispose()
        globalListener.unregister("itemTooltip", api)

        self._tooltipContent = nil
        self._tooltipModel = nil
        self._lastDataByCoordSys = nil
        self._cbParamsList = nil
    }

    // for tests and hosts, not in upstream.
    /// The text element of the tooltip box, nil until there was something to show.
    public var contentEl: ZRText? { return _tooltipContent?.el }
    /// Whether the tooltip box is shown (upstream `_tooltipContent.isShow()`).
    public func isShown() -> Bool { return _tooltipContent?.isShow() ?? false }
}

// upstream: function makeDispatchAction(payload, api)
private func makeDispatchAction(_ payload: Payload, _ api: ExtensionAPI) -> (Payload) -> Void {
    return (payload.other["dispatchAction"] as? (Payload) -> Void)
        ?? { [weak api] payload in api?.dispatchAction(payload) }
}

// upstream's `DataModel` is any `Model` that mixes in `DataFormatMixin`. `getData`, `getDataParams` and
//   `formatTooltip` are methods of its classes here, not of a common protocol, so the classes are told apart.
private enum TooltipDataModel {
    case series(SeriesModel)
    case marker(MarkerModel)
    case timeline(SliderTimelineModel)

    /// upstream: ecData.dataModel || seriesModel
    init?(_ dataModel: DataModel?, _ seriesModel: SeriesModel?) {
        if let markerModel = dataModel as? MarkerModel { self = .marker(markerModel) }
        else if let timelineModel = dataModel as? SliderTimelineModel { self = .timeline(timelineModel) }
        else if let seriesModel = (dataModel as? SeriesModel) ?? seriesModel { self = .series(seriesModel) }
        else { return nil }
    }

    var model: ComponentModel {
        switch self {
        case .series(let m): return m
        case .marker(let m): return m
        case .timeline(let m): return m
        }
    }

    var name: String { return model.name }

    func getData(_ dataType: SeriesDataType?) -> SeriesData {
        switch self {
        case .series(let m): return m.getData(dataType)
        case .marker(let m): return m.getData(dataType)
        case .timeline(let m): return m.getData(dataType)
        }
    }

    func getDataParams(_ dataIndex: Double, _ dataType: SeriesDataType?) -> CallbackDataParams {
        switch self {
        case .series(let m): return m.getDataParams(dataIndex, dataType)
        case .marker(let m): return m.getDataParams(dataIndex, dataType)
        case .timeline(let m): return m.getDataParams(dataIndex, dataType)
        }
    }

    func formatTooltip(_ dataIndex: Double, _ multipleSeries: Bool, _ dataType: SeriesDataType?) -> TooltipFormatResult? {
        switch self {
        case .series(let m): return m.formatTooltip(dataIndex, multipleSeries, dataType)
        case .marker(let m): return m.formatTooltip(dataIndex, multipleSeries, dataType?.rawValue)
        case .timeline(let m): return m.formatTooltip(dataIndex)
        }
    }
}

// upstream: valueFormatter ? extend({ valueFormatter }, frag) : frag
//   a fragment is an object that was created for this tooltip, so it is changed instead of copied.
private func extendWithValueFormatter(
    _ frag: TooltipMarkupBlockFragment, _ valueFormatter: Any?
) -> TooltipMarkupBlockFragment {
    if frag.valueFormatter == nil {
        frag.valueFormatter = resolveValueFormatterFunction(valueFormatter)
    }
    return frag
}

// not in upstream. A JS function can be called with any arguments, whereas a Swift closure in an option has
//   exactly one type and `as?` does not convert it. So the types that a user is likely to write are accepted.
private func resolveValueFormatterFunction(_ formatter: Any?) -> TooltipValueFormatter? {
    guard let formatter = formatter, util.isFunction(formatter) else { return nil }

    func value(_ v: Any?) -> Any { return v ?? NSNull() }
    if let f = formatter as? TooltipValueFormatter { return f }
    if let f = formatter as? (Any, Double) -> String { return { v, idx in f(value(v), Double(idx ?? 0)) } }
    if let f = formatter as? (Any?, Double) -> String { return { v, idx in f(v, Double(idx ?? 0)) } }
    if let f = formatter as? (Any, Int) -> String { return { v, idx in f(value(v), idx ?? 0) } }
    if let f = formatter as? (Any?, Int) -> String { return { v, idx in f(v, idx ?? 0) } }
    if let f = formatter as? (Any?, Int?) -> String { return { v, idx in f(v, idx) } }
    if let f = formatter as? (Any) -> String { return { v, _ in f(value(v)) } }
    if let f = formatter as? (Any?) -> String { return { v, _ in f(v) } }
    if let f = formatter as? (Double) -> String { return { v, _ in f(number.numberCoerce(v)) } }
    log.error(
        "tooltip.valueFormatter has an unsupported type: \(type(of: formatter)). Use (Any, Double) -> String.", true
    )
    return nil
}

// upstream reads `payload.tooltip` as `ComponentItemTooltipOption<unknown>`. Here it is an option bag or a string.
private func componentItemTooltipOption(_ tooltip: Any?) -> ComponentItemTooltipOption<Any>? {
    if let content = tooltip as? String, !content.isEmpty {
        var common = CommonTooltipOption<Any>()
        // Fixed formatter
        common.formatter = content
        // when `tooltipConfig.option` is a string rather than an object,
        // we can't know if the content needs to be encoded
        // for the sake of security, encode it by default.
        return ComponentItemTooltipOption(
            common: common, content: content, encodeHTMLContent: true, formatterParams: nil
        )
    }
    guard let bag = tooltip as? [String: Any] else { return nil }
    return ComponentItemTooltipOption(
        common: commonTooltipOptionFromOptionBag(bag),
        content: bag["content"] as? String,
        encodeHTMLContent: number.jsTruthy(bag["encodeHTMLContent"]),
        formatterParams: bag["formatterParams"] as? ComponentItemTooltipLabelFormatterParams
    )
}

// ----------------------------------------------------------------------------
// asIntOrNil — a NON-TRAPPING `Int(someDouble)`. `AxisTriggerDataIndex.seriesIndex`/`dataIndex` are
//   `Double` (a JS `number`), and `Int(Double.nan)` / `Int(±.infinity)` / an out-of-Int64-range value is
//   a runtime SIGTRAP in Swift, not a nil (PORTING.md §12 — do not mirror upstream's optimistic typing
//   with a construct that can crash). JS would just index with a non-integer key and get `undefined`,
//   which is what a nil result reproduces at the call site.
// ----------------------------------------------------------------------------
private func asIntOrNil(_ v: Double) -> Int? {
    return Int(exactly: v.rounded())
}

// ----------------------------------------------------------------------------
// jsBoolOrNil — is this value a JS BOOLEAN (and which one), as opposed to a number that merely happens
//   to be 0 or 1? A plain `v as? Bool` cannot answer that: Foundation conditionally bridges an
//   `NSNumber` holding 0/1 to `Bool`, so a numeric datum coming out of a bridged NSArray/NSDictionary
//   (JSON / plist-sourced series data — exactly what `getRawDataItem` can hand back) would read as a
//   boolean and never reach a numeric comparison. The CFBoolean type id is the reliable discriminator.
// ----------------------------------------------------------------------------
private func jsBoolOrNil(_ v: Any?) -> Bool? {
    if let n = v as? NSNumber {
        return CFGetTypeID(n) == CFBooleanGetTypeID() ? n.boolValue : nil
    }
    return v as? Bool
}

// ----------------------------------------------------------------------------
// `arr[i]` with a JS out-of-range read (-> `undefined` -> nil). Upstream `_updateContentNotChangedOnAxis`
//   indexes `cbParamsList` by SERIES INDEX, which may exceed its length; JS yields `undefined` and the
//   guard below skips the comparison, where Swift would trap.
// ----------------------------------------------------------------------------
private func elementAtOrNil<T>(_ arr: [T], _ i: Int) -> T? {
    return (i >= 0 && i < arr.count) ? arr[i] : nil
}

// ----------------------------------------------------------------------------
// tooltipStrictEquals — upstream `a === b` for the value kinds `_updateContentNotChangedOnAxis` compares
//   (a `ScaleDataValue` axis value: number | string | Date; and a raw data item: number | string | array
//   | object). Same-type only, exactly like JS (mixed types are never `===`).
//   note (divergence, LANGUAGE constraint): JS `===` on two objects is REFERENCE identity. A raw
//     data item is a Swift VALUE here (an `[Any]` row, a `[String: Any]` bag), for which identity is
//     unrepresentable, so those arms compare STRUCTURALLY (element/key-wise, recursively). Class
//     instances still compare by `===`, matching upstream exactly. The structural arms are strictly more
//     permissive than upstream — i.e. they can only say "unchanged" where upstream (holding the same
//     stored item, hence the same reference) also says "unchanged".
//   `jsStrictEquals` (data/helper/dataValueHelper.swift) covers fewer kinds of values.
// ----------------------------------------------------------------------------
private func tooltipStrictEquals(_ a: Any?, _ b: Any?) -> Bool {
    switch (a, b) {
    case (nil, nil): return true
    case (nil, _), (_, nil): return false
    default: break
    }
    // string === string
    if let sa = a as? String { return (b as? String) == sa }
    if b is String { return false }
    // boolean === boolean. Tested BEFORE the numeric arm, but via `jsBoolOrNil` (NOT `as? Bool`, which a
    //   bridged NSNumber holding 0/1 also satisfies — that would divert a numeric datum into this arm).
    //   Only a boolean-vs-boolean pair is decided here; a boolean vs anything else is `false` in JS
    //   (`true === 1` is false), and two NON-booleans fall through to the numeric arm untouched.
    let boolA = jsBoolOrNil(a)
    let boolB = jsBoolOrNil(b)
    if boolA != nil || boolB != nil {
        if let boolA = boolA, let boolB = boolB { return boolA == boolB }
        return false
    }
    // number === number (Int/Double/NSNumber all read as a Double here)
    if let na = number.optionNumber(a), let nb = number.optionNumber(b) { return na == nb }
    if number.optionNumber(a) != nil || number.optionNumber(b) != nil { return false }
    // Date === Date  (a `ScaleDataValue` arm; JS compares Date OBJECTS by reference, but a Swift `Date`
    //   is a value — same divergence as the collection arms below)
    if let da = a as? Date { return (b as? Date) == da }
    // structural arms (see the note above) — tested BEFORE the class arm so a data item that IS a
    //   collection (including a bridged NSArray/NSDictionary) compares by content, not by box identity.
    if let aa = a as? [Any], let bb = b as? [Any] {
        if aa.count != bb.count { return false }
        for i in 0..<aa.count where !tooltipStrictEquals(aa[i], bb[i]) { return false }
        return true
    }
    if let ad = a as? [String: Any], let bd = b as? [String: Any] {
        if ad.count != bd.count { return false }
        for (k, v) in ad where !tooltipStrictEquals(v, bd[k]) { return false }
        return true
    }
    // object === object → reference identity when both really ARE class instances (upstream verbatim).
    if let ao = a, let bo = b, type(of: ao) is AnyClass, type(of: bo) is AnyClass {
        return (ao as AnyObject) === (bo as AnyObject)
    }
    return false
}

// upstream:
//   type TooltipableOption = { tooltip?: CommonTooltipOption<unknown> };
//   type TooltipModelOptionCascade = Model<TooltipableOption> | CommonTooltipOption<unknown> | string;
//   (TooltipView.ts:1063-1067) — an untagged union of a `Model`, a raw tooltip OPTION, or the shorthand
//   string. In this port an option object IS the `[String: Any]` bag, so the union is carried as `Any`
//   and discriminated by `as?` exactly where upstream discriminates by `instanceof` / `isString`
//   (PORTING.md §9: an untagged union normally becomes a tagged enum — here the arms are already
//   distinguishable at runtime and upstream's own code is a chain of runtime type tests, so the
//   dynamic form keeps the body byte-comparable).
private typealias TooltipModelOptionCascade = Any

/**
 * From top to bottom. (the last one should be globalTooltipModel);
 */
// upstream `buildTooltipModel` (TooltipView.ts:1071). Cascades the tooltip option layers into a `Model`
//   chain whose `.get(...)` resolves from the most specific layer down to the global tooltip option
//   (and, when `defaultTooltipOption` is given, to that BELOW the global one — its only upstream user is
//   `positionDefault`, so an explicitly configured `position` at any layer still wins).
private func buildTooltipModel(
    _ modelCascade: [TooltipModelOptionCascade?],
    _ globalTooltipModel: TooltipModel,
    _ defaultTooltipOption: [String: Any]? = nil
) -> Model {
    // Last is always tooltip model.
    let ecModel = globalTooltipModel.ecModel
    var resultModel: Model

    if let defaultTooltipOption = defaultTooltipOption {
        resultModel = Model(defaultTooltipOption, ecModel, ecModel)
        resultModel = Model(globalTooltipModel.option, resultModel, ecModel)
    }
    else {
        resultModel = globalTooltipModel
    }

    var i = modelCascade.count - 1
    while i >= 0 {
        var tooltipOpt: Any? = modelCascade[i]
        if tooltipOpt != nil {
            if let modelOpt = tooltipOpt as? Model {
                tooltipOpt = modelOpt.get("tooltip", true)
            }
            // In each data item tooltip can be simply write:
            // {
            //  value: 10,
            //  tooltip: 'Something you need to know'
            // }
            if let stringOpt = tooltipOpt as? String {
                tooltipOpt = ["formatter": stringOpt]
            }
            if let tooltipOpt = tooltipOpt {
                resultModel = Model(tooltipOpt, resultModel, ecModel)
            }
        }
        i -= 1
    }

    return resultModel
}

// note (adaptation, NOT an upstream function — nothing to grep for upstream). Upstream's
//   `ecData.tooltipConfig.option` is already a plain JS object, so `buildTooltipModel` can drop it
//   straight into a `new Model(...)`. In THIS port it is the statically-typed
//   `ComponentItemTooltipOption<Any>` struct (util/innerStore.swift's `ECData.TooltipConfig`,
//   util/types.swift), while `Model` reads a `[String: Any]` option bag — so the struct is projected
//   field-for-field back onto the bag. This is the exact INVERSE of `commonTooltipOptionFromOptionBag`
//   (util/graphic.swift), which `setTooltipConfig` uses to get INTO the struct; the two must stay in
//   sync. A `nil` field is OMITTED (not stored as an `Any`-boxed `Optional.none`) so `Model._doGet`
//   falls through to the parent layer, which is what an absent/`undefined` JS key does.
private func componentItemTooltipOptionBag(_ opt: ComponentItemTooltipOption<Any>) -> [String: Any] {
    var bag = commonTooltipOptionBag(opt.common)
    if let v = opt.content { bag["content"] = v }
    if let v = opt.encodeHTMLContent { bag["encodeHTMLContent"] = v }
    // The `formatterParams` STRUCT itself is stored: `_showComponentItemTooltip` reads it back with
    //   `as? ComponentItemTooltipLabelFormatterParams`. Swift structs are values, so the read IS
    //   upstream's `clone(...)` ("Avoid users modify it.", TooltipView.ts:792).
    if let v = opt.formatterParams { bag["formatterParams"] = v }
    return bag
}

// The `CommonTooltipOption<T>` half of `componentItemTooltipOptionBag` (same note). Field order
//   follows the struct declaration in util/types.swift, which follows upstream's interface.
private func commonTooltipOptionBag(_ o: CommonTooltipOption<Any>) -> [String: Any] {
    var bag: [String: Any] = [:]
    if let v = o.show { bag["show"] = v }
    if let v = o.triggerOn { bag["triggerOn"] = v }
    if let v = o.alwaysShowContent { bag["alwaysShowContent"] = v }
    if let v = o.formatter { bag["formatter"] = v }
    if let v = o.valueFormatter { bag["valueFormatter"] = v }
    if let v = o.position { bag["position"] = v }
    if let v = o.confine { bag["confine"] = v }
    if let v = o.align { bag["align"] = v.rawValue }
    if let v = o.verticalAlign { bag["verticalAlign"] = v.rawValue }
    if let v = o.showDelay { bag["showDelay"] = v }
    if let v = o.hideDelay { bag["hideDelay"] = v }
    if let v = o.transitionDuration { bag["transitionDuration"] = v }
    if let v = o.enterable { bag["enterable"] = v }
    if let v = o.displayTransition { bag["displayTransition"] = v }
    if let v = o.backgroundColor { bag["backgroundColor"] = v }
    if let v = o.borderColor { bag["borderColor"] = v }
    if let v = o.borderRadius { bag["borderRadius"] = v }
    if let v = o.borderWidth { bag["borderWidth"] = v }
    if let v = o.shadowBlur { bag["shadowBlur"] = v }
    if let v = o.shadowColor { bag["shadowColor"] = v }
    if let v = o.shadowOffsetX { bag["shadowOffsetX"] = v }
    if let v = o.shadowOffsetY { bag["shadowOffsetY"] = v }
    if let v = o.padding { bag["padding"] = v }
    if let v = o.extraCssText { bag["extraCssText"] = v }
    if let v = o.textStyle { bag["textStyle"] = v }
    return bag
}

// upstream `calcTooltipPosition` (TooltipView.ts:1168): place the tooltip box around the hovered
//   graphic element's (already transformed) bounding `rect` for the STRING `position` keywords.
//   `position` is `TooltipOption['position']` upstream, narrowed to the builtin keyword string here —
//   any other string falls through the switch with x/y left at 0, exactly like upstream.
private func calcTooltipPosition(
    _ position: TooltipBuiltinPosition,
    _ rect: RectLike,
    _ contentSize: [Double],
    _ borderWidth: Double
) -> [Double] {
    let domWidth = contentSize.count > 0 ? contentSize[0] : 0
    let domHeight = contentSize.count > 1 ? contentSize[1] : 0
    let offset = ceil(2.0.squareRoot() * borderWidth) + 8   // upstream: Math.ceil(Math.SQRT2 * borderWidth) + 8
    var x: Double = 0
    var y: Double = 0
    let rectWidth = rect.width
    let rectHeight = rect.height
    switch position {
    case "inside":
        x = rect.x + rectWidth / 2 - domWidth / 2
        y = rect.y + rectHeight / 2 - domHeight / 2
    case "top":
        x = rect.x + rectWidth / 2 - domWidth / 2
        y = rect.y - domHeight - offset
    case "bottom":
        x = rect.x + rectWidth / 2 - domWidth / 2
        y = rect.y + rectHeight + offset
    case "left":
        x = rect.x - domWidth - offset
        y = rect.y + rectHeight / 2 - domHeight / 2
    case "right":
        x = rect.x + rectWidth + offset
        y = rect.y + rectHeight / 2 - domHeight / 2
    default:
        break   // upstream: no default case — x/y stay 0.
    }
    return [x, y]
}

// upstream's `isObject(positionExpr)` arm, adapted: a box-layout `position` is an `[String: Any]` option
//   bag in this port, but the `TooltipPositionCallback` return union also names the TYPED
//   `TooltipBoxLayoutOption` (util/types.swift). Normalize both into the bag `layout.getLayoutRect` reads.
//   Returns nil when `positionExpr` is neither (upstream: the `isObject` test failed).
// SEE ALSO `boxLayoutParamsToDict(_ p: BoxLayoutOptionMixin)` in component/visualMap/VisualMapView.swift —
//   the same typed-struct→layout-bag normalization for the OTHER box-layout struct. Do not add a third
//   copy; if a third consumer appears, hoist both next to `layout.getLayoutRect` (util/layout.swift).
private func boxLayoutOptionBag(_ positionExpr: Any?) -> [String: Any]? {
    if let bag = positionExpr as? [String: Any] {
        return bag
    }
    if let opt = positionExpr as? TooltipBoxLayoutOption {
        var bag: [String: Any] = [:]
        if let v = opt.top { bag["top"] = v }
        if let v = opt.left { bag["left"] = v }
        if let v = opt.right { bag["right"] = v }
        if let v = opt.bottom { bag["bottom"] = v }
        return bag
    }
    return nil
}

// Unwrap the ported `TopLevelFormatterParams` enum (upstream's `TooltipCallbackDataParams |
//   TooltipCallbackDataParams[]` union) into the `TooltipPositionCallbackParams` (= `Any`) arm a
//   `position` CALLBACK is spelled against: the SINGLE params bag on the item path, the per-series LIST
//   on the axis path — precisely the value upstream passes as the callback's 2nd argument.
private func positionCallbackParams(_ params: TopLevelFormatterParams) -> TooltipPositionCallbackParams {
    switch params {
    case .single(let one): return one
    case .multiple(let list): return list
    // The COMPONENT-item path passes its `formatterParams` object through unchanged, exactly as
    //   upstream does (the same value it hands the `formatter`).
    case .component(let one): return one
    }
}

// upstream: `coordSys && coordSys.model`. A polar or a single axis is both the coordinate system and its master, here
//   it conforms to the protocol of the master only.
private func modelOfCoordinateSystem(_ coordSys: Any?) -> ComponentModel? {
    return (coordSys as? CoordinateSystem)?.model ?? (coordSys as? CoordinateSystemMaster)?.model
}

// upstream `isCenterAlign` (TooltipView.ts:1205).
private func isCenterAlign(_ align: String) -> Bool {
    return align == "center" || align == "middle"
}

// upstream `shouldTooltipConfine` (component/tooltip/helper.ts:27): honour the explicit `confine`
//   option, else confine only when the authored renderMode is richText. The native drawing transport
//   is ZRText, but Web `auto` resolves to HTML and must retain HTML's default `confine: false` semantics.
private func shouldTooltipConfine(_ tooltipModel: Model) -> Bool {
    if let confine = tooltipModel.get("confine"), !util.isNull(confine) {
        return number.jsTruthy(confine)
    }
    // In richText mode, the outside part can not be visible.
    return tooltipModel.get("renderMode") as? String == "richText"
}

// Bridge the typed `CallbackDataParams` to the dynamic `[String: Any]` bag `formatTpl` reads by
//   `$vars` (mirrors the private `callbackDataParamsToTplParam` in model/mixin/dataFormat.swift).
private func tplParamFromDataParams(_ params: CallbackDataParams) -> [String: Any] {
    var tplParam: [String: Any] = [:]
    tplParam["$vars"] = params.vars
    tplParam["seriesName"] = params.seriesName
    tplParam["name"] = params.name
    tplParam["value"] = params.value
    if let percent = params.percent {
        tplParam["percent"] = percent
    }
    // NOTE: no `marker` entry — `formatTpl` only ever reads the keys listed under `$vars` (util/
    //   format.swift), and `getDataParams` sets `$vars = [seriesName, name, value]` (+ `percent` for
    //   pie/funnel). A `{marker}` token in a STRING formatter is left verbatim upstream too.
    return tplParam
}

// `format.formatTpl` takes upstream's `TplFormatterParam | TplFormatterParam[]` as a dynamic `Any`;
//   unwrap the params union into the matching shape (one bag for trigger:'item', the list of bags for
//   trigger:'axis' — upstream substitutes `{a0}`/`{b1}`/… per series from exactly that array).
private func tplParamFromFormatterParams(_ params: TopLevelFormatterParams) -> Any {
    switch params {
    case .single(let params):
        return tplParamFromDataParams(params)
    case .multiple(let params):
        return params.map(tplParamFromDataParams)
    case .component(let params):
        return tplParamFromComponentItemFormatterParams(params)
    }
}

// The COMPONENT-item counterpart of `tplParamFromDataParams`: upstream passes the plain
//   `formatterParams` object (`{componentType, name, $vars, ...formatterParamsExtra}`) straight to
//   `formatTpl`, which reads `$vars` and looks each listed key up ON THAT OBJECT. The port's typed
//   struct is flattened back to that bag — `other` FIRST so the declared fields cannot be shadowed by a
//   stray extra key (upstream's `setTooltipConfig` refuses to overwrite an own key: `if (!hasOwn(
//   formatterParams, key))`, util/graphic.ts:702).
private func tplParamFromComponentItemFormatterParams(
    _ params: ComponentItemTooltipLabelFormatterParams
) -> [String: Any] {
    var tplParam: [String: Any] = params.other
    tplParam["componentType"] = params.componentType
    tplParam["name"] = params.name
    tplParam["$vars"] = params.vars
    return tplParam
}

/**
 * Find target component by payload like:
 * ```js
 * { legendId: 'some_id', name: 'xxx' }
 * { toolboxIndex: 1, name: 'xxx' }
 * { geoName: 'some_name', name: 'xxx' }
 * ```
 * PENDING: at present only
 *
 * If not found, return null/undefined.
 */
private func findComponentReference(
    _ payload: Payload,
    _ ecModel: GlobalModel,
    _ api: ExtensionAPI
) -> (componentMainType: ComponentMainType, componentIndex: Double, el: Element)? {
    let queryOptionMap = model.preParseFinder(payload.other).queryOptionMap
    // upstream takes the first key of the payload. A Swift dictionary has no order, so the keys are sorted.
    guard let componentMainType = queryOptionMap.keys().sorted().first, componentMainType != "series",
          let queryOption = queryOptionMap.get(componentMainType) else {
        return nil
    }

    let queryResult = model.queryReferringComponents(
        ecModel,
        componentMainType,
        queryOption,
        QueryReferringOpt(useDefault: false, enableAll: false, enableNone: false)
    )
    guard let cmptModel = queryResult.models.first else {
        return nil
    }

    guard let view = api.getViewOfComponentModel(cmptModel) else { return nil }
    let payloadName = payload.other["name"].map { number.jsString($0) }
    var el: Element?
    view.group.traverse { subEl in
        if let tooltipConfig = innerStore.getECData(subEl).tooltipConfig, tooltipConfig.name == payloadName {
            el = subEl
            return true // stop
        }
        return false
    }

    guard let el = el else { return nil }
    return (componentMainType, cmptModel.componentIndex, el)
}

// ============================================================================
// Action registration — ported from install.ts (showTip / hideTip).
// ============================================================================
private let tooltipNoopAction: ActionHandler = { _, _, _ in nil }

/// Called by `ECharts.installOnce`.
public func installTooltipActions(_ registers: EChartsExtensionInstallRegisters) {
    _ = registers   // `registerAction` is a function of the module here.

    /**
     * @action
     * @property {string} type
     * @property {number} seriesIndex
     * @property {number} dataIndex
     * @property {number} [x]
     * @property {number} [y]
     */
    var showTip = ActionInfo(type: "showTip")
    showTip.event = "showTip"
    showTip.update = "tooltip:manuallyShowTip"
    registerAction(showTip, tooltipNoopAction)

    var hideTip = ActionInfo(type: "hideTip")
    hideTip.event = "hideTip"
    hideTip.update = "tooltip:manuallyHideTip"
    registerAction(hideTip, tooltipNoopAction)
}

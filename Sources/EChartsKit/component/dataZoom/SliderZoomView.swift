// Ported from echarts/src/component/dataZoom/SliderZoomView.ts — keep in sync with upstream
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

// upstream imports mapping:
//   import * as graphic from '../../util/graphic';           -> ZRenderKit `Rect` / `Group` / `Text`(ZRText) used directly;
//        the transform helpers are file-private copies at the bottom.
//   import DataZoomView from './DataZoomView';               -> `DataZoomView` is a thin base whose `render` only
//        caches `this.dataZoomModel / ecModel / api`. This class has a typed `dataZoomModel` of its own, so those
//        three fields + that caching are inlined here (see `super`-equivalent at the top of `render`) and
//        `SliderZoomView` extends `ComponentView` directly.
//   import { linearMap, asc, parsePercent, round } from '../../util/number';  -> `number.*`
//   import * as layout from '../../util/layout';             -> `layout.*` (util/layout.swift; getLayoutRect/getBoxLayoutParams/createBoxLayoutReference)
//   import { createSymbol, symbolBuildProxies } from '../../util/symbol';     -> `symbol.createSymbol` / `symbol.symbolBuildProxies`
//   import { createTextStyle } from '../../label/labelStyle';                 -> module-internal `createTextStyle` (AxisBuilder.swift)
//   import { enableHoverEmphasis } from '../../util/states';                  -> `states.enableHoverEmphasis`
//   import tokens from '../../visual/tokens';                                 -> `tokens`
//   import { isOrdinalScale, isTimeScale } from '../../scale/helper';         -> `helper.isOrdinalScale` / `helper.isTimeScale`
//   import { getAxisMainType, collectReferCoordSysModelInfo, getAlignTo } from './helper'; -> dataZoomHelper.swift
//   import * as throttle from '../../util/throttle';         -> `throttleUtil` (util/throttle.swift)
//   import sliderMove from '../helper/sliderMove';           -> `sliderMove` (component/helper/sliderMove.swift)

// Constants
private let DEFAULT_FRAME_BORDER_WIDTH: Double = 1
private let DEFAULT_FILLER_SIZE: Double = 30
private let DEFAULT_MOVE_HANDLE_SIZE: Double = 7
private let HORIZONTAL = "horizontal"
private let VERTICAL = "vertical"
private let LABEL_GAP: Double = 5
// const SHOW_DATA_SHADOW_SERIES_TYPE = ['line', 'bar', 'candlestick', 'scatter'];  -> see `_prepareDataShadowInfo`

// upstream: interface Displayables { sliderGroup; handles; handleLabels; dataShadowSegs; filler;
//   brushRect; moveHandle; moveHandleIcon; moveZone; }
//   Modeled as a `final class` (reference bag) of optionals so `render` can populate incrementally.
public final class SliderZoomDisplayables {
    public var sliderGroup: Group?
    // [coord of the first handle, coord of the second handle]
    // A `Path`, or a `ZRImage` for an `image://` icon.
    public var handles: [Displayable?] = [nil, nil]
    public var handleLabels: [ZRText?] = [nil, nil]
    public var filler: Rect?
    public var panel: Rect?               // upstream: the transparent `clickPanel` (over shadow, below handles).
    public var moveHandle: Rect?
    public var moveHandleIcon: Displayable?
    public var moveZone: Rect?
    public var brushRect: Rect?          // brush-select rubber band (upstream Displayables.brushRect).
    // The 3 shadow segment groups (unselected-left / selected / unselected-right); each clipped in _updateView.
    public var dataShadowSegs: [Group] = []
    public init() {}
}

// class SliderZoomView extends DataZoomView (extends ComponentView)
open class SliderZoomView: ComponentView {

    // upstream: private _showDataInfo(isEmphasis?) — toggle the handle-label visibility (dragging counts as
    //   emphasis unless emphasisShow is false) and highlight/dim the move handle.
    // @param isEmphasis true: show, false: hide
    func _showDataInfo(_ isEmphasis: Bool) {
        // const handleLabel = this.dataZoomModel.get('handleLabel') || {};
        let handleLabel = (self.dataZoomModel.get("handleLabel") as? [String: Any]) ?? [:]
        let normalShow = number.jsTruthy(handleLabel["show"])
        let emphasisHandleLabel = self.dataZoomModel.getModel(["emphasis", "handleLabel"])
        let emphasisShow = number.jsTruthy(emphasisHandleLabel.get("show"))
        // Dragging is considered as emphasis, unless emphasisShow is false.
        let toShow = (isEmphasis || self._dragging) ? emphasisShow : normalShow
        let displayables = self._displayables
        displayables.handleLabels[0]?.invisible = !toShow
        displayables.handleLabels[0]?.markRedraw()
        displayables.handleLabels[1]?.invisible = !toShow
        displayables.handleLabels[1]?.markRedraw()

        // Highlight move handle.
        if let moveHandle = displayables.moveHandle {
            if toShow {
                self.api.enterEmphasis(moveHandle, 1)
            }
            else {
                self.api.leaveEmphasis(moveHandle, 1)
            }
        }
    }

    // upstream: private _onOverDataInfoTriggerArea(isOver): void — hover over a handle / moveZone flips the
    //   data-info trigger flag and shows/hides the handle labels accordingly.
    private func _onOverDataInfoTriggerArea(_ isOver: Bool) {
        self._isOverDataInfoTriggerArea = isOver
        self._showDataInfo(isOver)
    }

    // static type = 'dataZoom.slider'; type = SliderZoomView.type;
    public static let type = "dataZoom.slider"
    open var type: String { return SliderZoomView.type }

    // ---- inlined from DataZoomView ----
    // upstream DataZoomView declares: dataZoomModel; ecModel; api; and its `render` caches all three.
    public var dataZoomModel: SliderZoomModel!
    public var ecModel: GlobalModel!
    public var api: ExtensionAPI!

    public internal(set) var _displayables = SliderZoomDisplayables()

    // upstream throttles the realtime drag dispatch via `throttle.createOrUpdate(this,
    //   '_dispatchZoomAction', model.get('throttle'), 'fixRate')`. Swift can't swap a method on a live
    //   instance, so the throttled wrapper of `_dispatchZoomAction(true)` lives in this slot. Set in
    //   `render`, called from `_onDragMove` (SliderZoomViewDrag.swift).
    var _dispatchZoomActionThrottled: ThrottledFunction?

    var _orient: String = HORIZONTAL

    var _range: [Double] = [0, 100]

    // [coord of the first handle, coord of the second handle]
    var _handleEnds: [Double] = [0, 0]

    // [length, thick]
    var _size: [Double] = [0, 0]

    // Brush-select state (upstream `_brushing` / `_brushStart` / `_brushStartTime`; consumed by the
    // brush handlers in SliderZoomViewDrag.swift).
    var _brushing = false
    var _brushStart: (x: Double, y: Double)?
    var _brushStartTime: Double = 0
    // `_onBrush` and `_onBrushEnd` on the zr.
    private var _brushListeners = ZrListeners()

    // Drag state (consumed by the drag slice in SliderZoomViewDrag.swift).
    var _dragging: Bool = false
    var _isOverDataInfoTriggerArea: Bool = false

    private var _handleWidth: Double = 0

    private var _handleHeight: Double = 0

    // upstream `_location: PointLike` — split into two Doubles (no PointLike bag needed).
    private var _locationX: Double = 0
    private var _locationY: Double = 0

    // upstream `_dataShadowInfo` — the representative series/axis whose values are previewed in the track.
    struct DataShadowInfo {
        let thisAxis: Axis
        let series: SeriesModel
        let thisDim: String
        let otherDim: String
        let otherAxisInverse: Bool
    }
    private var _dataShadowInfo: DataShadowInfo?

    // Cached raw data. Avoid rendering data shadow multiple times.
    // note (ownership, PORTING §17): weak, the cache does not keep the data of a removed series.
    private weak var _shadowData: SeriesData?
    private var _shadowDataCount: Int = 0   // Swift-only: `appendData` extends the same data object.
    private var _shadowDim: String?
    private var _shadowSize: [Double]?
    private var _shadowPolygonPts: [VectorArray] = []
    private var _shadowPolylinePts: [VectorArray] = []

    // upstream init(ecModel, api) only caches `api` + binds `_onBrush`/`_onBrushEnd`, see `_brushListeners`.

    // render(dataZoomModel, ecModel, api, payload)
    open override func render(
        _ model: ComponentModel,
        _ ecModel: GlobalModel,
        _ api: ExtensionAPI,
        _ payload: Payload
    ) {
        // super.render.apply(this, arguments)  — DataZoomView.render caches the three refs.
        let dataZoomModel = model as! SliderZoomModel
        self.dataZoomModel = dataZoomModel
        self.ecModel = ecModel
        self.api = api

        // throttle.createOrUpdate(this, '_dispatchZoomAction', dataZoomModel.get('throttle'), 'fixRate');
        self._dispatchZoomActionThrottled = throttleUtil.createOrUpdate(
            existing: self._dispatchZoomActionThrottled,
            origin: { [weak self] in self?._dispatchZoomAction(true) },
            rate: number.optionNumber(dataZoomModel.get("throttle")) ?? 100,
            throttleType: .fixRate
        )

        self._orient = dataZoomModel.getOrient()

        // if (dataZoomModel.get('show') === false) { this.group.removeAll(); return; }
        if (dataZoomModel.get("show") as? Bool) == false {
            _ = self.group.removeAll()
            return
        }

        // if (dataZoomModel.noTarget()) { this._clear(); this.group.removeAll(); return; }
        if dataZoomModel.noTarget() {
            self._clear()
            _ = self.group.removeAll()
            return
        }

        // Notice: this._resetInterval() should not be executed when payload.type is 'dataZoom' and it
        // originates from this same view (throttled self-dispatch). `payload.from` lives in `.other`.
        let payloadFrom = payload.other["from"] as? String
        if payload.type != "dataZoom" || payloadFrom != self.uid {
            self._buildView()
        }

        self._updateView()
    }

    open override func dispose(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        self._clear()
        super.dispose(ecModel, api)
    }

    private func _clear() {
        self._dispatchZoomActionThrottled = throttleUtil.clear(self._dispatchZoomActionThrottled)

        self._brushListeners.off(self.api?.getZr())
    }

    private func _buildView() {
        let thisGroup = self.group

        _ = thisGroup.removeAll()

        // upstream: this._brushing = false; this._displayables.brushRect = null;
        self._brushing = false
        self._displayables.brushRect = nil

        self._resetLocation()
        self._resetInterval()

        let barGroup = Group()
        self._displayables.sliderGroup = barGroup

        self._renderBackground()

        self._renderHandle()

        self._renderDataShadow()

        _ = thisGroup.add(barGroup)

        self._positionGroup()
    }

    private func _resetLocation() {
        let dataZoomModel = self.dataZoomModel!
        let api = self.api!
        let showMoveHandle = number.jsTruthy(dataZoomModel.get("brushSelect"))
        let moveHandleSize = showMoveHandle ? DEFAULT_MOVE_HANDLE_SIZE : 0

        // const refContainer = layout.createBoxLayoutReference(dataZoomModel, api).refContainer;
        let refContainer = layout.createBoxLayoutReference(dataZoomModel, api).refContainer

        // If some of x/y/width/height are not specified, auto-adapt according to target grid.
        let coordRect = self._findCoordRect()
        // const edgeGap = dataZoomModel.get('defaultLocationEdgeGap', true) || 0;
        let edgeGap = number.optionNumber(dataZoomModel.get("defaultLocationEdgeGap", true)) ?? 0

        // Default align by coordinate system rect. Keyed placeholder values ('ph').
        var positionInfo: [String: Double] = [:]
        if self._orient == HORIZONTAL {
            // Why using 'right': right should be used in vertical, and it is better to be consistent.
            positionInfo["right"] = refContainer.width - coordRect.x - coordRect.width
            positionInfo["top"] = refContainer.height - DEFAULT_FILLER_SIZE - edgeGap - moveHandleSize
            positionInfo["width"] = coordRect.width
            positionInfo["height"] = DEFAULT_FILLER_SIZE
        }
        else { // vertical
            positionInfo["right"] = edgeGap
            positionInfo["top"] = coordRect.y
            positionInfo["width"] = DEFAULT_FILLER_SIZE
            positionInfo["height"] = coordRect.height
        }

        // const layoutParams = layout.getLayoutParams(dataZoomModel.option);
        //   PORT-substitute: `getLayoutParams` (a copy of LOCATION_PARAMS off the raw option) is modeled by
        //   `getBoxLayoutParams(model, ignoreParent=false)`, which reads left/right/top/bottom/width/height.
        var layoutParams = layout.getBoxLayoutParams(dataZoomModel, false)

        // Replace the placeholder value ('ph') for right/top/width/height.
        if isPh(layoutParams.right) { layoutParams.right = positionInfo["right"]! }
        if isPh(layoutParams.top) { layoutParams.top = positionInfo["top"]! }
        if isPh(layoutParams.width) { layoutParams.width = positionInfo["width"]! }
        if isPh(layoutParams.height) { layoutParams.height = positionInfo["height"]! }

        // const layoutRect = layout.getLayoutRect(layoutParams, refContainer);
        let layoutRect = layout.getLayoutRect(layoutParams, refContainer)

        self._locationX = layoutRect.x
        self._locationY = layoutRect.y
        self._size = [layoutRect.width, layoutRect.height]
        // this._orient === VERTICAL && this._size.reverse();
        if self._orient == VERTICAL {
            self._size.reverse()
        }
    }

    private func _positionGroup() {
        let thisGroup = self.group
        let orient = self._orient

        // Just use the first axis to determine mapping.
        let targetAxisModel = self.dataZoomModel.getFirstTargetAxisModel()
        let inverse = number.jsTruthy(targetAxisModel?.get("inverse"))

        let sliderGroup = self._displayables.sliderGroup!
        // (this._dataShadowInfo || {}).otherAxisInverse
        let otherAxisInverse = self._dataShadowInfo?.otherAxisInverse ?? false

        // Transform barGroup (flip so the slider draws with the natural orientation).
        if orient == HORIZONTAL && !inverse {
            sliderGroup.scaleY = otherAxisInverse ? 1 : -1
            sliderGroup.scaleX = 1
        }
        else if orient == HORIZONTAL && inverse {
            sliderGroup.scaleY = otherAxisInverse ? 1 : -1
            sliderGroup.scaleX = -1
        }
        else if orient == VERTICAL && !inverse {
            sliderGroup.scaleY = otherAxisInverse ? -1 : 1
            sliderGroup.scaleX = 1
            sliderGroup.rotation = Double.pi / 2
        }
        else { // VERTICAL && inverse — don't use Math.PI, considering shadow direction.
            sliderGroup.scaleY = otherAxisInverse ? -1 : 1
            sliderGroup.scaleX = -1
            sliderGroup.rotation = Double.pi / 2
        }

        // Position barGroup
        let rect = thisGroup.getBoundingRect([sliderGroup])
        let rectX = rect.x.isNaN ? 0 : rect.x
        let rectY = rect.y.isNaN ? 0 : rect.y

        thisGroup.x = self._locationX - rectX
        thisGroup.y = self._locationY - rectY
        thisGroup.markRedraw()
    }

    func _getViewExtent() -> [Double] {
        return [0, self._size[0]]
    }

    private func _renderBackground() {
        let dataZoomModel = self.dataZoomModel!
        let size = self._size
        let barGroup = self._displayables.sliderGroup!

        var bgShape = RectShape()
        bgShape.x = 0
        bgShape.y = 0
        bgShape.width = size[0]
        bgShape.height = size[1]
        let bg = Rect(["shape": bgShape as PathShape])
        bg.silent = true
        bg.pathStyle.fill = zrPaintFromStyleValue(dataZoomModel.get("backgroundColor"))
        bg.z2 = -40
        _ = barGroup.add(bg)

        // Click panel, over shadow, below handles.
        var panelShape = RectShape()
        panelShape.x = 0
        panelShape.y = 0
        panelShape.width = size[0]
        panelShape.height = size[1]
        let clickPanel = Rect(["shape": panelShape as PathShape])
        clickPanel.pathStyle.fill = .string("transparent")
        clickPanel.z2 = 0
        // upstream: onclick: bind(this._onClickPanel, this) — click recenters the window; and when
        //   brushSelect, `clickPanel.on('mousedown', this._onBrushStart)` + crosshair cursor starts a brush.
        _ = clickPanel.on("click", { [weak self] _, args in
            guard let self = self, let e = args.first as? ZRenderKit.ElementEvent,
                  let local = self._displayables.sliderGroup?.transformCoordToLocal(e.offsetX, e.offsetY)
            else { return nil }
            self._onClickPanel(local[0], local[1])
            return nil
        })
        if number.jsTruthy(self.dataZoomModel.get("brushSelect")) {
            clickPanel.cursor = "crosshair"
            _ = clickPanel.on("mousedown", { [weak self] _, args in
                guard let self = self, let e = args.first as? ZRenderKit.ElementEvent else { return nil }
                self._onBrushStart(e.offsetX, e.offsetY)
                return nil
            })
            if self._brushListeners.isEmpty {
                let zr = self.api.getZr()
                self._brushListeners.on(zr, "mousemove") { [weak self] e in self?._onBrush(e) }
                self._brushListeners.on(zr, "mouseup") { [weak self] _ in self?._onBrushEnd() }
            }
        }
        else {
            self._brushListeners.off(self.api.getZr())
        }
        self._displayables.panel = clickPanel
        _ = barGroup.add(clickPanel)
    }

    private func _renderHandle() {
        let thisGroup = self.group
        let displayables = self._displayables
        displayables.handles = [nil, nil]
        displayables.handleLabels = [nil, nil]
        let sliderGroup = displayables.sliderGroup!
        let size = self._size
        let dataZoomModel = self.dataZoomModel!

        let borderRadius = number.optionNumber(dataZoomModel.get("borderRadius")) ?? 0

        let brushSelect = number.jsTruthy(dataZoomModel.get("brushSelect"))

        // The `filler` selected-window band.
        let filler = Rect()
        filler.silent = brushSelect
        filler.pathStyle.fill = zrPaintFromStyleValue(dataZoomModel.get("fillerColor"))
        var fillerTextConfig = ElementTextConfig()
        fillerTextConfig.position = "inside"
        filler.textConfig = fillerTextConfig
        displayables.filler = filler
        _ = sliderGroup.add(filler)

        // Frame border.
        var frameShape = RectShape()
        frameShape.x = 0
        frameShape.y = 0
        frameShape.width = size[0]
        frameShape.height = size[1]
        frameShape.r = .number(borderRadius)
        let frame = Rect(["shape": frameShape as PathShape])
        frame.silent = true
        frame.subPixelOptimize = true
        // stroke: get('dataBackgroundColor') || get('borderColor') (deprecated alias first)
        let strokeColor = dataZoomModel.get("dataBackgroundColor") ?? dataZoomModel.get("borderColor")
        frame.pathStyle.stroke = zrPaintFromStyleValue(strokeColor)
        frame.pathStyle.lineWidth = DEFAULT_FRAME_BORDER_WIDTH
        frame.pathStyle.fill = .string(tokens.color.transparent)
        _ = sliderGroup.add(frame)

        // Left and right handle to resize.
        for handleIndex in 0..<2 {
            var iconStr = (dataZoomModel.get("handleIcon") as? String) ?? ""
            // Compatible with old icon parsers: a bare path string without `path://`.
            if symbol.symbolBuildProxies[iconStr] == nil
                && !iconStr.contains("path://")
                && !iconStr.contains("image://") {
                iconStr = "path://" + iconStr
            }
            guard let path = symbol.createSymbol(iconStr, -1, 0, 2, 2, nil, true) as? Displayable else { continue }
            path.cursor = getCursor(self._orient)
            // upstream: handle.attr({ draggable: true, drift: bind(this._onDragMove, this, handleIndex),
            //   ondragend: bind(this._onDragEnd, this), ... }) — the resize-drag wiring.
            self._wireDrift(path, .at(handleIndex))
            _ = path.on("dragend", { [weak self] _, _ in self?._onDragEnd(); return nil })
            // onmouseover/onmouseout: bind(this._onOverDataInfoTriggerArea, this, true/false)
            _ = path.on("mouseover", { [weak self] _, _ in self?._onOverDataInfoTriggerArea(true); return nil })
            _ = path.on("mouseout", { [weak self] _, _ in self?._onOverDataInfoTriggerArea(false); return nil })
            path.z2 = 5

            let bRect = path.getBoundingRect()!
            let handleSize = dataZoomModel.get("handleSize")

            self._handleHeight = number.parsePercent(handleSize, self._size[1])
            self._handleWidth = bRect.width / bRect.height * self._handleHeight

            let handleStyle = dataZoomModel.getModel("handleStyle").getItemStyle()
            if let path = path as? Path {
                path.setStyle(barStyleFromDict(handleStyle))
                path.pathStyle.strokeNoScale = true
            }
            else {
                _ = path.attr("style", handleStyle)
            }
            path.rectHover = true

            path.ensureState("emphasis").style =
                dataZoomModel.getModel(["emphasis", "handleStyle"]).getItemStyle()
            states.enableHoverEmphasis(path)

            // const handleColor = dataZoomModel.get('handleColor'); // deprecated — nil by default.
            if let path = path as? Path, let handleColor = zrPaintFromStyleValue(dataZoomModel.get("handleColor")) {
                path.pathStyle.fill = handleColor
            }

            displayables.handles[handleIndex] = path
            _ = sliderGroup.add(path)

            // Handle label (start/end value text), invisible unless handleLabel.show.
            let textStyleModel = dataZoomModel.getModel("textStyle")
            let handleLabel = (dataZoomModel.get("handleLabel") as? [String: Any]) ?? [:]
            let handleLabelShow = number.jsTruthy(handleLabel["show"])

            var labelStyle = createTextStyle(
                textStyleModel,
                text: "",
                fill: textStyleModel.getTextColor(),
                align: .center,
                verticalAlign: .middle
            )
            labelStyle.x = 0
            labelStyle.y = 0
            let handleLabelText = ZRText(["style": labelStyle])
            handleLabelText.silent = true
            handleLabelText.invisible = !handleLabelShow
            handleLabelText.z2 = 10
            displayables.handleLabels[handleIndex] = handleLabelText
            _ = thisGroup.add(handleLabelText)
        }

        // Handle to move. Only visible when brushSelect is set true.
        if brushSelect {
            let moveHandleHeight = number.parsePercent(dataZoomModel.get("moveHandleSize"), size[1])
            var moveHandleShape = RectShape()
            moveHandleShape.r = .array([0, 0, 2, 2])
            moveHandleShape.y = size[1] - 0.5
            moveHandleShape.height = moveHandleHeight
            let moveHandle = Rect(["shape": moveHandleShape as PathShape])
            moveHandle.useStyle(barStyleFromDict(dataZoomModel.getModel("moveHandleStyle").getItemStyle()))
            moveHandle.silent = true
            displayables.moveHandle = moveHandle

            let iconSize = moveHandleHeight * 0.8
            let moveHandleIcon = symbol.createSymbol(
                (dataZoomModel.get("moveHandleIcon") as? String) ?? "",
                -iconSize / 2, -iconSize / 2, iconSize, iconSize,
                .string(tokens.color.neutral00),
                true
            ) as? Displayable
            moveHandleIcon?.silent = true
            moveHandleIcon?.y = size[1] + moveHandleHeight / 2 - 0.5
            displayables.moveHandleIcon = moveHandleIcon

            moveHandle.ensureState("emphasis").style =
                dataZoomModel.getModel(["emphasis", "moveHandleStyle"]).getItemStyle()

            let moveZoneExpandSize = Swift.min(size[1] / 2, Swift.max(moveHandleHeight, 10))
            var moveZoneShape = RectShape()
            moveZoneShape.y = size[1] - moveZoneExpandSize
            moveZoneShape.height = moveHandleHeight + moveZoneExpandSize
            let moveZone = Rect(["shape": moveZoneShape as PathShape])
            moveZone.invisible = true
            // actualMoveZone.on('mouseover', () => api.enterEmphasis(moveHandle))
            //   .on('mouseout', () => api.leaveEmphasis(moveHandle))
            _ = moveZone.on("mouseover", { [weak self] _, _ in
                guard let self = self, let mh = self._displayables.moveHandle else { return nil }
                self.api.enterEmphasis(mh); return nil
            })
            _ = moveZone.on("mouseout", { [weak self] _, _ in
                guard let self = self, let mh = self._displayables.moveHandle else { return nil }
                self.api.leaveEmphasis(mh); return nil
            })
            displayables.moveZone = moveZone

            _ = sliderGroup.add(moveHandle)
            _ = sliderGroup.add(moveHandleIcon)
            _ = sliderGroup.add(moveZone)
        }

        // actualMoveZone.attr({ draggable, cursor: 'grab', drift, ondragstart, ondragend, onmouseover, onmouseout });
        //   `_wireDrift` sets `draggable` and the three drag handlers.
        if let actualMoveZone: Displayable = brushSelect ? displayables.moveZone : displayables.filler {
            actualMoveZone.cursor = "grab"
            self._wireDrift(actualMoveZone, .all)
            _ = actualMoveZone.on("mouseover", { [weak self] _, _ in self?._onOverDataInfoTriggerArea(true); return nil })
            _ = actualMoveZone.on("mouseout", { [weak self] _, _ in self?._onOverDataInfoTriggerArea(false); return nil })
        }
    }

    // upstream: _prepareDataShadowInfo() — pick the first target series (of a shadow-able type) whose
    //   value dimension will be previewed inside the slider track.
    private func _prepareDataShadowInfo() -> DataShadowInfo? {
        let dataZoomModel = self.dataZoomModel!
        // showDataShadow === false disables the preview entirely.
        if (dataZoomModel.get("showDataShadow") as? Bool) == false { return nil }
        let showDataShadowForced = (dataZoomModel.get("showDataShadow") as? Bool) == true
        let shadowTypes: Set<String> = ["line", "bar", "candlestick", "scatter"]
        let ecModel = self.ecModel!

        var result: DataShadowInfo? = nil
        dataZoomModel.eachTargetAxis { axisDim, axisIndex in
            if result != nil { return }
            guard let proxy = dataZoomModel.getAxisProxy(axisDim, axisIndex) else { return }
            for seriesModel in proxy.getTargetSeriesModels() {
                if result != nil { break }
                if !showDataShadowForced && !shadowTypes.contains(seriesModel.subType) { continue }
                // const thisAxis = (ecModel.getComponent(getAxisMainType(axisDim), axisIndex)).axis;
                guard let axisComp = ecModel.getComponent(getAxisMainType(axisDim), axisIndex) as? AxisBaseModel,
                      let thisAxis = axisComp.axis as? Axis else { continue }
                // getOtherDim: 'x'↔'y', 'radius'↔'angle' (the value dimension previewed against the axis).
                let otherDimName = getOtherDim(axisDim)
                var otherAxisInverse = false
                // if (otherDim != null && coordSys.getOtherAxis) otherAxisInverse = ...inverse;
                if otherDimName != nil,
                   let coordSys = seriesModel.coordinateSystem as? CoordinateSystem,
                   let otherAxis = coordSys.getOtherAxis(thisAxis) {
                    otherAxisInverse = otherAxis.inverse
                }
                let data = seriesModel.getData()
                guard let dimName = otherDimName,
                      let mappedOther = data.mapDimension(dimName),
                      let mappedThis = data.mapDimension(axisDim) else { continue }
                result = DataShadowInfo(
                    thisAxis: thisAxis,
                    series: seriesModel,
                    thisDim: mappedThis,
                    otherDim: mappedOther,
                    otherAxisInverse: otherAxisInverse
                )
            }
        }
        return result
    }

    // upstream: _renderDataShadow() — draw a faint area+line preview of the target series' values across
    //   the slider track, as THREE stacked segment groups (unselected-left / selected / unselected-right);
    //   the middle group uses `selectedDataBackground` and `_updateView` clips each to its window band.
    private func _renderDataShadow() {
        let info = self._prepareDataShadowInfo()
        self._dataShadowInfo = info
        self._displayables.dataShadowSegs = []
        guard let info = info else { return }

        let size = self._size
        let oldSize = self._shadowSize
        let seriesModel = info.series
        let data = seriesModel.getRawData()
        // candlestick previews its 'open' dimension via getShadowDim() when that dim exists.
        var otherDim = info.otherDim
        if let candlestick = seriesModel as? CandlestickSeriesModel {
            let candlestickDim = candlestick.getShadowDim()
            if data.getDimensionIndex(candlestickDim) >= 0 {
                otherDim = candlestickDim
            }
        }

        // Not re-render if data doesn't change.
        if data !== self._shadowData || data.count() != self._shadowDataCount || otherDim != self._shadowDim
            || size[0] != oldSize?[0] || size[1] != oldSize?[1]
        {
            let thisDataExtent = data.getDataExtent(info.thisDim)
            var otherDataExtent = data.getDataExtent(otherDim)
            // Nice extent: pad the value extent by 30% so the preview never touches the track edges.
            let otherOffset = (otherDataExtent[1] - otherDataExtent[0]) * 0.3
            otherDataExtent = [otherDataExtent[0] - otherOffset, otherDataExtent[1] + otherOffset]
            let otherShadowExtent = [0.0, size[1]]
            let thisShadowExtent = [0.0, size[0]]

            var areaPoints: [VectorArray] = [VectorArray(size[0], 0), VectorArray(0, 0)]
            var linePoints: [VectorArray] = []
            let count = data.count()
            let step = thisShadowExtent[1] / Double(Swift.max(1, count - 1))
            let thisSpan = thisDataExtent[1] - thisDataExtent[0]
            let normalizationConstant = thisSpan != 0 ? size[0] / thisSpan : 0
            let isTimeAxis = info.thisAxis.type == "time"
            var thisCoord = -step

            // Optimize for large data shadow: subsample so the emitted vertex count stays ~size[0].
            // Infinity for a host without a width: then only the first item is left.
            let stride = (Double(count) / size[0]).rounded()
            var lastIsEmpty = false
            var hasLast = false

            func addItem(_ thisValue: Double, _ otherNum: Double, _ isEmpty: Bool, _ index: Int) {
                thisCoord = isTimeAxis
                    ? (thisValue - thisDataExtent[0]) * normalizationConstant
                    : thisCoord + step

                // See #4235.
                let otherCoord = isEmpty
                    ? 0
                    : number.linearMap(otherNum, otherDataExtent, otherShadowExtent, true)

                // Attempt to draw data shadow precisely when there are empty value.
                if isEmpty && !lastIsEmpty && index != 0 {
                    if let lastArea = areaPoints.last { areaPoints.append(VectorArray(lastArea[0], 0)) }
                    if let lastLine = linePoints.last { linePoints.append(VectorArray(lastLine[0], 0)) }
                }
                else if !isEmpty && lastIsEmpty && hasLast {
                    areaPoints.append(VectorArray(thisCoord, 0))
                    linePoints.append(VectorArray(thisCoord, 0))
                }

                if !isEmpty {
                    areaPoints.append(VectorArray(thisCoord, otherCoord))
                    linePoints.append(VectorArray(thisCoord, otherCoord))
                }

                lastIsEmpty = isEmpty
                hasLast = true
            }

            let store = data.getStore()
            let thisDimIdx = data.getDimensionIndex(info.thisDim)
            let otherDimIdx = data.getDimensionIndex(otherDim)
            // Swift-only: columns of numbers are read as such, `data.each` makes an array of boxed values per item.
            let isNumeric = store.isNumericDimension(thisDimIdx) && store.isNumericDimension(otherDimIdx)
            for index in 0..<(thisDimIdx >= 0 && otherDimIdx >= 0 ? count : 0) {
                if stride > 0 && Double(index).truncatingRemainder(dividingBy: stride) != 0 {
                    if !isTimeAxis {
                        thisCoord += step
                    }
                    continue
                }
                if isNumeric {
                    let otherNum = store.getNumeric(otherDimIdx, index)
                    addItem(store.getNumeric(thisDimIdx, index), otherNum, otherNum.isNaN, index)
                }
                else {
                    let rawOther = store.get(otherDimIdx, index)
                    let otherNum = number.numberCoerce(rawOther)
                    addItem(number.numberCoerce(store.get(thisDimIdx, index)), otherNum,
                            rawOther is NSNull || otherNum.isNaN || (rawOther as? String) == "", index)
                }
            }

            self._shadowPolygonPts = areaPoints
            self._shadowPolylinePts = linePoints
        }
        self._shadowData = data
        self._shadowDataCount = data.count()
        self._shadowDim = otherDim
        self._shadowSize = [size[0], size[1]]
        let polygonPts = self._shadowPolygonPts
        let polylinePts = self._shadowPolylinePts

        let dataZoomModel = self.dataZoomModel!
        let sliderGroup = self._displayables.sliderGroup!

        // Build one shadow segment group. `isSelectedArea` swaps to the (darker) selectedDataBackground.
        func createDataShadowGroup(_ isSelectedArea: Bool) -> Group {
            let model = dataZoomModel.getModel(isSelectedArea ? "selectedDataBackground" : "dataBackground")
            let group = Group()
            var areaShape = PolygonShape()
            areaShape.points = polygonPts
            let polygon = Polygon([
                "shape": areaShape as PathShape,
                "style": barStyleFromDict(model.getModel("areaStyle").getAreaStyle()),
                "silent": true,
                "z2": -20.0
            ])
            polygon.segmentIgnoreThreshold = 1
            var lineShape = PolylineShape()
            lineShape.points = polylinePts
            let polyline = Polyline([
                "shape": lineShape as PathShape,
                "style": barStyleFromDict(model.getModel("lineStyle").getLineStyle()),
                "silent": true,
                "z2": -19.0
            ])
            polyline.segmentIgnoreThreshold = 1
            _ = group.add(polygon)
            _ = group.add(polyline)
            return group
        }

        for i in 0..<3 {
            let group = createDataShadowGroup(i == 1)
            _ = sliderGroup.add(group)
            self._displayables.dataShadowSegs.append(group)
        }
    }

    private func _resetInterval() {
        // const range = this._range = this.dataZoomModel.getPercentRange();
        let range = self.dataZoomModel.getPercentRange() ?? [0, 100]
        self._range = range
        let viewExtent = self._getViewExtent()

        self._handleEnds = [
            number.linearMap(range[0], [0, 100], viewExtent, true),
            number.linearMap(range[1], [0, 100], viewExtent, true)
        ]
    }

    func _updateView(_ nonRealtime: Bool = false) {
        let displayables = self._displayables
        let handleEnds = self._handleEnds
        let handleInterval = number.asc(Array(handleEnds))
        let size = self._size

        for handleIndex in 0..<2 {
            // Handles
            guard let handle = displayables.handles[handleIndex] else { continue }
            let handleHeight = self._handleHeight
            handle.scaleX = handleHeight / 2
            handle.scaleY = handleHeight / 2
            // Trick: a tiny offset so the default handle's end point aligns to the drag window.
            handle.x = handleEnds[handleIndex] + (handleIndex != 0 ? -1.0 : 1.0)
            handle.y = size[1] / 2 - handleHeight / 2
        }

        // Filler
        _ = displayables.filler?.setShape("x", handleInterval[0])
        _ = displayables.filler?.setShape("y", 0.0)
        _ = displayables.filler?.setShape("width", handleInterval[1] - handleInterval[0])
        _ = displayables.filler?.setShape("height", size[1])

        // Move handle
        if let moveHandle = displayables.moveHandle {
            _ = moveHandle.setShape("x", handleInterval[0])
            _ = moveHandle.setShape("width", handleInterval[1] - handleInterval[0])
            _ = displayables.moveZone?.setShape("x", handleInterval[0])
            _ = displayables.moveZone?.setShape("width", handleInterval[1] - handleInterval[0])
            // Force update path on the invisible object.
            _ = displayables.moveZone?.getBoundingRect()
            displayables.moveHandleIcon?.x = handleInterval[0] + (handleInterval[1] - handleInterval[0]) / 2
        }

        // update clip path of shadow.
        let dataShadowSegs = displayables.dataShadowSegs
        let segIntervals = [0.0, handleInterval[0], handleInterval[1], size[0]]
        for i in 0..<dataShadowSegs.count {
            let segGroup = dataShadowSegs[i]
            let clipRect: Rect
            if let existing = segGroup.getClipPath() as? Rect {
                clipRect = existing
            }
            else {
                clipRect = Rect()
                segGroup.setClipPath(clipRect)
            }
            _ = clipRect.setShape("x", segIntervals[i])
            _ = clipRect.setShape("y", 0.0)
            _ = clipRect.setShape("width", segIntervals[i + 1] - segIntervals[i])
            _ = clipRect.setShape("height", size[1])
        }

        self._updateDataInfo(nonRealtime)
    }

    private func _updateDataInfo(_ nonRealtime: Bool) {
        let dataZoomModel = self.dataZoomModel!
        let displayables = self._displayables
        let handleLabels = displayables.handleLabels
        let orient = self._orient
        var labelTexts = ["", ""]

        if number.jsTruthy(dataZoomModel.get("showDetail")) {
            let axisProxy = dataZoomModel.findRepresentativeAxisProxy()
            if let axisProxy = axisProxy, let axis = axisProxy.getAxisModel().axis as? Axis {
                let scale = axis.scale
                let range = self._range

                let window: AxisProxyWindow
                if nonRealtime {
                    // See #4434, data and axis are not processed and reset yet in non-realtime mode.
                    var calcWinInput = DataZoomWindowInput(start: range[0], end: range[1])
                    if let alignTo = getAlignTo(dataZoomModel, axisProxy) {
                        let alignToWindow = alignTo.calculateDataWindow(calcWinInput).percentInverted
                        calcWinInput = DataZoomWindowInput(start: alignToWindow[0], end: alignToWindow[1])
                    }
                    window = axisProxy.calculateDataWindow(calcWinInput)
                }
                else {
                    window = axisProxy.getWindow()
                }

                labelTexts = [
                    formatLabel(dataZoomModel, 0, window, scale),
                    formatLabel(dataZoomModel, 1, window, scale)
                ]
            }
        }

        let orderedHandleEnds = number.asc(Array(self._handleEnds))

        for handleIndex in 0..<2 {
            guard let handleParent = displayables.handles[handleIndex]?.parent,
                  let labelText = handleLabels[handleIndex] else { continue }
            // Text should not transform by barGroup — ignore the handles' transform.
            let barTransform = szGetTransform(handleParent, self.group)
            let direction = szTransformDirection(handleIndex == 0 ? "right" : "left", barTransform, false)
            let offset = self._handleWidth / 2 + LABEL_GAP
            let textPoint = szApplyTransformPoint(
                [
                    orderedHandleEnds[handleIndex] + (handleIndex == 0 ? -offset : offset),
                    self._size[1] / 2
                ],
                barTransform,
                false
            )

            var style = createTextStyle(
                dataZoomModel.getModel("textStyle"),
                text: labelTexts[handleIndex],
                fill: dataZoomModel.getModel("textStyle").getTextColor(),
                align: TextAlign(rawValue: orient == HORIZONTAL ? direction : "center"),
                verticalAlign: TextVerticalAlign(rawValue: orient == HORIZONTAL ? "middle" : direction)
            )
            style.x = textPoint[0]
            style.y = textPoint[1]
            labelText.useStyle(style)
        }
    }

    // upstream: private _findCoordRect(): RectLike
    private func _findCoordRect() -> RectLike {
        // Find the grid corresponding to the first axis referred by dataZoom.
        var rect: RectLike?

        let coordSysInfoList = collectReferCoordSysModelInfo(self.dataZoomModel).infoList
        if rect == nil && !coordSysInfoList.isEmpty {
            // const coordSys = coordSysInfoList[0].model.coordinateSystem;
            //   coord host models (grid/single/polar) carry `coordinateSystem` via CoordinateSystemHostModel.
            if let hostModel = coordSysInfoList[0].model as? CoordinateSystemHostModel {
                // rect = coordSys.getRect && coordSys.getRect();
                rect = hostModel.coordinateSystem?.getRect()
            }
        }

        if rect == nil {
            let width = self.api.getWidth()
            let height = self.api.getHeight()
            rect = BoundingRect(width * 0.2, height * 0.2, width * 0.6, height * 0.6)
        }

        return rect!
    }
}

// upstream: function formatLabel(dataZoomModel, extentIdx, window, scale): string
private func formatLabel(
    _ dataZoomModel: SliderZoomModel,
    _ extentIdx: Int,
    _ window: AxisProxyWindow,
    _ scale: Scale
) -> String {
    let labelFormatter = dataZoomModel.get("labelFormatter")

    // let labelPrecision = dataZoomModel.get('labelPrecision');
    // if (labelPrecision == null || labelPrecision === 'auto') { labelPrecision = window.valuePrecision; }
    var labelPrecision: Double
    let rawPrecision = dataZoomModel.get("labelPrecision")
    if rawPrecision == nil || rawPrecision is NSNull || (rawPrecision as? String) == "auto" {
        labelPrecision = window.valuePrecision
    }
    else {
        labelPrecision = number.optionNumber(rawPrecision) ?? window.valuePrecision
    }

    // const value = window.value[extentIdx];
    let value = window.value.indices.contains(extentIdx) ? window.value[extentIdx] : Double.nan

    let valueStr: String
    if value.isNaN {
        valueStr = ""
    }
    else if helper.isOrdinalScale(scale) || helper.isTimeScale(scale) {
        valueStr = scale.getLabel(ScaleTick(value: value.rounded()))
    }
    else if labelPrecision.isFinite {
        valueStr = number.roundStr(value, labelPrecision)
    }
    else {
        valueStr = number.jsNumberString(value)
    }

    // isFunction(labelFormatter) ? labelFormatter(value, valueStr)
    //   : isString(labelFormatter) ? labelFormatter.replace('{value}', valueStr) : valueStr
    if let fn = labelFormatter as? ((Double, String) -> String) {
        return fn(value, valueStr)
    }
    if let template = labelFormatter as? String {
        return template.replacingOccurrences(of: "{value}", with: valueStr)
    }
    return valueStr
}

// upstream: function getOtherDim(thisDim) — the value dimension paired with the zoomed axis dimension.
private func getOtherDim(_ thisDim: String) -> String? {
    let map: [String: String] = ["x": "y", "y": "x", "radius": "angle", "angle": "radius"]
    return map[thisDim]
}

// upstream: function getCursor(orient) { return orient === 'vertical' ? 'ns-resize' : 'ew-resize'; }
private func getCursor(_ orient: String) -> String {
    return orient == VERTICAL ? "ns-resize" : "ew-resize"
}

// ---- port-local helpers (not in upstream) ----

// `layout.getLayoutParams` placeholder value is the string 'ph' (see SliderZoomModel.defaultOption).
private func isPh(_ value: Any?) -> Bool {
    return (value as? String) == "ph"
}

// ============================================================================
// Copies of the transform helpers of `util/graphic`.
// ============================================================================

/// upstream `util/graphic.getTransform(target, ancestor)` — matrix from `target` up to (excluding) `ancestor`.
private func szGetTransform(_ target: Transformable?, _ ancestor: Transformable?) -> MatrixArray {
    var mat = matrix.identity()
    var t = target
    while let cur = t, cur !== ancestor {
        mat = matrix.mul(cur.getLocalTransform(), mat)
        t = cur.parent
    }
    return mat
}

/// upstream `util/graphic.applyTransform(target, transform, invert?)` — apply matrix (or its inverse) to a point.
private func szApplyTransformPoint(_ target: [Double], _ transform: MatrixArray, _ invert: Bool) -> [Double] {
    var m = transform
    if invert {
        m = matrix.invert(m) ?? m
    }
    let r = vector.applyTransform(VectorArray(target[0], target[1]), m)
    return [r[0], r[1]]
}

/// upstream `util/graphic.transformDirection(direction, transform, invert?)`.
private func szTransformDirection(_ direction: String, _ transform: MatrixArray, _ invert: Bool) -> String {
    // Pick a base, ensure that transform result will not be (0, 0).
    let hBase = (transform[4] == 0 || transform[5] == 0 || transform[0] == 0)
        ? 1.0 : Swift.abs(2 * transform[4] / transform[0])
    let vBase = (transform[4] == 0 || transform[5] == 0 || transform[2] == 0)
        ? 1.0 : Swift.abs(2 * transform[4] / transform[2])

    var vertex: [Double] = [
        direction == "left" ? -hBase : direction == "right" ? hBase : 0,
        direction == "top" ? -vBase : direction == "bottom" ? vBase : 0
    ]
    vertex = szApplyTransformPoint(vertex, transform, invert)

    return Swift.abs(vertex[0]) > Swift.abs(vertex[1])
        ? (vertex[0] > 0 ? "right" : "left")
        : (vertex[1] > 0 ? "bottom" : "top")
}

// export default SliderZoomView;  -> `open class SliderZoomView` above.

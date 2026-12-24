// Ported from echarts/src/label/LabelManager.ts + label/installLabelLayout.ts — keep in sync with upstream.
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

// `runLabelLayoutStage` stands for the two life cycle handlers of `installLabelLayout.ts`. Upstream keeps the
//   manager until the next 'series:beforeupdate', because zooming a graph lays its labels out again
//   (`api.updateLabelLayout`). Here that action renders the graph view, so the manager lives for one pass.
//
// `LabelDesc` is `LabelLayoutData` (labelLayoutHelper.swift). Its `layoutOptionOrCb` is `layoutCallback` for a
//   function and `layoutOption` for an object.

private func prepareLayoutCallbackParams(
    _ labelItem: LabelLayoutData, _ hostEl: Element?
) -> LabelLayoutOptionCallbackParams {
    let label = labelItem.label
    let labelLine = hostEl?.getTextGuideLine()
    return LabelLayoutOptionCallbackParams(
        dataIndex: labelItem.dataIndex,
        dataType: labelItem.dataType,
        seriesIndex: labelItem.seriesIndex,
        text: label.textStyle?.text,
        align: label.textStyle?.align,
        verticalAlign: label.textStyle?.verticalAlign,
        rect: labelItem.hostRect ?? BoundingRect(0, 0, 0, 0),
        labelRect: labelItem.rect,
        // x: labelAttr.x,
        // y: labelAttr.y,
        // upstream: cloneArr(labelLine && labelLine.shape.points)
        labelLinePoints: (labelLine?.shape as? PolylineShape)?.points?.map { [$0.x, $0.y] }
    )
}

// upstream: const LABEL_OPTION_TO_STYLE_KEYS = ['align', 'verticalAlign', 'width', 'height', 'fontSize'] as const;
//   Written out in `updateLayoutConfig`, the fields have different types.

private let dummyTransformable = Transformable()

// upstream: labelLayoutInnerStore, labelLineAnimationStore -> `ECElementProps` (util/innerStore.swift).

private func extendWithKeys(_ target: inout [String: Any], _ source: [String: Any], _ keys: [String]) {
    for key in keys {
        if !util.isNull(source[key]) {
            target[key] = source[key]
        }
    }
}

private let LABEL_LAYOUT_PROPS = ["x", "y", "rotation"]

public final class LabelManager {

    // `internal` instead of `private`: the tests of the callback put labels into it.
    internal var _labelList: [LabelLayoutData] = []
    private var _chartViewList: [ChartView] = []

    public init() {}

    // Not called here: every update makes its own manager, see `runLabelLayoutStage`.
    public func clearLabels() {
        self._labelList = []
        self._chartViewList = []
    }

    /**
     * Add label to manager
     */
    private func _addLabel(
        _ dataIndex: Double?,
        _ dataType: SeriesDataType?,
        _ seriesModel: SeriesModel,
        _ label: ZRText,
        _ layoutOption: LabelLayoutOption?,
        _ layoutCallback: LabelLayoutOptionCallback?
    ) {
        let labelStyle = label.textStyle
        let hostEl = label.__hostTarget
        let textConfig = hostEl?.textConfig

        // TODO: If label is in other state.
        let labelTransform = label.getComputedTransform()
        let labelRect = label.getBoundingRect()?.clone() ?? BoundingRect(0, 0, 0, 0)
        labelRect.applyTransform(labelTransform)

        if labelTransform != nil {
            dummyTransformable.setLocalTransform(labelTransform)
        }
        else {
            // Identity transform.
            dummyTransformable.x = 0
            dummyTransformable.y = 0
            dummyTransformable.rotation = 0
            dummyTransformable.originX = 0
            dummyTransformable.originY = 0
            dummyTransformable.scaleX = 1
            dummyTransformable.scaleY = 1
        }

        dummyTransformable.rotation = containUtil.normalizeRadian(dummyTransformable.rotation)

        let host = label.__hostTarget
        var hostRect: BoundingRect?
        if let host = host {
            hostRect = host.getBoundingRect()?.clone()
            hostRect?.applyTransform(host.getComputedTransform())
        }

        let labelGuide = hostRect != nil ? host?.getTextGuideLine() : nil

        let labelItem = LabelLayoutData(
            label: label,
            labelLine: labelGuide,

            layoutOption: layoutOption,
            layoutCallback: layoutCallback,

            dataIndex: dataIndex,
            dataType: dataType,
            seriesIndex: seriesModel.seriesIndex,

            // Label with lower priority will be hidden when overlapped
            // Use rect size as default priority
            priority: hostRect.map { $0.width * $0.height } ?? 0,

            // Save default label attributes.
            // For restore if developers want get back to default value in callback.
            defaultAttr: SavedLabelAttr(
                ignore: label.ignore,
                labelGuideIgnore: labelGuide?.ignore ?? false,

                x: dummyTransformable.x,
                y: dummyTransformable.y,
                scaleX: dummyTransformable.scaleX,
                scaleY: dummyTransformable.scaleY,
                rotation: dummyTransformable.rotation,

                styleX: labelStyle?.x,
                styleY: labelStyle?.y,

                align: labelStyle?.align,
                verticalAlign: labelStyle?.verticalAlign,
                width: labelStyle?.width,
                height: labelStyle?.height,

                fontSize: labelStyle?.fontSize,

                cursor: label.cursor,

                attachedPos: textConfig?.position,
                attachedRot: textConfig?.rotation
            )
        )
        labelItem.seriesModel = seriesModel
        labelItem.rect = labelRect
        labelItem.hostRect = hostRect
        self._labelList.append(labelItem)
    }

    public func addLabelsOfSeries(_ chartView: ChartView) {
        self._chartViewList.append(chartView)

        guard let seriesModel = chartView.__model else { return }

        let rawOption = seriesModel.get("labelLayout")
        let layoutCallback = rawOption as? LabelLayoutOptionCallback
        let layoutOption = LabelManager.parseLayoutOption(rawOption)

        /**
         * Ignore layouting if it's not specified anything.
         */
        if !(layoutCallback != nil || layoutOption != nil) {
            return
        }

        _ = chartView.group.traverse { child -> Bool in
            if child.ignore {
                return true    // Stop traverse descendants.
            }

            // Only support label being hosted on graphic elements.
            let textEl = child.getTextContent()
            let ecData = innerStore.getECData(child)
            // Can only attach the text on the element with dataIndex
            if let textEl = textEl, innerStore.getECElementProps(textEl).disableLabelLayout != true {
                self._addLabel(ecData.dataIndex, ecData.dataType, seriesModel, textEl, layoutOption, layoutCallback)
            }
            return false
        }
    }

    // upstream takes `api` and reads its size.
    public func updateLayoutConfig(_ width: Double, _ height: Double) {
        // note (ownership, PORTING §17): the element keeps the handler, so the host is weak and the option is read
        //   while dragging. Upstream passes the `labelLine` model.
        func createDragHandler(_ el: Element, _ labelItem: LabelLayoutData) -> EventCallback {
            let dataIndex = labelItem.dataIndex
            let dataType = labelItem.dataType
            return { [weak el, weak seriesModel = labelItem.seriesModel] _, _ in
                guard let el = el, let seriesModel = seriesModel else { return nil }
                var hostModel: Model = seriesModel
                if let dataIndex = dataIndex {
                    let data = seriesModel.getData(dataType)
                    hostModel = data.getItemModel(Int(dataIndex))
                }
                labelGuideHelper.updateLabelLinePoints(el, hostModel.getModel("labelLine"))
                return nil
            }
        }
        for i in 0..<self._labelList.count {
            let labelItem = self._labelList[i]
            let label = labelItem.label
            let hostEl = label.__hostTarget
            let defaultLabelAttr = labelItem.defaultAttr
            // TODO A global layout option?
            if let layoutCallback = labelItem.layoutCallback {
                labelItem.layoutOption = layoutCallback(
                    prepareLayoutCallbackParams(labelItem, hostEl)
                )
            }

            let layoutOption = labelItem.layoutOption ?? LabelLayoutOption()
            labelItem.layoutOption = layoutOption

            let degreeToRadian = Double.pi / 180
            // TODO hostEl should always exists.
            // Or label should not have parent because the x, y is all in global space.
            if let hostEl = hostEl {
                var textConfig = hostEl.textConfig ?? ElementTextConfig()
                // Force to set local false.
                textConfig.local = false
                // Ignore position and rotation config on the host el if x or y is changed.
                textConfig.position = (layoutOption.x != nil || layoutOption.y != nil)
                    ? nil : defaultLabelAttr.attachedPos
                // Ignore rotation config on the host el if rotation is changed.
                textConfig.rotation = layoutOption.rotate != nil
                    ? layoutOption.rotate! * degreeToRadian : defaultLabelAttr.attachedRot
                textConfig.offset = [layoutOption.dx ?? 0, layoutOption.dy ?? 0]
                hostEl.textConfig = textConfig
                hostEl.markRedraw()
            }
            // `label.setStyle(key, value)` for each key, in one go.
            var labelStyle = label.textStyle ?? TextStyleProps()
            var needsUpdateLabelLine = false
            if layoutOption.x != nil {
                // TODO width of chart view.
                label.x = number.parsePercent(layoutOption.x, width)
                labelStyle.x = 0  // Ignore movement in style. TODO: origin.
                needsUpdateLabelLine = true
            }
            else {
                label.x = defaultLabelAttr.x
                labelStyle.x = defaultLabelAttr.styleX
            }

            if layoutOption.y != nil {
                // TODO height of chart view.
                label.y = number.parsePercent(layoutOption.y, height)
                labelStyle.y = 0  // Ignore movement in style.
                needsUpdateLabelLine = true
            }
            else {
                label.y = defaultLabelAttr.y
                labelStyle.y = defaultLabelAttr.styleY
            }

            if let labelLinePoints = layoutOption.labelLinePoints {
                let guideLine = hostEl?.getTextGuideLine()
                if let guideLine = guideLine {
                    _ = guideLine.setShape("points", labelLinePoints)
                    // Not update
                    needsUpdateLabelLine = false
                }
            }

            let labelLayoutStore = innerStore.getECElementProps(label)
            labelLayoutStore.needsUpdateLabelLine = needsUpdateLabelLine

            label.rotation = layoutOption.rotate != nil
                ? layoutOption.rotate! * degreeToRadian : defaultLabelAttr.rotation

            label.scaleX = defaultLabelAttr.scaleX
            label.scaleY = defaultLabelAttr.scaleY

            labelStyle.align = layoutOption.align ?? defaultLabelAttr.align
            labelStyle.verticalAlign = layoutOption.verticalAlign ?? defaultLabelAttr.verticalAlign
            labelStyle.width = layoutOption.width ?? defaultLabelAttr.width
            labelStyle.height = layoutOption.height ?? defaultLabelAttr.height
            labelStyle.fontSize = layoutOption.fontSize.map { .number($0) } ?? defaultLabelAttr.fontSize
            label.textStyle = labelStyle
            label.dirtyStyle()


            if layoutOption.draggable == true {
                label.draggable = .true
                label.cursor = "move"
                if let hostEl = hostEl {
                    // upstream only adds the handler, so an element that is updated gets one more each time.
                    _ = label.off("drag")
                    _ = label.on("drag", createDragHandler(hostEl, labelItem))
                }
            }
            else {
                // TODO Other drag functions?
                _ = label.off("drag")
                label.cursor = defaultLabelAttr.cursor
            }
        }
    }

    // upstream takes `api` and reads its size.
    public func layout(_ width: Double, _ height: Double) {
        var labelList: [LabelLayoutData] = []
        util.each(self._labelList) { inputItem, _ in
            if !inputItem.defaultAttr.ignore {
                if let item = labelLayoutHelper.newLabelLayoutWithGeometry(.init(), inputItem) {
                    labelList.append(item)
                }
            }
        }

        let labelsNeedsAdjustOnX = labelList.filter { item in
            return item.layoutOption?.moveOverlap == "shiftX"
        }
        let labelsNeedsAdjustOnY = labelList.filter { item in
            return item.layoutOption?.moveOverlap == "shiftY"
        }

        labelLayoutHelper.shiftLayoutOnXY(labelsNeedsAdjustOnX, 0, 0, width)
        labelLayoutHelper.shiftLayoutOnXY(labelsNeedsAdjustOnY, 1, 0, height)

        let labelsNeedsHideOverlap = labelList.filter { item in
            return item.layoutOption?.hideOverlap == true
        }

        labelLayoutHelper.restoreIgnore(labelsNeedsHideOverlap)
        labelLayoutHelper.hideOverlap(labelsNeedsHideOverlap)
    }

    /// upstream: the handlers of 'series:beforeupdate' and 'series:layoutlabels' (installLabelLayout.ts).
    public static func runLabelLayoutStage(_ chartViews: [ChartView], _ api: ExtensionAPI) {
        let labelManager = LabelManager()

        for chartView in chartViews {
            labelManager.addLabelsOfSeries(chartView)
        }
        labelManager.updateLayoutConfig(api.getWidth(), api.getHeight())
        labelManager.layout(api.getWidth(), api.getHeight())
        labelManager.processLabelsOverall()
    }

    /**
     * Process all labels. Not only labels with layoutOption.
     */
    public func processLabelsOverall() {
        util.each(self._chartViewList) { chartView, _ in
            guard let seriesModel = chartView.__model else { return }
            let ignoreLabelLineUpdate = chartView.ignoreLabelLineUpdate
            let animationEnabled = seriesModel.isAnimationEnabled() == true

            _ = chartView.group.traverse { child -> Bool in
                if child.ignore && innerStore.getECElementProps(child).forceLabelAnimation != true {
                    return true    // Stop traverse descendants.
                }

                var needsUpdateLabelLine = !ignoreLabelLineUpdate
                let label = child.getTextContent()
                if !needsUpdateLabelLine, let label = label {
                    needsUpdateLabelLine = innerStore.getECElementProps(label).needsUpdateLabelLine == true
                }
                if needsUpdateLabelLine {
                    self._updateLabelLine(child, seriesModel)
                }

                if animationEnabled {
                    self._animateLabels(child, seriesModel)
                }
                return false
            }
        }
    }

    private func _updateLabelLine(_ el: Element, _ seriesModel: SeriesModel) {
        // Only support label being hosted on graphic elements.
        let textEl = el.getTextContent()
        // Update label line style.
        let ecData = innerStore.getECData(el)

        // Only support labelLine on the labels represent data.
        if textEl != nil, let dataIndex = ecData.dataIndex.map({ Int($0) }) {
            let data = seriesModel.getData(ecData.dataType)
            let itemModel = data.getItemModel(dataIndex)

            var defaultStyle = PathStyleProps()
            if let visualStyle = data.getItemVisual(dataIndex, "style") as? [String: Any] {
                let visualType = (data.getVisual("drawType") as? String) ?? "fill"
                // Default to be same with main color
                defaultStyle.stroke = zrPaintFromStyleValue(visualStyle[visualType])
            }
            let labelLineModel = itemModel.getModel("labelLine")

            labelGuideHelper.setLabelLineStyle(el, labelGuideHelper.getLabelLineStatesModels(itemModel), defaultStyle)

            labelGuideHelper.updateLabelLinePoints(el, labelLineModel)
        }
    }

    private func _animateLabels(_ el: Element, _ seriesModel: SeriesModel) {
        let textEl = el.getTextContent()
        let guideLine = el.getTextGuideLine()
        let ecElement = innerStore.getECElementProps(el)
        // Animate
        if let textEl = textEl,
           // `forceLabelAnimation` has the highest priority
           ecElement.forceLabelAnimation == true
            || (!textEl.ignore
                && !textEl.invisible
                && ecElement.disableLabelAnimation != true
                && !isElementRemoved(el)) {
            let layoutStore = innerStore.getECElementProps(textEl)
            let oldLayout = layoutStore.oldLayout
            let ecData = innerStore.getECData(el)
            let dataIndex = ecData.dataIndex
            let newProps: [String: Any] = [
                "x": textEl.x,
                "y": textEl.y,
                "rotation": textEl.rotation
            ]
            let data = seriesModel.getData(ecData.dataType)

            if oldLayout == nil {
                _ = textEl.attr(newProps)
                // Disable fade in animation if value animation is enabled.
                if labelStyle.labelInner(textEl).valueAnimation != true {
                    if textEl.textStyle == nil { textEl.useStyle(TextStyleProps()) }
                    let oldOpacity = textEl.textStyle.opacity ?? 1
                    // Fade in animation
                    textEl.textStyle.opacity = 0
                    textEl.dirtyStyle()
                    initProps(textEl, [
                        "style": ["opacity": oldOpacity] as [String: Any]
                    ], seriesModel, dataIndex.map { Int($0) })
                }
            }
            else {
                _ = textEl.attr(oldLayout!)

                // Make sure the animation from is in the right status.
                if let prevStates = el.prevStates {
                    if prevStates.contains("select"), let oldLayoutSelect = layoutStore.oldLayoutSelect {
                        _ = textEl.attr(oldLayoutSelect)
                    }
                    if prevStates.contains("emphasis"), let oldLayoutEmphasis = layoutStore.oldLayoutEmphasis {
                        _ = textEl.attr(oldLayoutEmphasis)
                    }
                }
                updateProps(textEl, newProps, seriesModel, dataIndex.map { Int($0) })
            }
            layoutStore.oldLayout = newProps

            if let select = textEl.states["select"] {
                var layoutSelect: [String: Any] = [:]
                extendWithKeys(&layoutSelect, newProps, LABEL_LAYOUT_PROPS)
                extendWithKeys(&layoutSelect, select.props, LABEL_LAYOUT_PROPS)
                layoutStore.oldLayoutSelect = layoutSelect
            }

            if let emphasis = textEl.states["emphasis"] {
                var layoutEmphasis: [String: Any] = [:]
                extendWithKeys(&layoutEmphasis, newProps, LABEL_LAYOUT_PROPS)
                extendWithKeys(&layoutEmphasis, emphasis.props, LABEL_LAYOUT_PROPS)
                layoutStore.oldLayoutEmphasis = layoutEmphasis
            }

            labelStyle.animateLabelValue(textEl, dataIndex, data, seriesModel, seriesModel)
        }

        if let guideLine = guideLine, !guideLine.ignore, !guideLine.invisible,
           let points = (guideLine.shape as? PolylineShape)?.points {
            let layoutStore = innerStore.getECElementProps(guideLine)
            let oldLayout = layoutStore.oldLayout
            let newLayout: [String: Any] = ["points": points.map { [$0.x, $0.y] }]
            if oldLayout == nil {
                _ = guideLine.setShape("points", newLayout["points"])
                guideLine.pathStyle.strokePercent = 0
                initProps(guideLine, [
                    "style": ["strokePercent": 1.0] as [String: Any]
                ], seriesModel)
            }
            else {
                _ = guideLine.setShape("points", oldLayout!["points"])
                updateProps(guideLine, [
                    "shape": newLayout
                ], seriesModel)
            }

            layoutStore.oldLayout = newLayout
        }
    }

    // ─────────────────────── labelLayout option parsing ───────────────────────

    /// Parse the raw `labelLayout` option (already a `LabelLayoutOption`, or an option `[String: Any]`
    /// dict) into a `LabelLayoutOption`. Returns `nil` for an absent / empty option (the collection
    /// gate) or a callback form (which is handled separately by `addLabelsOfSeries`).
    static func parseLayoutOption(_ raw: Any?) -> LabelLayoutOption? {
        guard let raw = raw else { return nil }
        if let opt = raw as? LabelLayoutOption {
            return opt
        }
        guard let dict = raw as? [String: Any], !dict.isEmpty else {
            // Callback form (LabelLayoutOptionCallback) is handled separately by `addLabelsOfSeries`
            //   (it needs per-label geometry, resolved in `updateLayoutConfig`); empty dict → skip.
            return nil
        }
        var opt = LabelLayoutOption()
        opt.moveOverlap = dict["moveOverlap"] as? String
        opt.hideOverlap = number.jsTruthy(dict["hideOverlap"])
        opt.draggable = number.jsTruthy(dict["draggable"])
        opt.x = util.isNull(dict["x"]) ? nil : dict["x"]
        opt.y = util.isNull(dict["y"]) ? nil : dict["y"]
        opt.dx = number.optionNumber(dict["dx"])
        opt.dy = number.optionNumber(dict["dy"])
        opt.rotate = number.optionNumber(dict["rotate"])
        opt.align = dict["align"] as? ZRTextAlign ?? (dict["align"] as? String).flatMap(ZRTextAlign.init(rawValue:))
        opt.verticalAlign = dict["verticalAlign"] as? ZRTextVerticalAlign
            ?? (dict["verticalAlign"] as? String).flatMap(ZRTextVerticalAlign.init(rawValue:))
        opt.width = number.optionNumber(dict["width"])
        opt.height = number.optionNumber(dict["height"])
        opt.fontSize = number.optionNumber(dict["fontSize"])
        opt.labelLinePoints = dict["labelLinePoints"] as? [[Double]]
        return opt
    }

}

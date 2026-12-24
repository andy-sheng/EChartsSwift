// Ported from echarts/src/chart/line/LineSeries.ts — keep in sync with upstream.

import Foundation
import ZRenderKit

// upstream: const SERIES_TYPE_LINE (implicit) — the series subtype string.
public let SERIES_TYPE_LINE = "line"

// upstream: class LineSeriesModel extends SeriesModel<LineSeriesOption>
open class LineSeriesModel: SeriesModel {

    // upstream: static type = 'series.line'; type = LineSeriesModel.type;
    public override class var type: ComponentFullType { return "series." + SERIES_TYPE_LINE }

    // upstream: static dependencies = ['grid', 'polar'];
    public override class var dependencies: [String] { return ["grid", "polar"] }

    // upstream: getInitialData(option): SeriesData { ... createSeriesData(null, this, {useEncodeDefaulter:true}) }
    open override func getInitialData(_ option: ModelOption?, _ ecModel: GlobalModel?) -> SeriesData? {
        return createSeriesData(nil, self, CreateSeriesDataOpt(useEncodeDefaulter: true))
    }

    // upstream (instance field): hasSymbolVisual = true; — the symbol visual stage (visual/symbol.ts)
    //   reads it to populate the symbol / symbolSize / symbolRotate / symbolOffset item visuals that
    //   LineView's SymbolDraw pass consumes. The base declares `open var hasSymbolVisual = false`, so
    //   flip it in the init override (faithful to the upstream instance field). `defaultSymbol` stays
    //   'circle', but the line defaultOption already sets `symbol: 'emptyCircle'`, so `get("symbol")`
    //   supplies it before the fallback.
    open override func `init`(_ option: ModelOption?, _ parentModel: Model? = nil, _ ecModel: GlobalModel? = nil, _ rest: Any...) {
        super.`init`(option, parentModel, ecModel)
        self.hasSymbolVisual = true
    }

    // upstream basic line uses the default `visualStyleAccessPath = 'itemStyle'` / `visualDrawType = 'fill'`
    //   (NOT the `lineStyle`/`stroke` override that parallel/lines series use), so the palette color lands
    //   under the item visual style's `fill` key — `LineView` reads it and applies it as the line stroke.

    // upstream: static defaultOption = { z: 3, coordinateSystem: 'cartesian2d', clip: true, ... }.
    //   Left out: the options whose default is false, null or 'none', and `progressive`/`hoverLayerThreshold`,
    //   which have no effect on a line series here. `coordinateSystem` is
    //   LOAD-BEARING — `decideCoordSysUsageKind` reads `getShallow("coordinateSystem")` (fed by this
    //   static default via mergeDefaultAndTheme) to decide whether to inject the cartesian coord system;
    //   without it the line series gets NO coordinateSystem and `LineView` renders nothing.
    open override class var defaultOption: ModelOption? {
        return [
            "z": 3.0,
            "coordinateSystem": "cartesian2d",
            "legendHoverLink": true,
            "clip": true,
            // upstream LineSeries.ts:167 — the default line-label placement is 'top' (above the point),
            //   not the global label default. LOAD-BEARING for label position parity.
            "label": ["position": "top"] as [String: Any],
            // LOAD-BEARING for LineView's showSymbol pass: upstream defaultOption defaults
            //   `symbol: 'emptyCircle'`, `symbolSize: 6`, `showSymbol: true` (LineSeries.ts:202 — echarts
            //   6.x bumped the default from 4 to 6). Without these the symbol pass reads nil and draws
            //   nothing.
            "symbol": "emptyCircle",
            "symbolSize": 6.0,
            "showSymbol": true,
            // upstream LineSeries.ts:210 — 'auto' hides the point symbols when the line is dense (see
            //   LineView's getIsIgnoreFunc / canShowAllSymbolForCategory density check).
            "showAllSymbol": "auto",
            // upstream LineSeries.ts:174 — the endLabel default. `valueAnimation: true` is LOAD-BEARING:
            //   it makes `_endLabelOnDuring` re-fetch/interpolate the raw value at the animated clip edge
            //   each frame, so the end label's NUMBER climbs as the reveal sweeps (e.g. official-line-race,
            //   where the income counts up to its final figure). Without this default it reads false and
            //   the label shows the final value frozen from t=0.
            "endLabel": ["show": false, "valueAnimation": true, "distance": 8.0] as [String: Any],
            // upstream LineSeries.ts:180 — the default line width/type. LOAD-BEARING: LineView reads the stroke
            //   width from `lineStyleModel.getLineStyle()`; without this the polyline falls back to
            //   DEFAULT_PATH_STYLE.lineWidth (1).
            "lineStyle": ["width": 2.0, "type": "solid"] as [String: Any],
            // upstream LineSeries.ts:185 — `emphasis.scale: true` makes the data symbols scale up on
            //   hover by default (SymbolDraw's emphasis pass reads it). Without this default hover leaves
            //   the point symbols the same size.
            "emphasis": ["scale": true] as [String: Any],
            // upstream LineSeries.ts:224 — the morph-transition default: when a line series is universal-
            //   transitioned, each datum's shape is CLONED (rather than split) to divide into the target.
            "universalTransition": ["divideShape": "clone"] as [String: Any],
            // upstream LineSeries.ts:218 — LOAD-BEARING for the draw-on reveal CURVE. The line series
            //   OVERRIDES the global default `animationEasing: 'cubicInOut'` (globalDefault.swift:131)
            //   with 'linear'. Without this override here, `getAnimationConfig` → `getShallow` walks up
            //   to the global model and the native reveal eases (cubicInOut) while echarts.js reveals at
            //   constant speed (linear) — a visible animation-curve mismatch (e.g. official-line-race).
            "animationEasing": "linear"
        ] as [String: Any]
    }

    open override func getLegendIcon(_ opt: LegendIconParams) -> Element? {
        let group = Group()

        let line = symbol.createSymbol(
            "line",
            0,
            opt.itemHeight / 2,
            opt.itemWidth,
            0,
            zrPaintFromStyleValue(opt.lineStyle["stroke"]),
            false
        ) as? Path
        _ = group.add(line)
        line?.setStyle(barStyleFromDict(opt.lineStyle))

        let visualType = self.getData().getVisual("symbol") as? String
        let visualRotate = self.getData().getVisual("symbolRotate")
        let symbolType = visualType == nil || visualType == "none" ? "circle" : visualType!

        // Symbol size is 80% when there is a line
        let size = opt.itemHeight * 0.8
        let symbol = EChartsKit.symbol.createSymbol(
            symbolType,
            (opt.itemWidth - size) / 2,
            (opt.itemHeight - size) / 2,
            size,
            size,
            zrPaintFromStyleValue(opt.itemStyle["fill"])
        )
        guard let symbolEl = symbol as? Displayable else { return group }
        _ = group.add(symbolEl)

        if let path = symbolEl as? Path {
            path.setStyle(barStyleFromDict(opt.itemStyle))
        }
        else {
            _ = symbolEl.attr("style", opt.itemStyle)
        }

        let symbolRotate = (opt.iconRotate as? String) == "inherit" ? visualRotate : opt.iconRotate
        symbolEl.rotation = (number.optionNumber(symbolRotate) ?? 0) * Double.pi / 180
        symbolEl.setOrigin([opt.itemWidth / 2, opt.itemHeight / 2])

        if symbolType.contains("empty"), let path = symbolEl as? Path {
            path.pathStyle.stroke = path.pathStyle.fill
            path.pathStyle.fill = .string(tokens.color.neutral00)
            path.pathStyle.lineWidth = 2
        }

        return group
    }
}

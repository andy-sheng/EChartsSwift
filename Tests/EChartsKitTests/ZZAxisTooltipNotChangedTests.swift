// Regression test for `TooltipView._updateContentNotChangedOnAxis` (upstream TooltipView.ts:983) — the
// NO-CHANGE, position-only update path of the trigger:"axis" tooltip.
//
// Upstream, `_showAxisTooltip`'s `_showOrMove` callback compares the freshly built `dataByCoordSys` +
// `cbParamsList` against the ones the box on screen was built from (`_lastDataByCoordSys` /
// `_cbParamsList`); when they are equivalent it SKIPS rebuilding the content and only calls
// `_updatePosition`. `TooltipRichContent.setContent` constructs a BRAND NEW `ZRText` every time it runs
// (and re-adds it to the zr), so "the content was not rebuilt" is directly observable as ZRText IDENTITY:
//
//     same axis value hovered twice  -> `tooltipView.contentEl` is the SAME ZRText instance (only moved)
//     a different axis value hovered -> `tooltipView.contentEl` is a NEW ZRText instance
//
// Test 1 drives the REAL chain (injected pointer -> globalListener axisPointer + itemTooltip fan-out).
// Upstream TooltipView._tryShow runs on every mousemove; over empty grid it clears the axis memo before
// the pending axis showTip is delivered, so even the same category rebuilds while still following the
// pointer. Test 2 calls `_showAxisTooltip` directly with hand-built payload trees, which isolates the
// recursive comparison itself when no competing itemTooltip listener invalidates it.
import XCTest
import ZRenderKit
@testable import EChartsKit

final class ZZAxisTooltipNotChangedTests: XCTestCase {

    private func makeAxisBarView() -> EChartsView {
        let view = EChartsView(width: 400, height: 300)
        view.setOption([
            "tooltip": ["trigger": "axis", "hideDelay": 0.0] as [String: Any],
            "grid": ["left": 50.0, "top": 20.0, "width": 300.0, "height": 200.0] as [String: Any],
            "xAxis": ["type": "category", "data": ["A", "B", "C"]] as [String: Any],
            "yAxis": ["type": "value"] as [String: Any],
            "series": [["type": "bar", "data": [10.0, 20.0, 30.0]] as [String: Any]]
        ])
        return view
    }

    /// Bar `idx`'s rendered Rect centre x.
    private func barCenterX(_ view: EChartsView, _ idx: Int) -> Double {
        let series = view.ec.getModel()!.getSeriesByIndex(0)!
        guard let el = series.getData().getItemGraphicEl(idx), let rect = el as? Rect else {
            XCTFail("bar render must have populated a Rect for data index \(idx)"); return 0
        }
        let s = rect.shape as! RectShape
        return s.x + s.width / 2
    }

    // ------------------------------------------------------------------------
    // 1) Through the live pointer chain: upstream itemTooltip invalidates the memo on every mousemove.
    // ------------------------------------------------------------------------
    func testHoveringTheSameAxisValueTwiceFollowsUpstreamGlobalListenerInvalidation() {
        let view = makeAxisBarView()
        _ = view.zr.storage.getDisplayList(true)

        let bx = barCenterX(view, 1)     // category "B"
        let cx = barCenterX(view, 2)     // category "C"
        // Inside the grid but ABOVE bar B's top, i.e. over NO series element.
        let gy: Double = 45.0

        // ---- first hover on "B": the box is BUILT ----
        view._injectPointerForTest(type: "mousemove", zrX: bx, zrY: gy)
        guard let tv = view.tooltipView, let firstEl = tv.contentEl else {
            XCTFail("hovering an axis chart must create the TooltipView and its ZRText box"); return
        }
        XCTAssertTrue(tv.isShown())
        let firstText = firstEl.textStyle?.text ?? ""
        XCTAssertTrue(firstText.contains("B"), "sanity: the box must show category B — got:\n\(firstText)")
        let firstX = firstEl.x

        // ---- second hover, SAME category "B" (a few px right, still inside the same band) ----
        // Upstream's itemTooltip record runs in the same globalListener fan-out and `_tryShow` clears
        // `_lastDataByCoordSys` when there is no target. The subsequently delivered axis showTip must
        // therefore rebuild the content, while using the new pointer position.
        view._injectPointerForTest(type: "mousemove", zrX: bx + 3, zrY: gy)

        guard let secondEl = tv.contentEl else {
            XCTFail("the tooltip must remain present after the second mousemove"); return
        }
        XCTAssertFalse(secondEl === firstEl,
                       "upstream itemTooltip _tryShow invalidates the axis memo on every empty-grid move")
        XCTAssertTrue(tv.isShown(), "the tooltip must still be shown after the repeated mousemove")
        XCTAssertNotEqual(secondEl.x, firstX,
                          "the rebuilt box must still follow the new pointer position")
        XCTAssertEqual(secondEl.x, firstX + 3, accuracy: 1e-9, "the box follows the pointer")
        let secondText = secondEl.textStyle?.text ?? ""
        XCTAssertTrue(secondText.contains("B") && secondText.contains("20"), secondText)

        // ---- third hover on a DIFFERENT category "C": the content MUST be rebuilt ----
        view._injectPointerForTest(type: "mousemove", zrX: cx, zrY: gy)

        guard let newEl = tv.contentEl else {
            XCTFail("the tooltip box must exist after hovering category C"); return
        }
        XCTAssertFalse(newEl === firstEl,
                       "hovering a DIFFERENT axis value must rebuild the tooltip content")
        let newText = newEl.textStyle?.text ?? ""
        XCTAssertTrue(newText.contains("C") && newText.contains("30"),
                      "the rebuilt box must show category C's value — got:\n\(newText)")
    }

    // ------------------------------------------------------------------------
    // 2) The comparison itself, isolated: an EQUIVALENT-but-distinct payload tree is "not changed";
    //    a tree differing in exactly one compared field is "changed".
    // ------------------------------------------------------------------------
    func testUpdateContentNotChangedOnAxisComparesTheTreeStructurally() {
        let view = makeAxisBarView()
        _ = view.zr.storage.getDisplayList(true)
        guard let tv = view.tooltipView else { XCTFail("no tooltip view"); return }
        func show(_ tree: [DataByCoordSys], _ x: Double, _ y: Double) {
            tv._showAxisTooltip(tree, TryShowParams(offsetX: x, offsetY: y))
        }

        func tree(value: Double, dataIndex: Double) -> [DataByCoordSys] {
            [DataByCoordSys(
                coordSysId: "grid_0", coordSysIndex: 0,
                coordSysType: "cartesian2d", coordSysMainType: "grid",
                dataByAxis: [DataByAxis(
                    value: value, axisIndex: 0, axisDim: "x", axisType: "xAxis", axisId: "x_0",
                    seriesDataIndices: [AxisTriggerDataIndex(
                        seriesIndex: 0, dataIndexInside: dataIndex, dataIndex: dataIndex
                    )],
                    valueLabelPrecision: nil, valueLabelFormatter: nil
                )]
            )]
        }

        // (a) first show → built.
        show(tree(value: 1, dataIndex: 1), 100, 100)
        guard let firstEl = tv.contentEl else {
            XCTFail("_showAxisTooltip must build the ZRText box on the first call"); return
        }
        XCTAssertTrue((firstEl.textStyle?.text ?? "").contains("B"),
                      "sanity: axis value 1 is category B")

        // (b) an EQUIVALENT but freshly allocated tree at a new pointer position → NOT rebuilt, MOVED.
        let movedFromX = firstEl.x
        show(tree(value: 1, dataIndex: 1), 160, 140)
        XCTAssertTrue(tv.contentEl === firstEl,
                      "an equivalent dataByCoordSys must take the position-only branch (same ZRText)")
        XCTAssertNotEqual(firstEl.x, movedFromX,
                          "the position-only branch must move the existing box")

        // (c) a tree whose axis VALUE differs → rebuilt.
        show(tree(value: 2, dataIndex: 2), 160, 140)
        guard let secondEl = tv.contentEl else {
            XCTFail("the box must exist after the rebuild"); return
        }
        XCTAssertFalse(secondEl === firstEl,
                       "a different axis value must rebuild the content (new ZRText)")
        XCTAssertTrue((secondEl.textStyle?.text ?? "").contains("C"),
                      "sanity: axis value 2 is category C")

        // (d) same value again but a different seriesDataIndices dataIndex → rebuilt.
        show(tree(value: 2, dataIndex: 2), 160, 140)
        XCTAssertTrue(tv.contentEl === secondEl, "sanity: the repeat must NOT rebuild")
        show(tree(value: 2, dataIndex: 1), 160, 140)
        XCTAssertFalse(tv.contentEl === secondEl,
                       "a different seriesDataIndices dataIndex must rebuild the content")

        // (e) hiding clears the memo, so the next identical show must rebuild again.
        guard let thirdEl = tv.contentEl else { XCTFail("box must exist"); return }
        view.ec.dispatchAction(Payload(type: "hideTip"))
        show(tree(value: 2, dataIndex: 1), 160, 140)
        XCTAssertFalse(tv.contentEl === thirdEl,
                       "hideTip must clear _lastDataByCoordSys so the content is rebuilt on the next show")
    }

    // ------------------------------------------------------------------------
    // 3) A `setOption` that only changes something that the comparison does not see (here the `formatter`) must
    //    not leave the old content on screen while the pointer moves inside one category.
    // ------------------------------------------------------------------------
    func testHoverAfterSetOptionUsesTheNewFormatter() {
        let view = makeAxisBarView()
        _ = view.zr.storage.getDisplayList(true)
        let bx = barCenterX(view, 1)     // category "B"
        let gy: Double = 45.0

        view._injectPointerForTest(type: "mousemove", zrX: bx, zrY: gy)
        guard let tv = view.tooltipView, let firstEl = tv.contentEl else {
            XCTFail("hovering an axis chart must create the TooltipView and its ZRText box"); return
        }

        // Change ONLY the formatter — the dataByCoordSys tree and every `cbParams.data` the memo compares
        // stay byte-identical, so without the invalidation the next hover takes the no-change branch.
        view.setOption(["tooltip": [
            "trigger": "axis", "hideDelay": 0.0, "formatter": "CUSTOM-AXIS-FORMATTER"
        ] as [String: Any]])
        _ = view.zr.storage.getDisplayList(true)

        view._injectPointerForTest(type: "mousemove", zrX: bx + 3, zrY: gy)
        guard let newEl = tv.contentEl else {
            XCTFail("the tooltip box must exist after the re-hover"); return
        }
        XCTAssertFalse(newEl === firstEl,
                       "the next hover rebuilds the content instead of only moving the stale box")
        XCTAssertTrue((newEl.textStyle?.text ?? "").contains("CUSTOM-AXIS-FORMATTER"),
                      "the rebuilt box must use the NEW formatter — got:\n\(newEl.textStyle?.text ?? "")")
    }
}

// Entering pie sectors sweep open: endAngle animates from startAngle to the final angle when animation
// is on; sectors are at final angle with no animator when off. Faithful to PieView.ts PiePiece expansion.
import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class PieTransitionTests: XCTestCase {

    private func firstSector(_ el: Element) -> Sector? {
        if let s = el as? Sector { return s }
        if let g = el as? Group { for c in g.children() { if let hit = firstSector(c) { return hit } } }
        return nil
    }

    // Collect sectors in scene-graph (data) order.
    private func allSectors(_ el: Element, into out: inout [Sector]) {
        if let s = el as? Sector { out.append(s) }
        if let g = el as? Group { for c in g.children() { allSectors(c, into: &out) } }
    }

    private func option(_ animation: Bool) -> [String: Any] {
        [
            "animation": animation,
            "series": [["type": "pie", "radius": "60%",
                        "data": [["value": 40.0, "name": "a"], ["value": 60.0, "name": "b"]]]]
        ]
    }

    func test_sector_sweeps_open_when_animation_on() {
        let ec = ECharts(width: 400, height: 400)
        ec.setOption(option(true))
        guard let sec = firstSector(ec.getRoot()) else { return XCTFail("no pie sector") }
        XCTAssertGreaterThan(sec.animators.count, 0, "sector should have an expansion animator when animation on")
        // NOTE: we do NOT assert the live shape is synchronously collapsed here — initProps'
        //   `setToFinal: true` (basicTransition.swift) jumps the live shape to its FINAL value
        //   immediately (the same behavior observed for scatter's scaleX in Task 1), so a synchronous
        //   read of sec.shape is already the final angle by the time setOption returns. The genuine
        //   proof of a collapsed->final sweep is the track-step assertion below.

        // Strengthen: find the "shape" animator and step its "endAngle" track directly on the
        // animator's real target (the Path's internal shape-accessor CLASS — a value-type SectorShape
        // struct copy would NOT observe the mutation, since Track.step's `animationSet` call only
        // mutates whatever it's handed; the accessor writes back into `path.shape` for us). This proves
        // a genuine sweep-open delta (collapsed at t=0, final at t=1), not just animator presence.
        guard let animator = sec.animators.first(where: { $0.targetName == "shape" }) else {
            return XCTFail("no shape-targeted animator on sector")
        }
        guard let track = animator.getTrack("endAngle") else {
            return XCTFail("no endAngle track on the shape animator")
        }
        let target = animator.getTarget()
        track.step(target, 0.0)
        let startAngle = (sec.shape as? SectorShape)?.startAngle ?? .infinity
        XCTAssertEqual((sec.shape as? SectorShape)?.endAngle ?? .nan, startAngle, accuracy: 1e-6,
                       "endAngle track at t=0 should be collapsed (== startAngle)")
        track.step(target, 1.0)
        XCTAssertNotEqual((sec.shape as? SectorShape)?.endAngle ?? 0, startAngle,
                          "endAngle track at t=1 should be swept open")
    }

    // The clockwise-sweep fix: on the FIRST render of the whole pie, every sector is seeded collapsed
    // onto the pie's shared GLOBAL start angle (the first sector's startAngle) and BOTH its startAngle
    // and endAngle animate out — so the pie draws on like a sweeping clock hand (upstream PieView.ts
    // `startAngle != null` branch). The bug was that non-first sectors opened in place from their OWN
    // final start (only endAngle animated), so this test targets the SECOND sector, whose global start
    // differs from its own start. Regression guard: the buggy code has no `startAngle` track here at all.
    func test_nonfirst_sector_sweeps_from_global_start() {
        let ec = ECharts(width: 400, height: 400)
        ec.setOption(option(true))
        var sectors: [Sector] = []
        allSectors(ec.getRoot(), into: &sectors)
        guard sectors.count >= 2 else { return XCTFail("expected >= 2 pie sectors, got \(sectors.count)") }

        // Live shapes have already jumped to FINAL (initProps setToFinal) by the time setOption returns.
        let globalStart = (sectors[0].shape as? SectorShape)?.startAngle ?? .nan   // first sector's own start
        let second = sectors[1]
        let ownStart = (second.shape as? SectorShape)?.startAngle ?? .nan          // second sector's own start
        XCTAssertFalse(globalStart.isNaN || ownStart.isNaN, "sector shapes must be sectors")
        XCTAssertNotEqual(globalStart, ownStart, accuracy: 1e-6,
                          "precondition: the second sector's own start must differ from the global start")

        guard let animator = second.animators.first(where: { $0.targetName == "shape" }) else {
            return XCTFail("no shape-targeted animator on the second sector")
        }
        // The fix REQUIRES a startAngle track here (the buggy in-place open animated only endAngle).
        guard let startTrack = animator.getTrack("startAngle") else {
            return XCTFail("second sector has no startAngle track — it opened in place, not a global sweep")
        }
        let target = animator.getTarget()
        startTrack.step(target, 0.0)
        XCTAssertEqual((second.shape as? SectorShape)?.startAngle ?? .nan, globalStart, accuracy: 1e-6,
                       "at t=0 the second sector's startAngle should be collapsed onto the GLOBAL start")
        startTrack.step(target, 1.0)
        XCTAssertEqual((second.shape as? SectorShape)?.startAngle ?? .nan, ownStart, accuracy: 1e-6,
                       "at t=1 the second sector's startAngle should reach its own final start")
    }

    func test_sector_final_angle_when_animation_off() {
        let ec = ECharts(width: 400, height: 400)
        ec.setOption(option(false))
        guard let sec = firstSector(ec.getRoot()) else { return XCTFail("no pie sector") }
        XCTAssertEqual(sec.animators.count, 0, "no animator when animation off")
        let sh = sec.shape as? SectorShape
        XCTAssertNotEqual(sh?.endAngle ?? 0, sh?.startAngle ?? 0, "sector at final (non-collapsed) angle when off")
    }

    func test_outer_label_fades_and_guide_line_draws_on_entrance() {
        let ec = ECharts(width: 400, height: 400)
        ec.setOption(option(true))
        guard let sec = firstSector(ec.getRoot()),
              let label = sec.getTextContent(),
              let guide = sec.getTextGuideLine() else {
            return XCTFail("pie sector should own an outer label and guide line")
        }

        let labelAnimator = label.animators.first {
            $0.targetName == "style" && $0.getTrack("opacity") != nil
        }
        XCTAssertNotNil(labelAnimator, "global LabelManager should fade the label on first appearance")
        if let animator = labelAnimator, let track = animator.getTrack("opacity") {
            track.step(animator.getTarget(), 0)
            XCTAssertEqual(label.textStyle.opacity ?? -1, 0, accuracy: 1e-9)
            track.step(animator.getTarget(), 1)
            XCTAssertEqual(label.textStyle.opacity ?? -1, 1, accuracy: 1e-9)
        }

        let lineAnimator = guide.animators.first {
            $0.targetName == "style" && $0.getTrack("strokePercent") != nil
        }
        XCTAssertNotNil(lineAnimator, "global LabelManager should draw the guide line on first appearance")
        if let animator = lineAnimator, let track = animator.getTrack("strokePercent") {
            track.step(animator.getTarget(), 0)
            XCTAssertEqual(guide.pathStyle.strokePercent ?? -1, 0, accuracy: 1e-9)
            track.step(animator.getTarget(), 1)
            XCTAssertEqual(guide.pathStyle.strokePercent ?? -1, 1, accuracy: 1e-9)
        }
    }

    func test_corner_radius_and_direction_of_a_later_option() {
        for animation in [false, true] {
            let ec = ECharts(width: 400, height: 400)
            ec.setOption(option(animation))
            func finish() {
                var sectors: [Sector] = []
                allSectors(ec.getRoot(), into: &sectors)
                for animator in sectors.flatMap({ $0.animators }) {
                    if let clip = animator.getClip() {
                        _ = clip.step(0, 0)
                        if clip.step(10_000, 10_000) { clip.ondestroy() }
                    }
                }
            }
            func shapes() -> [SectorShape] {
                var sectors: [Sector] = []
                allSectors(ec.getRoot(), into: &sectors)
                return sectors.compactMap { $0.shape as? SectorShape }
            }
            finish()
            for (radius, expected) in [(5.0, [5, 5, 5, 5]), ([10.0, 2.0], [10, 2]), (0.0, [0, 0, 0, 0])] as [(Any, [Double])] {
                ec.setOption(["series": [["itemStyle": ["borderRadius": radius]]]])
                finish()
                XCTAssertEqual(shapes().map { $0.cornerRadius }, [.array(expected), .array(expected)], "animation: \(animation)")
            }
            XCTAssertEqual(shapes().map { $0.clockwise }, [true, true])
            ec.setOption(["series": [["clockwise": false]]])
            finish()
            XCTAssertEqual(shapes().map { $0.clockwise }, [false, false])
        }
    }

    func test_label_animation_is_disabled_with_series_animation() {
        let ec = ECharts(width: 400, height: 400)
        ec.setOption(option(false))
        guard let sec = firstSector(ec.getRoot()),
              let label = sec.getTextContent(),
              let guide = sec.getTextGuideLine() else {
            return XCTFail("pie sector should own an outer label and guide line")
        }
        XCTAssertFalse(label.animators.contains { $0.getTrack("opacity") != nil })
        XCTAssertFalse(guide.animators.contains { $0.getTrack("strokePercent") != nil })
        XCTAssertEqual(label.textStyle.opacity ?? 1, 1, accuracy: 1e-9)
        XCTAssertEqual(guide.pathStyle.strokePercent ?? 1, 1, accuracy: 1e-9)
    }
}

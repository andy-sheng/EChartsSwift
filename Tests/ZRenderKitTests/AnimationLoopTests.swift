// The frame loop and the lifetime of clips. Upstream leaves both to the browser. No upstream counterpart.
import XCTest
@testable import ZRenderKit

final class AnimationLoopTests: XCTestCase {

    private final class Target: AnimationTarget {
        var x: Double = 0
        func animationGet(_ key: String) -> Any? { return x }
        func animationSet(_ key: String, _ value: Any?) { x = value as? Double ?? x }
    }

    /// Runs frames until every clip has ended. How long that takes depends on how busy the machine is.
    private func runToTheEnd(_ animation: Animation) {
        let limit = Date().addingTimeInterval(30)
        while !animation.isFinished() && Date() < limit {
            animation.update()
            Thread.sleep(forTimeInterval: 0.002)
        }
    }

    func testChainedAnimatorRunsToItsEnd() {
        let animation = Animation()
        let target = Target()
        var frames = 0
        var done = 0
        animation.animate(target, nil)
            .when(20, ["x": 10.0])
            .during { _, _ in frames += 1 }
            .done { done += 1 }
            .start()
        runToTheEnd(animation)
        XCTAssertEqual(target.x, 10)
        XCTAssertGreaterThan(frames, 0)
        XCTAssertEqual(done, 1)
        XCTAssertTrue(animation.isFinished())
    }

    func testChainedAnimatorIsReleased() {
        // At its end, when the animation is cleared, and when the animation itself goes away.
        weak var ended: Animator<Target>?
        weak var cleared: Animator<Target>?
        weak var dropped: Animator<Target>?
        weak var weakAnimation: Animation?
        autoreleasepool {
            let animation = Animation()
            weakAnimation = animation
            func animate(_ time: Double) -> Animator<Target> {
                return animation.animate(Target(), nil).when(time, ["x": 10.0]).start()
            }
            ended = animate(1)
            runToTheEnd(animation)
            XCTAssertNil(ended)
            cleared = animate(1000)
            XCTAssertNotNil(cleared)
            animation.clear()
            XCTAssertNil(cleared)
            dropped = animate(1000)
            _ = animate(1000)
            XCTAssertNotNil(dropped)
        }
        XCTAssertNil(weakAnimation)
        XCTAssertNil(dropped)
    }

    func testAnimationWithManyClipsCanBeReleased() {
        // The clips are a linked list; it must not be released recursively.
        weak var last: Clip?
        autoreleasepool {
            let animation = Animation()
            for _ in 0..<200_000 {
                let clip = Clip(ClipProps(life: 1000))
                animation.addClip(clip)
                last = clip
            }
            XCTAssertNotNil(last)
        }
        XCTAssertNil(last)
    }

    func testHostIsToldWhenTheLoopStarts() {
        let animation = Animation()
        var starts = 0
        animation.onStartLoop = { starts += 1 }
        XCTAssertFalse(animation.isRunning)
        XCTAssertFalse(animation.step())

        animation.start()
        animation.start()
        XCTAssertEqual(starts, 1)
        XCTAssertTrue(animation.step())

        animation.pause()
        XCTAssertFalse(animation.isRunning)
        XCTAssertFalse(animation.step())
        animation.resume()
        XCTAssertEqual(starts, 2)
        XCTAssertTrue(animation.isRunning)

        animation.stop()
        XCTAssertFalse(animation.step())
        // Paused and resumed while stopped: nothing to run.
        animation.pause()
        animation.start()
        XCTAssertEqual(starts, 2)
        animation.resume()
        XCTAssertEqual(starts, 3)
    }

    func testZRenderLoopStopsWhenStillAndStartsOnChange() {
        let zr = ZRender(1, painter: StillPainter())
        var starts = 0
        zr.animation.onStartLoop = { starts += 1 }
        let circle = Circle()
        zr.add(circle)
        var frames = 0
        while zr.animation.step() {
            frames += 1
            XCTAssertLessThan(frames, 100)
            if frames >= 100 { return }
        }
        // Upstream stops after more than 10 still frames.
        XCTAssertGreaterThanOrEqual(frames, 10)
        XCTAssertEqual(starts, 0)

        circle.animateTo(["shape": ["r": 10.0]], { var c = ElementAnimateConfig(); c.duration = 5; return c }())
        XCTAssertEqual(starts, 1)
        while zr.animation.step() { Thread.sleep(forTimeInterval: 0.001) }
        XCTAssertEqual((circle.shape as? CircleShape)?.r, 10)
        zr.dispose()
    }

    private final class StillPainter: PainterBase {
        func refresh(_ displayList: [Displayable]) {}
        func resize(_ width: Double?, _ height: Double?, _ dpr: Double?) {}
        func clear() {}
        func getWidth() -> Double { return 100 }
        func getHeight() -> Double { return 100 }
        func dispose() {}
    }
}

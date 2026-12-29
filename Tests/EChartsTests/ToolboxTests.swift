// Images of a chart and of a group, and the toolbox: a file to save, and the data to read and change.

#if os(macOS)
import AppKit
@testable import ECharts
import ImageIO
import XCTest

final class ToolboxTests: CoreTestCase {

    private func make(_ option: [String: Any], width: Double = 400, height: Double = 300) throws -> EChartsChart {
        let chart = try XCTUnwrap(EChartsChart(width: width, height: height, scale: 1))
        chart.setOption(["animation": false].merging(option) { $1 })
        runFrames(chart)
        return chart
    }

    private func runFrames(_ chart: EChartsChart) {
        var count = 0
        while chart.wantsFrames && count < 300 {
            chart.frame()
            count += 1
        }
    }

    private func color(_ image: CGImage?, _ x: Int, _ y: Int) throws -> [UInt8] {
        let image = try XCTUnwrap(image)
        var pixel = [UInt8](repeating: 0, count: 4)
        let context = try XCTUnwrap(CGContext(
            data: &pixel, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ))
        context.draw(image, in: CGRect(x: -x, y: y - image.height + 1, width: image.width, height: image.height))
        return pixel
    }

    private func size(_ image: CGImage?) -> [Int] { return image.map { [$0.width, $0.height] } ?? [] }

    private func square(_ color: String) -> [String: Any] {
        return ["type": "rect", "shape": ["x": 10, "y": 10, "width": 80, "height": 80], "style": ["fill": color]]
    }

    func testAnImageOfAChart() throws {
        let chart = try make(["graphic": [square("#00ff00")], "title": ["text": "█████", "left": 200, "top": 10]])
        defer { chart.dispose() }
        XCTAssertEqual(size(chart.getImage()), [400, 300])
        XCTAssertEqual(try color(chart.getImage(), 50, 50), [0, 255, 0, 255])
        XCTAssertEqual(try color(chart.getImage(), 5, 5), [0, 0, 0, 0])

        let image = chart.getImage(.init(pixelRatio: 2, backgroundColor: "#0000ff", excludeComponents: ["title"]))
        XCTAssertEqual(size(image), [800, 600])
        XCTAssertEqual(try color(image, 100, 100), [0, 255, 0, 255])
        XCTAssertEqual(try color(image, 10, 10), [0, 0, 255, 255])
        XCTAssertNotEqual(try color(chart.getImage(), 215, 20), [0, 0, 0, 0], "the title")
        XCTAssertEqual(try color(image, 430, 40), [0, 0, 255, 255], "without the title")

        for type in [EChartsImageOptions.FileType.png, .jpeg] {
            let url = try XCTUnwrap(chart.getDataURL(.init(type: type, backgroundColor: "#ffffff")))
            let prefix = "data:image/\(type.rawValue);base64,"
            XCTAssertTrue(url.hasPrefix(prefix), String(url.prefix(40)))
            let data = try XCTUnwrap(Data(base64Encoded: String(url.dropFirst(prefix.count))))
            let source = try XCTUnwrap(CGImageSourceCreateWithData(data as CFData, nil))
            XCTAssertEqual(CGImageSourceGetType(source) as String?, "public.\(type.rawValue)")
            XCTAssertEqual(size(CGImageSourceCreateImageAtIndex(source, 0, nil)), [400, 300])
        }
        chart.dispose()
        XCTAssertNil(chart.getImage())
    }

    func testAnImageOfConnectedCharts() throws {
        let left = try make(["graphic": [square("#ff0000")]], width: 100, height: 100)
        // What sticks out of a chart is cut off.
        var wide = square("#0000ff")
        wide["shape"] = ["x": -50, "y": 10, "width": 100, "height": 80]
        let right = try make(["graphic": [wide], "backgroundColor": "#ffff00"], width: 100, height: 100)
        defer {
            EChartsChart.disconnect("images")
            left.dispose()
            right.dispose()
        }
        left.place = { CGPoint(x: 30, y: 200) }
        right.place = { CGPoint(x: 150, y: 220) }
        XCTAssertEqual(size(left.getConnectedImage()), [100, 100], "there is no group")
        for chart in [left, right] { chart.group = "images" }
        EChartsChart.connect("images")
        let image = left.getConnectedImage(.init(pixelRatio: 2, connectedBackgroundColor: "#00ff00"))
        XCTAssertEqual(size(image), [440, 240])
        XCTAssertEqual(try color(image, 100, 100), [255, 0, 0, 255])
        XCTAssertEqual(try color(image, 220, 100), [0, 255, 0, 255], "between them")
        XCTAssertEqual(try color(image, 250, 140), [0, 0, 255, 255])
        XCTAssertEqual(try color(image, 400, 140), [255, 255, 0, 255], "the background of the right one")
        XCTAssertEqual(try color(image, 300, 20), [0, 255, 0, 255], "above the right one")
        XCTAssertNotNil(right.getConnectedDataURL())
    }

    /// A chart with one feature in the toolbox, whose icon is around the point 10, 10
    private func make(_ name: String, _ feature: [String: Any]) throws -> EChartsChart {
        let icon = feature.merging(["icon": "M0,0L10,0L10,10L0,10Z"]) { $1 }
        return try make([
            "toolbox": ["left": 0, "top": 0, "itemSize": 20, "padding": 0, "feature": [name: icon]] as [String: Any],
            "xAxis": ["data": ["a", "b"]], "yAxis": [String: Any](), "series": [["type": "bar", "name": "s", "data": [3, 1]]]
        ])
    }

    private func click(_ chart: EChartsChart) {
        chart.mouseMoved(x: 10, y: 10)
        chart.mouseDown(x: 10, y: 10)
        chart.mouseUp(x: 10, y: 10)
        runFrames(chart)
    }

    func testTheToolboxSavesAnImage() throws {
        let chart = try make("saveAsImage", ["name": "sales", "pixelRatio": 2])
        defer { chart.dispose() }
        click(chart)
        var files: [EChartsImageFile] = []
        chart.onSaveAsImage = { files.append($0) }
        click(chart)
        let file = try XCTUnwrap(files.first)
        XCTAssertEqual(files.count, 1)
        XCTAssertEqual(file.name, "sales.png")
        XCTAssertEqual(size(file.image), [800, 600])
        XCTAssertEqual(file.data?.prefix(4), Data([0x89, 0x50, 0x4e, 0x47]))
        XCTAssertEqual(try color(file.image, 20, 20), [255, 255, 255, 255], "on white, and without the toolbox")
    }

    func testTheDataAreShownAndChanged() throws {
        let chart = try make("dataView", ["lang": ["Data", "Done", "Apply"], "textColor": "rgba(255, 0, 0, 0.5)"])
        defer { chart.dispose() }
        var shown: EChartsDataView?
        var hidden = 0
        chart.onShowDataView = { shown = $0 }
        chart.onHideDataView = { view in
            XCTAssertTrue(view === shown)
            shown = nil
            hidden += 1
        }
        click(chart)
        let view = try XCTUnwrap(shown)
        XCTAssertEqual([view.title, view.closeText, view.refreshText], ["Data", "Done", "Apply"])
        XCTAssertEqual(view.text, " \ts\na\t3\nb\t1")
        XCTAssertNil(view.html)
        XCTAssertFalse(view.isReadOnly)
        XCTAssertEqual(view.color("textColor")?.components, [1, 0, 0, 0.5])
        view.close()
        XCTAssertEqual(hidden, 1)

        click(chart)
        try XCTUnwrap(shown).refresh(" \ts\na\t3\nb\t100")
        XCTAssertEqual(hidden, 2)
        runFrames(chart)
        XCTAssertNotNil(chart.convertToPixel(finder: ["seriesIndex": 0], value: ["b", 100]))
        let series = (chart.option?["series"] as? [[String: Any]])?.first
        XCTAssertTrue("\(series?["data"] ?? "")".contains("100"), "\(series ?? [:])")
    }

    func testTheContentOfTheApp() throws {
        var changed: String?
        let toContent: EChartsFunction = { option in
            let series = ((option.first as? [String: Any])?["series"] as? [[String: Any]])?.first
            return "<b>\(series?["name"] ?? "")</b>"
        }
        let toOption: EChartsFunction = { arguments in
            changed = arguments.first as? String
            return ["title": ["text": "changed"]]
        }
        let chart = try make("dataView", ["optionToContent": toContent, "contentToOption": toOption])
        defer { chart.dispose() }
        var shown: EChartsDataView?
        chart.onShowDataView = { shown = $0 }
        click(chart)
        XCTAssertEqual(shown?.html, "<b>s</b>")
        XCTAssertNil(shown?.text)
        shown?.refresh("<b>t</b>")
        XCTAssertEqual(changed, "<b>t</b>")
        XCTAssertEqual((chart.option?["title"] as? [[String: Any]])?.first?["text"] as? String, "changed")
    }

    func testTheViewShowsASheet() throws {
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 600, height: 500), styleMask: [.borderless], backing: .buffered, defer: true)
        window.isReleasedWhenClosed = false
        // A sheet needs a window that is on the screen, but nobody has to see it.
        window.alphaValue = 0
        window.ignoresMouseEvents = true
        window.orderBack(nil)
        defer { window.close() }
        let view = EChartsView(frame: NSRect(x: 40, y: 100, width: 400, height: 300))
        window.contentView?.addSubview(view)
        let chart = try XCTUnwrap(view.chart)
        XCTAssertEqual(chart.place?(), CGPoint(x: 40, y: window.frame.height - 400))

        chart.setOption([
            "animation": false,
            "toolbox": ["left": 0, "top": 0, "itemSize": 20, "padding": 0, "feature": ["dataView": [:] as [String: Any]]] as [String: Any],
            "xAxis": ["data": ["a", "b"]], "yAxis": [String: Any](), "series": [["type": "bar", "name": "s", "data": [3, 1]]]
        ])
        runFrames(chart)
        click(chart)
        let sheet = try XCTUnwrap(window.attachedSheet?.contentViewController?.view)
        func all<T>(_ type: T.Type, in view: NSView) -> [T] {
            return (view as? T).map { [$0] } ?? view.subviews.flatMap { all(type, in: $0) }
        }
        let text = try XCTUnwrap(all(NSTextView.self, in: sheet).first)
        XCTAssertEqual(text.string, " \ts\na\t3\nb\t1")
        text.string = " \ts\na\t3\nb\t50"
        let buttons = all(NSButton.self, in: sheet)
        XCTAssertEqual(buttons.map(\.title), ["Close", "Refresh"])
        buttons[1].performClick(nil)
        XCTAssertNil(window.attachedSheet)
        XCTAssertTrue("\((chart.option?["series"] as? [Any])?.first ?? "")".contains("50"))

        click(chart)
        XCTAssertNotNil(window.attachedSheet)
        view.dispose()
        XCTAssertNil(window.attachedSheet, "the end of the chart closes it")
    }

    func testAnAnimatedResizeAndASilentOne() throws {
        let chart = try make(["animation": true, "xAxis": ["data": ["a", "b"]], "yAxis": [String: Any](), "series": [["type": "bar", "data": [3, 1]]]])
        defer { chart.dispose() }
        var images = 0
        var updates = 0
        chart.onImage = { _ in images += 1 }
        chart.on("updated") { _ in updates += 1 }
        chart.resize(width: 300, height: 300, scale: 1)
        runFrames(chart)
        XCTAssertLessThanOrEqual(images, 2)
        XCTAssertEqual(updates, 1)
        images = 0
        chart.resize(width: 400, height: 300, scale: 1, animation: ["duration": 100])
        while chart.wantsFrames {
            chart.frame()
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01))
        }
        XCTAssertGreaterThan(images, 4)
        XCTAssertEqual(updates, 2)
        chart.resize(width: 300, height: 300, scale: 1, silent: true)
        chart.setTheme(["backgroundColor": "#ffffff"], silent: true)
        XCTAssertEqual(updates, 2)
        chart.setTheme(["backgroundColor": "#000000"])
        XCTAssertEqual(updates, 3)

        let before = EChartsPlatform.log
        defer { EChartsPlatform.log = before }
        var logs: [String] = []
        EChartsPlatform.log = { logs.append($0) }
        chart.showLoading("spinner", ["text": "Wait"])
        XCTAssertTrue(logs.contains { $0.contains("spinner") }, "\(logs)")
        logs = []
        chart.showLoading("default", ["text": "Wait"])
        chart.showLoading(["text": "Wait"])
        chart.hideLoading()
        XCTAssertEqual(logs, [])
    }
}

#endif

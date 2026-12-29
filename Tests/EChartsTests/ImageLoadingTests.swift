// Images that load by themselves: data URLs, files and servers, the loader of an app, and what waits for them.

#if os(macOS)
import CoreGraphics
@testable import ECharts
import ImageIO
import UniformTypeIdentifiers
import XCTest

/// Answers the requests of `URLSession.shared` in this process.
private final class Server: URLProtocol {
    static var files: [String: Data] = [:]
    static var requests: [String] = []

    override class func canInit(with request: URLRequest) -> Bool { return request.url?.host == "images.test" }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { return request }
    override func stopLoading() {}

    override func startLoading() {
        let url = request.url!
        DispatchQueue.main.sync { Self.requests.append(url.path) }
        let data = Self.files[url.path]
        let response = HTTPURLResponse(url: url, statusCode: data == nil ? 404 : 200, httpVersion: nil, headerFields: nil)!
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: data ?? Data("Not found".utf8))
        client?.urlProtocolDidFinishLoading(self)
    }
}

final class ImageLoadingTests: CoreTestCase {

    private var logs: [String] = []
    private var time = 0.0

    override func setUpWithError() throws {
        try super.setUpWithError()
        URLProtocol.registerClass(Server.self)
        let (log, now, loader) = (EChartsPlatform.log, EChartsImages.now, EChartsImages.loader)
        EChartsPlatform.log = { [unowned self] in logs.append($0) }
        EChartsImages.now = { [unowned self] in time }
        EChartsImages.removeAll()
        addTeardownBlock {
            (EChartsPlatform.log, EChartsImages.now, EChartsImages.loader) = (log, now, loader)
            URLProtocol.unregisterClass(Server.self)
            (Server.files, Server.requests) = ([:], [])
        }
    }

    private func picture(_ red: CGFloat, _ green: CGFloat, _ blue: CGFloat, _ width: Int, _ height: Int) -> CGImage {
        let context = CGContext(
            data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        )!
        context.setFillColor(red: red, green: green, blue: blue, alpha: 1)
        context.fill(CGRect(x: 0, y: 0, width: width, height: height))
        return context.makeImage()!
    }

    private func png(_ image: CGImage) -> Data {
        let data = NSMutableData()
        let file = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil)!
        CGImageDestinationAddImage(file, image, nil)
        CGImageDestinationFinalize(file)
        return data as Data
    }

    private func dataURL(_ image: CGImage) -> String {
        return "data:image/png;base64," + png(image).base64EncodedString()
    }

    private func isRed(_ chart: EChartsChart, _ x: Int, _ y: Int) throws -> Bool {
        let color = try color(chart.getImage(), x, y)
        return color[0] > 200 && color[1] < 60 && color[2] < 60 && color[3] == 255
    }

    /// Lets the images arrive, and paints.
    private func wait(_ chart: EChartsChart, until done: () throws -> Bool) rethrows -> Bool {
        let end = Date(timeIntervalSinceNow: 5)
        while Date() < end {
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.005))
            runFrames(chart)
            if try done() { return true }
        }
        return false
    }

    /// An image whose width comes from its file, 10 from the right
    private func logo(_ source: String) -> [String: Any] {
        return ["graphic": [["type": "image", "right": 10, "top": 0, "style": ["image": source]] as [String: Any]]]
    }

    func testASmallImageInTheOptionIsInTheFirstFrame() throws {
        let chart = try XCTUnwrap(EChartsChart(width: 400, height: 300, scale: 1))
        defer { chart.dispose() }
        chart.setOption(logo(dataURL(picture(1, 0, 0, 40, 20))).merging(["animation": false]) { $1 })
        chart.frame()
        XCTAssertTrue(try isRed(chart, 351, 10))
        XCTAssertFalse(try isRed(chart, 349, 10))
    }

    func testEverythingWithAnImageWaitsForIt() throws {
        // Large enough to be decoded beside the main thread
        let red = dataURL(picture(1, 0, 0, 1200, 600))
        let label: [String: Any] = [
            "formatter": "{icon|}", "rich": ["icon": ["height": 20, "backgroundColor": ["image": red]] as [String: Any]]
        ]
        let chart = try make([
            "grid": ["left": 100, "top": 0, "width": 200, "height": 200],
            "xAxis": ["show": false, "data": ["a", "b"]],
            "yAxis": ["max": 2, "splitLine": ["show": false], "axisLabel": label.merging(["margin": 0]) { $1 }] as [String: Any],
            "graphic": [["type": "image", "right": 0, "bottom": 0, "style": ["image": red, "height": 30]] as [String: Any]],
            "series": [
                ["type": "scatter", "symbol": "image://" + red, "symbolSize": 20, "data": [1],
                 "itemStyle": ["opacity": 1]] as [String: Any],
                ["type": "bar", "barWidth": 100, "data": [NSNull(), 2],
                 "itemStyle": ["color": ["image": red, "repeat": "repeat"]]] as [String: Any]
            ]
        ])
        defer { chart.dispose() }
        // The point, the bar, the label of the axis at 0, and the graphic: 60 wide for a height of 30
        let places = [[150, 100], [250, 100], [70, 196], [342, 298]]
        for place in places { XCTAssertFalse(try isRed(chart, place[0], place[1]), "\(place)") }
        XCTAssertTrue(try wait(chart) { try places.allSatisfy { try isRed(chart, $0[0], $0[1]) } })
        XCTAssertFalse(try isRed(chart, 338, 298))
        XCTAssertEqual(logs, [])
    }

    func testAFile() throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("echarts \(UUID().uuidString).png")
        try png(picture(1, 0, 0, 40, 20)).write(to: url)
        defer { try? FileManager.default.removeItem(at: url) }
        for source in [url.path, url.absoluteString] {
            let chart = try make(logo(source))
            defer { chart.dispose() }
            XCTAssertTrue(try wait(chart) { try isRed(chart, 351, 10) }, source)
        }
    }

    func testAServer() throws {
        Server.files["/logo.png"] = png(picture(1, 0, 0, 40, 20))
        let chart = try make(logo("https://images.test/logo.png"))
        defer { chart.dispose() }
        XCTAssertTrue(try wait(chart) { try isRed(chart, 351, 10) })
        // The next chart has it at once.
        let second = try make(logo("https://images.test/logo.png"))
        defer { second.dispose() }
        XCTAssertTrue(try isRed(second, 351, 10))
        XCTAssertEqual(Server.requests, ["/logo.png"])
    }

    func testAnImageThatIsNotThere() throws {
        let source = "https://images.test/none.png"
        let chart = try make(logo(source))
        defer { chart.dispose() }
        XCTAssertTrue(wait(chart) { !logs.isEmpty })
        XCTAssertEqual(logs, ["The image \(source) could not be loaded: the server answered with the status 404"])
        XCTAssertNil(EChartsImages.image(source))
        XCTAssertEqual(Server.requests.count, 1, "not again at once")

        time += 31
        Server.files["/none.png"] = png(picture(1, 0, 0, 40, 20))
        XCTAssertNil(EChartsImages.image(source))
        XCTAssertTrue(try wait(chart) { try isRed(chart, 351, 10) })
        XCTAssertEqual(logs.count, 1)
    }

    func testTheLoaderOfAnApp() throws {
        var asked: [String] = []
        var later: ((CGImage?) -> Void)?
        EChartsImages.loader = { [unowned self] source, completion in
            asked.append(source)
            if source == "now" { completion(picture(1, 0, 0, 40, 20)) } else { later = completion }
        }
        let now = try make(logo("now"))
        XCTAssertTrue(try isRed(now, 351, 10), "without waiting")
        now.dispose()

        let chart = try make(logo("later"))
        defer { chart.dispose() }
        XCTAssertFalse(try isRed(chart, 351, 10))
        let image = picture(1, 0, 0, 40, 20)
        DispatchQueue.global().async { later?(image) }
        XCTAssertTrue(try wait(chart) { try isRed(chart, 351, 10) })
        XCTAssertEqual(asked, ["now", "later"])

        // What the app gives itself is not asked for, also when a chart waits for it already.
        chart.setOption(logo("given"), notMerge: true)
        runFrames(chart)
        XCTAssertFalse(try isRed(chart, 351, 10))
        EChartsImages.put(image, for: "given")
        runFrames(chart)
        XCTAssertTrue(try isRed(chart, 351, 10))
    }

    func testTheCacheHasALimit() {
        let limit = EChartsImages.cacheLimit
        defer { EChartsImages.cacheLimit = limit }
        var asked: [String] = []
        EChartsImages.loader = { source, completion in
            asked.append(source)
            completion(nil)
        }
        EChartsImages.cacheLimit = 100 * 100 * 4 * 2
        for name in ["a", "b", "c"] {
            EChartsImages.put(picture(1, 0, 0, 100, 100), for: name)
            time += 1
        }
        XCTAssertNil(EChartsImages.image("a"), "the oldest one is gone")
        XCTAssertNotNil(EChartsImages.image("b"))
        XCTAssertNotNil(EChartsImages.image("c"))
        XCTAssertEqual(asked, ["a"])
    }
}

#endif

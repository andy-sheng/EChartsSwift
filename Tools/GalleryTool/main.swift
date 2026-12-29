// The examples of the gallery without a window. Hand-written. Build the Rust core before: scripts/build-rust-core.sh.
//
// usage:
//   GalleryTool --list
//   GalleryTool --render <dir> [--width <pixels>] [name …]
//       <dir>/<name>.png for each example, drawn by the chart of the Rust core with 2 pixels per point. A name that ends
//       with .js is a file that is no example.
//   GalleryTool --web <dir> [--width <pixels>] [name …]
//       The same, drawn by echarts.js in WebKit.
//   GalleryTool --compare <dir> [name …]
//       Both, as <name>.png and <name>.web.png. Prints one line for each: name, share of different pixels, notes. The
//       fonts and the edges of WebKit differ a little; scripts/compare-examples.sh compares the elements instead.
//       With --wait <seconds> before the names, --render, --web and --compare take the picture later.
//   GalleryTool --difference <dir> <dir> [name …]
//       The same line for the pictures of two directories.
//   GalleryTool --sources <dir>
//       The source that the editor of the app shows for each example.
//   GalleryTool --time [name …]
//       Milliseconds for each example: read its source, run it, draw the first frame, run it again after an edit.
//   GalleryTool --fuzz <seed> <edits> [name …]
//       Runs each source with random edits, as somebody would type them, and prints each before it runs: what the last
//       line shows if the process dies is an edit that crashes the app. A panic of the core is a line of its own.
#if os(macOS)
import AppKit
import ECharts
import GalleryCore
import ImageIO
import WebKit

let scale = 2.0

/// Examples that start empty and grow, or that load in steps: the picture is taken later.
/// (One whose data is painted in parts needs no entry: the picture is taken when the chart is finished.)
let settleSeconds: [String: Double] = [
    "official-lines-ny": 3, "official-line-race": 0.5, "official-bar-race": 0.5, "official-pie-pattern": 0.3,
    "official-scatter-map-brush": 0.6, "official-graph-force-dynamic": 3, "official-map-bar-morph": 0.1,
    "official-custom-wind": 12,
]

/// The pictures are without animation, but these examples show nothing then. They are taken while the animation runs, after so
/// many seconds.
let movingSeconds: [String: Double] = ["official-graphic-stroke-animation": 2.2]

/// The run loop turns, so timers fire, and the chart gets its frames.
@MainActor
func wait(_ seconds: Double, _ chart: EChartsChart? = nil, until done: () -> Bool = { false }) {
    let end = Date(timeIntervalSinceNow: seconds)
    while !done(), Date() < end {
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.005))
        if chart?.wantsFrames == true { chart?.frame() }
    }
}

/// For all examples, `--wait`
var moreSeconds = 0.0

/// How long the picture of a chart that never finishes waits, like one with ripples.
let patience = 2.0

/// The picture of the chart of the Rust core, after the source that the app shows has run.
@MainActor
func render(_ example: GalleryExample, notes: inout [String]) throws -> CGImage? {
    guard let script = ExampleScript() else { throw CocoaError(.fileReadNoSuchFile) }
    guard let chart = EChartsChart(width: example.width, height: example.height, scale: scale, locale: "ZH")
    else { throw CocoaError(.executableLoad) }
    var logged: [String] = [], image: CGImage?
    script.onLog = { level, message, line in
        if level != .log { logged.append("\(level) \(message)" + (line.map { " (line \($0))" } ?? "")) }
    }
    chart.onImage = { image = $0 }
    defer {
        script.stop()
        chart.dispose()
        notes += logged
    }
    let source = try ExampleSource(example.readSource())
    let moving = movingSeconds[example.name]
    try script.run(source.text, folds: source.folds, chart: chart, isStatic: moving == nil)
    chart.frame()
    if let moving {
        wait(moving, chart)
        return image
    }
    wait((settleSeconds[example.name] ?? 0.03) + moreSeconds, chart)
    wait(patience, chart, until: { !chart.wantsFrames })
    return image
}

/// The picture that echarts.js draws for the same source.
@MainActor
func renderWeb(_ example: GalleryExample, notes: inout [String]) throws -> CGImage? {
    let moving = movingSeconds[example.name]
    guard let page = try example.webPage(example.readSource(), isStatic: moving == nil, locale: "ZH") else { return nil }
    let frame = CGRect(x: 0, y: 0, width: example.width, height: example.height)
    let window = NSWindow(contentRect: frame, styleMask: [.borderless], backing: .buffered, defer: false)
    let web = WKWebView(frame: frame)
    window.contentView = web
    web.loadHTMLString(page, baseURL: nil)
    wait(20, until: { !web.isLoading })
    wait(moving ?? (settleSeconds[example.name] ?? 0.1) + moreSeconds)
    func ask(_ expression: String) -> Any? {
        var answer: Any?
        web.evaluateJavaScript(expression) { result, _ in answer = result ?? NSNull() }
        wait(20, until: { answer != nil })
        return answer
    }
    let end = Date(timeIntervalSinceNow: moving == nil ? patience : 0)
    while ask("window.__finished") as? Bool == false, Date() < end { wait(0.05) }
    var image: CGImage?, isDone = false
    web.takeSnapshot(with: nil) { snapshot, _ in
        image = snapshot?.cgImage(forProposedRect: nil, context: nil, hints: nil)
        isDone = true
    }
    wait(20, until: { isDone })
    if let error = ask("window.__error") as? String, !error.isEmpty { notes.append(error) }
    return image
}

// MARK: - Pictures

func context(_ width: Int, _ height: Int) -> CGContext {
    return CGContext(
        data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
}

/// On white, as on the page of the website.
func draw(_ image: CGImage, width: Int, height: Int) -> CGContext {
    let context = context(width, height), bounds = CGRect(x: 0, y: 0, width: width, height: height)
    context.setFillColor(.white)
    context.fill(bounds)
    context.interpolationQuality = .high
    context.draw(image, in: bounds)
    return context
}

func difference(_ a: CGImage, _ b: CGImage) -> Double {
    guard a.width == b.width, a.height == b.height else { return 1 }
    let (first, second) = (draw(a, width: a.width, height: a.height), draw(b, width: a.width, height: a.height))
    let count = a.width * a.height
    let x = first.data!.bindMemory(to: UInt8.self, capacity: count * 4)
    let y = second.data!.bindMemory(to: UInt8.self, capacity: count * 4)
    var different = 0
    for i in 0..<count
    where (0..<3).contains(where: { abs(Int(x[i * 4 + $0]) - Int(y[i * 4 + $0])) > 24 }) { different += 1 }
    return Double(different) / Double(count)
}

func write(_ image: CGImage, to url: URL, width: Double? = nil) throws {
    let width = width ?? Double(image.width)
    let height = (width * Double(image.height) / Double(image.width)).rounded()
    guard let image = draw(image, width: Int(width), height: Int(height)).makeImage(),
          let destination = CGImageDestinationCreateWithURL(url as CFURL, "public.png" as CFString, 1, nil)
    else { throw CocoaError(.fileWriteUnknown) }
    CGImageDestinationAddImage(destination, image, nil)
    guard CGImageDestinationFinalize(destination) else { throw CocoaError(.fileWriteUnknown) }
}

func read(_ url: URL) -> CGImage? {
    return CGImageSourceCreateWithURL(url as CFURL, nil).flatMap { CGImageSourceCreateImageAtIndex($0, 0, nil) }
}

// MARK: - Other measurements

@MainActor
func time(_ example: GalleryExample, _ script: ExampleScript) throws {
    var marks = [CACurrentMediaTime()]
    let source = try ExampleSource(example.readSource())
    marks.append(CACurrentMediaTime())
    for edit in ["", "// edited"] {
        guard let chart = EChartsChart(width: example.width, height: example.height, scale: scale) else { return }
        chart.onImage = { _ in }
        try script.run(source.text + edit, folds: source.folds, chart: chart)
        marks.append(CACurrentMediaTime())
        chart.frame()
        marks.append(CACurrentMediaTime())
        script.stop()
        chart.dispose()
    }
    let parts = zip(marks, marks.dropFirst()).map { String(format: "%.0f", ($1 - $0) * 1000) }
    print(example.name, parts.joined(separator: "\t"), separator: "\t")
}

struct Random: RandomNumberGenerator {
    var state: UInt64
    mutating func next() -> UInt64 {  // splitmix64
        state &+= 0x9E37_79B9_7F4A_7C15
        var z = state
        z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
        z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
        return z ^ (z >> 31)
    }
}

/// Changes one value of the source.
func edit(_ text: String, _ random: inout Random) -> (text: String, note: String) {
    let units = Array(text.utf16)
    let tokens = scriptTokens(units).filter { [.string, .number, .word, .keyword].contains($0.kind) }
    guard let token = tokens.randomElement(using: &random) else { return (text, "") }
    let old = String(decoding: units[token.range], as: UTF16.self)
    let numbers = [
        "0", "-1", "1", "0.5", "1e9", "NaN", "Infinity", "null", "undefined", "'50%'", "'x'", "[]", "{}", "[1, 2]",
    ]
    let strings = [
        "''", "'line'", "'bar'", "'pie'", "'category'", "'value'", "'time'", "'log'", "'center'", "'50%'", "'auto'",
        "'red'", "null", "undefined", "12", "[]", "{}", "true", "function (p) { return p; }",
    ]
    let new: String
    switch token.kind {
    case .number: new = numbers.randomElement(using: &random)!
    case .string: new = strings.randomElement(using: &random)!
    // Another name for a key, so that its value is missing.
    default: new = ["true", "false"].contains(old) ? ["true", "false", "null"].randomElement(using: &random)! : old + "X"
    }
    let line = units[..<token.range.lowerBound].reduce(1) { $1 == 10 ? $0 + 1 : $0 }
    let result = String(decoding: units[..<token.range.lowerBound], as: UTF16.self) + new
        + String(decoding: units[token.range.upperBound...], as: UTF16.self)
    return (result, "line \(line): \(old.prefix(40)) -> \(new)")
}

@MainActor
func fuzz(_ example: GalleryExample, _ script: ExampleScript, _ count: Int, _ random: inout Random) throws {
    let source = try ExampleSource(example.readSource())
    script.onLog = { _, message, _ in
        if message.contains("panicked") { print(example.name, "PANIC", message, separator: "\t") }
    }
    for _ in 0..<count {
        let (text, note) = edit(source.text, &random)
        print(example.name, note, separator: "\t")
        guard let chart = EChartsChart(width: example.width, height: example.height, scale: 1) else { return }
        chart.onImage = { _ in }
        do {
            try script.run(text, folds: source.folds, chart: chart)
            wait(0.02, chart)
            // A tap in the middle, for the tooltip.
            chart.mouseMoved(x: example.width / 2, y: example.height / 2)
            wait(0.01, chart)
        }
        catch {}
        script.stop()
        chart.dispose()
    }
}

// MARK: - Main

@MainActor
func main() -> Int32 {
    setvbuf(stdout, nil, _IOLBF, 0)
    var arguments = Array(CommandLine.arguments.dropFirst())
    func take(_ flag: String) -> Double? {
        guard let index = arguments.firstIndex(of: flag), index + 1 < arguments.count else { return nil }
        defer { arguments.removeSubrange(index...(index + 1)) }
        return Double(arguments[index + 1])
    }
    let width = take("--width")
    moreSeconds = take("--wait") ?? 0
    func directory(_ path: String) -> URL {
        let url = URL(fileURLWithPath: path, isDirectory: true)
        try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return url
    }
    /// The examples that are named from this argument on, or all
    func forEach(from index: Int, _ body: (GalleryExample) throws -> Void) -> Int32 {
        let names = Set(arguments.dropFirst(index))
        let files = names.filter { $0.hasSuffix(".js") }.sorted().map { GalleryExample(file: URL(fileURLWithPath: $0)) }
        var failures: Int32 = 0
        for example in files + GalleryExample.all.filter({ names.isEmpty || names.contains($0.name) }) {
            autoreleasepool {
                do { try body(example) }
                catch {
                    let failure = error as? ExampleScript.Failure
                    let message = failure.map { $0.message + ($0.line.map { " (line \($0))" } ?? "") } ?? "\(error)"
                    print(example.name, "FAILED", message, separator: "\t")
                    failures += 1
                }
            }
        }
        return failures == 0 ? 0 : 1
    }
    func report(_ name: String, _ a: CGImage?, _ b: CGImage?, _ notes: [String] = []) {
        let share = a.flatMap { a in b.map { difference(a, $0) } } ?? 1
        print(name, String(format: "%.4f", share), notes.joined(separator: " | "), separator: "\t")
    }

    switch (arguments.first, arguments.count) {
    case ("--list", 1): return forEach(from: 1) { print($0.name) }
    case ("--render", 2...), ("--web", 2...):
        let out = directory(arguments[1])
        return forEach(from: 2) { example in
            var notes: [String] = []
            let image = try arguments[0] == "--web" ? renderWeb(example, notes: &notes) : render(example, notes: &notes)
            if let image { try write(image, to: out.appendingPathComponent(example.name + ".png"), width: width) }
            else { notes.append("no picture") }
            if !notes.isEmpty { print(example.name, notes.joined(separator: " | "), separator: "\t") }
        }
    case ("--compare", 2...):
        let out = directory(arguments[1])
        return forEach(from: 2) { example in
            var notes: [String] = []
            let (native, web) = try (render(example, notes: &notes), renderWeb(example, notes: &notes))
            try native.map { try write($0, to: out.appendingPathComponent(example.name + ".png")) }
            try web.map { try write($0, to: out.appendingPathComponent(example.name + ".web.png")) }
            report(example.name, native, web, notes)
        }
    case ("--difference", 3...):
        let (a, b) = (directory(arguments[1]), directory(arguments[2]))
        return forEach(from: 3) { example in
            let file = example.name + ".png"
            report(example.name, read(a.appendingPathComponent(file)), read(b.appendingPathComponent(file)))
        }
    case ("--sources", 2):
        let out = directory(arguments[1])
        return forEach(from: 2) { example in
            let text = try ExampleSource(example.readSource()).text
            try Data(text.utf8).write(to: out.appendingPathComponent(example.name + ".js"))
        }
    case ("--time", _):
        let start = CACurrentMediaTime()
        guard let script = ExampleScript() else { return 1 }
        print(String(format: "ExampleScript.init\t%.0f", (CACurrentMediaTime() - start) * 1000))
        print("name", "source", "run", "draw", "run", "draw", separator: "\t")
        return forEach(from: 1) { try time($0, script) }
    case ("--fuzz", 3...):
        guard let seed = UInt64(arguments[1]), let count = Int(arguments[2]), let script = ExampleScript() else {
            return 2
        }
        let result = forEach(from: 3) { example in
            var random = Random(state: seed)
            try fuzz(example, script, count, &random)
        }
        print("done")
        return result
    default:
        print("usage: GalleryTool --list | --render <dir> | --web <dir> | --compare <dir> | --difference <dir> <dir>")
        print("       | --sources <dir> | --time | --fuzz <seed> <edits>, and names of examples. See main.swift.")
        return 2
    }
}

_ = NSApplication.shared
NSApp.setActivationPolicy(.prohibited)
exit(MainActor.assumeIsolated { main() })
#else
fatalError("GalleryTool is a macOS tool")
#endif

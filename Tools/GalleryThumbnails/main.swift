// Pictures of the gallery demos, drawn by the native engine without a window. Run from anywhere.
//
// usage:
//   GalleryThumbnails <out-dir> [--width <points>] [name …]
//       <out-dir>/<name>.png for each demo, for the first page of the gallery app.
//   GalleryThumbnails --check [--web] [--images <dir>] [name …]
//       Runs the example source of each official demo (`ExampleScript`) and compares the picture with the one of
//       the ported Swift option, or with that of echarts.js in WebKit. Prints one line per demo: name, share of
//       different pixels, notes.
//   GalleryThumbnails --draw-lists <dir> [name …]
//       <dir>/<name>.swift.png as `--check --images` writes them, but each frame is recorded as a draw list and
//       replayed: the way of a platform whose pixels are not made in Swift.
//   GalleryThumbnails --list
//   GalleryThumbnails --time [name …]
//       Milliseconds for each demo: make its source, run it, draw the first frame, run it again after an edit.
//   GalleryThumbnails --fuzz <seed> <edits> [name …]
//       Runs each source with random edits, as somebody would type them, and prints each before it runs: what the
//       last line shows if the process dies is an edit that crashes the app.
//   GalleryThumbnails --sources <dir>
//       The source that the editor of the app shows for each demo.
#if os(macOS)
  import AppKit
  import EChartsDemoCore
  import EChartsKit
  import ImageIO
  import EChartsApple
  import WebKit
  import ZRenderKit

  let dpr = 2.0

  /// Demos that start empty and grow, or that load in steps: the picture is taken later.
  let settleSeconds: [String: Double] = [
    "official-lines-ny": 3, "official-line-race": 0.5, "official-bar-race": 0.5, "official-pie-pattern": 0.3,
    "official-scatter-map-brush": 0.6, "official-graph-force-dynamic": 3, "official-map-bar-morph": 0.1,
  ]

  /// Without a frame clock the elements stay at the first frame of each animation. Ripples and flying symbols loop
  /// forever, so they are taken somewhere on the way.
  func advanceAnimations(_ element: Element) {
    for animator in element.animators {
      guard let clip = animator.getClip() else { continue }
      let time = element.name == "effectSymbol" || element.name == "ripple" ? 400.0 : 1000.0
      _ = clip.step(0, 0)
      _ = clip.step(time, time)
    }
    if let text = element.getTextContent() { advanceAnimations(text) }
    if let line = element.getTextGuideLine() { advanceAnimations(line) }
    if let group = element as? Group { group.children().forEach(advanceAnimations) }
  }

  /// The chart with its last frame painted.
  @MainActor
  func show(_ demo: EChartsDemo, _ painter: PainterBase, _ body: (EChartsView) throws -> Void) rethrows -> EChartsView {
    let view = EChartsView(
      ec: ECharts(width: demo.width, height: demo.height, locale: "ZH"), width: demo.width, height: demo.height,
      painter: painter)
    try body(view)
    RunLoop.main.run(until: Date(timeIntervalSinceNow: settleSeconds[demo.name] ?? 0.03))
    view.getZr().storage.getRoots().forEach(advanceAnimations)
    view.getZr().refresh()
    view.getZr().flush()
    return view
  }

  @MainActor
  func render(_ demo: EChartsDemo, notes: inout [String], _ body: (EChartsView) throws -> Void) rethrows -> CGImage? {
    let painter = CALayerPainter(
      size: CGSize(width: demo.width, height: demo.height), dpr: dpr,
      backgroundColor: CGColor(red: 1, green: 1, blue: 1, alpha: 1))
    let view = try show(demo, painter, body)
    defer { view.dispose() }
    if let image = painter.rootLayer.contents { return (image as! CGImage) }
    // A demo with moving symbols has a layer for each `zlevel`.
    let context = CGContext(
      data: nil, width: Int(demo.width * dpr), height: Int(demo.height * dpr), bitsPerComponent: 8, bytesPerRow: 0,
      space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    let bounds = CGRect(x: 0, y: 0, width: context.width, height: context.height)
    context.setFillColor(painter.backgroundColor ?? .white)
    context.fill(bounds)
    for layer in painter.rootLayer.sublayers ?? [] {
      guard let image = layer.contents else { continue }
      context.draw(image as! CGImage, in: bounds)
    }
    return context.makeImage()
  }

  /// The source that the app shows, on the native engine.
  @MainActor
  func renderSource(_ demo: EChartsDemo, notes: inout [String]) throws -> CGImage? {
    let source = ExampleSource(demo)
    guard let script = ExampleScript() else { throw ExampleScript.Failure(message: "echarts.js missing", line: nil) }
    var logged: [String] = []
    script.onLog = { level, message, line in
      if level != .log { logged.append("\(level) \(message)" + (line.map { " (line \($0))" } ?? "")) }
    }
    defer {
      script.stop()
      notes += logged
    }
    return try render(demo, notes: &notes) { view in
      try script.run(source.text, folds: source.folds, chart: view, maps: demo.mapRegistrations, isStatic: true)
    }
  }

  /// The ported option, through `DrawListPainter` and `DrawListReader`.
  @MainActor
  func renderDrawList(_ demo: EChartsDemo) throws -> (image: CGImage?, words: Int) {
    let reader = DrawListReader<CGRenderer> { CGRenderer(width: $0, height: $1, dpr: $2) }
    var failure: Error?
    var words = 0
    let painter = DrawListPainter(width: demo.width, height: demo.height, dpr: dpr) { frame in
      words = frame.count
      do { try reader.load(frame) } catch { failure = error }
    }
    painter.setBackgroundColor("#fff")
    var option = demo.option
    option["animation"] = false
    let view = show(demo, painter) { $0.setOption(option) }
    defer { view.dispose() }
    if let failure { throw failure }
    let size = CGSize(width: reader.width, height: reader.height)
    let canvas = CGRenderer(size: size, dpr: reader.dpr) { context, bounds in
      context.setFillColor(reader.background?.cgColor ?? CGColor(gray: 1, alpha: 0))
      context.fill(bounds)
    }
    guard let canvas else { return (nil, words) }
    try reader.draw(into: canvas)
    return (canvas.ctx.makeImage(), words)
  }

  @MainActor
  func renderOption(_ demo: EChartsDemo, notes: inout [String]) -> CGImage? {
    var option = demo.option
    option["animation"] = false
    return render(demo, notes: &notes) { $0.setOption(option) }
  }

  /// The picture that echarts.js draws for the same source.
  @MainActor
  func renderWeb(_ demo: EChartsDemo) -> CGImage? {
    guard let html = echartsHTMLPage(demo, snapshot: true, locale: "ZH") else { return nil }
    let size = CGRect(x: 0, y: 0, width: demo.width, height: demo.height)
    let window = NSWindow(contentRect: size, styleMask: [.borderless], backing: .buffered, defer: false)
    let web = WKWebView(frame: size)
    window.contentView = web
    // Without a server: a file next to the vendored assets, for examples with relative URLs.
    web.loadHTMLString(html, baseURL: nil)
    func spin(_ seconds: Double, until done: () -> Bool) {
      let end = Date(timeIntervalSinceNow: seconds)
      while !done() && Date() < end { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01)) }
    }
    spin(20) { !web.isLoading }
    spin(0.4 + (settleSeconds[demo.name] ?? 0)) { false }
    var image: CGImage?
    var isDone = false
    web.takeSnapshot(with: nil) { snapshot, _ in
      image = snapshot?.cgImage(forProposedRect: nil, context: nil, hints: nil)
      isDone = true
    }
    spin(20) { isDone }
    return image
  }

  @MainActor
  func time(_ demo: EChartsDemo, _ script: ExampleScript) {
    var marks = [CACurrentMediaTime()]
    let source = ExampleSource(demo)
    _ = demo.mapRegistrations
    marks.append(CACurrentMediaTime())
    for edit in ["", "// edited"] {
      let painter = CALayerPainter(size: CGSize(width: demo.width, height: demo.height), dpr: dpr)
      let view = EChartsView(width: demo.width, height: demo.height, painter: painter)
      try? script.run(source.text + edit, folds: source.folds, chart: view, maps: demo.mapRegistrations)
      marks.append(CACurrentMediaTime())
      view.zr.flush()
      marks.append(CACurrentMediaTime())
      script.stop()
      view.dispose()
    }
    let parts = zip(marks, marks.dropFirst()).map { String(format: "%.0f", ($1 - $0) * 1000) }
    print(demo.name, parts.joined(separator: "\t"), separator: "\t")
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
    let numbers = ["0", "-1", "1", "0.5", "1e9", "NaN", "Infinity", "null", "undefined", "'50%'", "'x'", "[]", "{}", "[1, 2]"]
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
  func fuzz(_ demo: EChartsDemo, _ script: ExampleScript, _ count: Int, _ random: inout Random) {
    let source = ExampleSource(demo)
    for _ in 0..<count {
      let (text, note) = edit(source.text, &random)
      print(demo.name, note, separator: "\t")
      let view = EChartsView(
        width: demo.width, height: demo.height,
        painter: CALayerPainter(size: CGSize(width: demo.width, height: demo.height), dpr: 1))
      do {
        try script.run(text, folds: source.folds, chart: view, maps: demo.mapRegistrations)
        view.zr.flush()
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.002))
        view.getZr().storage.getRoots().forEach(advanceAnimations)
        // A tap in the middle, for the tooltip.
        let tap = ZRRawEvent()
        (tap.zrX, tap.zrY) = (demo.width / 2, demo.height / 2)
        view.zr.handler.dispatch("mousemove", tap)
        view.zr.flush()
      }
      catch {}
      script.stop()
      view.dispose()
    }
  }

  func pixels(_ image: CGImage) -> [UInt8] {
    let width = image.width, height = image.height
    var bytes = [UInt8](repeating: 0, count: width * height * 4)
    let context = CGContext(
      data: &bytes, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
      space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
    return bytes
  }

  func difference(_ a: CGImage, _ b: CGImage) -> Double {
    guard a.width == b.width, a.height == b.height else {
      print("sizes differ: \(a.width)×\(a.height), \(b.width)×\(b.height)")
      return 1
    }
    let (x, y) = (pixels(a), pixels(b))
    var count = 0
    for i in stride(from: 0, to: x.count, by: 4)
    where (0..<3).contains(where: { abs(Int(x[i + $0]) - Int(y[i + $0])) > 24 }) { count += 1 }
    return Double(count) / Double(x.count / 4)
  }

  func write(_ image: CGImage, to url: URL, width: Double? = nil) throws {
    var image = image
    if let width {
      let height = (width * Double(image.height) / Double(image.width)).rounded()
      let context = CGContext(
        data: nil, width: Int(width), height: Int(height), bitsPerComponent: 8, bytesPerRow: 0,
        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
      context.interpolationQuality = .high
      context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
      image = context.makeImage()!
    }
    guard let destination = CGImageDestinationCreateWithURL(url as CFURL, "public.png" as CFString, 1, nil)
    else { throw CocoaError(.fileWriteUnknown) }
    CGImageDestinationAddImage(destination, image, nil)
    guard CGImageDestinationFinalize(destination) else { throw CocoaError(.fileWriteUnknown) }
  }

  @MainActor
  func main() -> Int32 {
    setvbuf(stdout, nil, _IOLBF, 0)
    var arguments = Array(CommandLine.arguments.dropFirst())
    func take(_ flag: String) -> String? {
      guard let index = arguments.firstIndex(of: flag), index + 1 < arguments.count else { return nil }
      let value = arguments[index + 1]
      arguments.removeSubrange(index...(index + 1))
      return value
    }
    func directory(_ path: String) -> URL {
      let url = URL(fileURLWithPath: path, isDirectory: true)
      try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
      return url
    }
    if arguments == ["--list"] {
      EChartsDemoRegistry.everything.forEach { print($0.name) }
      return 0
    }
    echarts.use([CanvasRenderer.self])
    if arguments.count == 2, arguments[0] == "--sources" {
      let out = directory(arguments[1])
      for demo in EChartsDemoRegistry.everything {
        let source = ExampleSource(demo)
        try? Data(source.text.utf8).write(to: out.appendingPathComponent(demo.name + ".js"))
      }
      return 0
    }
    if arguments.count >= 2, arguments[0] == "--draw-lists" {
      installNativePlatformAPI()
      // As on such a platform. The sizes of the images come from the host.
      setPlatformAPI(PartialPlatformAPI(
        loadImage: { src, onload, _ in
          guard let image = loadCGImage(src) else { return nil }
          onload()
          return HostImage(src: src, width: Double(image.width), height: Double(image.height))
        },
        rasterize: { SceneImage($0, $1, $2, $3) }))
      let out = directory(arguments[1])
      let names = Set(arguments.dropFirst(2))
      var failures: Int32 = 0
      for demo in EChartsDemoRegistry.everything where names.isEmpty || names.contains(demo.name) {
        autoreleasepool {
          do {
            let (image, words) = try renderDrawList(demo)
            if let image { try write(image, to: out.appendingPathComponent(demo.name + ".swift.png")) }
            print(demo.name, words, separator: "\t")
          }
          catch {
            failures += 1
            print(demo.name, "\(error)", separator: "\t")
          }
        }
      }
      return failures
    }
    if arguments.count > 2, arguments[0] == "--fuzz", let seed = UInt64(arguments[1]), let count = Int(arguments[2]) {
      guard let script = ExampleScript() else { return 1 }
      let names = Set(arguments.dropFirst(3))
      for demo in EChartsDemoRegistry.everything where names.isEmpty || names.contains(demo.name) {
        var random = Random(state: seed)
        autoreleasepool { fuzz(demo, script, count, &random) }
      }
      print("done")
      return 0
    }
    if arguments.first == "--time" {
      let start = CACurrentMediaTime()
      guard let script = ExampleScript() else { return 1 }
      print(String(format: "ExampleScript.init\t%.0f", (CACurrentMediaTime() - start) * 1000))
      print("name", "source", "run", "draw", "run", "draw", separator: "\t")
      for demo in EChartsDemoRegistry.everything where arguments.count == 1 || arguments.contains(demo.name) {
        autoreleasepool { time(demo, script) }
      }
      return 0
    }
    let images = take("--images").map(directory)
    let width = take("--width").flatMap(Double.init) ?? 480
    let isWeb = arguments.firstIndex(of: "--web").map { arguments.remove(at: $0) } != nil
    let check = arguments.first == "--check"
    guard let first = arguments.first else {
      print("usage: GalleryThumbnails <out-dir> [--width <points>] [name …] | --check [--images <dir>] [name …]")
      return 2
    }
    let names = Set(arguments.dropFirst())
    let demos = EChartsDemoRegistry.everything.filter {
      names.isEmpty ? !check || $0.collection == .official : names.contains($0.name)
    }
    var failures: Int32 = 0
    for demo in demos {
      autoreleasepool {
        var notes: [String] = []
        do {
          let source = try renderSource(demo, notes: &notes)
          if check {
            let option = isWeb ? renderWeb(demo) : renderOption(demo, notes: &notes)
            let share = source.flatMap { source in option.map { difference(source, $0) } } ?? 1
            print(demo.name, String(format: "%.4f", share), notes.joined(separator: " | "), separator: "\t")
            if let images {
              if let source { try write(source, to: images.appendingPathComponent(demo.name + ".js.png")) }
              if let option { try write(option, to: images.appendingPathComponent(demo.name + (isWeb ? ".web.png" : ".swift.png"))) }
            }
          }
          else if let source {
            try write(source, to: directory(first).appendingPathComponent(demo.name + ".png"), width: width)
          }
        }
        catch {
          let failure = error as? ExampleScript.Failure
          let message = failure.map { $0.message + ($0.line.map { " (line \($0))" } ?? "") } ?? "\(error)"
          print(demo.name, "FAILED", message, separator: "\t")
          failures += 1
          var notes: [String] = []
          if !check, let image = renderOption(demo, notes: &notes) {
            try? write(image, to: directory(first).appendingPathComponent(demo.name + ".png"), width: width)
          }
        }
      }
    }
    return failures == 0 ? 0 : 1
  }

  _ = NSApplication.shared
  NSApp.setActivationPolicy(.prohibited)
  exit(MainActor.assumeIsolated { main() })
#else
  fatalError("GalleryThumbnails is a macOS tool")
#endif

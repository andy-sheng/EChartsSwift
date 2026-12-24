// Same fixed-input CPU benchmark for Native and the pinned WKWebView ECharts renderer.
// Run from the repository root. Timings measure submitted CPU work, not presentation latency.
//
// usage:
//   ChartPerformanceProbe <demo | synthetic:<kind>:<count>[:noanim]> [native|web] [options]
//   ChartPerformanceProbe <demo | synthetic:…> snapshot <out-prefix> [--images]
//   ChartPerformanceProbe --list      the names of the registry demos
//   ChartPerformanceProbe --kinds     the synthetic kinds
//
// `snapshot` is for comparing two builds of the port with each other, not for timing. With the animations
// off it writes <out-prefix>.scene.txt: after the first render, three wheel steps, a mouse move, the pointer
// leaving, `setOption` with the same option and a resize, every element of the display list (transform,
// style, a hash of its path, clips) and a hash of the pixels. `--images` also writes a PNG per step.
//
// options, native only:
//   --phases a,b,…     more phases after the fixed run: hover, animate, update, resize
//   --loop <phase>     repeat one phase for --seconds, so that a sampler can attach to the process:
//                      setOption | wheel | hover | repaint | update | resize | idle
//                      (`idle` keeps the rendered chart alive for a memory tool such as `heap`)
//   --seconds <n>      how long `--loop` runs (default 8)
//   --headless         no painter: the model, the layout and the views alone
// options, both modes:
//   --size <w>x<h>     logical size (default 640x420)
//   --dpr <d>          device pixel ratio (default 2)
//
// The fixed run (metadata, registry, setOption, initialFlush, five wheel events, three repaints) is what
// scripts/benchmark-native-web.py reads; the options only add records.
#if os(macOS)
  import Foundation
  import AppKit
  import WebKit
  import EChartsKit
  import EChartsDemoCore
  import ZRenderKit
  import NativePainter
  import ImageIO

  func now() -> Double { ProcessInfo.processInfo.systemUptime * 1000 }
  /// CPU time of the calling thread, in ms. Unlike the wall clock it leaves out the time the thread waits.
  func cpuNow() -> Double { Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)) / 1e6 }
  func emit(_ value: [String: Any]) {
    let d = try! JSONSerialization.data(withJSONObject: value, options: [.sortedKeys])
    print(String(data: d, encoding: .utf8)!)
    fflush(stdout)
  }
  func usage() -> Never {
    fputs(
      """
      usage: ChartPerformanceProbe <demo | synthetic:<kind>:<count>[:noanim]> [native|web]
               [--phases hover,animate,update,resize] [--loop <phase>] [--seconds <n>]
               [--headless] [--size <w>x<h>] [--dpr <d>]
             ChartPerformanceProbe <demo | synthetic:…> snapshot <out-prefix> [--images]
             ChartPerformanceProbe --list | --kinds

      """, stderr)
    exit(2)
  }

  // MARK: - Synthetic options

  let syntheticKinds = [
    "line", "line-lttb", "line-symbol", "line-time", "area", "lines-multi", "bar", "bar-large", "bar-stack",
    "scatter", "scatter-large", "candlestick", "heatmap", "pie", "parallel", "graph", "treemap", "custom",
  ]

  /// The 64-bit LCG of the gallery demos: the same sequence in every run.
  struct ProbeRandom {
    var state: UInt64 = 0x9E37_79B9_7F4A_7C15
    mutating func next() -> Double {
      state = state &* 6_364_136_223_846_793_005 &+ 1_442_695_040_888_963_407
      return Double(state >> 11) / Double(1 << 53)
    }
    mutating func walk(_ count: Int, from start: Double = 100, step: Double = 1) -> [Double] {
      var value = start
      var out: [Double] = []
      out.reserveCapacity(count)
      for _ in 0..<count {
        value += (next() * 2 - 1) * step
        out.append((value * 100).rounded() / 100)
      }
      return out
    }
  }

  /// An option with `count` data items per series (for `heatmap` about `count` cells, for `graph` and `treemap`
  /// `count` nodes). Every cartesian kind has an inside and a slider dataZoom and an axis tooltip, the usual
  /// setup of a chart that holds much data.
  func syntheticOption(_ kind: String, _ count: Int, animation: Bool) -> [String: Any]? {
    var random = ProbeRandom()
    let zoom: [[String: Any]] = [["type": "inside"], ["type": "slider"]]
    var option: [String: Any] = [:]
    func categories(_ count: Int) -> [String] { (0..<count).map { "c\($0)" } }
    func cartesian(_ series: [[String: Any]], xAxis: [String: Any], trigger: String = "axis") -> [String: Any] {
      return [
        "tooltip": ["trigger": trigger] as [String: Any],
        "xAxis": xAxis, "yAxis": ["scale": true] as [String: Any],
        "dataZoom": zoom, "series": series,
      ]
    }
    switch kind {
    case "line", "line-lttb", "line-symbol", "area":
      var series: [String: Any] = ["type": "line", "data": random.walk(count), "showSymbol": kind == "line-symbol"]
      if kind == "line-lttb" { series["sampling"] = "lttb" }
      if kind == "area" { series["areaStyle"] = [:] as [String: Any] }
      option = cartesian([series], xAxis: ["type": "category", "data": categories(count)])
    case "line-time":
      let values = random.walk(count)
      let start = 1_600_000_000_000.0
      let data: [[Double]] = (0..<count).map { [start + Double($0) * 60_000, values[$0]] }
      option = cartesian(
        [["type": "line", "data": data, "showSymbol": false]], xAxis: ["type": "time"])
    case "lines-multi":
      // Ten series that share the items, as on a dashboard with several metrics.
      let per = max(count / 10, 1)
      let series: [[String: Any]] = (0..<10).map { i in
        ["type": "line", "name": "s\(i)", "data": random.walk(per, from: Double(100 + i * 10)), "showSymbol": false]
      }
      option = cartesian(series, xAxis: ["type": "category", "data": categories(per)])
      option["legend"] = [:] as [String: Any]
    case "bar", "bar-large":
      var series: [String: Any] = ["type": "bar", "data": random.walk(count, from: 3000, step: 50).map { abs($0) }]
      if kind == "bar-large" { series["large"] = true }
      option = cartesian([series], xAxis: ["type": "category", "data": categories(count)])
    case "bar-stack":
      let per = max(count / 4, 1)
      let series: [[String: Any]] = (0..<4).map { i in
        [
          "type": "bar", "name": "s\(i)", "stack": "total",
          "data": random.walk(per, from: 300, step: 20).map { abs($0) },
        ]
      }
      option = cartesian(series, xAxis: ["type": "category", "data": categories(per)])
      option["legend"] = [:] as [String: Any]
    case "scatter", "scatter-large":
      let data: [[Double]] = (0..<count).map { _ in
        let x = random.next() * 10
        return [x, sin(x) + (random.next() - 0.5) * 2]
      }
      var series: [String: Any] = ["type": "scatter", "data": data, "symbolSize": kind == "scatter" ? 4.0 : 3.0]
      if kind == "scatter-large" { series["large"] = true }
      option = cartesian([series], xAxis: ["scale": true] as [String: Any], trigger: "item")
    case "candlestick":
      // [open, close, lowest, highest] and two moving averages, as in the official K line examples.
      var close = 100.0
      var ohlc: [[Double]] = []
      var closes: [Double] = []
      ohlc.reserveCapacity(count)
      for _ in 0..<count {
        let open = close
        close = ((open + (random.next() * 2 - 1) * 2) * 100).rounded() / 100
        let low = min(open, close) - (random.next() * 100).rounded() / 100
        let high = max(open, close) + (random.next() * 100).rounded() / 100
        ohlc.append([open, close, low, high])
        closes.append(close)
      }
      func average(_ days: Int) -> [Any] {
        var sum = 0.0
        return closes.indices.map { i -> Any in
          sum += closes[i]
          if i >= days { sum -= closes[i - days] }
          return i < days - 1 ? "-" as Any : ((sum / Double(days)) * 100).rounded() / 100 as Any
        }
      }
      option = cartesian(
        [
          ["type": "candlestick", "name": "K", "data": ohlc],
          ["type": "line", "name": "MA5", "data": average(5), "showSymbol": false, "smooth": true],
          ["type": "line", "name": "MA20", "data": average(20), "showSymbol": false, "smooth": true],
        ], xAxis: ["type": "category", "data": categories(count)])
      option["legend"] = [:] as [String: Any]
    case "heatmap":
      let side = max(Int(Double(count).squareRoot().rounded()), 1)
      var data: [[Double]] = []
      data.reserveCapacity(side * side)
      for x in 0..<side {
        for y in 0..<side { data.append([Double(x), Double(y), (random.next() * 1000).rounded() / 10]) }
      }
      option = [
        "tooltip": [:] as [String: Any],
        "xAxis": ["type": "category", "data": categories(side)] as [String: Any],
        "yAxis": ["type": "category", "data": categories(side)] as [String: Any],
        "visualMap": ["min": 0.0, "max": 100.0, "calculable": true] as [String: Any],
        "series": [["type": "heatmap", "data": data] as [String: Any]],
      ]
    case "pie":
      let data: [[String: Any]] = (0..<count).map { ["name": "n\($0)", "value": (random.next() * 1000).rounded()] }
      option = ["tooltip": [:] as [String: Any], "series": [["type": "pie", "data": data] as [String: Any]]]
    case "parallel":
      let data: [[Double]] = (0..<count).map { _ in (0..<6).map { _ in (random.next() * 1000).rounded() / 10 } }
      option = [
        "parallelAxis": (0..<6).map { ["dim": Double($0), "name": "d\($0)"] as [String: Any] },
        "series": [["type": "parallel", "data": data, "lineStyle": ["width": 1.0] as [String: Any]] as [String: Any]],
      ]
    case "graph":
      let nodes: [[String: Any]] = (0..<count).map {
        ["name": "n\($0)", "x": random.next() * 1000, "y": random.next() * 1000, "symbolSize": 4.0]
      }
      let links: [[String: Any]] = (0..<count * 2).map { _ in
        ["source": "n\(Int(random.next() * Double(count)))", "target": "n\(Int(random.next() * Double(count)))"]
      }
      option = [
        "tooltip": [:] as [String: Any],
        "series": [["type": "graph", "layout": "none", "roam": true, "data": nodes, "links": links] as [String: Any]],
      ]
    case "treemap":
      let groups = max(Int(Double(count).squareRoot().rounded()), 1)
      let data: [[String: Any]] = (0..<groups).map { g in
        [
          "name": "g\(g)",
          "children": (0..<max(count / groups, 1)).map {
            ["name": "g\(g)-\($0)", "value": (random.next() * 1000).rounded() + 1] as [String: Any]
          },
        ]
      }
      option = ["tooltip": [:] as [String: Any], "series": [["type": "treemap", "data": data] as [String: Any]]]
    case "custom":
      // A rectangle per item, the form of the official profile and gantt examples.
      let data: [[Double]] = (0..<count).map { i in
        [Double(i % 50), Double(i / 50), random.next() * 0.8 + 0.1]
      }
      func number(_ value: Any?) -> Double {
        if let d = value as? Double { return d }
        if let i = value as? Int { return Double(i) }
        return (value as? NSNumber)?.doubleValue ?? 0
      }
      let renderItem: CustomSeriesRenderItem = { _, api in
        let start = api.coord([number(api.value(0.0, nil)), number(api.value(1.0, nil))], nil)
        let size = api.size([1.0, 1.0], nil) as? [Double] ?? [1, 1]
        guard start.count >= 2, size.count >= 2 else { return nil }
        return [
          "type": "rect",
          "shape": [
            "x": start[0], "y": start[1] - size[1] / 2,
            "width": size[0] * number(api.value(2.0, nil)), "height": size[1] * 0.8,
          ] as [String: Any],
          "style": api.style(nil, nil),
        ] as [String: Any]
      }
      option = cartesian(
        [["type": "custom", "data": data, "renderItem": renderItem, "encode": ["x": 0.0, "y": 1.0] as [String: Any]]],
        xAxis: ["scale": true] as [String: Any], trigger: "item")
    default:
      return nil
    }
    if !animation { option["animation"] = false }
    return option
  }

  // MARK: - Arguments

  var positional: [String] = []
  var extraPhases: [String] = []
  var loopPhase: String?
  var loopSeconds = 8.0
  var headless = false
  var snapshotImages = false
  var sizeGiven = false
  var width = 640.0
  var height = 420.0
  var dpr = 2.0
  do {
    var args = CommandLine.arguments.dropFirst().makeIterator()
    while let arg = args.next() {
      switch arg {
      case "--list":
        for demo in EChartsDemoRegistry.everything where demo.nativeSupported { print(demo.name) }
        exit(0)
      case "--kinds":
        for kind in syntheticKinds { print(kind) }
        exit(0)
      case "--phases":
        guard let value = args.next() else { usage() }
        extraPhases = value.split(separator: ",").map(String.init)
      case "--loop":
        guard let value = args.next() else { usage() }
        loopPhase = value
      case "--seconds":
        guard let value = args.next().flatMap(Double.init) else { usage() }
        loopSeconds = value
      case "--headless":
        headless = true
      case "--images":
        snapshotImages = true
      case "--size":
        guard let parts = args.next()?.split(separator: "x").compactMap({ Double($0) }), parts.count == 2
        else { usage() }
        (width, height) = (parts[0], parts[1])
        sizeGiven = true
      case "--dpr":
        guard let value = args.next().flatMap(Double.init) else { usage() }
        dpr = value
      default:
        if arg.hasPrefix("--") { usage() }
        positional.append(arg)
      }
    }
  }
  guard positional.count >= 1 else { usage() }
  let name = positional[0]
  let mode = positional.count > 1 ? positional[1] : "native"
  guard mode == "native" || mode == "web" || (mode == "snapshot" && positional.count > 2) else { usage() }

  // MARK: - The chart under test

  emit([
    "phase": "metadata", "mode": mode, "width": width, "height": height, "dpr": dpr, "wheelCount": 5,
    "wheelDelta": 1, "wheelIntervalMs": 150, "metric": "submitted-cpu-ms",
  ])
  let tRegistry = now()
  let option: [String: Any]
  let webOptionJS: String?
  if name.hasPrefix("synthetic:") {
    let parts = name.split(separator: ":").map(String.init)
    guard parts.count >= 3, let count = Int(parts[2]),
          let synthetic = syntheticOption(parts[1], count, animation: !parts.dropFirst(3).contains("noanim"))
    else { usage() }
    option = synthetic
    webOptionJS = nil
  }
  else {
    guard let demo = EChartsDemoRegistry.byName(name) else {
      fputs("unknown demo: \(name)\n", stderr)
      exit(2)
    }
    option = mode == "snapshot" ? demo.option : demo.liveOption ?? demo.option
    webOptionJS = demo.webOptionJS
    if mode == "snapshot", !sizeGiven { (width, height) = (demo.width, demo.height) }
  }
  emit(["phase": "registry", "ms": now() - tRegistry, "demo": name])

  final class MeterPainter: PainterBase {
    let base: PainterBase
    var times: [Double] = []
    var type: String { "canvas" }
    init(_ base: PainterBase) { self.base = base }
    func refresh(_ list: [Displayable]) {
      let t = now()
      base.refresh(list)
      times.append(now() - t)
    }
    func resize(_ w: Double?, _ h: Double?, _ dpr: Double?) { base.resize(w, h, dpr) }
    func clear() { base.clear() }
    func getWidth() -> Double { base.getWidth() }
    func getHeight() -> Double { base.getHeight() }
    func configLayer(_ zLevel: Double, _ config: Any?) { base.configLayer(zLevel, config) }
    func dispose() { base.dispose() }
  }


  // MARK: - Snapshot: what a build draws, for a comparison with another build

  /// FNV-1a over the bit patterns. Every NaN counts as the same value.
  struct SceneHash {
    var value: UInt64 = 0xcbf2_9ce4_8422_2325
    mutating func add(_ bits: UInt64) {
      var bits = bits
      for _ in 0..<8 {
        value = (value ^ (bits & 0xff)) &* 0x0000_0100_0000_01b3
        bits >>= 8
      }
    }
    mutating func add(_ number: Double) { add(number.isNaN ? UInt64.max : number.bitPattern) }
    var text: String { String(value, radix: 16) }
  }
  func hashed<S: Sequence>(_ numbers: S) -> String where S.Element == Double {
    var hash = SceneHash()
    var count = 0
    for number in numbers {
      hash.add(number)
      count += 1
    }
    return "\(count):\(hash.text)"
  }
  /// A value of a style or a shape as text, exact for numbers. Follows structs, enums, optionals and arrays.
  func describe(_ value: Any, depth: Int = 0) -> String {
    switch value {
    case let d as Double: return "\(d)"
    case let i as Int: return "\(i)"
    case let b as Bool: return "\(b)"
    case let s as String: return "\"\(s)\""
    case let a as [Double]: return a.count > 16 ? "#" + hashed(a) : "\(a)"
    case let a as ContiguousArray<Double>: return a.count > 16 ? "#" + hashed(a) : "\(Array(a))"
    default: break
    }
    let mirror = Mirror(reflecting: value)
    switch mirror.displayStyle {
    case .optional:
      guard let inner = mirror.children.first?.value else { return "nil" }
      return describe(inner, depth: depth)
    case .collection:
      if depth > 5 { return "[…]" }
      let items = mirror.children.map { describe($0.value, depth: depth + 1) }
      if items.count > 16 {
        var hash = SceneHash()
        for item in items { for byte in item.utf8 { hash.add(UInt64(byte)) } }
        return "#\(items.count):\(hash.text)"
      }
      return "[" + items.joined(separator: ",") + "]"
    case .enum:
      let name = String(describing: value).prefix { $0 != "(" }
      guard let payload = mirror.children.first?.value else { return String(name) }
      return depth > 5 ? String(name) : "\(name)(\(describe(payload, depth: depth + 1)))"
    case .struct, .class, .tuple, .dictionary:
      if depth > 5 || mirror.children.isEmpty { return "<\(type(of: value))>" }
      if mirror.displayStyle == .dictionary {
        return "<\(type(of: value)) \(mirror.children.count)>"
      }
      var fields: [String] = []
      var current: Mirror? = mirror
      while let m = current {
        for child in m.children {
          let text = describe(child.value, depth: depth + 1)
          if text != "nil" { fields.append("\(child.label ?? "_")=\(text)") }
        }
        current = mirror.displayStyle == .class ? m.superclassMirror : nil
        if depth > 0, mirror.displayStyle == .class { break }
      }
      return "{" + fields.joined(separator: ",") + "}"
    default:
      return "<\(type(of: value))>"
    }
  }
  func describe(element el: Displayable, index: Int) -> String {
    var parts = [
      "\(index) \(el.type) name=\"\(el.name)\" zlevel=\(el.zlevel) z=\(el.z) z2=\(el.z2)",
      "flags=\(el.ignore ? "I" : "-")\(el.invisible ? "V" : "-")\(el.silent ? "S" : "-")\(el.culling ? "C" : "-") inc=\(el.incremental)",
      "m=\(el.transform.map { "\($0)" } ?? "nil")",
    ]
    if let path = el as? Path {
      parts.append("style=" + describe(path.pathStyle as Any))
      let proxy = path.getCachedPathProxy(false)
      parts.append("path=" + hashed(proxy.data.prefix(Int(proxy.len()))))
      if let boost = path.largeSymbolBoostRects() {
        parts.append("boost=\(path.largeRectsAreCompound ? "compound" : "each")#" + hashed(boost))
      }
      parts.append("shape=" + describe(path.shape as Any))
    }
    else if let span = el as? TSpan {
      parts.append("style=" + describe(span.tspanStyle as Any))
    }
    else if let image = el as? ZRImage {
      parts.append("style=" + describe(image.imageStyle as Any))
    }
    else {
      parts.append("style=" + describe(el.style as Any))
    }
    if let clips = el.__clipPaths, !clips.isEmpty {
      let texts = clips.map { clip -> String in
        let proxy = clip.getCachedPathProxy(false)
        return hashed(proxy.data.prefix(Int(proxy.len()))) + "@" + (clip.transform.map { "\($0)" } ?? "nil")
      }
      parts.append("clips=[" + texts.joined(separator: " ") + "]")
    }
    return parts.joined(separator: " | ")
  }
  func pixelHash(_ image: CGImage) -> String {
    guard let data = image.dataProvider?.data, let bytes = CFDataGetBytePtr(data) else { return "nodata" }
    let length = CFDataGetLength(data)
    var hash: UInt64 = 0xcbf2_9ce4_8422_2325
    for i in 0..<length { hash = (hash ^ UInt64(bytes[i])) &* 0x0000_0100_0000_01b3 }
    return "\(image.width)x\(image.height):" + String(hash, radix: 16)
  }
  func writePNG(_ image: CGImage, _ path: String) {
    guard let destination = CGImageDestinationCreateWithURL(
      URL(fileURLWithPath: path) as CFURL, "public.png" as CFString, 1, nil) else { return }
    CGImageDestinationAddImage(destination, image, nil)
    CGImageDestinationFinalize(destination)
  }

  if mode == "snapshot" {
    let prefix = positional[2]
    var still = option
    still["animation"] = false
    let painter = CALayerPainter(
      size: CGSize(width: width, height: height), dpr: dpr,
      backgroundColor: CGColor(red: 1, green: 1, blue: 1, alpha: 1))
    let view = EChartsView(width: width, height: height, painter: painter, useCoarsePointer: false)
    var out = ""
    func settle(_ seconds: Double) { RunLoop.current.run(until: Date(timeIntervalSinceNow: seconds)) }
    func step(_ name: String, _ body: () -> Void) {
      body()
      view.zr.flush()
      let list = view.zr.storage.getDisplayList(false)
      var pixels = "none"
      if let contents = painter.rootLayer.contents {
        let image = contents as! CGImage
        pixels = pixelHash(image)
        if snapshotImages { writePNG(image, "\(prefix).\(name).png") }
      }
      out += "## \(name) elements=\(list.count) pixels=\(pixels)\n"
      for (index, element) in list.enumerated() { out += describe(element: element, index: index) + "\n" }
    }
    step("s0-first") { view.setOption(still) }
    step("s1-wheel") {
      for _ in 0..<3 {
        view._injectWheelForTest(zrDelta: 1, zrX: width / 2, zrY: height * 100 / 420)
        settle(0.12)
      }
    }
    step("s2-hover") {
      view._injectPointerForTest(type: "mousemove", zrX: width * 0.5, zrY: height * 0.45)
      settle(0.25)
      view._injectPointerForTest(type: "mousemove", zrX: width * 0.4, zrY: height * 0.5)
      settle(0.25)
    }
    step("s3-out") {
      view._injectGlobalOutForTest()
      settle(0.25)
    }
    step("s4-update") { view.setOption(still) }
    step("s5-resize") {
      var opts = ZRenderResizeOpt()
      opts.width = width + 60
      opts.height = height + 40
      view.resize(opts)
    }
    try! out.write(toFile: prefix + ".scene.txt", atomically: true, encoding: .utf8)
    view.dispose()
    exit(0)
  }

  if mode == "native" {
    func makePainter() -> MeterPainter {
      return MeterPainter(
        headless
          ? HeadlessPainter(width: width, height: height)
          : CALayerPainter(size: CGSize(width: width, height: height), dpr: dpr))
    }
    func makeView(_ painter: MeterPainter) -> EChartsView {
      return EChartsView(width: width, height: height, painter: painter, useCoarsePointer: false)
    }
    /// Let the timers of the chart run (throttled actions, the tooltip delay), without counting the wait.
    func settle(_ seconds: Double = 0.03) { RunLoop.current.run(until: Date(timeIntervalSinceNow: seconds)) }

    let painter = makePainter()
    let view = makeView(painter)
    let t = now()
    view.setOption(option)
    emit(["phase": "setOption", "ms": now() - t, "paintMs": painter.times.reduce(0, +)])
    var t2 = now()
    view.zr.flush()
    emit([
      "phase": "initialFlush", "ms": now() - t2, "paintMs": painter.times,
      "displayList": view.zr.storage.getDisplayList(false).count,
      "dataCounts": view.ec.getModel()!.getSeries().map { $0.getData().count() },
    ])
    painter.times = []

    // One step of each phase. The wall clock and the CPU time of this thread, in ms.
    func timed(_ body: () -> Void) -> (wall: Double, cpu: Double) {
      let wall = now(), cpu = cpuNow()
      body()
      return (now() - wall, cpuNow() - cpu)
    }
    var hoverStep = 0
    /// Moves the pointer along the middle of the chart, there and back.
    func hover() -> [String: Any] {
      let columns = 40
      let position = hoverStep % (2 * columns)
      let column = position < columns ? position : 2 * columns - 1 - position
      hoverStep += 1
      let x = width * (0.12 + 0.76 * Double(column) / Double(columns - 1))
      painter.times = []
      let event = timed { view._injectPointerForTest(type: "mousemove", zrX: x, zrY: height * 0.45) }
      // The tooltip and the axisPointer follow in a throttled or delayed call.
      let deferred = timed { settle(0.02) }
      let flush = timed { view.zr.flush() }
      return [
        "eventMs": event.wall, "deferredCpuMs": deferred.cpu, "flushMs": flush.wall, "paintMs": painter.times,
        "x": x,
      ]
    }
    var wheelStep = 0
    /// Zooms in five times, then out five times, so that a loop stays in the range of the fixed run.
    func wheel(looping: Bool) -> [String: Any] {
      let delta = !looping || (wheelStep / 5) % 2 == 0 ? 1.0 : -1.0
      wheelStep += 1
      painter.times = []
      let event = timed { view._injectWheelForTest(zrDelta: delta, zrX: width / 2, zrY: height * 100 / 420) }
      let flush = timed { view.zr.flush() }
      return ["eventMs": event.wall, "flushMs": flush.wall, "paintMs": painter.times]
    }
    func update() -> [String: Any] {
      painter.times = []
      let set = timed { view.setOption(option) }
      let flush = timed { view.zr.flush() }
      return ["setOptionMs": set.wall, "flushMs": flush.wall, "paintMs": painter.times]
    }
    var resizeStep = 0
    func resize() -> [String: Any] {
      resizeStep += 1
      painter.times = []
      var opts = ZRenderResizeOpt()
      opts.width = resizeStep % 2 == 1 ? width + 60 : width
      opts.height = resizeStep % 2 == 1 ? height + 40 : height
      let resize = timed { view.resize(opts) }
      let flush = timed { view.zr.flush() }
      return ["resizeMs": resize.wall, "flushMs": flush.wall, "paintMs": painter.times]
    }
    /// The frames of the animations that the last change has started, at 60 per second.
    func animate() -> [String: Any] {
      var frames: [Double] = []
      var paints: [Double] = []
      let start = now()
      while now() - start < 1500, frames.count < 90 {
        painter.times = []
        let frame = timed { view.zr.animation.step() }
        frames.append(frame.wall)
        paints.append(painter.times.reduce(0, +))
        if view.zr.animation.isFinished() { break }
        let rest = 1000.0 / 60 - frame.wall
        if rest > 0 { Thread.sleep(forTimeInterval: rest / 1000) }
      }
      return ["frameMs": frames, "paintMs": paints]
    }
    func counts() -> [Int] { view.ec.getModel()!.getSeries().map { $0.getData().count() } }

    if let loopPhase = loopPhase {
      // For a sampler: one phase again and again.
      emit(["phase": "loopStart", "loop": loopPhase, "seconds": loopSeconds, "pid": Int(getpid())])
      let end = now() + loopSeconds * 1000
      var iterations = 0
      var total = 0.0
      while now() < end {
        let t = now()
        autoreleasepool {
          switch loopPhase {
          case "setOption":
            let painter = makePainter()
            let view = makeView(painter)
            view.setOption(option)
            view.zr.flush()
            view.dispose()
          case "wheel": _ = wheel(looping: true)
          case "hover": _ = hover()
          case "repaint": view.zr.refreshImmediately()
          case "update": _ = update()
          case "resize": _ = resize()
          case "idle": settle(0.2)
          default: usage()
          }
        }
        total += now() - t
        iterations += 1
      }
      emit(["phase": "loopEnd", "loop": loopPhase, "iterations": iterations, "meanMs": total / Double(max(iterations, 1))])
      view.dispose()
      exit(0)
    }

    for i in 0..<5 {
      RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.15))
      painter.times = []
      t2 = now()
      view._injectWheelForTest(zrDelta: 1, zrX: width / 2, zrY: height * 100 / 420)
      let eventMs = now() - t2
      let t3 = now()
      view.zr.flush()
      let flushMs = now() - t3
      var ranges: [[Double]] = []
      view.ec.getModel()!.eachComponent("dataZoom") { m, _ in
        if let d = m as? DataZoomModel, let r = d.getPercentRange() { ranges.append(r) }
      }
      emit([
        "phase": "wheel", "i": i, "eventMs": eventMs, "flushMs": flushMs, "paintMs": painter.times,
        "dataCounts": counts(), "ranges": ranges,
      ])
    }
    for i in 0..<3 {
      let t = now()
      view.zr.refreshImmediately()
      emit(["phase": "repaint", "i": i, "ms": now() - t])
    }
    for phase in extraPhases {
      switch phase {
      case "hover":
        for i in 0..<12 {
          var record = hover()
          record["phase"] = "hover"
          record["i"] = i
          emit(record)
        }
        view._injectGlobalOutForTest()
        settle()
        view.zr.flush()
      case "animate":
        // The animations that a zoom step starts.
        _ = wheel(looping: false)
        var record = animate()
        record["phase"] = "animate"
        emit(record)
      case "update":
        for i in 0..<3 {
          var record = update()
          record["phase"] = "update"
          record["i"] = i
          emit(record)
        }
      case "resize":
        for i in 0..<4 {
          var record = resize()
          record["phase"] = "resize"
          record["i"] = i
          emit(record)
        }
      default:
        usage()
      }
    }
    var resources = rusage()
    getrusage(RUSAGE_SELF, &resources)
    emit(["phase": "memory", "peakResidentMB": Double(resources.ru_maxrss) / 1_048_576])
    view.dispose()
    exit(0)
  }
  final class WebDriver: NSObject, WKNavigationDelegate, WKScriptMessageHandler {
    var web: WKWebView!
    func userContentController(
      _ userContentController: WKUserContentController, didReceive message: WKScriptMessage
    ) {
      if let o = message.body as? [String: Any] {
        emit(o)
        if o["phase"] as? String == "done" { exit(0) }
      }
    }
  }
  let app = NSApplication.shared
  app.setActivationPolicy(.prohibited)
  let driver = WebDriver()
  let config = WKWebViewConfiguration()
  config.userContentController.add(driver, name: "probe")
  driver.web = WKWebView(frame: CGRect(x: 0, y: 0, width: width, height: height), configuration: config)
  let dist = try! String(contentsOfFile: "upstream/echarts/dist/echarts.js")
  let optionJS: String
  if let js = webOptionJS {
    optionJS = js
  } else {
    // Closures (a `renderItem`) have no JSON form.
    guard JSONSerialization.isValidJSONObject(option) else {
      fputs("the option of \(name) has no JSON form, it can not run in web mode\n", stderr)
      exit(2)
    }
    let data = try! JSONSerialization.data(withJSONObject: option)
    optionJS = "option = " + String(data: data, encoding: .utf8)! + ";"
  }
  let wheelX = width / 2
  let wheelY = height * 100 / 420
  let script = """
    function report(x){window.webkit.messageHandlers.probe.postMessage(x);}
    var option;
    \(optionJS)
    var chart=echarts.init(document.getElementById('main'),null,{width:\(width),height:\(height),devicePixelRatio:\(dpr)});
    var paints=[]; var painter=chart.getZr().painter; var orig=painter.refresh;
    painter.refresh=function(){var t=performance.now();var r=orig.apply(this,arguments);paints.push(performance.now()-t);return r;};
    var t=performance.now();chart.setOption(option);report({phase:'setOption',ms:performance.now()-t,paintMs:paints.slice()});
    var i=0;
    function wheel(){paints=[];var t=performance.now();chart.getZr().handler.mousewheel({zrX:\(wheelX),zrY:\(wheelY),zrDelta:1,wheelDelta:1,preventDefault:function(){},stopPropagation:function(){}});var eventMs=performance.now()-t;var t2=performance.now();chart.getZr().flush();report({phase:'wheel',i:i,eventMs:eventMs,flushMs:performance.now()-t2,paintMs:paints.slice(),dataCounts:chart.getModel().getSeries().map(s=>s.getData().count()),ranges:(chart.getOption().dataZoom||[]).map(d=>[d.start,d.end])});if(++i<5)setTimeout(wheel,150);else {for(var j=0;j<3;j++){t=performance.now();chart.getZr().refreshImmediately();report({phase:'repaint',i:j,ms:performance.now()-t});}report({phase:'done'});}}
    setTimeout(wheel,300);
    """
  let html =
    "<html><body style='margin:0'><div id='main' style='width:\(width)px;height:\(height)px'></div><script>"
    + dist + "</script><script>" + script + "</script></body></html>"
  driver.web.loadHTMLString(
    html, baseURL: URL(fileURLWithPath: FileManager.default.currentDirectoryPath))
  DispatchQueue.main.asyncAfter(deadline: .now() + 180) {
    emit(["phase": "timeout"])
    exit(3)
  }
  app.run()

#else
  import Foundation
  fatalError("ChartPerformanceProbe requires macOS")
#endif

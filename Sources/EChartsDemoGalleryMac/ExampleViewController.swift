// ExampleViewController.swift — one example: its source at the left, its chart at the right, after the editor of the
// ECharts website. The source runs on the Rust core, or on echarts.js in a web view.
#if canImport(AppKit) && !canImport(UIKit)
import AppKit
import ECharts
import GalleryCore
import WebKit

final class ExampleViewController: NSSplitViewController, GalleryPage {
    var onBack: (() -> Void)?
    var isDark = false { didSet { darkButton.state = isDark ? .on : .off; run() } }
    var hasDecal = false { didSet { decalButton.state = hasDecal ? .on : .off; run() } }
    var isWeb = false { didSet { engine.selectedSegment = isWeb ? 1 : 0; run() } }
    private(set) var isEdited = false { didSet { resetButton.isEnabled = isEdited } }

    var subtitle: String { example.titles.subtitle }
    private(set) lazy var toolbar = makeToolbar()

    private let example: GalleryExample
    private var source: ExampleSource?
    private lazy var script = ExampleViewController.takeScript()

    private let editor = CodeEditorView()
    private let stage: ChartStage
    private let engine = NSSegmentedControl()
    private let darkButton = NSButton()
    private let decalButton = NSButton()
    private let resetButton = NSButton()

    private var native: EChartsView?
    private var web: WKWebView?
    private var webStart = 0.0
    /// Runs the source a moment after the last key.
    private var pending: DispatchWorkItem?
    private var lastDuration = 0.0
    private static let slow = 1.0

    /// Reading echarts.js takes about 0.1 s. The gallery does it for the next page while nothing else happens. Each
    /// page has a script of its own, so what one example does to the globals does not reach the next.
    private static var spare: ExampleScript?
    static func prepareScript() {
        // Not in the tracking mode, so never while a scroller or a menu is used.
        RunLoop.main.perform(inModes: [.default]) {
            MainActor.assumeIsolated { if spare == nil { spare = ExampleScript() } }
        }
    }
    private static func takeScript() -> ExampleScript? {
        defer { spare = nil }
        return spare ?? ExampleScript()
    }

    init(_ example: GalleryExample) {
        self.example = example
        stage = ChartStage(CGSize(width: example.width, height: example.height))
        super.init(nibName: nil, bundle: nil)
        title = example.titles.title
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    // MARK: View

    override func viewDidLoad() {
        super.viewDidLoad()
        let code = NSSplitViewItem(viewController: pane(editor, GalleryStyle.card))
        code.minimumThickness = 320
        let chart = NSSplitViewItem(viewController: pane(stage, GalleryStyle.background))
        chart.minimumThickness = 420
        // The chart gets the room of a wider window.
        code.holdingPriority = .init(rawValue: 251)
        addSplitViewItem(code)
        addSplitViewItem(chart)
        splitView.autosaveName = "Example"
        editor.onChange = { [weak self] in self?.sourceDidChange() }
        stage.onScale = { [weak self] in self?.updateDensity() }
        load()
    }

    override func viewWillAppear() {
        super.viewWillAppear()
        // Until the divider has been moved for the first time.
        if UserDefaults.standard.object(forKey: "NSSplitView Subview Frames Example") == nil {
            view.layoutSubtreeIfNeeded()
            splitView.setPosition((splitView.bounds.width * 0.42).rounded(), ofDividerAt: 0)
        }
    }

    /// `content` below the toolbar.
    private func pane(_ content: NSView, _ color: NSColor) -> NSViewController {
        let controller = NSViewController()
        let root = ColorView(color)
        content.translatesAutoresizingMaskIntoConstraints = false
        root.addSubview(content)
        NSLayoutConstraint.activate([
            content.leadingAnchor.constraint(equalTo: root.leadingAnchor),
            content.trailingAnchor.constraint(equalTo: root.trailingAnchor),
            content.topAnchor.constraint(equalTo: root.safeAreaLayoutGuide.topAnchor),
            content.bottomAnchor.constraint(equalTo: root.bottomAnchor),
        ])
        controller.view = root
        return controller
    }

    private func makeToolbar() -> NSToolbar {
        let back = NSToolbarItem(itemIdentifier: .init("back"))
        back.label = "示例"
        back.toolTip = "返回示例列表（⌘[）"
        back.image = NSImage(systemSymbolName: "chevron.left", accessibilityDescription: "返回示例列表")
        back.isNavigational = true
        back.isBordered = true
        back.target = self
        back.action = #selector(goBack)

        engine.segmentCount = 2
        engine.setLabel("原生", forSegment: 0)
        engine.setLabel("echarts.js", forSegment: 1)
        engine.selectedSegment = 0
        engine.target = self
        engine.action = #selector(engineDidChange)
        engine.setAccessibilityIdentifier("engine")
        func button(_ button: NSButton, _ title: String, _ symbol: String?, _ hint: String, _ action: Selector) {
            button.title = title
            button.image = symbol.flatMap { NSImage(systemSymbolName: $0, accessibilityDescription: title) }
            button.imagePosition = symbol == nil ? .noImage : .imageOnly
            button.bezelStyle = .texturedRounded
            button.toolTip = hint
            button.target = self
            button.action = action
            button.setAccessibilityLabel(title)
        }
        button(darkButton, "深色模式", "moon", "深色模式（⌘D）", #selector(darkDidChange))
        button(decalButton, "无障碍花纹", "circle.lefthalf.filled", "无障碍花纹（⇧⌘D）", #selector(decalDidChange))
        for toggle in [darkButton, decalButton] { toggle.setButtonType(.pushOnPushOff) }
        button(resetButton, "还原", nil, "还原源码（⇧⌘R）", #selector(resetSource))
        resetButton.isEnabled = false
        let runButton = NSButton()
        button(runButton, "运行", nil, "运行源码（⌘R）", #selector(runSource))
        runButton.bezelColor = .controlAccentColor

        func item(_ name: String, _ label: String, _ view: NSView) -> NSToolbarItem {
            let item = NSToolbarItem(itemIdentifier: .init(name))
            item.label = label
            item.view = view
            return item
        }
        let items = [
            back, item("engine", "引擎", engine), item("dark", "深色模式", darkButton),
            item("decal", "无障碍花纹", decalButton), item("reset", "还原", resetButton), item("run", "运行", runButton),
        ]
        return PageToolbar("example", [
            .init("back"), .flexibleSpace, .init("engine"), .init("dark"), .init("decal"), .space, .init("reset"),
            .init("run"),
        ], items)
    }

    @objc private func goBack() { onBack?() }
    @objc private func engineDidChange() { isWeb = engine.selectedSegment == 1 }
    @objc private func darkDidChange() { isDark = darkButton.state == .on }
    @objc private func decalDidChange() { hasDecal = decalButton.state == .on }
    @objc private func resetSource() { reset() }
    @objc private func runSource() { run() }

    func find() { editor.find() }

    /// The page is left for good.
    func close() {
        pending?.cancel()
        script?.stop()
        removeChart()
    }

    // MARK: Source

    /// A big example takes a while, up to 30 MB.
    private func load() {
        let example = example
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            let result = Result { ExampleSource(try example.readSource()) }
            DispatchQueue.main.async {
                guard let self else { return }
                guard case .success(let source) = result else {
                    return self.stage.show("读不到 assets/examples/\(example.name).js", isError: true)
                }
                self.source = source
                self.editor.text = source.text
                self.editor.focus()
                self.run()
            }
        }
    }

    private func sourceDidChange() {
        pending?.cancel()
        isEdited = editor.text != source?.text
        if lastDuration > Self.slow {
            return stage.show("已修改。这个图表较大，点「运行」（⌘R）生效", isError: false)
        }
        let work = DispatchWorkItem { [weak self] in self?.run() }
        pending = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6, execute: work)
    }

    func reset() {
        guard let source else { return }
        editor.text = source.text
        isEdited = false
        run()
    }

    // MARK: Running

    func run() {
        pending?.cancel()
        guard source != nil else { return }
        if isWeb { runWeb() } else { runNative() }
    }

    /// More pixels than the chart has on the screen would only take time.
    private var density: Double { Double(stage.scale * (view.window?.backingScaleFactor ?? 2)) }

    /// A new chart for each run. The last one stays if the source has an error.
    private func runNative() {
        guard let source, let script else {
            return stage.show("读不到 echarts.js，请先运行 scripts/sync-upstream.sh", isError: true)
        }
        view.window?.layoutIfNeeded()
        let start = CACurrentMediaTime()
        let new = EChartsView(
            frame: CGRect(x: 0, y: 0, width: example.width, height: example.height), theme: isDark ? "dark" : nil,
            locale: "ZH")
        guard let chart = new.chart else {
            return stage.show("没有 Rust 核心，请先运行 scripts/build-rust-core.sh", isError: true)
        }
        new.devicePixelRatio = density
        editor.errorLine = nil
        var callbackError = false
        script.onLog = { [weak self] level, message, line in
            if level == .error, !callbackError {
                callbackError = true
                self?.show(message, line)
            }
            else if level == .alert { self?.stage.show(message, isError: false) }
            else if level != .error { print("[\(level)]", message) }
        }
        script.onFirstOption = nil
        let hasOption: Bool
        do {
            hasOption = try script.run(
                editor.text, folds: source.folds, chart: chart,
                overrides: hasDecal ? ["aria": ["enabled": true, "decal": ["show": true]] as [String: Any]] : [:])
        }
        catch {
            new.dispose()
            let failure = error as? ExampleScript.Failure
            return show(failure?.message ?? "\(error)", failure?.line)
        }
        removeChart()
        native = new
        chart.frame()
        stage.showNative(new)
        lastDuration = CACurrentMediaTime() - start
        guard !callbackError else { return }
        if !hasOption {
            script.onFirstOption = { [weak self] in
                guard let self, !callbackError else { return }
                self.showDone("Rust 核心", self.lastDuration)
            }
            return stage.show("已运行，图表还没有内容", isError: false)
        }
        showDone("Rust 核心", lastDuration)
    }

    /// The window has got another size or is on another screen.
    private func updateDensity() {
        guard let native, abs((native.devicePixelRatio ?? 0) - density) > 0.01 else { return }
        native.devicePixelRatio = density
    }

    private func runWeb() {
        guard let source else { return }
        webStart = CACurrentMediaTime()
        script?.stop()
        guard let page = example.webPage(
            source.standalone(editor.text), theme: isDark ? "dark" : nil, locale: "ZH", decal: hasDecal) else { return stage.show("读不到 echarts.js", isError: true) }
        editor.errorLine = nil
        removeChart()
        let web = WKWebView()
        web.navigationDelegate = self
        self.web = web
        stage.showWeb(web, isDark: isDark)
        web.loadHTMLString(page, baseURL: nil)
    }

    private func removeChart() {
        native?.dispose()
        native = nil
        web = nil
        stage.clear()
    }

    // MARK: Status

    private func showDone(_ engine: String, _ seconds: Double) {
        let time = DateFormatter.localizedString(from: Date(), dateStyle: .none, timeStyle: .medium)
        stage.show(String(format: "%@  图表已生成，%.0f ms（%@）", time, seconds * 1000, engine), isError: false)
    }

    private func show(_ message: String, _ line: Int?) {
        editor.errorLine = line
        stage.show(line.map { "第 \($0) 行：\(message)" } ?? message, isError: true)
    }
}

extension ExampleViewController: WKNavigationDelegate {
    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        guard webView === web else { return }
        webView.evaluateJavaScript("window.__error") { [weak self, weak webView] result, _ in
            guard let self, webView === self.web else { return }
            let message = (result as? String ?? "").components(separatedBy: "\n")[0]
            if message.isEmpty { self.showDone("echarts.js", CACurrentMediaTime() - self.webStart) }
            else { self.stage.show("echarts.js：\(message)", isError: true) }
        }
    }
}

// MARK: - The chart

/// The chart as large as the pane allows, and a line about the last run below it. The chart keeps the size of the
/// example and is scaled, as in the iOS app: the examples are made for that size.
private final class ChartStage: NSView {
    /// The chart is shown with another number of pixels.
    var onScale: (() -> Void)?
    private(set) var scale: CGFloat = 1

    private let size: CGSize
    private let card = ColorView(.white)
    private let status = NSTextField(wrappingLabelWithString: " ")
    private let spinner = NSProgressIndicator()
    private var fitted: NSView?
    private var pending: DispatchWorkItem?

    init(_ size: CGSize) {
        self.size = size
        super.init(frame: .zero)
        card.roundCorners()
        card.setAccessibilityIdentifier("chart")
        status.font = .monospacedDigitSystemFont(ofSize: 11, weight: .regular)
        status.maximumNumberOfLines = 3
        status.setAccessibilityIdentifier("status")
        spinner.style = .spinning
        spinner.controlSize = .small
        spinner.isDisplayedWhenStopped = false
        spinner.startAnimation(nil)
        for child in [card, status, spinner] as [NSView] { addSubview(child) }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    override var isFlipped: Bool { true }

    override func layout() {
        super.layout()
        let margin: CGFloat = 16, below: CGFloat = 60
        let old = scale
        scale = max(0.1, min((bounds.width - 2 * margin) / size.width, (bounds.height - margin - below) / size.height))
        let width = size.width * scale, height = size.height * scale
        card.frame = NSRect(x: ((bounds.width - width) / 2).rounded(), y: margin, width: width, height: height)
        status.frame = NSRect(x: margin, y: card.frame.maxY + 8, width: bounds.width - 2 * margin, height: 48)
        spinner.frame = NSRect(x: card.frame.midX - 8, y: card.frame.midY - 8, width: 16, height: 16)
        fit()
        if abs(old - scale) > 0.001 { scaleDidChange() }
    }

    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        scaleDidChange()
    }

    /// Only after the last step of a drag: each new surface is drawn from scratch.
    private func scaleDidChange() {
        pending?.cancel()
        let work = DispatchWorkItem { [weak self] in self?.onScale?() }
        pending = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.15, execute: work)
    }

    /// A scroll view scales its content, and the points of the mouse with it, by its magnification.
    func showNative(_ chart: EChartsView) {
        let scroll = NSScrollView()
        scroll.drawsBackground = false
        scroll.hasVerticalScroller = false
        scroll.hasHorizontalScroller = false
        scroll.verticalScrollElasticity = .none
        scroll.horizontalScrollElasticity = .none
        scroll.automaticallyAdjustsContentInsets = false
        scroll.documentView = chart
        show(scroll, .white)
    }

    func showWeb(_ web: WKWebView, isDark: Bool) { show(web, isDark ? .black : .white) }

    private func show(_ view: NSView, _ background: NSColor) {
        clear()
        fitted = view
        card.color = background
        card.addSubview(view)
        fit()
    }

    func clear() {
        fitted?.removeFromSuperview()
        fitted = nil
    }

    private func fit() {
        fitted?.frame = card.bounds
        if let scroll = fitted as? NSScrollView {
            // The magnification is clamped to these.
            scroll.minMagnification = min(scale, 1)
            scroll.maxMagnification = max(scale, 1)
            scroll.magnification = scale
        }
        (fitted as? WKWebView)?.pageZoom = scale
    }

    func show(_ text: String, isError: Bool) {
        spinner.stopAnimation(nil)
        status.stringValue = text
        status.textColor = isError ? .systemRed : .secondaryLabelColor
    }
}
#endif

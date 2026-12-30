// ExampleViewController.swift — one example: its source at the left (or below), its chart at the right (or above),
// after the editor of the ECharts website. The source runs on the Rust core, or on echarts.js in a web view.
#if canImport(UIKit)
import ECharts
import GalleryCore
import UIKit
import WebKit

final class ExampleViewController: UIViewController {
    private let example: GalleryExample
    private var source: ExampleSource?
    private lazy var script = ExampleViewController.takeScript()

    private let editor = CodeEditorView()
    private let runButton = UIButton(type: .system)
    private let resetButton = UIButton(type: .system)
    private let engine = UISegmentedControl(items: ["原生", "echarts.js"])
    private let darkButton = ToggleButton("深色模式", "moon")
    private let decalButton = ToggleButton("无障碍花纹", "circle.lefthalf.filled")
    private let card = UIView()
    private let status = UILabel()
    private let spinner = UIActivityIndicatorView(style: .medium)

    private var native: EChartsView?
    private var web: WKWebView? {
        didSet { letDragsGoBack(web == nil) }
    }
    /// Runs the source a moment after the last key.
    private var pending: DispatchWorkItem?
    private var lastDuration = 0.0
    private static let slow = 1.0

    /// Reading echarts.js takes about 0.1 s. The gallery does it for the next page while nothing else happens. Each
    /// page has a script of its own, so what one example does to the globals does not reach the next.
    private static var spare: ExampleScript?
    static func prepareScript() {
        // Not in the tracking mode, so never while the gallery is scrolled.
        RunLoop.main.perform(inModes: [.default]) {
            MainActor.assumeIsolated { if spare == nil { spare = ExampleScript() } }
        }
    }
    private static func takeScript() -> ExampleScript? {
        defer { spare = nil }
        return spare ?? ExampleScript()
    }

    private let code = UIStackView()
    private let chart = UIStackView()
    private var wide: [NSLayoutConstraint] = []
    private var narrow: [NSLayoutConstraint] = []

    init(_ example: GalleryExample) {
        self.example = example
        super.init(nibName: nil, bundle: nil)
        title = example.titles.title
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    // MARK: View

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = GalleryStyle.background
        navigationItem.largeTitleDisplayMode = .never
        makeCode()
        makeChart()
        let guide = view.safeAreaLayoutGuide
        for child in [chart, code] {
            child.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(child)
        }
        let aspect = card.heightAnchor.constraint(
            equalTo: card.widthAnchor, multiplier: example.height / example.width)
        aspect.priority = .defaultHigh
        NSLayoutConstraint.activate([
            aspect,
            chart.trailingAnchor.constraint(equalTo: guide.trailingAnchor, constant: -12),
            chart.topAnchor.constraint(equalTo: guide.topAnchor, constant: 8),
            chart.bottomAnchor.constraint(lessThanOrEqualTo: guide.bottomAnchor, constant: -8),
            code.leadingAnchor.constraint(equalTo: guide.leadingAnchor),
            code.bottomAnchor.constraint(equalTo: view.keyboardLayoutGuide.topAnchor),
        ])
        wide = [
            code.topAnchor.constraint(equalTo: guide.topAnchor),
            code.widthAnchor.constraint(equalTo: guide.widthAnchor, multiplier: 0.44),
            chart.leadingAnchor.constraint(equalTo: code.trailingAnchor, constant: 12),
        ]
        narrow = [
            chart.leadingAnchor.constraint(equalTo: guide.leadingAnchor, constant: 12),
            code.topAnchor.constraint(equalTo: chart.bottomAnchor, constant: 8),
            code.trailingAnchor.constraint(equalTo: guide.trailingAnchor),
            // The chart stays in view while the keyboard is up.
            code.heightAnchor.constraint(greaterThanOrEqualTo: chart.heightAnchor, multiplier: 0.8),
        ]
        spinner.startAnimating()
        load()
    }

    private func makeCode() {
        let label = UILabel()
        label.text = "代码编辑"
        label.font = .systemFont(ofSize: 15, weight: .semibold)
        let badge = UILabel()
        badge.text = " JS "
        badge.font = .monospacedSystemFont(ofSize: 11, weight: .bold)
        badge.textColor = .black
        badge.backgroundColor = UIColor(red: 0.97, green: 0.87, blue: 0.12, alpha: 1)

        runButton.configuration = .filled()
        runButton.configuration?.title = "运行"
        runButton.configuration?.buttonSize = .small
        runButton.accessibilityIdentifier = "run"
        runButton.addAction(UIAction { [weak self] _ in self?.run() }, for: .touchUpInside)
        resetButton.configuration = .gray()
        resetButton.configuration?.title = "还原"
        resetButton.configuration?.buttonSize = .small
        resetButton.accessibilityIdentifier = "reset"
        resetButton.isEnabled = false
        resetButton.addAction(UIAction { [weak self] _ in self?.reset() }, for: .touchUpInside)

        let bar = UIStackView(arrangedSubviews: [label, badge, UIView(), resetButton, runButton])
        bar.spacing = 8
        bar.alignment = .center
        bar.isLayoutMarginsRelativeArrangement = true
        bar.directionalLayoutMargins = .init(top: 6, leading: 12, bottom: 6, trailing: 12)
        bar.backgroundColor = GalleryStyle.card
        let line = UIView()
        line.backgroundColor = .separator
        line.heightAnchor.constraint(equalToConstant: 0.5).isActive = true
        code.axis = .vertical
        for child in [bar, line, editor] { code.addArrangedSubview(child) }
        editor.onChange = { [weak self] in self?.sourceDidChange() }
    }

    private func makeChart() {
        engine.selectedSegmentIndex = 0
        engine.accessibilityIdentifier = "engine"
        engine.addAction(UIAction { [weak self] _ in self?.run() }, for: .valueChanged)
        for button in [darkButton, decalButton] { button.onToggle = { [weak self] in self?.run() } }
        let bar = UIStackView(arrangedSubviews: [engine, UIView(), darkButton, decalButton])
        bar.spacing = 6
        bar.alignment = .center

        card.backgroundColor = .white
        card.layer.cornerRadius = 8
        card.layer.masksToBounds = true
        card.accessibilityIdentifier = "chart"
        spinner.translatesAutoresizingMaskIntoConstraints = false
        card.addSubview(spinner)
        NSLayoutConstraint.activate([
            spinner.centerXAnchor.constraint(equalTo: card.centerXAnchor),
            spinner.centerYAnchor.constraint(equalTo: card.centerYAnchor),
        ])
        spinner.color = .gray

        status.font = .monospacedDigitSystemFont(ofSize: 12, weight: .regular)
        status.numberOfLines = 3
        status.accessibilityIdentifier = "status"
        status.text = " "
        chart.axis = .vertical
        chart.spacing = 8
        for child in [bar, card, status] { chart.addArrangedSubview(child) }
        status.setContentCompressionResistancePriority(.required, for: .vertical)
        engine.setContentCompressionResistancePriority(.required, for: .vertical)
    }

    override func viewWillLayoutSubviews() {
        super.viewWillLayoutSubviews()
        let isWide = view.bounds.width >= 900 || view.bounds.width > view.bounds.height && view.bounds.width >= 640
        if wide[0].isActive != isWide || narrow[0].isActive == isWide {
            NSLayoutConstraint.deactivate(isWide ? narrow : wide)
            NSLayoutConstraint.activate(isWide ? wide : narrow)
        }
        let hasTitles = view.bounds.width >= 700
        darkButton.showsTitle = hasTitles
        decalButton.showsTitle = hasTitles
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        letDragsGoBack(web == nil)
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        letDragsGoBack(true)
    }

    /// Since iOS 26, a drag to the right goes back wherever it starts. The native chart keeps the drags that it uses, a web
    /// view cannot. There only a drag from the edge of the screen goes back.
    private func letDragsGoBack(_ isAllowed: Bool) {
        if #available(iOS 26, *) {
            navigationController?.interactiveContentPopGestureRecognizer?.isEnabled = isAllowed
        }
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        guard isMovingFromParent else { return }
        pending?.cancel()
        script?.stop()
        native?.dispose()
    }

    // MARK: Source

    /// A big example takes a while, up to 30 MB.
    private func load() {
        let example = example
        DispatchQueue.global(qos: .userInitiated).async {
            let result = Result { ExampleSource(try example.readSource()) }
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                guard case .success(let source) = result else {
                    return self.show("读不到 assets/examples/\(example.name).js", isError: true)
                }
                self.source = source
                self.editor.text = source.text
                self.run()
            }
        }
    }

    private func sourceDidChange() {
        pending?.cancel()
        resetButton.isEnabled = editor.text != source?.text
        if lastDuration > Self.slow {
            return show("已修改。这个图表较大，点「运行」生效", isError: false)
        }
        let work = DispatchWorkItem { [weak self] in self?.run() }
        pending = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6, execute: work)
    }

    private func reset() {
        guard let source else { return }
        editor.text = source.text
        resetButton.isEnabled = false
        run()
    }

    // MARK: Running

    private func run() {
        pending?.cancel()
        guard source != nil else { return }
        if engine.selectedSegmentIndex == 0 { runNative() } else { runWeb() }
    }

    /// A new chart for each run. The last one stays if the source has an error.
    private func runNative() {
        guard let source, let script else {
            return show("读不到 upstream/echarts/dist/echarts.js，请先运行 scripts/sync-upstream.sh", isError: true)
        }
        let start = CACurrentMediaTime()
        let size = CGSize(width: example.width, height: example.height)
        let new = EChartsView(
            frame: CGRect(origin: .zero, size: size), theme: darkButton.isOn ? "dark" : nil, locale: "ZH")
        guard let chart = new.chart else { return }
        // The chart is scaled to the card. More pixels than it has there would only take time.
        new.devicePixelRatio = Double(traitCollection.displayScale * card.bounds.width / size.width)
        editor.errorLine = nil
        var callbackError: (String, Int?)?
        script.onLog = { [weak self] level, message, line in
            if level == .error, callbackError == nil {
                callbackError = (message, line)
                self?.show(message, line)
            }
            else if level == .alert { self?.show(message, isError: false) }
            else if level != .error { print("[\(level)]", message) }
        }
        script.onFirstOption = nil
        let hasOption: Bool
        do {
            hasOption = try script.run(
                editor.text, folds: source.folds, chart: chart,
                overrides: decalButton.isOn ? ["aria": ["enabled": true, "decal": ["show": true]] as [String: Any]] : [:])
        }
        catch {
            new.dispose()
            let failure = error as? ExampleScript.Failure
            return show(failure?.message ?? "\(error)", failure?.line)
        }
        removeChart()
        native = new
        var picture: CGImage?
        chart.frame()
        if let contents = new.layer.contents, CFGetTypeID(contents as CFTypeRef) == CGImage.typeID {
            picture = (contents as! CGImage)
        }
        place(FitBox(content: new, logicalSize: size), picture.map(GalleryThumbnail.corner))
        lastDuration = CACurrentMediaTime() - start
        guard callbackError == nil else { return }
        if !hasOption {
            script.onFirstOption = { [weak self] in
                guard let self, callbackError == nil else { return }
                self.showDone("Rust 核心", self.lastDuration)
            }
            return show("已运行，图表还没有内容", isError: false)
        }
        showDone("Rust 核心", lastDuration)
    }

    private func runWeb() {
        guard let source else { return }
        let start = CACurrentMediaTime()
        script?.stop()
        guard let page = example.webPage(
            source.standalone(editor.text), theme: darkButton.isOn ? "dark" : nil, locale: "ZH",
            decal: decalButton.isOn) else { return show("读不到 echarts.js", isError: true) }
        editor.errorLine = nil
        removeChart()
        let web = WKWebView()
        web.scrollView.isScrollEnabled = false
        web.navigationDelegate = self
        self.web = web
        place(
            FitBox(content: web, logicalSize: CGSize(width: example.width, height: example.height), scales: false),
            darkButton.isOn ? UIColor.black.cgColor : nil)
        webStart = start
        web.loadHTMLString(page, baseURL: nil)
    }
    private var webStart = 0.0

    private func removeChart() {
        spinner.stopAnimating()
        native?.dispose()
        native = nil
        web = nil
        card.subviews.filter { $0 !== spinner }.forEach { $0.removeFromSuperview() }
    }

    /// The card is wider than the chart while the keyboard is up. It continues the background of the chart.
    private func place(_ view: UIView, _ background: CGColor?) {
        view.frame = card.bounds
        view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        card.addSubview(view)
        card.backgroundColor = background.map(UIColor.init(cgColor:)) ?? .white
    }

    // MARK: Status

    private func showDone(_ engine: String, _ seconds: Double) {
        let time = DateFormatter.localizedString(from: Date(), dateStyle: .none, timeStyle: .medium)
        show(String(format: "%@  图表已生成，%.0f ms（%@）", time, seconds * 1000, engine), isError: false)
    }

    private func show(_ message: String, _ line: Int?) {
        editor.errorLine = line
        show(line.map { "第 \($0) 行：\(message)" } ?? message, isError: true)
    }

    private func show(_ text: String, isError: Bool) {
        spinner.stopAnimating()
        status.text = text
        status.textColor = isError ? .systemRed : .secondaryLabel
    }
}

extension ExampleViewController: WKNavigationDelegate {
    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        guard webView === web else { return }
        webView.evaluateJavaScript("window.__error") { [weak self, weak webView] result, _ in
            guard let self, webView === self.web else { return }
            let message = (result as? String ?? "").components(separatedBy: "\n")[0]
            if message.isEmpty { self.showDone("echarts.js", CACurrentMediaTime() - self.webStart) }
            else { self.show("echarts.js：\(message)", isError: true) }
        }
    }
}

/// A switch that fits next to the others on a phone.
private final class ToggleButton: UIButton {
    var onToggle: (() -> Void)?
    private(set) var isOn = false { didSet { update() } }
    var showsTitle = true { didSet { if showsTitle != oldValue { update() } } }
    private let name: String
    private let symbol: String

    init(_ name: String, _ symbol: String) {
        self.name = name
        self.symbol = symbol
        super.init(frame: .zero)
        accessibilityLabel = name
        addAction(UIAction { [weak self] _ in
            self?.isOn.toggle()
            self?.onToggle?()
        }, for: .touchUpInside)
        update()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    private func update() {
        var configuration: UIButton.Configuration = isOn ? .tinted() : .gray()
        configuration.image = UIImage(systemName: isOn ? symbol + (symbol == "moon" ? ".fill" : "") : symbol)
        configuration.preferredSymbolConfigurationForImage = .init(pointSize: 12)
        configuration.imagePadding = 4
        configuration.buttonSize = .small
        configuration.title = showsTitle ? name : nil
        self.configuration = configuration
        accessibilityTraits = isOn ? [.button, .selected] : .button
    }
}
#endif

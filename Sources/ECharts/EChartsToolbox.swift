// ECharts — what `EChartsView` shows for the toolbox: the share sheet or the save panel for an image, and a sheet for the
// data. Hand-written, not a translation.
//
// upstream: component/toolbox/feature/SaveAsImage.ts and DataView.ts, with the elements of a page

import Foundation

#if canImport(QuartzCore)
import CoreGraphics
import WebKit

#if canImport(UIKit)
import UIKit

enum EChartsToolbox {

    static func save(_ file: EChartsImageFile, from view: UIView) {
        guard let presenter = view.presenter, let data = file.data else {
            return EChartsPlatform.log("There is no view controller to offer \(file.name).")
        }
        // The sheet takes the name from the file.
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        // (A title of a chart can have any character.)
        let url = folder.appendingPathComponent(file.name.replacingOccurrences(of: "/", with: "-"))
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            try data.write(to: url)
        } catch {
            return EChartsPlatform.log("\(file.name) could not be written: \(error)")
        }
        let sheet = UIActivityViewController(activityItems: [url], applicationActivities: nil)
        if Bundle.main.object(forInfoDictionaryKey: "NSPhotoLibraryAddUsageDescription") == nil {
            // Without the text, iOS ends the app that writes into the library.
            sheet.excludedActivityTypes = [.saveToCameraRoll]
        }
        sheet.completionWithItemsHandler = { _, _, _, _ in try? FileManager.default.removeItem(at: folder) }
        // On an iPad, it is a popover.
        sheet.popoverPresentationController?.sourceView = view
        sheet.popoverPresentationController?.sourceRect = CGRect(x: view.bounds.midX, y: view.bounds.midY, width: 1, height: 1)
        sheet.popoverPresentationController?.permittedArrowDirections = []
        presenter.present(sheet, animated: true)
    }

    /// Returns what hides it.
    static func show(_ data: EChartsDataView, over view: UIView) -> (() -> Void)? {
        guard let presenter = view.presenter else {
            EChartsPlatform.log("There is no view controller to show the data.")
            return nil
        }
        let sheet = UINavigationController(rootViewController: DataViewController(data))
        sheet.presentationController?.delegate = sheet.viewControllers.first as? DataViewController
        presenter.present(sheet, animated: true)
        return { [weak sheet] in
            if sheet?.isBeingDismissed == false { sheet?.dismiss(animated: true) }
        }
    }
}

private extension UIView {
    /// The view controller of the view, or what it presents now
    var presenter: UIViewController? {
        guard window != nil else { return nil }
        var next: UIResponder? = self
        while let responder = next, !(responder is UIViewController) { next = responder.next }
        var controller = next as? UIViewController ?? window?.rootViewController
        while let presented = controller?.presentedViewController, !presented.isBeingDismissed { controller = presented }
        return controller
    }
}

private final class DataViewController: UIViewController, UIAdaptivePresentationControllerDelegate {
    private let data: EChartsDataView
    private let text = UITextView()
    private var page: WKWebView?

    init(_ data: EChartsDataView) {
        self.data = data
        super.init(nibName: nil, bundle: nil)
    }

    required init?(coder: NSCoder) { return nil }

    override func viewDidLoad() {
        super.viewDidLoad()
        title = data.title
        let background = data.color("backgroundColor").map(UIColor.init) ?? .systemBackground
        view.backgroundColor = background
        overrideUserInterfaceStyle = data.isDark ? .dark : .light
        navigationController?.overrideUserInterfaceStyle = overrideUserInterfaceStyle
        let bar = UINavigationBarAppearance()
        bar.configureWithOpaqueBackground()
        bar.backgroundColor = background
        if let color = data.color("textColor") { bar.titleTextAttributes[.foregroundColor] = UIColor(cgColor: color) }
        navigationItem.standardAppearance = bar
        navigationItem.scrollEdgeAppearance = bar

        let close = UIBarButtonItem(title: data.closeText, style: .plain, target: self, action: #selector(close))
        navigationItem.leftBarButtonItem = close
        if !data.isReadOnly {
            let refresh = UIBarButtonItem(title: data.refreshText, style: .done, target: self, action: #selector(refresh))
            navigationItem.rightBarButtonItem = refresh
        }
        for button in [navigationItem.leftBarButtonItem, navigationItem.rightBarButtonItem] {
            button?.tintColor = data.color("buttonColor").map(UIColor.init)
        }

        let content: UIView
        if let html = data.html {
            let page = webView(html, data)
            self.page = page
            content = page
        } else {
            let font = UIFont.monospacedSystemFont(ofSize: 14, weight: .regular)
            text.typingAttributes = columns(font, data.color("textColor").map(UIColor.init) ?? .label)
            text.attributedText = NSAttributedString(string: data.text ?? "", attributes: text.typingAttributes)
            text.isEditable = !data.isReadOnly
            text.backgroundColor = data.color("textareaColor").map(UIColor.init) ?? background
            text.alwaysBounceVertical = true
            // The data are no prose.
            text.autocorrectionType = .no
            text.autocapitalizationType = .none
            text.spellCheckingType = .no
            text.smartDashesType = .no
            text.smartQuotesType = .no
            text.smartInsertDeleteType = .no
            content = text
        }
        content.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(content)
        NSLayoutConstraint.activate([
            content.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
            content.leadingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.leadingAnchor, constant: 8),
            content.trailingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.trailingAnchor, constant: -8),
            content.bottomAnchor.constraint(equalTo: view.keyboardLayoutGuide.topAnchor)
        ])
    }

    @objc private func close() { data.close() }

    @objc private func refresh() {
        read(page, else: text.text) { [data] in data.refresh($0) }
    }

    /// The user has pulled the sheet down.
    func presentationControllerDidDismiss(_ presentationController: UIPresentationController) { data.close() }
}

#elseif canImport(AppKit)
import AppKit

enum EChartsToolbox {

    static func save(_ file: EChartsImageFile, from view: NSView) {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = file.name.replacingOccurrences(of: "/", with: "-")
        let write = { (response: NSApplication.ModalResponse) in
            guard response == .OK, let url = panel.url else { return }
            do {
                try file.data?.write(to: url)
            } catch {
                NSAlert(error: error).runModal()
            }
        }
        if let window = view.window {
            panel.beginSheetModal(for: window, completionHandler: write)
        } else {
            panel.begin(completionHandler: write)
        }
    }

    /// Returns what hides it.
    static func show(_ data: EChartsDataView, over view: NSView) -> (() -> Void)? {
        guard let window = view.window else {
            EChartsPlatform.log("There is no window to show the data.")
            return nil
        }
        let sheet = NSWindow(contentViewController: DataViewController(data))
        window.beginSheet(sheet)
        return { [weak window] in window?.endSheet(sheet) }
    }
}

private final class DataViewController: NSViewController {
    private let data: EChartsDataView
    private let text = NSTextView()
    private var page: WKWebView?

    init(_ data: EChartsDataView) {
        self.data = data
        super.init(nibName: nil, bundle: nil)
    }

    required init?(coder: NSCoder) { return nil }

    override func loadView() {
        func color(_ name: String) -> NSColor? { return data.color(name).flatMap(NSColor.init) }
        let title = NSTextField(labelWithString: data.title)
        title.font = .boldSystemFont(ofSize: NSFont.systemFontSize)
        title.textColor = color("textColor") ?? .labelColor

        let content: NSView
        if let html = data.html {
            let page = webView(html, data)
            self.page = page
            content = page
        } else {
            text.isEditable = !data.isReadOnly
            text.isRichText = false
            text.allowsUndo = true
            let font = NSFont.monospacedSystemFont(ofSize: NSFont.systemFontSize, weight: .regular)
            text.typingAttributes = columns(font, color("textColor") ?? .textColor)
            text.textStorage?.setAttributedString(NSAttributedString(string: data.text ?? "", attributes: text.typingAttributes))
            text.insertionPointColor = color("textColor") ?? .textColor
            text.backgroundColor = color("textareaColor") ?? .textBackgroundColor
            // The data are no prose.
            text.isAutomaticDashSubstitutionEnabled = false
            text.isAutomaticQuoteSubstitutionEnabled = false
            text.isAutomaticTextReplacementEnabled = false
            text.isAutomaticSpellingCorrectionEnabled = false
            text.isContinuousSpellCheckingEnabled = false
            text.autoresizingMask = .width
            let scroll = NSScrollView()
            scroll.documentView = text
            scroll.hasVerticalScroller = true
            scroll.borderType = .lineBorder
            content = scroll
        }

        let close = NSButton(title: data.closeText, target: self, action: #selector(close))
        close.keyEquivalent = "\u{1b}"
        let buttons = NSStackView(views: [close])
        if !data.isReadOnly {
            let refresh = NSButton(title: data.refreshText, target: self, action: #selector(refresh))
            refresh.bezelColor = color("buttonColor")
            buttons.addArrangedSubview(refresh)
        }

        view = NSView()
        view.wantsLayer = true
        view.layer?.backgroundColor = data.color("backgroundColor")
        view.appearance = NSAppearance(named: data.isDark ? .darkAqua : .aqua)
        for part in [title, content, buttons] {
            part.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(part)
        }
        NSLayoutConstraint.activate([
            title.topAnchor.constraint(equalTo: view.topAnchor, constant: 16),
            title.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            content.topAnchor.constraint(equalTo: title.bottomAnchor, constant: 12),
            content.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 16),
            content.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -16),
            content.widthAnchor.constraint(greaterThanOrEqualToConstant: 480),
            content.heightAnchor.constraint(greaterThanOrEqualToConstant: 320),
            buttons.topAnchor.constraint(equalTo: content.bottomAnchor, constant: 12),
            buttons.trailingAnchor.constraint(equalTo: content.trailingAnchor),
            buttons.bottomAnchor.constraint(equalTo: view.bottomAnchor, constant: -16)
        ])
    }

    @objc private func close() { data.close() }

    @objc private func refresh() {
        read(page, else: text.string) { [data] in data.refresh($0) }
    }
}
#endif

/// The items of a row are separated by tabs. They have to be under each other.
private func columns(_ font: Any, _ color: Any) -> [NSAttributedString.Key: Any] {
    let paragraph = NSMutableParagraphStyle()
    paragraph.tabStops = []
    paragraph.defaultTabInterval = 88
    return [.font: font, .foregroundColor: color, .paragraphStyle: paragraph]
}

/// The HTML of `optionToContent`. The user can change what is in form elements, or all of it if there are none.
private func webView(_ html: String, _ data: EChartsDataView) -> WKWebView {
    let page = WKWebView()
    let editable = !data.isReadOnly && html.range(of: "<(textarea|input|select)", options: [.regularExpression, .caseInsensitive]) == nil
    page.loadHTMLString("""
        <html><head><meta name="viewport" content="width=device-width, initial-scale=1">\
        <style>\(data.style)</style></head><body\(editable ? " contenteditable" : "")>\(html)</body></html>
        """, baseURL: nil)
    return page
}

/// Hands over what the user has left in the page, or in the text if there is no page.
private func read(_ page: WKWebView?, else text: String, _ body: @escaping (String) -> Void) {
    guard let page else { return body(text) }
    // What was typed into a form element is not in the HTML by itself.
    page.evaluateJavaScript("""
        document.querySelectorAll('textarea').forEach(function (el) { el.textContent = el.value; });
        document.querySelectorAll('input').forEach(function (el) { el.setAttribute('value', el.value); });
        document.body.innerHTML
        """) { html, error in
        if let html = html as? String {
            body(html)
        } else {
            EChartsPlatform.log("The data view cannot be read: \(error.map(String.init(describing:)) ?? "")")
        }
    }
}

#endif

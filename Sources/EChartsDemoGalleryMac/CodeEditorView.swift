// CodeEditorView.swift — a text view for JavaScript: colours, line numbers, indentation.
#if canImport(AppKit) && !canImport(UIKit)
import AppKit
import EChartsDemoCore

final class CodeEditorView: NSView, NSTextViewDelegate {
    /// Not called for `text = …`.
    var onChange: (() -> Void)?

    var text: String {
        get { textView.string }
        set {
            textView.string = newValue
            undo.removeAllActions()
            highlighter = ScriptHighlighter()
            refresh()
            textView.setSelectedRange(NSRange(location: 0, length: 0))
            textView.scroll(.zero)
        }
    }

    /// A line, from 1, that is marked because it has an error.
    var errorLine: Int? {
        didSet { if errorLine != oldValue { gutter.needsDisplay = true } }
    }

    // The line numbers need the layout manager of TextKit 1. A text view does not keep a storage it did not make.
    private let storage = NSTextStorage()
    private let textView: NSTextView
    private let scroll = NSScrollView()
    private lazy var gutter = Gutter(self)
    private var highlighter = ScriptHighlighter()
    /// That of the window would keep the edits of the last example.
    private let undo = UndoManager()
    private static let font = NSFont.monospacedSystemFont(ofSize: 12, weight: .regular)

    init() {
        let manager = NSLayoutManager()
        storage.addLayoutManager(manager)
        let container = NSTextContainer(size: NSSize(width: 0, height: CGFloat.greatestFiniteMagnitude))
        container.widthTracksTextView = true
        manager.addTextContainer(container)
        textView = NSTextView(frame: .zero, textContainer: container)
        super.init(frame: .zero)

        textView.isVerticallyResizable = true
        textView.autoresizingMask = .width
        textView.maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: .greatestFiniteMagnitude)
        textView.textContainerInset = NSSize(width: 0, height: 8)
        textView.drawsBackground = false
        textView.isRichText = false
        textView.importsGraphics = false
        textView.allowsUndo = true
        textView.usesFindBar = true
        textView.isIncrementalSearchingEnabled = true
        textView.isAutomaticQuoteSubstitutionEnabled = false
        textView.isAutomaticDashSubstitutionEnabled = false
        textView.isAutomaticTextReplacementEnabled = false
        textView.isAutomaticSpellingCorrectionEnabled = false
        textView.isAutomaticTextCompletionEnabled = false
        textView.isContinuousSpellCheckingEnabled = false
        textView.isGrammarCheckingEnabled = false
        textView.smartInsertDeleteEnabled = false
        textView.font = Self.font
        textView.textColor = .textColor
        textView.typingAttributes = [.font: Self.font, .foregroundColor: NSColor.textColor]
        textView.setAccessibilityIdentifier("code")
        textView.delegate = self

        scroll.documentView = textView
        scroll.hasVerticalScroller = true
        scroll.drawsBackground = false
        scroll.contentView.postsBoundsChangedNotifications = true
        NotificationCenter.default.addObserver(
            self, selector: #selector(didScroll), name: NSView.boundsDidChangeNotification, object: scroll.contentView)
        for child in [scroll, gutter] {
            child.translatesAutoresizingMaskIntoConstraints = false
            addSubview(child)
        }
        NSLayoutConstraint.activate([
            gutter.leadingAnchor.constraint(equalTo: leadingAnchor),
            gutter.topAnchor.constraint(equalTo: topAnchor),
            gutter.bottomAnchor.constraint(equalTo: bottomAnchor),
            gutter.widthAnchor.constraint(equalToConstant: 44),
            scroll.leadingAnchor.constraint(equalTo: gutter.trailingAnchor),
            scroll.trailingAnchor.constraint(equalTo: trailingAnchor),
            scroll.topAnchor.constraint(equalTo: topAnchor),
            scroll.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    func focus() { window?.makeFirstResponder(textView) }

    func find() {
        focus()
        let sender = NSMenuItem()
        sender.tag = NSTextFinder.Action.showFindInterface.rawValue
        textView.performTextFinderAction(sender)
    }

    override func layout() {
        super.layout()
        gutter.needsDisplay = true
    }

    @objc private func didScroll() { gutter.needsDisplay = true }

    // MARK: Text

    func undoManager(for view: NSTextView) -> UndoManager? { undo }

    func textDidChange(_ notification: Notification) {
        refresh()
        onChange?()
    }

    func textView(_ textView: NSTextView, doCommandBy selector: Selector) -> Bool {
        let range = textView.selectedRange()
        switch selector {
        case #selector(NSResponder.insertNewline(_:)):
            // The next line starts like this one, a step further in after an open bracket.
            let source = textView.string as NSString
            let start = source.lineRange(for: NSRange(location: range.location, length: 0)).location
            let line = source.substring(with: NSRange(location: start, length: range.location - start))
            textView.insertText("\n" + scriptIndentation(after: line), replacementRange: range)
            return true
        case #selector(NSResponder.insertTab(_:)):
            textView.insertText("  ", replacementRange: range)
            return true
        default: return false
        }
    }

    func textView(_ textView: NSTextView, shouldChangeTextIn range: NSRange, replacementString text: String?) -> Bool {
        guard let text, text.utf16.count == 1, !textView.hasMarkedText(), let replacement = scriptPunctuation(
            text, at: range.location, in: Array(textView.string.utf16), highlighter.tokens) else { return true }
        textView.insertText(replacement, replacementRange: range)
        return false
    }

    /// Colours what has changed, and counts the lines.
    private func refresh() {
        // An input method is still composing.
        guard !textView.hasMarkedText() else { return }
        if let (range, tokens) = highlighter.update(Array(textView.string.utf16)) {
            storage.beginEditing()
            storage.setAttributes([.font: Self.font, .foregroundColor: NSColor.textColor], range: NSRange(range))
            for token in tokens {
                if let color = Self.color(token.kind) {
                    storage.addAttribute(.foregroundColor, value: color, range: NSRange(token.range))
                }
            }
            storage.endEditing()
        }
        gutter.needsDisplay = true
    }

    private static func color(_ kind: ScriptToken.Kind) -> NSColor? {
        switch kind {
        case .comment: return .systemGray
        case .string, .regex: return stringColor
        case .number: return .systemOrange
        case .keyword: return .systemPurple
        case .word, .punctuation: return nil
        }
    }
    /// The system's green is too light on white.
    private static let stringColor = NSColor(name: nil) { appearance in
        appearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua
            ? .systemGreen : NSColor(srgbRed: 0.05, green: 0.52, blue: 0.25, alpha: 1)
    }

    // MARK: Line numbers

    private final class Gutter: NSView {
        private weak var editor: CodeEditorView?

        init(_ editor: CodeEditorView) {
            self.editor = editor
            super.init(frame: .zero)
            clipsToBounds = true
        }

        @available(*, unavailable)
        required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

        override var isFlipped: Bool { true }

        override func draw(_ rect: NSRect) {
            guard let editor, let manager = editor.textView.layoutManager,
                  let container = editor.textView.textContainer else { return }
            let view = editor.textView
            let origin = view.textContainerOrigin.y - editor.scroll.contentView.bounds.minY
            let visible = NSRect(x: 0, y: -origin, width: view.bounds.width, height: bounds.height)
            let glyphs = manager.glyphRange(forBoundingRect: visible, in: container)
            let characters = manager.characterRange(forGlyphRange: glyphs, actualGlyphRange: nil)
            let starts = editor.highlighter.lineStarts
            let length = editor.storage.length

            // The first line that starts after the top is the one after the first visible.
            var line = max(0, (starts.firstIndex { $0 > characters.location } ?? starts.count) - 1)
            while line < starts.count, starts[line] <= NSMaxRange(characters) {
                let isEnd = starts[line] >= length
                let frame = isEnd && manager.extraLineFragmentRect != .zero
                    ? manager.extraLineFragmentRect
                    : length == 0 ? NSRect(x: 0, y: 0, width: 0, height: 15)
                    : manager.lineFragmentRect(
                        forGlyphAt: manager.glyphIndexForCharacter(at: min(starts[line], length - 1)),
                        effectiveRange: nil)
                let hasError = editor.errorLine == line + 1
                if hasError {
                    NSColor.systemRed.setFill()
                    NSBezierPath(
                        roundedRect: NSRect(x: 4, y: frame.minY + origin, width: bounds.width - 9, height: frame.height),
                        xRadius: 3, yRadius: 3).fill()
                }
                let number = NSAttributedString(string: String(line + 1), attributes: [
                    .font: NSFont.monospacedDigitSystemFont(ofSize: 10, weight: hasError ? .semibold : .regular),
                    .foregroundColor: hasError ? NSColor.white : NSColor.tertiaryLabelColor,
                ])
                let size = number.size()
                number.draw(at: NSPoint(
                    x: bounds.width - 9 - size.width, y: frame.minY + origin + (frame.height - size.height) / 2))
                line += 1
            }
        }
    }
}
#endif

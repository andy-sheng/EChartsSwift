// CodeEditorView.swift — a text view for JavaScript: colours, line numbers, indentation, a row of keys.
#if canImport(UIKit)
import EChartsDemoCore
import UIKit

final class CodeEditorView: UIView, UITextViewDelegate {
    /// Not called for `text = …`.
    var onChange: (() -> Void)?

    var text: String {
        get { textView.text }
        set {
            textView.text = newValue
            highlighter = ScriptHighlighter()
            refresh()
            textView.contentOffset = .zero
            textView.selectedRange = NSRange(location: 0, length: 0)
        }
    }

    /// A line, from 1, that is marked because it has an error.
    var errorLine: Int? {
        didSet { if errorLine != oldValue { gutter.setNeedsDisplay() } }
    }

    private let textView: UITextView
    private lazy var gutter = Gutter(self)
    private var highlighter = ScriptHighlighter()
    private static let font = UIFont.monospacedSystemFont(ofSize: 13, weight: .regular)

    override init(frame: CGRect) {
        // The line numbers need the layout manager of TextKit 1, which is the only one before iOS 16.
        if #available(iOS 16, *) {
            textView = UITextView(usingTextLayoutManager: false)
            textView.isFindInteractionEnabled = true
        }
        else {
            textView = UITextView()
        }
        super.init(frame: frame)
        backgroundColor = GalleryStyle.card
        textView.backgroundColor = .clear
        textView.font = Self.font
        textView.textColor = .label
        textView.typingAttributes = [.font: Self.font, .foregroundColor: UIColor.label]
        textView.autocorrectionType = .no
        textView.autocapitalizationType = .none
        textView.spellCheckingType = .no
        textView.smartQuotesType = .no
        textView.smartDashesType = .no
        textView.smartInsertDeleteType = .no
        textView.alwaysBounceVertical = true
        textView.keyboardDismissMode = .interactive
        textView.accessibilityIdentifier = "code"
        textView.delegate = self
        textView.inputAccessoryView = KeyRow(textView)
        gutter.isUserInteractionEnabled = false
        for child in [textView, gutter] as [UIView] {
            child.translatesAutoresizingMaskIntoConstraints = false
            addSubview(child)
        }
        NSLayoutConstraint.activate([
            gutter.leadingAnchor.constraint(equalTo: leadingAnchor),
            gutter.topAnchor.constraint(equalTo: topAnchor),
            gutter.bottomAnchor.constraint(equalTo: bottomAnchor),
            gutter.widthAnchor.constraint(equalToConstant: 40),
            textView.leadingAnchor.constraint(equalTo: gutter.trailingAnchor),
            textView.trailingAnchor.constraint(equalTo: trailingAnchor),
            textView.topAnchor.constraint(equalTo: topAnchor),
            textView.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    override func layoutSubviews() {
        super.layoutSubviews()
        gutter.setNeedsDisplay()
    }

    // MARK: Text

    func textViewDidChange(_ textView: UITextView) {
        refresh()
        onChange?()
    }

    func scrollViewDidScroll(_ scrollView: UIScrollView) { gutter.setNeedsDisplay() }

    func textView(_ textView: UITextView, shouldChangeTextIn range: NSRange, replacementText text: String) -> Bool {
        switch text {
        case "\n":
            // The next line starts like this one, a step further in after an open bracket.
            let source = textView.text as NSString
            let start = source.lineRange(for: NSRange(location: range.location, length: 0)).location
            let line = source.substring(with: NSRange(location: start, length: range.location - start))
            let indent = scriptIndentation(after: line)
            if indent.isEmpty { return true }
            textView.insertText("\n" + indent)
            return false
        case "\t":
            textView.insertText("  ")
            return false
        default:
            guard textView.markedTextRange == nil, text.utf16.count == 1, let replacement = scriptPunctuation(
                text, at: range.location, in: Array(textView.text.utf16), highlighter.tokens) else { return true }
            textView.insertText(replacement)
            return false
        }
    }

    /// Colours what has changed, and counts the lines.
    private func refresh() {
        // An input method is still composing.
        guard textView.markedTextRange == nil else { return }
        if let (range, tokens) = highlighter.update(Array(textView.text.utf16)) {
            let storage = textView.textStorage
            storage.beginEditing()
            storage.setAttributes([.font: Self.font, .foregroundColor: UIColor.label], range: NSRange(range))
            for token in tokens {
                if let color = Self.color(token.kind) {
                    storage.addAttribute(.foregroundColor, value: color, range: NSRange(token.range))
                }
            }
            storage.endEditing()
        }
        gutter.setNeedsDisplay()
    }

    private static func color(_ kind: ScriptToken.Kind) -> UIColor? {
        switch kind {
        case .comment: return .systemGray
        case .string, .regex: return .systemGreen
        case .number: return .systemOrange
        case .keyword: return .systemPurple
        case .word, .punctuation: return nil
        }
    }

    // MARK: Line numbers

    private final class Gutter: UIView {
        private weak var editor: CodeEditorView?

        init(_ editor: CodeEditorView) {
            self.editor = editor
            super.init(frame: .zero)
            backgroundColor = .clear
            contentMode = .redraw
        }

        @available(*, unavailable)
        required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

        override func draw(_ rect: CGRect) {
            guard let editor else { return }
            let view = editor.textView
            let manager = view.layoutManager
            let origin = view.textContainerInset.top - view.contentOffset.y
            let visible = CGRect(x: 0, y: -origin, width: view.bounds.width, height: bounds.height)
            let glyphs = manager.glyphRange(forBoundingRect: visible, in: view.textContainer)
            let characters = manager.characterRange(forGlyphRange: glyphs, actualGlyphRange: nil)
            let starts = editor.highlighter.lineStarts
            let length = view.textStorage.length

            // The first line that starts after the top is the one after the first visible.
            var line = max(0, (starts.firstIndex { $0 > characters.location } ?? starts.count) - 1)
            while line < starts.count, starts[line] <= NSMaxRange(characters) {
                let isEnd = starts[line] >= length
                let frame = isEnd && manager.extraLineFragmentRect != .zero
                    ? manager.extraLineFragmentRect
                    : length == 0 ? CGRect(x: 0, y: 0, width: 0, height: CodeEditorView.font.lineHeight)
                    : manager.lineFragmentRect(
                        forGlyphAt: manager.glyphIndexForCharacter(at: min(starts[line], length - 1)),
                        effectiveRange: nil)
                let hasError = editor.errorLine == line + 1
                if hasError {
                    UIColor.systemRed.setFill()
                    UIBezierPath(
                        roundedRect: CGRect(x: 3, y: frame.minY + origin, width: bounds.width - 7, height: frame.height),
                        cornerRadius: 3).fill()
                }
                let number = NSAttributedString(string: String(line + 1), attributes: [
                    .font: UIFont.monospacedDigitSystemFont(ofSize: 11, weight: hasError ? .semibold : .regular),
                    .foregroundColor: hasError ? UIColor.white : UIColor.tertiaryLabel,
                ])
                let size = number.size()
                number.draw(at: CGPoint(
                    x: bounds.width - 8 - size.width, y: frame.minY + origin + (frame.height - size.height) / 2))
                line += 1
            }
        }
    }

    // MARK: Keys

    /// The characters of a script are on the second and third page of the keyboard.
    private final class KeyRow: UIInputView {
        private weak var textView: UITextView?

        init(_ textView: UITextView) {
            self.textView = textView
            super.init(frame: CGRect(x: 0, y: 0, width: 320, height: 44), inputViewStyle: .keyboard)
            let keys = UIStackView()
            keys.distribution = .fillEqually
            for key in ["{", "}", "[", "]", "(", ")", "'", ":", ",", ";", "="] {
                let button = UIButton(type: .system, primaryAction: UIAction(title: key) { [weak self] _ in
                    self?.textView?.insertText(key)
                })
                button.titleLabel?.font = .monospacedSystemFont(ofSize: 18, weight: .regular)
                button.tintColor = .label
                keys.addArrangedSubview(button)
            }
            let done = UIButton(type: .system, primaryAction: UIAction(
                image: UIImage(systemName: "keyboard.chevron.compact.down")
            ) { [weak self] _ in self?.textView?.resignFirstResponder() })
            done.accessibilityLabel = "收起键盘"
            let row = UIStackView(arrangedSubviews: [keys, done])
            row.translatesAutoresizingMaskIntoConstraints = false
            addSubview(row)
            NSLayoutConstraint.activate([
                done.widthAnchor.constraint(equalToConstant: 48),
                row.leadingAnchor.constraint(equalTo: safeAreaLayoutGuide.leadingAnchor, constant: 4),
                row.trailingAnchor.constraint(equalTo: safeAreaLayoutGuide.trailingAnchor),
                row.topAnchor.constraint(equalTo: topAnchor),
                row.bottomAnchor.constraint(equalTo: bottomAnchor),
            ])
        }

        @available(*, unavailable)
        required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }
    }
}
#endif

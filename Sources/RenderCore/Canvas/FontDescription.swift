// RenderCore — the font of a text. Hand-written, not a translation.
//
// Drawing and measuring have to agree on the font, or the layout reserves another width than the glyphs take. So
// there is one place that reads zrender's fonts, and each platform has one function from here to its font type.

import Foundation
import ZRenderKit

public struct FontDescription: Hashable {
    /// What a CSS family means on every platform. The faces are the choice of the platform.
    public enum Family: Hashable {
        case sansSerif, serif, monospace
        case named(String)
    }

    public var size: Double = DEFAULT_FONT_SIZE
    public var family: Family = .sansSerif
    public var bold = false
    public var italic = false

    public init() {}

    /// A CSS font shorthand, for example `italic bold 12px sans-serif`. The default font for `nil`.
    public init(css: String?) {
        guard let css = css else { return }
        if let parsed = parsedFonts[css] {
            self = parsed
            return
        }
        let parsed = parseCSSFont(css)
        if parsed.size > 0 { size = parsed.size }
        if let name = parsed.family { family = Family(css: name) }
        bold = parsed.bold
        italic = parsed.italic
        // Zooming text creates a new size per frame, so the number of keys has no natural limit.
        if parsedFonts.count >= 256 { parsedFonts.removeAll(keepingCapacity: true) }
        parsedFonts[css] = self
    }

    /// The discrete fields of a style win over its `font`.
    init(_ style: TSpanStyleProps) {
        self.init(css: style.font)
        if let size = style.fontSize, size != 0 { self.size = size }
        if let family = style.fontFamily { self.family = Family(css: family) }
        switch style.fontWeight {
        case .bold?, .bolder?: bold = true
        case .number(let weight)? where weight >= 600: bold = true
        default: break
        }
        if style.fontStyle == .italic || style.fontStyle == .oblique { italic = true }
    }
}

/// Belongs to the thread that lays out and draws, like the caches of zrender.
private var parsedFonts: [String: FontDescription] = [:]

extension FontDescription.Family {
    /// The first family of a CSS list. A list with a generic family means that one.
    init(css: String) {
        let lower = css.lowercased()
        if lower.contains("sans-serif") || lower.isEmpty { self = .sansSerif }
        else if lower.contains("mono") { self = .monospace }
        else if lower.contains("serif") { self = .serif }
        else {
            let first = css.split(separator: ",").first.map(String.init) ?? css
            self = .named(first.trimmingCharacters(in: CharacterSet(charactersIn: " '\"")))
        }
    }
}

/// Parse a CSS font shorthand ("[style] [variant] [weight] <size>px [/lh] <family>"). note: a narrow parser — it
/// scans for the `…px` size token, bold/italic keywords before it, and treats the remainder as the family (no
/// line-height, %, em, etc.).
func parseCSSFont(_ font: String) -> (size: Double, family: String?, bold: Bool, italic: Bool) {
    let tokens = font.split(separator: " ").map(String.init)
    var size: Double = 0
    var bold = false
    var italic = false
    var sizeIndex = -1
    for (i, tok) in tokens.enumerated() {
        let t = tok.lowercased()
        if t.hasSuffix("px") {
            // `12px` or `12px/14` (line-height) — take the numeric prefix.
            let num = t.dropLast(2).split(separator: "/").first.map(String.init) ?? ""
            if let v = Double(num) { size = v; sizeIndex = i }
        }
        else if sizeIndex < 0 {
            if t == "bold" || t == "bolder" { bold = true }
            else if t == "italic" || t == "oblique" { italic = true }
            else if let w = Double(t), w >= 600 { bold = true }
        }
    }
    var family: String?
    if sizeIndex >= 0 && sizeIndex + 1 < tokens.count {
        family = tokens[(sizeIndex + 1)...].joined(separator: " ")
    }
    return (size, family, bold, italic)
}

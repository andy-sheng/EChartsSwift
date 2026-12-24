// ApplePainterSupport — font resolution. Hand-written, not a translation.
//
// One place turns a zrender font (the CSS shorthand of a `TSpan`, or its discrete fields) into a
// `CTFont`. Drawing (`CGRenderer.drawText`), measuring (NativeTextMeasure.swift) and the Metal
// painter's glyph outlines all go through it, so layout can never size text with a different face
// than the one that is drawn.

import Foundation
#if canImport(CoreGraphics) && canImport(CoreText)
import CoreGraphics
import CoreText
import ZRenderKit

// MARK: - Font cache

/// Resolving a font parses the CSS shorthand and asks Core Text for the face, its family name (to
/// detect a substitution) and a styled copy. Charts use a handful of fonts for thousands of labels
/// that are measured and drawn again on every frame, so the results are kept, keyed by the
/// unresolved description.
///
/// Locked because text may be measured or drawn off the main thread; `CTFont` itself is thread-safe.
final class NativeFontCache {

    struct Key: Hashable {
        var font: String?
        var fontSize: Double?
        var fontFamily: String?
        var bold: Bool
        var italic: Bool
    }

    static let shared = NativeFontCache()

    /// Zooming text creates a new size per frame, so the number of keys has no natural limit.
    static let capacity = 256

    private let lock = NSLock()
    private var fonts: [Key: CTFont] = [:]
    private var observer: NSObjectProtocol?

    init() {
        // A family that was missing resolves to a substitute. When the app registers the real font
        // later (downloaded fonts), forget the substitutes.
        observer = NotificationCenter.default.addObserver(
            forName: kCTFontManagerRegisteredFontsChangedNotification as NSNotification.Name,
            object: nil, queue: nil
        ) { [weak self] _ in
            self?.removeAll()
            // zrender keeps the widths of the texts that it has measured. Setting its platform drops them.
            if Thread.isMainThread { platformApi = platformApi }
            else { DispatchQueue.main.async { platformApi = platformApi } }
        }
    }

    deinit {
        if let observer = observer { NotificationCenter.default.removeObserver(observer) }
    }

    func font(for key: Key, resolve: (Key) -> CTFont) -> CTFont {
        lock.lock()
        let cached = fonts[key]
        lock.unlock()
        if let cached = cached { return cached }
        // Not under the lock: loading a font can call back into this class through the notification.
        let font = resolve(key)
        lock.lock()
        if fonts.count >= Self.capacity { fonts.removeAll(keepingCapacity: true) }
        fonts[key] = font
        lock.unlock()
        return font
    }

    func removeAll() {
        lock.lock(); defer { lock.unlock() }
        fonts.removeAll()
    }

    var count: Int {
        lock.lock(); defer { lock.unlock() }
        return fonts.count
    }
}

public extension TextStyle {

    /// The `CTFont` for the font fields, preferring the discrete `fontSize`/`fontFamily` over the CSS
    /// `font` shorthand (which is parsed as a fallback by `parseCSSFont`). Cached.
    func makeCTFont() -> CTFont {
        let key = NativeFontCache.Key(
            font: font, fontSize: fontSize, fontFamily: fontFamily, bold: bold, italic: italic
        )
        return NativeFontCache.shared.font(for: key, resolve: resolveCTFont)
    }
}

// MARK: - Font resolution

private func resolveCTFont(_ key: NativeFontCache.Key) -> CTFont {
    var size = key.fontSize ?? 0
    var family = key.fontFamily
    var bold = key.bold
    var italic = key.italic

    if (size == 0 || family == nil), let f = key.font {
        let parsed = parseCSSFont(f)
        if size == 0 { size = parsed.size }
        if family == nil { family = parsed.family }
        bold = bold || parsed.bold
        italic = italic || parsed.italic
    }
    if size == 0 { size = DEFAULT_FONT_SIZE }
    let resolvedFamily = family ?? DEFAULT_FONT_FAMILY

    var base = makeBaseFont(resolvedFamily, size: CGFloat(size))
    // Apply bold / italic symbolic traits where the family doesn't already encode them.
    var traits: CTFontSymbolicTraits = []
    if bold { traits.insert(.traitBold) }
    if italic { traits.insert(.traitItalic) }
    if !traits.isEmpty,
       let styled = CTFontCreateCopyWithSymbolicTraits(base, CGFloat(size), nil, traits, traits) {
        base = styled
    }
    return base
}

/// Map a generic CSS family (sans-serif/serif/monospace) to a concrete font, else create by name;
/// falls back to the system font.
func makeBaseFont(_ family: String, size: CGFloat) -> CTFont {
    let lower = family.lowercased()
    // Generic families → platform system / standard faces.
    if lower.contains("sans-serif") || lower.isEmpty {
        // DELIBERATE: the CSS generic `sans-serif` (zrender's DEFAULT_FONT_FAMILY) resolves to
        // HELVETICA, not the platform UI font — that is what the reference implementation does, and
        // measured metrics confirm it: at 12px "2015/1/9" advances 46.7109pt under Helvetica, matching
        // the browser oracle exactly, versus 48.30 under the system font (San Francisco).
        //
        // This is a product-level choice, so it is recorded rather than assumed. The system font makes
        // charts look native but makes every text-driven layout — legend sizing, grid.containLabel,
        // label truncation, calculateCategoryInterval's tick thinning — land on different values than
        // the library this is a port OF. Measured over the 709-slot structural sweep against the
        // previous state: Helvetica nets +1326 badness improvement (39 slots better / 51 worse, and the
        // regressions are dominated by low-severity paint-order ripples — custom-error-scatter for
        // instance stays 184/184 elements with zero unmatched — while the wins are real label-set
        // convergence: grid-multiple 218→44, area-rainfall 122→44). The system font scored net −1928.
        // The pixel oracle agrees: area-rainfall 22.58%→21.98%, grid-multiple 5.34%→4.63%,
        // pie-simple 1.62%→1.22%, candlestick-sh-2015 unchanged.
        //
        // An embedder that wants the native look should set `textStyle.fontFamily` in the option
        // rather than changing this generic mapping.
        return CTFontCreateWithName("Helvetica" as CFString, size, nil)
    }
    if lower.contains("monospace") || lower.contains("mono") {
        return CTFontCreateWithName("Menlo" as CFString, size, nil)
    }
    if lower.contains("serif") {
        return CTFontCreateWithName("Times New Roman" as CFString, size, nil)
    }
    // Named family (strip quotes / take the first comma-separated candidate). Core Text silently
    // substitutes Helvetica when a requested face is unavailable. CSS canvas does not: a valid font
    // shorthand whose sole named family is missing falls through to the browser's default serif face.
    // Detect Core Text's substitution and use Times New Roman, matching WebKit's canvas fallback.
    let first = family.split(separator: ",").first.map(String.init) ?? family
    let name = first.trimmingCharacters(in: CharacterSet(charactersIn: " '\""))
    let requested = CTFontCreateWithName(name as CFString, size, nil)
    let resolvedFamily = (CTFontCopyFamilyName(requested) as String).lowercased()
    let requestedName = name.lowercased()
    if !resolvedFamily.contains(requestedName) && !requestedName.contains(resolvedFamily) {
        return CTFontCreateWithName("Times New Roman" as CFString, size, nil)
    }
    return requested
}

/// Parse a CSS font shorthand ("[style] [variant] [weight] <size>px [/lh] <family>") into the
/// subset Core Text needs. note: a narrow parser — it scans for the `…px` size token, bold/
/// italic keywords before it, and treats the remainder as the family (no line-height, %, em, etc.).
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

/// `FontWeight` → bold predicate (bold / bolder, or a numeric weight ≥ 600).
func fontWeightIsBold(_ w: FontWeight) -> Bool {
    switch w {
    case .bold, .bolder: return true
    case .normal, .lighter: return false
    case .number(let n): return n >= 600
    }
}

#endif

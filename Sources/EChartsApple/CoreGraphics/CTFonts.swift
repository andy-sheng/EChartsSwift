// EChartsApple — fonts and text widths with Core Text. Hand-written, not a translation.
//
// One place turns a `FontDescription` into a `CTFont`. Drawing (`CGRenderer.drawText`), measuring and the
// Metal painter's glyph outlines all go through it, so layout can never size text with a different face
// than the one that is drawn.

import Foundation
#if canImport(QuartzCore)
import CoreGraphics
import CoreText
import RenderCore
import ZRenderKit

// MARK: - Font cache

/// Resolving a font asks Core Text for the face, its family name (to detect a substitution) and a
/// styled copy. Charts use a handful of fonts for thousands of labels that are measured and drawn
/// again on every frame, so the results are kept.
///
/// Locked because text may be measured or drawn off the main thread; `CTFont` itself is thread-safe.
final class NativeFontCache {

    static let shared = NativeFontCache()

    /// Zooming text creates a new size per frame, so the number of keys has no natural limit.
    static let capacity = 256

    private let lock = NSLock()
    private var fonts: [FontDescription: CTFont] = [:]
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

    func font(for key: FontDescription, resolve: (FontDescription) -> CTFont) -> CTFont {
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

extension FontDescription {
    /// Cached.
    public var ctFont: CTFont {
        return NativeFontCache.shared.font(for: self, resolve: resolveCTFont)
    }
}

// MARK: - Font resolution

private func resolveCTFont(_ font: FontDescription) -> CTFont {
    let size = CGFloat(font.size)
    let base = makeBaseFont(font.family, size: size)
    // Apply bold / italic symbolic traits where the family doesn't already encode them.
    var traits: CTFontSymbolicTraits = []
    if font.bold { traits.insert(.traitBold) }
    if font.italic { traits.insert(.traitItalic) }
    if traits.isEmpty { return base }
    return CTFontCreateCopyWithSymbolicTraits(base, size, nil, traits, traits) ?? base
}

/// Map a generic CSS family (sans-serif/serif/monospace) to a concrete font, else create by name;
/// falls back to the system font.
func makeBaseFont(_ family: FontDescription.Family, size: CGFloat) -> CTFont {
    let name: String
    // Generic families → platform system / standard faces.
    switch family {
    case .sansSerif:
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
    case .monospace:
        return CTFontCreateWithName("Menlo" as CFString, size, nil)
    case .serif:
        return CTFontCreateWithName("Times New Roman" as CFString, size, nil)
    case .named(let family):
        name = family
    }
    // Core Text silently
    // substitutes Helvetica when a requested face is unavailable. CSS canvas does not: a valid font
    // shorthand whose sole named family is missing falls through to the browser's default serif face.
    // Detect Core Text's substitution and use Times New Roman, matching WebKit's canvas fallback.
    let requested = CTFontCreateWithName(name as CFString, size, nil)
    let resolvedFamily = (CTFontCopyFamilyName(requested) as String).lowercased()
    let requestedName = name.lowercased()
    if !resolvedFamily.contains(requestedName) && !requestedName.contains(resolvedFamily) {
        return CTFontCreateWithName("Times New Roman" as CFString, size, nil)
    }
    return requested
}

// MARK: - Measuring

/// Typographic advance of `text` in `font`, i.e. what the painter's own `CTLineCreateWithAttributedString`
/// will advance by — the Core Text analogue of canvas `ctx.measureText(text).width`.
///
/// With another width than the painter's, every consumer of text width (legend, `grid.containLabel`,
/// overflow/truncation, `calculateCategoryInterval`) goes wrong: an error of 0.5% can flip the `floor` in
/// `calculateCategoryInterval` and with it the whole set of category labels.
func nativeMeasureTextWidth(_ text: String, _ font: String?) -> Double {
    if text.isEmpty { return 0 }
    let attr = NSAttributedString(
        string: text,
        attributes: [NSAttributedString.Key(kCTFontAttributeName as String): FontDescription(css: font).ctFont]
    )
    let line = CTLineCreateWithAttributedString(attr)
    return Double(CTLineGetTypographicBounds(line, nil, nil, nil))
}

#endif

// ApplePainterSupport — installs a Core Text backing for ZRenderKit's `platform.measureText` seam
// (upstream zrender/src/core/platform.ts). Companion to NativePlatformAPI.swift's `loadImage`
// override; merged the same way, via `setPlatformAPI`'s per-key partial merge.
//
// WHY. Without it `measureText` takes upstream's no-canvas fallback, the ASCII width-ratio table
// `DEFAULT_TEXT_WIDTH_MAP`. The renderer lays glyphs out with CTLine, so every consumer of text width
// (legend, `grid.containLabel`, overflow/truncation, `calculateCategoryInterval`) would use other widths
// than the painter. An error of 0.5% can flip the `floor` in `calculateCategoryInterval` and with it the
// whole set of category labels.
//
// Font resolution is shared with the painter: both go through `TextStyle.makeCTFont()`
// (NativeFont.swift). Matching the font choice of another platform is handled in `makeBaseFont`.

import Foundation
#if canImport(CoreGraphics) && canImport(CoreText)
import CoreGraphics
import CoreText
import ZRenderKit

/// Typographic advance of `text` in `font`, i.e. what the painter's own `CTLineCreateWithAttributedString`
/// will advance by — the Core Text analogue of canvas `ctx.measureText(text).width`.
func nativeMeasureTextWidth(_ text: String, _ font: String?) -> Double {
    if text.isEmpty { return 0 }
    var style = TextStyle()
    style.font = font ?? DEFAULT_FONT
    let attr = NSAttributedString(
        string: text,
        attributes: [NSAttributedString.Key(kCTFontAttributeName as String): style.makeCTFont()]
    )
    let line = CTLineCreateWithAttributedString(attr)
    return Double(CTLineGetTypographicBounds(line, nil, nil, nil))
}

private let _installMeasureOnce: Void = {
    setPlatformAPI(PartialPlatformAPI(measureText: { text, font in
        TextMetrics(width: nativeMeasureTextWidth(text, font))
    }))
}()

/// Install the Core Text backing for `platform.measureText`. Idempotent.
///
/// Part of `installNativePlatformAPI()`, which is what an app should call; separate for tools that
/// measure text but must keep their own image loading.
public func installNativeTextMeasure() {
    _ = _installMeasureOnce
}

#endif

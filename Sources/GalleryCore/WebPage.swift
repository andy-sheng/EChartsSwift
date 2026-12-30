// WebPage.swift — an example in a page with the real echarts.js, to compare with. Hand-written.

import Foundation

extension GalleryExample {

    /// A page of its own that runs `source` as the editor of the website does: assets/gallery/page.html.
    ///
    /// - Parameters:
    ///   - isStatic: for a picture: no animation, the same random numbers each time, and a repeating example stays at its
    ///     first state. (`setTimeout` is left alone, because ECharts needs it.)
    ///   - decal: the patterns of the component `aria`.
    /// - Returns: nil if echarts.js can not be read. An error of the source is in `window.__error` of the page, and
    ///   `window.__finished` says that nothing moves any more and all data is painted.
    public func webPage(
        _ source: String, isStatic: Bool = false, theme: String? = nil, locale: String? = nil, decal: Bool = false
    ) -> String? {
        guard var page = try? String(contentsOf: GalleryFiles.gallery("page.html"), encoding: .utf8),
              let echarts = try? String(contentsOf: GalleryFiles.echarts, encoding: .utf8) else { return nil }
        // It would end the script early.
        func inline(_ script: String) -> String { script.replacingOccurrences(of: "</script", with: "<\\/script") }
        func literal(_ text: String?) -> String { text.map { "'\($0)'" } ?? "null" }
        // The source comes last, because it may have braces of its own.
        for (name, value) in [
            ("width", String(Int(width))), ("height", String(Int(height))), ("isStatic", String(isStatic)),
            ("theme", literal(theme)), ("locale", literal(locale ?? "EN")), ("decal", String(decal)),
            ("echarts", inline(echarts)), ("source", inline(source)),
        ] {
            page = page.replacingOccurrences(of: "{{\(name)}}", with: value)
        }
        return page
    }
}

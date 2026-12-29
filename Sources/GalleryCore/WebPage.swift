// WebPage.swift — an example in a page with the real echarts.js, to compare with. Hand-written.

import Foundation

/// WebKit draws no frames for a window that is not on the screen, and ECharts needs them to paint big data in parts.
private let timerFramesJS = """
    window.requestAnimationFrame = function (frame) {
      return setTimeout(function () { frame(performance.now()); }, 1);
    };
    """

extension GalleryExample {

    /// A page of its own that runs `source` as the editor of the website does: it puts `myChart` and `app` in scope and
    /// runs the code, which either only assigns `option`, or drives `myChart` itself.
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
        guard let echarts = try? String(contentsOf: GalleryFiles.echarts, encoding: .utf8) else { return nil }
        // It would end the script early.
        func inline(_ script: String) -> String { script.replacingOccurrences(of: "</script", with: "<\\/script") }
        func literal(_ text: String?) -> String { text.map { "'\($0)'" } ?? "null" }
        // (The viewport: iOS would lay the page out for 980 points and show it tiny.)
        return """
        <!DOCTYPE html><html><head><meta charset="utf-8"><meta name="viewport" content="width=\(Int(width))">
        <script>\(isStatic ? timerFramesJS : "")</script>
        <script>\(inline(echarts))</script>
        </head><body style="margin:0;background:#fff">
        <div id="main" style="width:\(Int(width))px;height:\(Int(height))px"></div>
        <script>
        window.__error = '';
        window.addEventListener('error', function (event) { window.__error = String(event.error || event.message); });
        var app = {}, option;
        var myChart = echarts.init(
          document.getElementById('main'), \(literal(theme)), { renderer: 'canvas', locale: \(literal(locale ?? "EN")) });
        var __applied = false, __snapshot = \(isStatic);
        window.__finished = false;
        myChart.on('finished', function () { window.__finished = true; });
        (function (setOption) {
          myChart.setOption = function (option, a, b) {
            __applied = true;
            window.__finished = false;
            if (option && typeof option === 'object') {
              if (__snapshot) { option.animation = false; }
              if (\(decal)) { option.aria = { enabled: true, decal: { show: true } }; }
            }
            return setOption.call(myChart, option, a, b);
          };
        })(myChart.setOption);
        if (__snapshot) {
          window.setInterval = function () { return 0; };
          Math.random = \(seededRandomJS);
        }
        </script>
        <script>
        \(inline(source))
        </script>
        <script>if (!__applied && option) { myChart.setOption(option); }</script>
        </body></html>
        """
    }
}

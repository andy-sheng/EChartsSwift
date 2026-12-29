# Differences from ECharts

The Rust core does what the pinned ECharts does, see `rust/PORTING.md`. This is what it does differently on purpose, because an
app is not a web page, or because upstream throws or paints nonsense. Everything else that differs is a bug, or a `TODO` in the
source. A path without a folder is in `rust/crates/echarts/src`.

## The tooltip

`renderMode: 'auto'` is `'html'`, as in a browser (`component/tooltip/TooltipHTMLContent.rs`, `zrender/src/core/env.rs`). There is
no DOM, so the core places the HTML itself and paints it in the chart (`component/tooltip/htmlLayout.rs`). It knows the HTML and
the CSS that tooltips use: texts, blocks, floats, inline blocks, lists, tables, rows of `display: flex`, links and images.
`tests/tooltipHTML.rs` compares it with Chrome.

- The tooltip ends at the edge of the chart, where a page shows it above its surroundings. `confine` is still false by default.
- A content without any tag is a plain text and keeps its line breaks and spaces. A browser makes one line of it.
- Only the names of HTML elements are tags. `<unknown>` and `<5` are shown; a browser would swallow them.
- `{name|text}` has the style `tooltip.textStyle.rich.name` if there is one. Upstream has this only for `richText`.
- A number that a formatter returns is shown. Upstream shows no tooltip then.
- `className`, `appendTo` and the elements that a formatter returns or a `position` function gets do not exist.
- The place changes with every move of the pointer, and not at most every 50 ms.
- An image of the chart has no tooltip, as in a browser, although it is painted in the chart (`core/echarts.rs`).
- An explicit `renderMode: 'richText'` is exactly upstream's.

## Maps

- The fill of an SVG map can be a `<pattern>` (`zrender/src/tool/parseSVG.rs`), which upstream leaves out. A skew in its
  `patternTransform`, `preserveAspectRatio` and `overflow` are not supported. `zrender/tests/svg.rs` tests it.

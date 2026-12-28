// swift-tools-version:5.9
import PackageDescription

// iOS-Chart: a faithful, line-by-line port of Apache ECharts + ZRender (TypeScript)
// to Swift. The package is split so the *translated* zrender logic (ZRenderKit) is
// kept structurally identical to upstream for future re-syncing, while the actual
// pixel pushing lives in a separate, hand-written native renderer (NativePainter).
let package = Package(
    name: "iOS-Chart",
    platforms: [
        .iOS(.v15),
        .macOS(.v12)
    ],
    products: [
        .library(name: "ZRenderKit", targets: ["ZRenderKit"]),
        .library(name: "NativePainter", targets: ["NativePainter"]),
        .library(name: "EChartsKit", targets: ["EChartsKit"]),
        .library(name: "ApplePainterSupport", targets: ["ApplePainterSupport"]),
        .library(name: "NativeRenderer", targets: ["NativeRenderer"]),
        .library(name: "EChartsDemoCore", targets: ["EChartsDemoCore"])
    ],
    dependencies: [],
    targets: [
        // Faithful translation of zrender/src/** — keep in sync with upstream.
        .target(
            name: "ZRenderKit",
            path: "Sources/ZRenderKit"
        ),
        // Fresh native renderer (Core Graphics / Core Animation). NOT a translation.
        // Plugs into the renderer-seam protocols exported by ZRenderKit.
        .target(
            name: "NativePainter",
            dependencies: ["ZRenderKit", "ApplePainterSupport"],
            path: "Sources/NativePainter"
        ),
        // Translation of echarts/src/** — placeholder for now.
        .target(
            name: "EChartsKit",
            dependencies: ["ZRenderKit"],
            path: "Sources/EChartsKit"
        ),
        .target(name: "ApplePainterSupport", dependencies: ["ZRenderKit"]),
        .target(name: "NativeRenderer", dependencies: ["NativePainter", "EChartsKit"]),
        .executableTarget(
            name: "ChartPerformanceProbe",
            dependencies: ["NativePainter", "EChartsKit", "EChartsDemoCore"],
            path: "Tools/ChartPerformanceProbe"
        ),
        // Draws the pictures for the first page of the gallery app, and compares the example sources with the
        // ported options.
        .executableTarget(
            name: "GalleryThumbnails",
            dependencies: ["NativePainter", "NativeRenderer", "EChartsKit", "EChartsDemoCore"],
            path: "Tools/GalleryThumbnails"
        ),
        .testTarget(
            name: "ZRenderKitTests",
            dependencies: ["ZRenderKit", "NativePainter"],
            path: "Tests/ZRenderKitTests"
        ),
        // The hand-written painter, its text metrics, the input bridge and the chart host.
        .testTarget(
            name: "NativePainterTests",
            dependencies: ["ZRenderKit", "ApplePainterSupport", "NativePainter", "EChartsKit", "NativeRenderer"],
            path: "Tests/NativePainterTests"
        ),
        // Behavioral oracle: ported ECharts unit tests (scale/number) run against
        // the translated EChartsKit modules. The first oracle for the Phase-5a scale math.
        .testTarget(
            name: "EChartsKitTests",
            dependencies: ["EChartsKit", "ZRenderKit", "NativePainter", "NativeRenderer", "EChartsDemoCore"],
            path: "Tests/EChartsKitTests"
        ),
        // Shared ECharts demo definitions (EChartsDemo value type + Demos/<name>.swift registry +
        // the echarts.js web-pane page builder) — consumed by BOTH the macOS and iOS galleries,
        // which SwiftPM forbids from sharing a source directory. Platform-independent (Foundation).
        .target(
            name: "EChartsDemoCore",
            dependencies: ["ZRenderKit", "EChartsKit"],
            path: "Sources/EChartsDemoCore"
        ),
        // iOS ECharts demo gallery — a UIKit app: all examples on one page, and for each its source, which can be
        // edited, next to the chart. Same demo registry via EChartsDemoCore. Built for the iOS SIMULATOR and staged
        // as a .app by scripts/build-echarts-gallery-ios.sh.
        // Compiles to a stub `exit(1)` main on non-UIKit platforms so `swift build` stays green.
        .executableTarget(
            name: "EChartsDemoGalleryiOS",
            dependencies: ["ZRenderKit", "NativePainter", "NativeRenderer", "EChartsKit", "EChartsDemoCore"],
            path: "Sources/EChartsDemoGalleryiOS"
        ),
        // The same gallery for macOS, written with AppKit, staged as a .app by scripts/build-echarts-gallery.sh.
        // Compiles to a stub `exit(1)` main elsewhere.
        .executableTarget(
            name: "EChartsDemoGalleryMac",
            dependencies: ["ZRenderKit", "NativePainter", "NativeRenderer", "EChartsKit", "EChartsDemoCore"],
            path: "Sources/EChartsDemoGalleryMac"
        )
    ]
)

// swift-tools-version:5.9
import PackageDescription

// Apache ECharts + ZRender in Swift for iOS and macOS. See docs/ARCHITECTURE.md, also for the Rust core that replaces it.
//
//   ZRenderKit, EChartsKit   the translated library. Foundation only, structurally identical to upstream.
//   RenderCore               the hand-written half of a painter that is the same everywhere.
//   EChartsApple             Core Graphics / Core Animation, UIKit and AppKit.
//   ECharts                  the Rust core behind the same kind of view.
let apple: TargetDependencyCondition? = .when(platforms: [.iOS, .macOS])

/// On this machine, the target `ECharts` loads the library that `scripts/build-rust-core.sh` builds, when a test starts.
/// It is linked weakly against a list of its functions, so `swift build` and `swift test` work without Rust, and
/// `EChartsTests` then says that it is skipped. (Do not ask for the library here: SwiftPM keeps the answer of a manifest
/// in its cache, and would not notice when the library appears.)
let rustCore: [LinkerSetting] = [
    .unsafeFlags(
        ["-Xlinker", "-weak_library", "-Xlinker", Context.packageDirectory + "/Sources/CECharts/libecharts_ffi.tbd"]
            + ["release", "debug"].flatMap {
                ["-Xlinker", "-rpath", "-Xlinker", Context.packageDirectory + "/rust/target/\($0)"]
            },
        .when(platforms: [.macOS])
    )
]

let package = Package(
    name: "EChartsSwift",
    platforms: [
        .iOS(.v15),
        .macOS(.v12)
    ],
    products: [
        .library(name: "ZRenderKit", targets: ["ZRenderKit"]),
        .library(name: "EChartsKit", targets: ["EChartsKit"]),
        .library(name: "RenderCore", targets: ["RenderCore"]),
        .library(name: "EChartsApple", targets: ["EChartsApple"]),
        .library(name: "EChartsDemoCore", targets: ["EChartsDemoCore"]),
        .library(name: "ECharts", targets: ["ECharts"])
    ],
    dependencies: [],
    targets: [
        // Faithful translation of zrender/src/** — keep in sync with upstream.
        .target(name: "ZRenderKit"),
        // Faithful translation of echarts/src/** — keep in sync with upstream.
        .target(name: "EChartsKit", dependencies: ["ZRenderKit"]),
        // Walks a display list and calls a `SceneCanvas`; records draw lists; sequences input and frames.
        .target(name: "RenderCore", dependencies: ["ZRenderKit"]),
        // The painter and the host views of iOS and macOS. Compiles to nothing elsewhere.
        .target(name: "EChartsApple", dependencies: ["ZRenderKit", "EChartsKit", "RenderCore"]),

        // Shared ECharts demo definitions (EChartsDemo value type + Demos/<name>.swift registry +
        // the echarts.js web-pane page builder), used by the gallery apps of all platforms.
        .target(name: "EChartsDemoCore", dependencies: ["ZRenderKit", "EChartsKit"]),
        // iOS ECharts demo gallery — a UIKit app: all examples on one page, and for each its source, which can be
        // edited, next to the chart. Same demo registry via EChartsDemoCore. Built for the iOS SIMULATOR and staged
        // as a .app by scripts/build-echarts-gallery-ios.sh.
        // Compiles to a stub `exit(1)` main on non-UIKit platforms so `swift build` stays green.
        .executableTarget(
            name: "EChartsDemoGalleryiOS",
            dependencies: ["ZRenderKit", "EChartsApple", "EChartsKit", "EChartsDemoCore"]
        ),
        // The same gallery for macOS, written with AppKit, staged as a .app by scripts/build-echarts-gallery.sh.
        // Compiles to a stub `exit(1)` main elsewhere.
        .executableTarget(
            name: "EChartsDemoGalleryMac",
            dependencies: ["ZRenderKit", "EChartsApple", "EChartsKit", "EChartsDemoCore"]
        ),

        // The C interface of rust/crates/ffi. The module map names the header there.
        .systemLibrary(name: "CECharts"),
        // The Rust core behind the same kind of view. Compiles to nothing elsewhere.
        .target(
            name: "ECharts",
            dependencies: ["CECharts", "RenderCore", "ZRenderKit", .target(name: "EChartsApple", condition: apple)],
            linkerSettings: rustCore
        ),

        .executableTarget(
            name: "ChartPerformanceProbe",
            dependencies: ["EChartsApple", "EChartsKit", "EChartsDemoCore"],
            path: "Tools/ChartPerformanceProbe"
        ),
        // Draws the pictures for the first page of the gallery app, and compares the example sources with the
        // ported options.
        .executableTarget(
            name: "GalleryThumbnails",
            dependencies: ["EChartsApple", "EChartsKit", "EChartsDemoCore"],
            path: "Tools/GalleryThumbnails"
        ),
        // Writes the sources of the examples and their maps, from which Oracle/dump-charts.js records what they draw.
        .executableTarget(name: "ExampleSources", dependencies: ["EChartsDemoCore"], path: "Tools/ExampleSources"),

        .testTarget(
            name: "ZRenderKitTests",
            dependencies: ["ZRenderKit", .target(name: "EChartsApple", condition: apple)]
        ),
        // The platform-neutral half of a painter: input, frames, scene walking, draw lists.
        .testTarget(
            name: "RenderCoreTests",
            dependencies: ["ZRenderKit", "RenderCore"]
        ),
        // The Apple painter, its text metrics and the chart host.
        .testTarget(
            name: "EChartsAppleTests",
            dependencies: ["ZRenderKit", "RenderCore", "EChartsKit", .target(name: "EChartsApple", condition: apple)]
        ),
        // Behavioral oracle: ported ECharts unit tests (scale/number) run against
        // the translated EChartsKit modules. The first oracle for the Phase-5a scale math.
        .testTarget(
            name: "EChartsKitTests",
            dependencies: [
                "EChartsKit", "ZRenderKit", "EChartsDemoCore", .target(name: "EChartsApple", condition: apple)
            ]
        ),
        // The Rust core through its Swift API. Skipped until `scripts/build-rust-core.sh` has built it.
        .testTarget(
            name: "EChartsTests",
            dependencies: ["ECharts", "EChartsKit", "EChartsDemoCore", "RenderCore",
                           .target(name: "EChartsApple", condition: apple)]
        )
    ]
)

// swift-tools-version:5.9
import Foundation
import PackageDescription

// Apache ECharts + ZRender in Swift for iOS and macOS. See docs/ARCHITECTURE.md, also for the Rust core that replaces it.
//
//   ZRenderKit, EChartsKit   the translated library. Foundation only, structurally identical to upstream.
//   RenderCore               the hand-written half of a painter that is the same everywhere.
//   EChartsApple             Core Graphics / Core Animation, UIKit and AppKit.
//   ECharts                  the Rust core behind the same kind of view. Present only when the core is built,
//                            so that `swift build` and `swift test` work without Rust.
let apple: TargetDependencyCondition? = .when(platforms: [.iOS, .macOS])

/// Where `scripts/build-rust-core.sh` put the static library of the Rust core, if it did.
let rustCore: String? = {
    for profile in ["release", "debug"] {
        let path = Context.packageDirectory + "/rust/target/\(profile)"
        if FileManager.default.fileExists(atPath: path + "/libecharts_ffi.a") { return path }
    }
    return nil
}()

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
        .library(name: "EChartsDemoCore", targets: ["EChartsDemoCore"])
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
        )
    ]
)

// The Rust core and its view. `scripts/build-rust-core.sh` builds the static library; without it these
// targets do not exist and the package is the pure Swift one above.
if let rustCore {
    package.products.append(.library(name: "ECharts", targets: ["ECharts"]))
    package.targets.append(contentsOf: [
        // The C interface of rust/crates/ffi. The module map names the header there and links libecharts_ffi.
        .systemLibrary(name: "CECharts", path: "Sources/CECharts"),
        .target(
            name: "ECharts",
            dependencies: ["CECharts", "RenderCore", "ZRenderKit", .target(name: "EChartsApple", condition: apple)],
            linkerSettings: [.unsafeFlags(["-L\(rustCore)"])]
        ),
        .testTarget(
            name: "EChartsTests",
            dependencies: ["ECharts", "EChartsKit", "EChartsDemoCore", "RenderCore",
                           .target(name: "EChartsApple", condition: apple)],
            linkerSettings: [.unsafeFlags(["-L\(rustCore)"])]
        )
    ])
}

// swift-tools-version:5.9
import PackageDescription

// Apache ECharts for iOS and macOS: the Swift API of the core in rust/. See docs/ARCHITECTURE.md.

/// On this machine, what uses the target `ECharts` loads the library that `scripts/build-rust-core.sh` builds, when it
/// starts. It is linked weakly against a list of its functions, so `swift build` and `swift test` work without Rust, and
/// `EChartsTests` then says that it is skipped. (Do not ask for the library here: SwiftPM keeps the answer of a manifest
/// in its cache, and would not notice when the library appears.)
///
/// These flags are for the tests and the executables, never for `ECharts` itself: SwiftPM does not let an app depend on a
/// version of a package when the product has unsafe flags. An app links `ECharts.xcframework`, see README.md.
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
        .library(name: "ECharts", targets: ["ECharts"])
    ],
    targets: [
        // The C interface of rust/crates/ffi. The module map names the header there.
        .systemLibrary(name: "CECharts"),
        // The API, the views and the painter. Compiles to nothing on other platforms.
        .target(name: "ECharts", dependencies: ["CECharts"]),

        // What the gallery apps and tools share: the examples of assets/examples and the engine that runs their
        // JavaScript against a chart of the core.
        .target(name: "GalleryCore", dependencies: ["ECharts"]),
        // iOS ECharts demo gallery — a UIKit app: all examples on one page, and for each its source, which can be
        // edited, next to the chart. Built for the iOS SIMULATOR and staged as a .app by
        // scripts/build-echarts-gallery-ios.sh.
        // Compiles to a stub `exit(1)` main on non-UIKit platforms so `swift build` stays green.
        .executableTarget(
            name: "EChartsDemoGalleryiOS", dependencies: ["ECharts", "GalleryCore"], linkerSettings: rustCore
        ),
        // The same gallery for macOS, written with AppKit, staged as a .app by scripts/build-echarts-gallery.sh.
        // Compiles to a stub `exit(1)` main elsewhere.
        .executableTarget(
            name: "EChartsDemoGalleryMac", dependencies: ["ECharts", "GalleryCore"], linkerSettings: rustCore
        ),
        // The examples without a window: draws the pictures for the first page of the gallery apps, compares with
        // echarts.js, measures, and tries random edits.
        .executableTarget(
            name: "GalleryTool", dependencies: ["ECharts", "GalleryCore"], path: "Tools/GalleryTool", linkerSettings: rustCore
        ),

        // Skipped until `scripts/build-rust-core.sh` has built the core.
        .testTarget(name: "EChartsTests", dependencies: ["ECharts", "GalleryCore"], linkerSettings: rustCore)
    ]
)

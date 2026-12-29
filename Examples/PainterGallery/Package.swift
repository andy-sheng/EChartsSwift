// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "PainterGallery",
    platforms: [.macOS(.v12)],
    dependencies: [
        .package(name: "EChartsSwift", path: "../.."),
        .package(path: "../../RasterizerPainter")
    ],
    targets: [
        .executableTarget(name: "DemoGallery", dependencies: [
            .product(name: "ZRenderKit", package: "EChartsSwift"),
            .product(name: "EChartsApple", package: "EChartsSwift"),
            .product(name: "RasterizerPainter", package: "RasterizerPainter")
        ]),
        .executableTarget(name: "EChartsDemoGallery", dependencies: [
            .product(name: "ZRenderKit", package: "EChartsSwift"),
            .product(name: "EChartsApple", package: "EChartsSwift"),
            .product(name: "EChartsKit", package: "EChartsSwift"),
            .product(name: "EChartsDemoCore", package: "EChartsSwift"),
            .product(name: "RasterizerPainter", package: "RasterizerPainter"),
            .product(name: "RasterizerRenderer", package: "RasterizerPainter")
        ])
    ]
)

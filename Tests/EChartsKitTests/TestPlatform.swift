// What the tests need from the platform to draw the tiles of decals and patterns.
import ZRenderKit
#if canImport(QuartzCore)
import EChartsApple
#endif

/// Connects ZRenderKit to the platform the tests run on. Without it, a chart has no decals.
func installTestPlatform() {
    #if canImport(QuartzCore)
    installNativePlatformAPI()
    #else
    installStubRasterizer()
    #endif
}

/// Tiles without content, for tests that only look at which elements exist. Text keeps the widths of the
/// platform that is installed.
func installStubRasterizer() {
    setPlatformAPI(PartialPlatformAPI(rasterize: { _, _, _, _ in
        RasterImage(pixelWidth: 1, pixelHeight: 1, pixels: [0, 0, 0, 255])
    }))
}

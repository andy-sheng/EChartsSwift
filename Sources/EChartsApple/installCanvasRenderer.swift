// Ported from echarts/src/renderer/installCanvasRenderer.ts — keep in sync with upstream

#if canImport(QuartzCore)
import EChartsKit

public enum CanvasRenderer: EChartsExtension {
    public static func install(_ registers: EChartsExtensionInstallRegisters) {
        installNativePlatformAPI()
        registers.registerPainter("canvas") { CALayerPainter($0, $1, $2, $3) }
    }
}
#endif

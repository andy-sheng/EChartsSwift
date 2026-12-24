// NativePainter — the native host of a zrender scene. Hand-written, not a translation.
//
// `ZRenderView` is the analog of `zrender.init(dom)` with a canvas painter: a `NativeChartHost` that
// creates the `ZRender` it shows, resizes it on layout and disposes it with the view. For a chart use
// `NativeChartHost` with `echarts.init`.

import Foundation

#if canImport(UIKit) || canImport(AppKit)
import QuartzCore
import ZRenderKit
import ApplePainterSupport

#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

/// A view (`UIView` / `NSView`) that shows a zrender scene and makes it interactive. Add elements via
/// `view.zr.add(...)`.
///
/// The scene is disposed when the view is released. Call `zr.dispose()` when something that outlives the
/// view, such as a timer, may still hold it.
public final class ZRenderView: NativeChartHost {

    /// The painter whose `rootLayer` this view hosts. `CALayerPainter` by default; an
    /// alternative backend (e.g. the Metal `RasterizerPainter`) can be injected at init.
    public let painter: LayerHostedPainter

    /// The ZRender host facade (owns the `Handler` wired to `proxy`).
    public let zr: ZRender

    /// What the painter was last resized to.
    private var laidOutSize: CGSize?

    /// - Parameter dpr: device pixels per point, `nil` to follow the screen the view is on.
    public init(frame: CGRect, dpr: Double? = nil, backgroundColor bg: CGColor? = nil,
                painter injected: LayerHostedPainter? = nil) {
        // A painter cannot start without a surface. A view that has no size yet gets one with its layout.
        let size = frame.width > 0 && frame.height > 0 ? frame.size : CGSize(width: 1, height: 1)
        let painter = injected ?? CALayerPainter(size: size, dpr: dpr, backgroundColor: bg)
        let proxy = NativeHandlerProxy()
        var opts = ZRenderInitOpt()
        #if canImport(UIKit)
        opts.useCoarsePointer = true
        #else
        opts.useCoarsePointer = false
        #endif

        self.painter = painter
        self.zr = ZRenderKit.`init`(nil, opts, painter: painter, proxy: proxy)

        super.init(frame: frame, proxy: proxy)

        mount(zr, painter)
        // An injected painter that has another scale than the screen keeps it, see `mount`.
        if injected == nil { followsScreenScale = dpr == nil }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) is not supported")
    }

    deinit {
        zr.dispose()
    }

    // MARK: Layout

    #if canImport(UIKit)
    public override func layoutSubviews() {
        super.layoutSubviews()
        resizeToBounds()
    }
    #else
    public override func layout() {
        super.layout()
        resizeToBounds()
    }
    #endif

    private func resizeToBounds() {
        let size = bounds.size
        if size.width <= 0 || size.height <= 0 || size == laidOutSize { return }
        laidOutSize = size
        painter.rootLayer.frame = CGRect(origin: .zero, size: size)
        var opt = ZRenderResizeOpt()
        opt.width = Double(size.width)
        opt.height = Double(size.height)
        zr.resize(opt)
        zr.refresh()
        // Now, not with the next frame, so that the new size of the layer and its new content appear together.
        zr.flush()
    }
}

#endif // canImport(UIKit) || canImport(AppKit)

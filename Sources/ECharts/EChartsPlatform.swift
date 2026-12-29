// ECharts — what the Rust core needs from Apple platforms. Hand-written, not a translation.
//
// The Rust core calls back through per-thread C function pointers (`ech_platform`): the time, text
// widths, image sizes, logging, links, timers and the functions of options. Everything here runs on the main
// thread, where the charts live.

import Foundation

#if canImport(QuartzCore)
import CECharts
import CoreText
import EChartsApple
import QuartzCore
import ZRenderKit

#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

public enum EChartsPlatform {

    /// Where the messages of the core go. The Xcode console by default.
    public static var log: (String) -> Void = { print("[ECharts] \($0)") }

    /// The width of one line of text as a chart measures it. `font` is a CSS font like `"bold 14px sans-serif"`.
    public static func measureText(_ text: String, font: String) -> Double {
        install()
        return measureWidth(text, font)
    }

    /// Installs the platform of the main thread. Idempotent; every chart creation calls it.
    public static func install() {
        _ = installed
    }

    private static let installed: Void = {
        installNativeTextMeasure()
        setPlatform()
        // A font that was missing was replaced by another one, and the core keeps the widths that it has measured.
        NotificationCenter.default.addObserver(
            forName: kCTFontManagerRegisteredFontsChangedNotification as NSNotification.Name, object: nil, queue: .main
        ) { _ in setPlatform() }
    }()

    private static func setPlatform() {
        var platform = ech_platform(
            ctx: nil,
            get_time: { _ in EChartsPlatform.getTime() },
            measure_text: { _, text, length, font in
                guard let text, length > 0 else { return 0 }
                let string = String(utf16CodeUnits: text, count: length)
                return EChartsPlatform.measureWidth(string, font.map { String(cString: $0) })
            },
            image_size: { _, src, size in
                guard let src, let size, let image = EChartsImages.image(String(cString: src)) else { return false }
                size[0] = Double(image.width)
                size[1] = Double(image.height)
                return true
            },
            log_message: { _, message in
                EChartsPlatform.log(message.map { String(cString: $0) } ?? "")
            },
            open_link: { _, link, target in
                guard let link, let url = URL(string: String(cString: link)) else { return }
                _ = target
                #if canImport(UIKit)
                UIApplication.shared.open(url)
                #elseif canImport(AppKit)
                NSWorkspace.shared.open(url)
                #endif
            },
            schedule_timer: { _, id, delay in EChartsPlatform.schedule(id: id, delay: delay) },
            cancel_timer: { _, id in EChartsPlatform.cancel(id: id) },
            call: { _, id, arguments, result in
                guard let function = CallbackRegistry.function(id),
                      let returned = function(ValueReader.read(arguments) as? [Any] ?? []) else { return }
                ValueWriter.with(returned) { ech_return_value(result, $0) }
            },
            release: { _, id in CallbackRegistry.remove(id) }
        )
        ech_set_platform(&platform)
    }

    /// A test replaces it.
    static var measureWidth: (String, String?) -> Double = { platformApi.measureText($0, $1).width }

    /// The present time in milliseconds. A test replaces it.
    static var getTime: () -> Double = { CACurrentMediaTime() * 1000 }

    // MARK: Timers

    private static var pending: [Double: DispatchWorkItem] = [:]

    /// What a due timer does. `ech_timer_fired`; a test replaces it.
    static var onTimer: (Double) -> Void = { ech_timer_fired($0) }

    static func schedule(id: Double, delay: Double) {
        let work = DispatchWorkItem {
            pending[id] = nil
            onTimer(id)
        }
        pending[id] = work
        DispatchQueue.main.asyncAfter(deadline: .now() + delay / 1000, execute: work)
    }

    static func cancel(id: Double) {
        pending.removeValue(forKey: id)?.cancel()
    }
}

#endif

// ECharts — what the Rust core needs from Apple platforms. Hand-written, not a translation.
//
// The Rust core calls back through per-thread C function pointers (`ech_platform`): the time, text
// widths, image sizes, logging, links, timers and option callbacks. Everything here runs on the main
// thread, where the charts live.

import Foundation

#if canImport(QuartzCore)
import CECharts
import EChartsApple
import QuartzCore
import ZRenderKit

#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

/// A function inside an option, like a `formatter`. The core calls it with the upstream arguments as
/// JSON values (dictionaries, arrays, strings, numbers); what it returns goes back the same way.
public typealias EChartsFunction = ([Any]) -> Any?

public enum EChartsPlatform {

    /// Where the messages of the core go. The Xcode console by default.
    public static var log: (String) -> Void = { print("[ECharts] \($0)") }

    /// Installs the platform of the main thread. Idempotent; every chart creation calls it.
    public static func install() {
        _ = installed
    }

    private static let installed: Void = {
        installNativeTextMeasure()
        var platform = ech_platform(
            ctx: nil,
            get_time: { _ in CACurrentMediaTime() * 1000 },
            measure_text: { _, text, length, font in
                guard let text, length > 0 else { return 0 }
                let string = String(utf16CodeUnits: text, count: length)
                return platformApi.measureText(string, font.map { String(cString: $0) }).width
            },
            image_size: { _, src, size in
                guard let src, let size, let image = loadCGImage(String(cString: src)) else { return false }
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
                guard let json = CallbackRegistry.invoke(id, argumentsJSON: arguments.map { String(cString: $0) }),
                      let result else { return }
                json.withCString { ech_return_string(result, $0) }
            }
        )
        ech_set_platform(&platform)
    }()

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

/// The functions inside options, under the ids that went over the border as `{"$callback": id}`.
enum CallbackRegistry {

    private static var functions: [Double: EChartsFunction] = [:]
    private static var nextId: Double = 1

    /// Keeps the function and returns the id to send instead of it.
    static func register(_ function: @escaping EChartsFunction) -> Double {
        let id = nextId
        nextId += 1
        functions[id] = function
        return id
    }

    /// A chart that is disposed lets go of the functions of its options.
    static func remove(_ ids: [Double]) {
        for id in ids {
            functions[id] = nil
        }
    }

    /// The core calls function `id` with a JSON array of arguments; the result goes back as JSON.
    static func invoke(_ id: Double, argumentsJSON: String?) -> String? {
        guard let function = functions[id] else { return nil }
        let arguments = argumentsJSON.flatMap(OptionJSON.decode) as? [Any] ?? []
        guard let result = function(arguments) else { return nil }
        return OptionJSON.encodeFragment(result)
    }
}

#endif

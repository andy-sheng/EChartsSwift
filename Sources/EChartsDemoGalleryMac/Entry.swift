// Entry.swift — EChartsDemoGalleryMac entry point: the AppKit twin of EChartsDemoGalleryiOS.
//
// A small copy of the examples page of the ECharts website: all charts on one page (GalleryViewController), and for
// each its source, which can be edited, next to the chart (ExampleViewController). The logic is that of the iOS app
// and is in EChartsDemoCore; only the views are written for each system.
//
// Built by scripts/build-echarts-gallery.sh. EChartsDemoGallery in Examples/PainterGallery is the command-line tool
// that renders and compares the same demos.

#if canImport(AppKit) && !canImport(UIKit)

import AppKit
import EChartsDemoCore
import EChartsKit
import NativeRenderer

@main
enum EChartsDemoGalleryMac {
    @MainActor
    static func main() {
        let app = NSApplication.shared
        let delegate = AppDelegate()
        app.delegate = delegate
        app.setActivationPolicy(.regular)
        withExtendedLifetime(delegate) { app.run() }
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    private var main: MainWindowController?

    func applicationDidFinishLaunching(_ notification: Notification) {
        echarts.use([CanvasRenderer.self])
        let main = MainWindowController()
        self.main = main
        NSApp.mainMenu = makeMainMenu(main)
        // Opens one example, as in the iOS app.
        if let demo = ProcessInfo.processInfo.environment["ECHARTS_DEMO"].flatMap(EChartsDemoRegistry.byName) {
            main.open(demo)
        }
        main.showWindow(nil)
        // The Finder does this for an app, but nobody does it for `swift run`.
        if Bundle.main.bundleIdentifier == nil { NSApp.activate(ignoringOtherApps: true) }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
    func applicationSupportsSecureRestorableState(_ app: NSApplication) -> Bool { true }
}

#else

import Foundation

@main
struct EChartsDemoGalleryMac {
    static func main() {
        FileHandle.standardError.write(Data("EChartsDemoGalleryMac is the macOS app, see EChartsDemoGalleryiOS.\n".utf8))
        exit(1)
    }
}

#endif

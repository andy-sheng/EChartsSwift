// Entry.swift — EChartsDemoGalleryiOS entry point.
//
// The examples of assets/examples (GalleryCore) as a small copy of the examples page of the ECharts website: all charts on one
// page (GalleryViewController), and for each its source, which can be edited, next to the chart
// (ExampleViewController). The source is JavaScript. `ExampleScript` runs it in JavaScriptCore and hands the option
// to the Rust core; the same source can be run with echarts.js in a WKWebView to compare.
//
// No command line: Tools/GalleryTool draws and compares the examples on macOS.
// Built for the iOS SIMULATOR by scripts/build-echarts-gallery-ios.sh. The app carries what it reads from the
// repository (echarts.js, the assets of the examples, the thumbnails), see `GalleryFiles`.

#if canImport(UIKit)

import UIKit
import GalleryCore

// ---------------------------------------------------------------------------
// FitBox — scale-to-fit container for a fixed-logical-size content view.
//
// The native chart keeps the size of the example, like the web pane it is compared with, so the
// host view keeps bounds = example.width × example.height and is transform-scaled to fit — the exact
// visual analog of the web pane's `<meta viewport width=…>` scaling. UIKit routes touches
// through the transform, so interaction coordinates stay logical for free. A web view scales its page itself, so it
// only gets the frame.
// ---------------------------------------------------------------------------
final class FitBox: UIView {
    private let logicalSize: CGSize
    private let content: UIView
    private let scales: Bool

    init(content: UIView, logicalSize: CGSize, scales: Bool = true) {
        self.content = content
        self.scales = scales
        self.logicalSize = logicalSize
        super.init(frame: .zero)
        addSubview(content)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard bounds.width > 0, bounds.height > 0,
              logicalSize.width > 0, logicalSize.height > 0 else { return }
        let scale = min(bounds.width / logicalSize.width, bounds.height / logicalSize.height)
        guard scales else {
            let size = CGSize(width: logicalSize.width * scale, height: logicalSize.height * scale)
            content.frame = CGRect(
                x: (bounds.width - size.width) / 2, y: (bounds.height - size.height) / 2,
                width: size.width, height: size.height)
            return
        }
        // Set bounds+center (not frame) — frame is undefined under a non-identity transform.
        content.bounds = CGRect(origin: .zero, size: logicalSize)
        content.center = CGPoint(x: bounds.midX, y: bounds.midY)
        content.transform = CGAffineTransform(scaleX: scale, y: scale)
    }
}

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    func application(_ application: UIApplication,
                     didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
        return true
    }

    func application(_ application: UIApplication,
                     configurationForConnecting connectingSceneSession: UISceneSession,
                     options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        let configuration = UISceneConfiguration(
            name: "Default Configuration",
            sessionRole: connectingSceneSession.role)
        configuration.delegateClass = SceneDelegate.self
        return configuration
    }
}

final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(_ scene: UIScene,
               willConnectTo session: UISceneSession,
               options connectionOptions: UIScene.ConnectionOptions) {
        guard let windowScene = scene as? UIWindowScene else { return }
        let window = UIWindow(windowScene: windowScene)
        window.backgroundColor = GalleryStyle.background
        // A launch-only test hook lets device smoke tests open an exact example without relying on
        // off-screen scrolling through the experimental physical-device UI channel.
        let gallery = GalleryViewController()
        window.rootViewController = UINavigationController(rootViewController: gallery)
        if let example = ProcessInfo.processInfo.environment["ECHARTS_DEMO"].flatMap(GalleryExample.named) {
            gallery.show(example, animated: false)
        }
        window.makeKeyAndVisible()
        self.window = window
    }
}

#else

import Foundation
@main
struct EChartsDemoGalleryiOSMain {
    static func main() {
        FileHandle.standardError.write(Data(
            "EChartsDemoGalleryiOS requires iOS (UIKit) — build it with scripts/build-echarts-gallery-ios.sh.\n".utf8))
        exit(1)
    }
}

#endif

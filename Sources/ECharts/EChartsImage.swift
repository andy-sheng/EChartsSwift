// ECharts — images of a chart, and what the toolbox wants from the app. Hand-written, not a translation.

import Foundation

#if canImport(QuartzCore)
import CECharts
import CoreGraphics
import EChartsApple
import ImageIO
import RenderCore

/// What an image of a chart shows, like the options of `getDataURL` of ECharts
public struct EChartsImageOptions {

    /// The type of an image file
    public enum FileType: String {
        case png, jpeg
    }

    /// Only for a data URL
    public var type = FileType.png
    /// How many pixels a point of the chart has. The one of the chart by default.
    public var pixelRatio: Double?
    /// The one of the option by default. A color, or the dictionary of a gradient or a pattern.
    public var backgroundColor: Any?
    /// Between the charts of a group, for an image of connected charts
    public var connectedBackgroundColor: Any?
    /// The main types of the components that are not in the image, like `["toolbox"]`. As in ECharts, an image of
    /// connected charts has them all.
    public var excludeComponents: [String]

    public init(
        type: FileType = .png, pixelRatio: Double? = nil, backgroundColor: Any? = nil,
        connectedBackgroundColor: Any? = nil, excludeComponents: [String] = []
    ) {
        self.type = type
        self.pixelRatio = pixelRatio
        self.backgroundColor = backgroundColor
        self.connectedBackgroundColor = connectedBackgroundColor
        self.excludeComponents = excludeComponents
    }
}

/// An image that the user wants as a file, from `saveAsImage` of the toolbox
public struct EChartsImageFile {
    /// With its extension, like `"echarts.png"`
    public let name: String
    public let type: EChartsImageOptions.FileType
    public let image: CGImage

    /// The content of the file
    public var data: Data? {
        return encode(image, type)
    }
}

/// The data of a chart as a text that the user can read and change, from `dataView` of the toolbox
public final class EChartsDataView {
    let id: Double
    private let values: [String: Any]

    init(id: Double, _ values: [String: Any]) {
        self.id = id
        self.values = values
    }

    private func string(_ name: String) -> String { return values[name] as? String ?? "" }

    public var title: String { return string("title") }
    /// The data. `nil` if the option has an `optionToContent`, see `html`.
    public var text: String? { return values["text"] as? String }
    /// What `optionToContent` of the option has returned
    public var html: String? { return values["html"] as? String }
    /// The user can change nothing, and there is no refresh button.
    public var isReadOnly: Bool { return values["readOnly"] as? Bool ?? false }
    /// The texts of the buttons, in the language of the chart
    public var closeText: String { return string("closeText") }
    public var refreshText: String { return string("refreshText") }

    /// The colors of the option by the names that they have there: `backgroundColor`, `textColor`, `textareaColor`,
    /// `textareaBorderColor`, `buttonColor` and `buttonTextColor`
    public func color(_ name: String) -> CGColor? {
        guard let values = EChartsColor.parse(string(name)), values.count == 4 else { return nil }
        return CGColor(
            srgbRed: CGFloat(values[0] / 255), green: CGFloat(values[1] / 255), blue: CGFloat(values[2] / 255),
            alpha: CGFloat(values[3])
        )
    }

    /// Whether the background of the option is dark, so that the buttons of the system have to be light
    var isDark: Bool {
        guard let color = color("backgroundColor")?.components, color.count == 4 else { return false }
        return color[3] > 0.5 && 0.3 * color[0] + 0.59 * color[1] + 0.11 * color[2] < 0.5
    }

    /// The CSS of a page with the colors of the option
    var style: String {
        return "body { font: 14px sans-serif; background: \(string("backgroundColor")); color: \(string("textColor")) }"
    }

    /// Gives the changed text, or the changed HTML, to the chart. `onHideDataView` of the chart is called then.
    public func refresh(_ content: String) {
        ech_data_view_refresh(id, content)
    }

    /// The user has closed it. `onHideDataView` of the chart is called then.
    public func close() {
        ech_data_view_close(id)
    }
}

extension EChartsChart {

    /// An image of the chart as it is now. An animation that has just begun shows its first step: set the option with
    /// `"animation": false`, or wait for the event `"finished"`.
    public func getImage(_ options: EChartsImageOptions = .init()) -> CGImage? {
        return image(options, connected: false)
    }

    /// An image of all charts of the group at their places in the window, if `connect` was called for it, else of this chart
    public func getConnectedImage(_ options: EChartsImageOptions = .init()) -> CGImage? {
        return image(options, connected: true)
    }

    /// `getImage` as a data URL
    public func getDataURL(_ options: EChartsImageOptions = .init()) -> String? {
        return dataURL(getImage(options), options.type)
    }

    /// `getConnectedImage` as a data URL
    public func getConnectedDataURL(_ options: EChartsImageOptions = .init()) -> String? {
        return dataURL(getConnectedImage(options), options.type)
    }

    private func dataURL(_ image: CGImage?, _ type: EChartsImageOptions.FileType) -> String? {
        guard let image, let data = encode(image, type) else { return nil }
        return "data:image/\(type.rawValue);base64,\(data.base64EncodedString())"
    }

    private func image(_ options: EChartsImageOptions, connected: Bool) -> CGImage? {
        return drawList(options, connected: connected).flatMap(drawImage)
    }

    /// The frame of an image. It is valid until the next one.
    func drawList(_ options: EChartsImageOptions, connected: Bool) -> UnsafeBufferPointer<UInt32>? {
        guard !isDisposed else { return nil }
        var values: [String: Any] = ["excludeComponents": options.excludeComponents]
        values["pixelRatio"] = options.pixelRatio
        values["backgroundColor"] = options.backgroundColor
        values["connectedBackgroundColor"] = options.connectedBackgroundColor
        var count = 0
        let words = ValueWriter.with(values) { ech_chart_get_image(chart, $0, connected, &count) }
        return words.map { UnsafeBufferPointer(start: $0, count: count) }
    }
}

/// The picture of a frame that has all its resources
func drawImage(_ words: UnsafeBufferPointer<UInt32>) -> CGImage? {
    let reader = makeReader()
    do {
        try reader.load(ContiguousArray(words))
        return try reader.picture()
    } catch {
        EChartsPlatform.log("An image could not be drawn: \(error)")
        return nil
    }
}

func makeReader() -> DrawListReader<CGRenderer> {
    let reader = DrawListReader<CGRenderer> { CGRenderer(width: $0, height: $1, dpr: $2) }
    reader.imageOfURL = { EChartsImages.image($0).map { .image($0) } }
    return reader
}

extension DrawListReader where Canvas == CGRenderer {

    /// The last frame with its background
    func picture() throws -> CGImage? {
        let color = background?.cgColor
        let size = CGSize(width: width, height: height)
        guard let canvas = CGRenderer(size: size, dpr: dpr, prepare: { context, bounds in
            context.setFillColor(color ?? CGColor(gray: 0, alpha: 0))
            context.fill(bounds)
        }) else { return nil }
        try draw(into: canvas)
        return canvas.ctx.makeImage()
    }
}

private func encode(_ image: CGImage, _ type: EChartsImageOptions.FileType) -> Data? {
    let data = NSMutableData()
    let identifier = type == .png ? "public.png" : "public.jpeg"
    guard let destination = CGImageDestinationCreateWithData(data, identifier as CFString, 1, nil) else { return nil }
    CGImageDestinationAddImage(destination, image, nil)
    return CGImageDestinationFinalize(destination) ? data as Data : nil
}

#endif

// GalleryExample.swift — the examples of the gallery, which are files in assets/examples. Hand-written.

import Foundation

/// Where the files of the repository are: beneath `Repository` in an app, at the same paths as in the source checkout,
/// or in the checkout itself.
public enum GalleryFiles {
    /// What an app carries goes first, so that it shows the same on every machine.
    public static let root: URL = {
        if let resources = Bundle.main.resourceURL {
            let bundled = resources.appendingPathComponent("Repository", isDirectory: true)
            if FileManager.default.fileExists(atPath: bundled.path) { return bundled }
        }
        return URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent()   // GalleryCore
            .deletingLastPathComponent()   // Sources
            .deletingLastPathComponent()
    }()

    static let assets = root.appendingPathComponent("assets", isDirectory: true)
    /// A file that the gallery apps of all platforms share
    static func gallery(_ name: String) -> URL { assets.appendingPathComponent("gallery/\(name)") }
    /// The library as the website loads it.
    static let echarts = root.appendingPathComponent("upstream/echarts/dist/echarts.js")
}

/// One example: the JavaScript of the official editor, and the size of its chart.
public struct GalleryExample: Decodable {

    /// Also the name of its file. The ones of the website start with `official-`.
    public let name: String
    public let category: String
    /// The other categories under which the website shows it.
    public let alsoIn: [String]?
    public let summary: String
    public let width: Double
    public let height: Double
    /// One that is not in `assets/examples`
    private var file: URL?

    private enum CodingKeys: CodingKey { case name, category, alsoIn, summary, width, height }

    public init(file: URL, width: Double = 700, height: Double = 525) {
        self.name = file.deletingPathExtension().lastPathComponent
        self.category = ""
        self.alsoIn = nil
        self.summary = ""
        self.width = width
        self.height = height
        self.file = file
    }

    /// Whether it is on the website. The others came with the port.
    public var isOfficial: Bool { name.hasPrefix(GalleryExample.prefix) }
    private static let prefix = "official-"

    /// The summary of an official example is its Chinese and its English title.
    public var titles: (title: String, subtitle: String) {
        let parts = summary.components(separatedBy: " — ")
        if isOfficial, parts.count == 2 { return (parts[0], parts[1]) }
        return (isOfficial ? String(name.dropFirst(GalleryExample.prefix.count)) : name, summary)
    }

    /// All examples, in the order of the gallery.
    public static let all: [GalleryExample] = {
        let index = GalleryFiles.assets.appendingPathComponent("examples/index.json")
        do { return try JSONDecoder().decode([GalleryExample].self, from: Data(contentsOf: index)) }
        catch {
            assertionFailure("\(index.path): \(error)")
            return []
        }
    }()

    public static func named(_ name: String) -> GalleryExample? { all.first { $0.name == name } }

    /// The source, with the data that the website loads from a file in the place of its name: up to 30 MB.
    public func readSource() throws -> String {
        let file = file ?? GalleryFiles.assets.appendingPathComponent("examples/\(name).js")
        return try GalleryExample.expand(String(contentsOf: file, encoding: .utf8))
    }

    /// `{{path}}` stands for a file in `assets`, `{{string:path}}` for a string with its text and `{{base64:path}}` for
    /// its bytes.
    private static func expand(_ source: String) throws -> String {
        let template = try NSRegularExpression(pattern: #"\{\{(?:(string|base64):)?([\w./-]+)\}\}"#)
        let text = source as NSString
        var result = "", end = 0
        for match in template.matches(in: source, range: NSRange(location: 0, length: text.length)) {
            result += text.substring(with: NSRange(location: end, length: match.range.location - end))
            end = match.range.location + match.range.length
            let file = assets(text.substring(with: match.range(at: 2)))
            switch match.range(at: 1).location == NSNotFound ? "" : text.substring(with: match.range(at: 1)) {
            case "string":
                let quoted = try JSONSerialization.data(
                    withJSONObject: String(contentsOf: file, encoding: .utf8), options: .fragmentsAllowed)
                result += String(decoding: quoted, as: UTF8.self)
            case "base64": result += try Data(contentsOf: file).base64EncodedString()
            default: result += try String(contentsOf: file, encoding: .utf8)
            }
        }
        return result + text.substring(from: end)
    }

    private static func assets(_ path: String) -> URL { GalleryFiles.assets.appendingPathComponent(path) }
}

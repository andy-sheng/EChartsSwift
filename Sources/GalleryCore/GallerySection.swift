// GallerySection.swift — how the gallery apps group and search the examples. Hand-written.

import Foundation

/// A category of the website, or the demos of the port.
public struct GallerySection {
    public let id: String
    public let title: String
    /// An SF Symbol, which an older system may not have.
    public let symbol: String
    public let examples: [GalleryExample]

    /// A category of the website. The file has them in its order.
    private struct Category: Decodable {
        let id: String
        let title: String
        let symbol: String
    }
    private static let categories: [Category] = {
        let file = GalleryFiles.gallery("sections.json")
        do { return try JSONDecoder().decode([Category].self, from: Data(contentsOf: file)) }
        catch {
            assertionFailure("\(file.path): \(error)")
            return []
        }
    }()

    public static let all: [GallerySection] = {
        var examples: [String: [GalleryExample]] = [:]
        for example in GalleryExample.all where example.isOfficial {
            for category in [example.category] + (example.alsoIn ?? []) {
                examples[category, default: []].append(example)
            }
        }
        let others = examples.keys.filter { id in !categories.contains { $0.id == id } }.sorted()
            .map { Category(id: $0, title: $0, symbol: "chart.bar") }
        return (categories + others).compactMap { category in
            guard let examples = examples[category.id] else { return nil }
            return GallerySection(
                id: category.id, title: category.title, symbol: category.symbol, examples: examples)
        } + [
            GallerySection(
                id: "port", title: "移植用例", symbol: "hammer", examples: GalleryExample.all.filter { !$0.isOfficial })
        ]
    }()

    /// The examples that contain all words of `query`, in their title, their name or their category.
    public static func matching(_ query: String) -> [GallerySection] {
        // An input method puts narrow spaces between the syllables that it is still composing.
        let words = query.lowercased().split(whereSeparator: \.isWhitespace)
        return words.isEmpty ? all : all.compactMap { section in
            let examples = section.examples.filter { example in
                let text = "\(section.title) \(section.id) \(example.name) \(example.summary)".lowercased()
                return words.allSatisfy { text.contains($0) }
            }
            return examples.isEmpty ? nil : GallerySection(
                id: section.id, title: section.title, symbol: section.symbol, examples: examples)
        }
    }
}

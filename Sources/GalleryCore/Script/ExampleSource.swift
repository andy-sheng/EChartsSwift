// ExampleSource.swift — the source of an example as an editor shows it. Hand-written.
//
// Up to 30 MB of a source is data that the website loads from a file, or a library such as d3, so that is folded: the
// text says `$data1`, and `ExampleScript` defines `$data1` before it runs the text.

import Foundation

public struct ExampleSource {

    /// What the text calls `name`.
    public struct Fold {
        public let name: String
        /// The expression that was there.
        public let script: String
    }

    /// For the editor.
    public let text: String
    public let folds: [Fold]

    public init(_ script: String) {
        (text, folds) = foldData(script.trimmingCharacters(in: .newlines) + "\n")
    }

    /// `text`, which may have been edited, as a script of its own, for the page with echarts.js.
    public func standalone(_ text: String) -> String {
        return folds.filter { text.contains($0.name) }.map { "var \($0.name) = \($0.script); " }.joined() + text
    }
}

// MARK: - Folding

/// A longer line does not help anyone who reads the source.
private let longLine = 800
/// More than this makes the editor slow, even in short lines.
private let longData = 20_000

/// An inlined library is shorter than that, but not a part of the example.
private let longLibrary = 5000

/// A literal without references, long enough to be folded. Or a library.
private struct Literal {
    var range: Range<Int>
    var isLibrary = false
    var itemCount = 1
    var children: [Literal] = []
    /// The longest part of a line that is in it.
    var lineLength = 0
}

private func foldData(_ source: String) -> (text: String, folds: [ExampleSource.Fold]) {
    let units = Array(source.utf16)
    let folded = foldable(in: units)
    if folded.isEmpty { return (source, []) }

    func string(_ range: Range<Int>) -> String { String(decoding: units[range], as: UTF16.self) }
    var text = ""
    var folds: [ExampleSource.Fold] = []
    var end = 0
    for literal in folded {
        let name = "$data\(folds.count + 1)"
        let size = ByteCountFormatter.string(fromByteCount: Int64(literal.range.count), countStyle: .file)
        let items = literal.isLibrary ? "第三方库，" : literal.itemCount > 1 ? "\(literal.itemCount) 项，" : ""
        text += string(end..<literal.range.lowerBound) + "\(name) /* 已折叠：\(items)\(size) */"
        folds.append(ExampleSource.Fold(name: name, script: string(literal.range)))
        end = literal.range.upperBound
    }
    return (text + string(end..<units.count), folds)
}

/// The parts to fold, in order.
private func foldable(in units: [UInt16]) -> [Literal] {
    /// An open bracket.
    struct Level {
        var start: Int
        var commaCount = 0
        /// Whether it is data: no call, no statement and no name of a variable.
        var isData: Bool
        var literals: [Literal] = []
    }
    var levels = [Level(start: 0, isData: false)]
    var roots: [Literal] = []
    var statementStart: Int?

    /// A literal that is not in a longer one.
    func close(_ level: Level, at end: Int) {
        let range = level.start..<end
        if level.isData {
            guard range.count >= longLine else { return }
            var literal = Literal(range: range, itemCount: level.commaCount + 1, children: level.literals)
            var length = 0
            for index in range {
                length = units[index] == 0x0A ? 0 : length + 1
                if length > literal.lineLength { literal.lineLength = length }
                // Enough to know, and a line may have millions of units.
                if length > longLine { break }
            }
            levels[levels.count - 1].literals.append(literal)
        }
        else {
            levels[levels.count - 1].isData = false
            roots += level.literals
        }
    }

    let tokens = scriptTokens(units)
    for (index, token) in tokens.enumerated() {
        let next = index + 1 < tokens.count && tokens[index + 1].kind == .punctuation
            ? units[tokens[index + 1].range.lowerBound] : 0
        if token.kind == .comment { continue }
        if statementStart == nil { statementStart = token.range.lowerBound }
        switch token.kind {
        case .comment: break
        case .number: break
        case .string:
            if token.range.count > longLine, next != 0x3A {
                levels[levels.count - 1].literals.append(
                    Literal(range: token.range, lineLength: token.range.count))
            }
            if units[token.range.lowerBound] == 0x60 { levels[levels.count - 1].isData = false }
        case .regex: levels[levels.count - 1].isData = false
        case .word, .keyword:
            // A key, or a constant.
            let word = token.range.count <= 9 ? String(decoding: units[token.range], as: UTF16.self) : ""
            if next != 0x3A, !["true", "false", "null", "undefined", "NaN"].contains(word) {
                levels[levels.count - 1].isData = false
            }
        case .punctuation:
            switch units[token.range.lowerBound] {
            case 0x5B, 0x7B:  // [ {
                levels.append(Level(start: token.range.lowerBound, isData: true))
                continue
            case 0x28:  // (
                levels.append(Level(start: token.range.lowerBound, isData: false))
                continue
            case 0x5D, 0x7D, 0x29:  // ] } )
                if levels.count > 1 { close(levels.removeLast(), at: token.range.upperBound) }
            case 0x2C: levels[levels.count - 1].commaCount += 1
            case 0x3A, 0x2D, 0x2B: break  // : - +
            case 0x3B where levels.count == 1:  // ;
                let range = statementStart!..<token.range.lowerBound
                statementStart = nil
                // The wrapper that a library has for a page and for a module loader.
                if range.count > longLibrary,
                   String(decoding: units[range].prefix(1000), as: UTF16.self).contains("define.amd") {
                    roots.removeAll { $0.range.lowerBound >= range.lowerBound }
                    roots.append(Literal(range: range, isLibrary: true))
                }
            default: levels[levels.count - 1].isData = false
            }
        }
    }
    for level in levels { roots += level.literals }

    func choose(_ literal: Literal) -> [Literal] {
        if literal.isLibrary { return [literal] }
        guard literal.lineLength > longLine || literal.range.count > longData else { return [] }
        let children = literal.children
        let isList = literal.itemCount >= 20
            && !children.contains { $0.range.count * 2 > literal.range.count }
        if !isList, !children.isEmpty {
            // An option, or an object with a few lists: only its data.
            let parts = children.flatMap(choose)
            let rest = literal.range.count - parts.reduce(0) { $0 + $1.range.count }
            if !parts.isEmpty, parts.count <= 12, rest < 6000 { return parts }
        }
        return [literal]
    }
    return roots.flatMap(choose).sorted { $0.range.lowerBound < $1.range.lowerBound }
}

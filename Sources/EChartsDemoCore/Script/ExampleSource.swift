// ExampleSource.swift — the source of a demo as an editor shows it. Hand-written.
//
// An official example keeps its script. Up to 30 MB of it is data that the website loads from a file, or a library
// such as d3, so that is folded: the text says `$data1`, and `ExampleScript` defines `$data1` before it runs the
// text. A demo of the port has no script, its option is printed as one.

import EChartsKit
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

    public init(_ demo: EChartsDemo) {
        let script = demo.webOptionJS?.trimmingCharacters(in: .newlines)
            ?? "option = " + OptionPrinter().print(demo.option, indent: "") + ";"
        (text, folds) = foldData(script + "\n")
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

// MARK: - Printing

/// Prints a Swift option as the JavaScript of an example.
private struct OptionPrinter {
    /// A dictionary has no order. This is that of the examples.
    private static let order: [String: Int] = Dictionary(uniqueKeysWithValues: [
        "type", "id", "name", "baseOption", "options", "title", "tooltip", "legend", "toolbox", "dataset", "visualMap",
        "axisPointer", "grid", "polar", "geo", "calendar", "matrix", "parallel", "parallelAxis", "radar", "singleAxis",
        "angleAxis", "radiusAxis", "xAxis", "yAxis", "dataZoom", "brush", "timeline", "graphic", "text", "subtext",
        "show", "x", "y", "value",
    ].enumerated().map { ($1, $0) })
    private static let last = ["data", "nodes", "links", "edges", "series", "children"]

    private static func rank(_ key: String) -> Int {
        return order[key] ?? last.firstIndex(of: key).map { 1000 + $0 } ?? 500
    }

    func print(_ value: Any, indent: String) -> String {
        let type = Swift.type(of: value)
        if type == String.self { return quote(value as! String) }
        if type == Bool.self { return value as! Bool ? "true" : "false" }
        if type == Double.self { return number(value as! Double) }
        if type == Int.self { return String(value as! Int) }
        if value is NSNull { return "null" }

        let inner = indent + "  "
        if let object = value as? [String: Any] {
            if object.isEmpty { return "{}" }
            let keys = object.keys.sorted {
                let (a, b) = (Self.rank($0), Self.rank($1))
                return a == b ? $0 < $1 : a < b
            }
            let fields = keys.map { "\(name($0)): \(print(object[$0]!, indent: inner))" }
            return join(fields, "{ ", " }", indent, object.values.contains { $0 is [String: Any] } ? 0 : 100)
        }
        if let list = value as? [Any] {
            if list.isEmpty { return "[]" }
            let items = list.map { print($0, indent: inner) }
            let isFlat = !list.contains { $0 is [String: Any] || $0 is [Any] }
            if isFlat, items.count > 8 {
                // Numbers and names: as many in a line as fit.
                var lines = [""]
                for item in items {
                    if lines[lines.count - 1].count + item.count > 96 { lines.append("") }
                    lines[lines.count - 1] += (lines[lines.count - 1].isEmpty ? "" : " ") + item + ","
                }
                lines[lines.count - 1].removeLast()
                if lines.count > 1 {
                    return "[\n" + lines.map { inner + $0 }.joined(separator: "\n") + "\n\(indent)]"
                }
            }
            return join(items, "[", "]", indent, 100)
        }
        if let number = value as? NSNumber, !(value is Bool) { return self.number(number.doubleValue) }
        // A closure, for example. No demo of the port has one.
        return "undefined /* Swift \(type) */"
    }

    private func join(_ items: [String], _ open: String, _ close: String, _ indent: String, _ width: Int) -> String {
        let line = open + items.joined(separator: ", ") + close
        if indent.count + line.count <= width, !line.contains("\n") { return line }
        let inner = indent + "  "
        return open.trimmingCharacters(in: .whitespaces) + "\n" + items.map { inner + $0 }.joined(separator: ",\n")
            + "\n" + indent + close.trimmingCharacters(in: .whitespaces)
    }

    private func number(_ value: Double) -> String {
        if value.isNaN { return "NaN" }
        if value.isInfinite { return value < 0 ? "-Infinity" : "Infinity" }
        if value == value.rounded(), abs(value) < 1e15 { return String(Int(value)) }
        return String(value)
    }

    private func name(_ key: String) -> String {
        let isPlain = key.unicodeScalars.enumerated().allSatisfy { index, scalar in
            scalar == "_" || scalar == "$" || scalar.properties.isAlphabetic
                || index > 0 && ("0"..."9").contains(scalar)
        }
        return isPlain && !key.isEmpty ? key : quote(key)
    }

    private func quote(_ string: String) -> String {
        var result = "'"
        for scalar in string.unicodeScalars {
            switch scalar {
            case "'": result += "\\'"
            case "\\": result += "\\\\"
            case "\n": result += "\\n"
            case "\r": result += "\\r"
            case "\t": result += "\\t"
            case "\u{2028}", "\u{2029}": result += "\\u" + String(scalar.value, radix: 16)
            default: result.unicodeScalars.append(scalar)
            }
        }
        return result + "'"
    }
}

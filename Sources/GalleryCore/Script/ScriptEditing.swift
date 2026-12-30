// ScriptEditing.swift — what the source editors of the gallery apps share. Hand-written.

/// The tokens and the lines of a source that is being edited. It finds the part whose colours an edit has changed.
public struct ScriptHighlighter {
    /// Where the lines start, in UTF-16 units.
    public private(set) var lineStarts = [0]
    public private(set) var tokens: [ScriptToken] = []
    private var length = 0

    public init() {}

    /// The part to colour again, with its tokens. nil if nothing has changed. The text between the tokens has no
    /// colour.
    public mutating func update(_ units: [UInt16]) -> (range: Range<Int>, tokens: ArraySlice<ScriptToken>)? {
        lineStarts = [0] + units.indices.filter { units[$0] == 0x0A }.map { $0 + 1 }
        let old = tokens
        tokens = scriptTokens(units)
        var first = 0
        while first < min(old.count, tokens.count), old[first].kind == tokens[first].kind,
              old[first].range == tokens[first].range { first += 1 }
        // From the end the ranges have moved by the length of the change.
        let shift = units.count - length
        var last = 0
        while last < min(old.count, tokens.count) - first {
            let (a, b) = (old[old.count - 1 - last], tokens[tokens.count - 1 - last])
            guard a.kind == b.kind, a.range.lowerBound + shift == b.range.lowerBound,
                  a.range.count == b.range.count else { break }
            last += 1
        }
        length = units.count
        let start = first > 0 ? tokens[first - 1].range.upperBound : 0
        let end = last > 0 ? tokens[tokens.count - last].range.lowerBound : units.count
        return start < end ? (start..<end, tokens[first..<(tokens.count - last)]) : nil
    }
}

/// The spaces at the start of the line after `line`: those of `line`, and a step more after an open bracket.
public func scriptIndentation(after line: String) -> String {
    let indent = String(line.prefix { $0 == " " })
    guard let last = line.last(where: { $0 != " " }), "{[(".contains(last) else { return indent }
    return indent + "  "
}

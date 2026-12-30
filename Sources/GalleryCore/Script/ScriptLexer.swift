// ScriptLexer.swift — splits JavaScript into tokens, to colour it and to find its data. Hand-written.

/// A token of a source, with its range in UTF-16 units. White space is left out.
public struct ScriptToken {
    public enum Kind { case comment, string, regex, number, word, keyword, punctuation }
    public let kind: Kind
    public let range: Range<Int>
}

private let keywords: Set<String> = [
    "async", "await", "break", "case", "catch", "class", "const", "continue", "default", "delete", "do", "else",
    "extends", "false", "finally", "for", "function", "if", "in", "instanceof", "let", "new", "null", "of", "return",
    "static", "super", "switch", "this", "throw", "true", "try", "typeof", "undefined", "var", "void", "while",
    "yield",
]
private let longestKeyword = 10

/// An unfinished token, such as a string without its closing quote, ends with its line or with the source.
public func scriptTokens(_ source: [UInt16]) -> [ScriptToken] {
    var tokens: [ScriptToken] = []
    source.withUnsafeBufferPointer { text in
        let count = text.count
        func isWord(_ unit: UInt16) -> Bool {
            switch unit {
            case 0x30...0x39, 0x41...0x5A, 0x61...0x7A, 0x24, 0x5F: return true  // 0-9 A-Z a-z $ _
            case 0xA0, 0x2028, 0x2029, 0x3000, 0xFEFF: return false
            default: return unit > 0x7F
            }
        }
        /// After a value a slash divides, elsewhere it starts a regular expression.
        func startsRegex() -> Bool {
            guard let last = tokens.last(where: { $0.kind != .comment }) else { return true }
            switch last.kind {
            case .number, .string, .regex, .word: return false
            case .keyword: return true
            default: return ![0x29, 0x5D, 0x7D].contains(text[last.range.upperBound - 1])  // ) ] }
            }
        }

        var i = 0
        while i < count {
            let start = i
            let unit = text[i]
            let next = i + 1 < count ? text[i + 1] : 0
            var kind = ScriptToken.Kind.punctuation
            switch unit {
            case 0x09...0x0D, 0x20, 0xA0, 0x2028, 0x2029, 0x3000, 0xFEFF:
                i += 1
                continue
            case 0x2F where next == 0x2F:  // //
                kind = .comment
                while i < count, text[i] != 0x0A { i += 1 }
            case 0x2F where next == 0x2A:  // /*
                kind = .comment
                i += 2
                while i < count, !(text[i] == 0x2F && text[i - 1] == 0x2A && i > start + 2) { i += 1 }
                i = min(i + 1, count)
            case 0x22, 0x27, 0x60:  // " ' `
                kind = .string
                i += 1
                while i < count, text[i] != unit {
                    if text[i] == 0x5C { i += 1 }
                    else if text[i] == 0x0A, unit != 0x60 { break }
                    i += 1
                }
                i = min(i + 1, count)
            case 0x2F where startsRegex():
                kind = .regex
                i += 1
                var inClass = false
                while i < count, text[i] != 0x0A, inClass || text[i] != 0x2F {
                    if text[i] == 0x5C { i += 1 }
                    else if text[i] == 0x5B { inClass = true }
                    else if text[i] == 0x5D { inClass = false }
                    i += 1
                }
                i = min(i + 1, count)
                while i < count, isWord(text[i]) { i += 1 }
            case 0x30...0x39,
                 0x2E where (0x30...0x39).contains(next):
                kind = .number
                while i < count, isWord(text[i]) || text[i] == 0x2E
                        || ((text[i] == 0x2B || text[i] == 0x2D) && (text[i - 1] | 0x20) == 0x65 && next | 0x20 != 0x78) {
                    i += 1
                }
            default:
                if isWord(unit) {
                    while i < count, isWord(text[i]) { i += 1 }
                    kind = i - start <= longestKeyword
                        && keywords.contains(String(decoding: text[start..<i], as: UTF16.self)) ? .keyword : .word
                }
                else { i += 1 }
            }
            tokens.append(ScriptToken(kind: kind, range: start..<i))
        }
    }
    return tokens
}

private let punctuation: [String: String] = [
    "，": ",", "。": ".", "：": ":", "；": ";", "（": "(", "）": ")", "「": "{", "」": "}", "【": "[", "】": "]",
    "《": "<", "》": ">", "！": "!", "？": "?", "＝": "=", "＋": "+", "＊": "*", "／": "/", "｜": "|", "＆": "&",
    "‘": "'", "’": "'", "“": "\"", "”": "\"",
]

/// What to insert at `position` for a character that a Chinese keyboard types where JavaScript needs `,` or `}`. nil
/// if it stays: in a string or a comment it is text. Only the quotes are replaced there as well, to end the string.
public func scriptPunctuation(
    _ character: String, at position: Int, in source: [UInt16], _ tokens: [ScriptToken]
) -> String? {
    guard let replacement = punctuation[character] else { return nil }
    if replacement == "'" || replacement == "\"" { return replacement }
    let isText = tokens.contains { token in
        let range = token.range
        guard range.lowerBound < position, position <= range.upperBound else { return false }
        switch token.kind {
        case .comment: return position < range.upperBound || source[range.lowerBound + 1] == 0x2F  // to the line's end
        case .string:
            let isClosed = range.count > 1 && source[range.upperBound - 1] == source[range.lowerBound]
            return position < range.upperBound || !isClosed
        default: return false
        }
    }
    return isText ? nil : replacement
}

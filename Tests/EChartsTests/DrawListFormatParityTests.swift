// The draw list format of the core against that of the Swift API. The readers of every platform replay what
// rust/crates/drawlist writes, so the opcodes must be the same words with the same numbers.

@testable import ECharts
import XCTest

final class DrawListFormatParityTests: XCTestCase {

    /// `pub const NAME: u32 = value;` of each `pub mod` of rust/crates/drawlist/src/format.rs.
    private static let rust: (header: [String: UInt32], modules: [String: [(name: String, value: UInt32)]]) = {
        let url = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("rust/crates/drawlist/src/format.rs")
        guard let source = try? String(contentsOf: url, encoding: .utf8) else { return ([:], [:]) }
        var header: [String: UInt32] = [:]
        var modules: [String: [(String, UInt32)]] = [:]
        var module: String?
        for line in source.split(separator: "\n") {
            let line = line.trimmingCharacters(in: .whitespaces)
            if let range = line.range(of: "pub mod ") {
                module = String(line[range.upperBound...].prefix(while: \.isLetter))
            } else if line == "}" {
                module = nil
            } else if line.hasPrefix("pub const "), let equals = line.range(of: " = "),
                      let colon = line.range(of: ":") {
                let name = String(line[line.index(line.startIndex, offsetBy: 10)..<colon.lowerBound])
                let text = line[equals.upperBound...].prefix(while: { $0 != ";" })
                    .replacingOccurrences(of: "_", with: "")
                let value = text.hasPrefix("0x")
                    ? UInt32(text.dropFirst(2), radix: 16)
                    : UInt32(text)
                guard let value else { continue }
                if let module {
                    modules[module, default: []].append((name, value))
                } else {
                    header[name] = value
                }
            }
        }
        return (header, modules)
    }()

    /// `DEFINE_IMAGE_URL` → `defineImageURL`
    private func camel(_ snake: String) -> String {
        let words = snake.lowercased().split(separator: "_").map(String.init)
        return words.enumerated().map { i, word in
            if i == 0 { return word }
            if word == "url" { return "URL" }
            return word.prefix(1).uppercased() + word.dropFirst()
        }.joined()
    }

    private func compare<E: RawRepresentable>(
        _ module: String, _ make: (UInt32) -> E?, file: StaticString = #filePath, line: UInt = #line
    ) where E.RawValue == UInt32 {
        let constants = Self.rust.modules[module] ?? []
        XCTAssertFalse(constants.isEmpty, "format.rs was found and has `pub mod \(module)`", file: file, line: line)
        for (name, value) in constants {
            guard let swift = make(value) else {
                XCTFail("\(module).\(name) = \(value) is missing in Swift", file: file, line: line)
                continue
            }
            XCTAssertEqual(String(describing: swift), camel(name), "the value \(value)", file: file, line: line)
        }
        // No Swift case without a Rust constant: the same count over the whole word range of the section.
        let values = Set(constants.map(\.value))
        for value in UInt32(0)...64 where make(value) != nil && !values.contains(value) {
            XCTFail("Swift has \(module) opcode \(value), format.rs does not", file: file, line: line)
        }
    }

    func testTheHeaderIsTheSame() {
        XCTAssertEqual(Self.rust.header["MAGIC"], DrawListFormat.magic)
        XCTAssertEqual(Self.rust.header["VERSION"], DrawListFormat.version)
        XCTAssertEqual(Self.rust.header["HEADER_WORDS"].map(Int.init), DrawListFormat.headerWords)
    }

    func testTheResourcesAreTheSame() {
        compare("resource", DrawListResource.init(rawValue:))
    }

    func testTheVerbsAreTheSame() {
        compare("verb", DrawListVerb.init(rawValue:))
    }

    func testTheDrawingOpsAreTheSame() {
        compare("op", DrawListOp.init(rawValue:))
    }
}

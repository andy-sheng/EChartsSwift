// Writes the examples of the gallery for Oracle/dump-charts.js, one JSON object a line: {name, width, height, source, maps}.
//
//     swift run ExampleSources > /tmp/examples.jsonl
//     EXAMPLES=/tmp/examples.jsonl DEMOS='^official-' OUT=/tmp/x.jsonl node Oracle/dump-charts.js
//
// Many sources have data that is computed in Swift, so that JavaScript cannot read them from the files of the examples.

import EChartsDemoCore
import Foundation

let output = FileHandle.standardOutput
for demo in EChartsDemoRegistry.everything {
    // An example without a source has only an option, which can have functions in Swift.
    guard let source = demo.webOptionJS else { continue }
    var line: [String: Any] = [
        "name": demo.name, "width": demo.width, "height": demo.height, "source": source,
    ]
    if !demo.mapRegistrations.isEmpty { line["maps"] = demo.mapRegistrations }
    guard JSONSerialization.isValidJSONObject(line) else {
        FileHandle.standardError.write(Data("\(demo.name) is no JSON\n".utf8))
        continue
    }
    output.write(try JSONSerialization.data(withJSONObject: line, options: [.sortedKeys, .withoutEscapingSlashes]))
    output.write(Data("\n".utf8))
}

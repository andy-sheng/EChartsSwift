// PortStub.swift — the inventory of knowingly-unimplemented behaviour, and the thing that makes it
// impossible to forget.
//
// WHY THIS EXISTS
//
// An empty function BODY inside a file marked ported is the gap that is hard to see. A stub that CRASHES
// announces itself and gets fixed; one that silently degrades gives a plausible chart, nothing crashes and
// no test goes red. This file makes every hit of such a stub LOUD and, above all, ENUMERABLE (not a crash,
// some of these stubs are on paths that run on every chart):
//   - DEBUG builds log each stub the first time it is hit.
//   - `PortStub.hits` is the machine-readable answer to "which unimplemented behaviour did this chart
//     actually depend on?" — `scripts/port-stubs.sh` renders every demo and reports exactly which
//     demos are silently degraded, and by what.
//
// The rule that follows: a knowingly-empty body MUST call `PortStub.hit`, a comment saying "no-op stub" is
// not an inventory. `scripts/port-stubs.sh --check` fails if a demo hits a stub that is not in its baseline.

import Foundation

public enum PortStub {

    /// One knowingly-unimplemented behaviour, and what a caller silently gets instead.
    public struct Gap: Hashable, Sendable {
        /// Stable id, `<file>.<symbol>` — what a report and an allowlist key on.
        public let id: String
        /// What upstream does here, and what we do instead. Written for whoever hits it in a report,
        /// not for whoever wrote the stub.
        public let consequence: String
    }

    private static let lock = NSLock()
    nonisolated(unsafe) private static var _hits: [Gap: Int] = [:]
    nonisolated(unsafe) private static var _logged: Set<String> = []

    /// Call from the empty body. Records the hit; in DEBUG, logs it once per id.
    public static func hit(_ id: String, _ consequence: String) {
        let gap = Gap(id: id, consequence: consequence)
        lock.lock()
        _hits[gap, default: 0] += 1
        let firstTime = _logged.insert(id).inserted
        lock.unlock()
        #if DEBUG
        if firstTime {
            FileHandle.standardError.write(Data("[PORT-STUB] \(id) — \(consequence)\n".utf8))
        }
        #endif
    }

    /// Every stub hit since the last `reset()`, with hit counts. The sweep reports this per demo.
    public static var hits: [Gap: Int] {
        lock.lock(); defer { lock.unlock() }
        return _hits
    }

    /// Start a fresh measurement (the sweep resets between demos to attribute hits to one demo).
    public static func reset() {
        lock.lock(); defer { lock.unlock() }
        _hits = [:]
        _logged = []
    }
}

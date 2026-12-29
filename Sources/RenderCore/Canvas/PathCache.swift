// RenderCore — what a platform made of the paths, kept between frames. Hand-written, not a translation.

import Foundation
import ZRenderKit

/// Keeps one value per `PathProxy` until its geometry changes: a compiled path, or the id of a path that was sent
/// to the host. Owned by one painter, used on its drawing thread. The geometry is element-local: transforms,
/// clipping, colors and compositing still apply on every draw. Bounded by entries AND commands.
public final class PathCache<Value> {
    private final class Entry {   // A class: a lookup must not copy the weak reference.
        let generation: Int
        weak var proxy: PathProxy?
        let version: Double
        let length: Double
        let percent: Double
        let threshold: VectorArray
        let commands: ContiguousArray<Double>
        let value: Value

        init(generation: Int, proxy: PathProxy, version: Double, length: Double, percent: Double,
             threshold: VectorArray, commands: ContiguousArray<Double>, value: Value) {
            self.generation = generation
            self.proxy = proxy
            self.version = version
            self.length = length
            self.percent = percent
            self.threshold = threshold
            self.commands = commands
            self.value = value
        }
    }

    private let minEntries: Int
    private var maxEntries: Int
    private let maxCommands: Int
    private var entries: [ObjectIdentifier: Entry] = [:]
    private var order: [(key: ObjectIdentifier, generation: Int)] = []
    private var head = 0
    private var generation = 0
    private var commandCount = 0

    /// Called with each value that the cache drops, also with one that it never kept.
    public var onRemove: ((Value) -> Void)?

    public init(maxEntries: Int = 2048, maxCommands: Int = 1_000_000) {
        self.minEntries = max(0, maxEntries)
        self.maxEntries = self.minEntries
        self.maxCommands = max(0, maxCommands)
    }

    /// Make room for all paths of the next frame. The cache drops the oldest entry when it is full, so with one
    /// path too many every path of every frame would be compiled again.
    public func reserve(_ pathCount: Int) {
        guard minEntries > 0 else { return }
        maxEntries = max(minEntries, pathCount)
    }

    /// The value for the first `percent` of `proxy`. `make` gets a rebuilder's input: replay the path with
    /// `proxy.rebuildPath(rebuilder, percent)`.
    public func value(for proxy: PathProxy, percent: Double, make: () -> Value) -> Value {
        let key = ObjectIdentifier(proxy)
        let version = proxy.getVersion()
        let length = proxy.len()
        let threshold = proxy.getRebuildPathThreshold()
        if let entry = entries[key], entry.proxy === proxy,
           entry.version == version, entry.length == length,
           entry.percent == percent, entry.threshold == threshold,
           entry.commands == proxy.data {
            return entry.value
        }

        let value = make()
        // Retain the COW command buffer, not the scene object. Equality is O(1) for the unchanged
        // buffer; a direct setData/data mutation is still detected even without increaseVersion().
        let cost = proxy.data.count
        if let old = entries.removeValue(forKey: key) { didRemove(old) }
        guard maxEntries > 0, cost <= maxCommands else {
            onRemove?(value)
            return value
        }
        while entries.count >= maxEntries || commandCount + cost > maxCommands {
            let oldest = order[head]
            head += 1
            if let old = entries[oldest.key], old.generation == oldest.generation {
                entries.removeValue(forKey: oldest.key)
                didRemove(old)
            }
        }
        // Discard stale FIFO records in amortized O(1), rather than scanning on every insertion.
        if order.count > maxEntries * 2 {
            order = order[head...].filter { entries[$0.key]?.generation == $0.generation }
            head = 0
        }
        generation += 1
        entries[key] = Entry(generation: generation, proxy: proxy, version: version, length: length, percent: percent,
                             threshold: threshold, commands: proxy.data, value: value)
        order.append((key, generation))
        commandCount += cost
        return value
    }

    private func didRemove(_ entry: Entry) {
        commandCount -= entry.commands.count
        onRemove?(entry.value)
    }

    /// Forget the paths that no longer exist, once per frame. A chart that once showed a large series would
    /// otherwise keep its geometry until other paths push it out, which may never happen.
    public func removeUnused() {
        for (key, entry) in entries where entry.proxy == nil {
            entries.removeValue(forKey: key)
            didRemove(entry)
        }
    }

    public var count: Int { return entries.count }

    public func removeAll() {
        let old = entries
        entries.removeAll()
        order.removeAll()
        head = 0
        commandCount = 0
        if let onRemove = onRemove { old.values.forEach { onRemove($0.value) } }
    }
}

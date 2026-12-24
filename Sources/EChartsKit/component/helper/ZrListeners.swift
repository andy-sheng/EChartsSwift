// The listeners that a view or a controller has on the zr. Upstream has no counterpart: it removes a listener with
// `zr.off(eventName, handler)`, which compares the functions, and Swift closures can not be compared.

import Foundation
import ZRenderKit

struct ZrListeners {

    private var tokens: [(eventName: String, token: EventHandlerToken)] = []

    var isEmpty: Bool { return tokens.isEmpty }

    /// `handler` must not hold its owner strongly, because the zr keeps it until `off`.
    mutating func on(_ zr: ZRender?, _ eventName: String, _ handler: @escaping (ElementEvent) -> Void) {
        let token = zr?.onWithToken(eventName, { _, args in
            if let e = args.first as? ElementEvent { handler(e) }
            return nil
        })
        if let token = token { tokens.append((eventName, token)) }
    }

    /// Remove all of them. Other listeners of the same events stay.
    mutating func off(_ zr: ZRender?) {
        for (eventName, token) in tokens { zr?.off(eventName, token: token) }
        tokens = []
    }
}

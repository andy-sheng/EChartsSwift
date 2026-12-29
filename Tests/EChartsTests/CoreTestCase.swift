// The tests of the target ECharts need the Rust core. The package links it weakly, so they can say what is missing.

#if os(macOS)
import Darwin
import XCTest

class CoreTestCase: XCTestCase {

    override func setUpWithError() throws {
        try XCTSkipIf(dlsym(dlopen(nil, RTLD_NOW), "ech_set_platform") == nil,
                      "The Rust core is not built. Run scripts/build-rust-core.sh first.")
    }
}

#endif

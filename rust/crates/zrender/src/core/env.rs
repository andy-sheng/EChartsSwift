// Ported from zrender/src/core/env.ts — keep in sync with upstream
//! upstream finds out here what the browser can do. The hosts of this core are all the same, so only one question is left.

use std::cell::Cell;

thread_local!(static DOM_SUPPORTED: Cell<bool> = const { Cell::new(true) });

/// Whether to behave as in the page of a browser, and not as in Node.js without a `document`.
///
/// True: an app replaces a page, although it has no DOM. Only the tests that compare with recordings from Node.js set it to
/// false. (See `getTooltipRenderMode` of ECharts.)
pub fn domSupported() -> bool {
    DOM_SUPPORTED.get()
}

/// For the current thread
pub fn setDomSupported(supported: bool) {
    DOM_SUPPORTED.set(supported);
}

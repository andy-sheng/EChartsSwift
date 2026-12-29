// Ported from zrender/src/core/event.ts — keep in sync with upstream
//! Only what the port needs: the host normalizes its events into `ZRRawEvent` itself, see `handler::ZRRawEvent`.
//! `eventTool.stop(e.event)` is `ElementEvent::stop`.

use crate::handler::ZRRawEvent;

pub fn isMiddleOrRightButtonOnMouseUpDown(e: &ZRRawEvent) -> bool {
    e.which == 2 || e.which == 3
}

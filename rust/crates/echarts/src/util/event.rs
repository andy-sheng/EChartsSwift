// Ported from echarts/src/util/event.ts — keep in sync with upstream

use zrender::El;

pub fn findEventDispatcher(target: Option<&El>, det: impl Fn(&El) -> bool, returnFirstMatch: bool) -> Option<El> {
    let mut found = None;
    let mut target = target.cloned();
    while let Some(el) = target {
        if det(&el) {
            found = Some(el.clone());
            if returnFirstMatch {
                break;
            }
        }

        target = el.hostTarget().or_else(|| el.parent());
    }
    found
}

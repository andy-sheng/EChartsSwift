// Ported from echarts/src/component/helper/interactionMutex.ts — keep in sync with upstream

use std::cell::RefCell;

use jsvalue::Str;
use zrender::ZRender;

use crate::core::{registerAction, ActionInfo};

/// upstream: `makeInner<InteractionMutexResource, ZRenderType>()`. The only resource key is `globalPan`.
#[derive(Default)]
struct InteractionMutexResource {
    globalPan: RefCell<Option<Str>>,
}

pub fn take(zr: &ZRender, resourceKey: &str, userKey: &str) {
    debug_assert_eq!(resourceKey, "globalPan");
    zr.inner::<InteractionMutexResource>().globalPan.replace(Some(Str::new(userKey)));
}

pub fn release(zr: &ZRender, resourceKey: &str, userKey: &str) {
    debug_assert_eq!(resourceKey, "globalPan");
    let store = zr.inner::<InteractionMutexResource>();
    let mut uKey = store.globalPan.borrow_mut();

    if uKey.as_deref() == Some(userKey) {
        *uKey = None;
    }
}

pub fn isTaken(zr: &ZRender, resourceKey: &str) -> bool {
    debug_assert_eq!(resourceKey, "globalPan");
    zr.inner::<InteractionMutexResource>().globalPan.borrow().is_some()
}

/// payload: {
///     type: 'takeGlobalCursor',
///     key: 'dataZoomSelect', or 'brush', or ...,
///         If no userKey, release global cursor.
/// }
// TODO: SELF REGISTERED. (upstream registers at import; here the callers install it, see `install`.)
pub fn install() {
    registerAction(ActionInfo::new("takeGlobalCursor", |_, _, _| None).event("globalCursorTaken"));
}

// Ported from echarts/src/component/axisPointer/globalListener.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{Str, Value};
use zrender::ElementEvent;

use crate::core::Api;

/// `(currTrigger, event, dispatchAction)`. `dispatchAction` is a `Value::Func`, so that the
/// handler can put it into an action payload (see `axisTrigger`); call it with one payload.
pub type Handler = Rc<dyn Fn(&str, Option<&ElementEvent>, &Value)>;

#[derive(Default)]
pub struct Record {
    pub handler: RefCell<Option<Handler>>,
}

/// upstream: `inner(zr)`, kept on the chart's `api.innerStore()` here (the chart and its zr are one to one)
#[derive(Default)]
struct InnerStore {
    initialized: Cell<bool>,
    records: RefCell<Vec<(Str, Option<Rc<Record>>)>>,
}

struct Pendings {
    showTip: RefCell<Vec<Value>>,
    hideTip: RefCell<Vec<Value>>,
}

pub fn register(key: impl Into<Str>, api: &Api, handler: Option<Handler>) {
    // upstream returns early in a node environment; a native host is always interactive.

    let store = api.innerStore().get::<InnerStore>();

    initGlobalListeners(&store, api);

    let record = {
        let mut records = store.records.borrow_mut();
        let key = key.into();
        match records.iter_mut().find(|(known, _)| *known == key) {
            Some((_, slot)) => slot.get_or_insert_with(<_>::default).clone(),
            None => {
                let record = Rc::<Record>::default();
                records.push((key, Some(record.clone())));
                record
            }
        }
    };
    record.handler.replace(handler);
}

fn initGlobalListeners(store: &Rc<InnerStore>, api: &Api) {
    if store.initialized.get() {
        return;
    }

    store.initialized.set(true);

    let zr = api.getZr();
    let useHandler = |eventType: &'static str, cb: Rc<dyn Fn(&Record, &ElementEvent, &Value)>| {
        let api = Rc::downgrade(api);
        let store = store.clone();
        zr.handler.events.on(eventType, move |e: &ElementEvent| {
            let Some(api) = api.upgrade() else { return };
            let (dispatchAction, pendings) = makeDispatchAction(&api);

            // A handler may register or unregister reentrantly: iterate over a copy.
            let records: Vec<Rc<Record>> =
                store.records.borrow().iter().filter_map(|(_, record)| record.clone()).collect();
            for record in records {
                cb(&record, e, &dispatchAction);
            }

            dispatchTooltipFinally(&pendings, &api);
        });
    };

    useHandler("click", Rc::new(|record, e, dispatchAction| doEnter("click", record, e, dispatchAction)));
    useHandler("mousemove", Rc::new(|record, e, dispatchAction| doEnter("mousemove", record, e, dispatchAction)));
    // For example, dataZoom may update series layout while mousewheel,
    // axisPointer and tooltip need to follow that updates, otherwise,
    // highlighted items (by axisPointer) may have no chance to downplay.
    useHandler("mousewheel", Rc::new(|record, e, dispatchAction| doEnter("mousewheel", record, e, dispatchAction)));
    // useHandler('mouseout', onLeave);
    useHandler("globalout", Rc::new(onLeave));
}

fn dispatchTooltipFinally(pendings: &Pendings, api: &Api) {
    let showTip = pendings.showTip.borrow();
    let hideTip = pendings.hideTip.borrow();
    let showLen = showTip.len();
    let hideLen = hideTip.len();

    let mut actuallyPayload: Option<Value> = None;
    if showLen > 0 {
        actuallyPayload = Some(showTip[showLen - 1].clone());
    } else if hideLen > 0 {
        actuallyPayload = Some(hideTip[hideLen - 1].clone());
    }
    if let Some(mut actuallyPayload) = actuallyPayload {
        if let Some(payload) = actuallyPayload.object_mut() {
            payload.set("dispatchAction", Value::Null);
        }
        api.dispatchAction(actuallyPayload);
    }
}

fn onLeave(record: &Record, _e: &ElementEvent, dispatchAction: &Value) {
    callHandler(record, "leave", None, dispatchAction);
}

fn doEnter(currTrigger: &str, record: &Record, e: &ElementEvent, dispatchAction: &Value) {
    callHandler(record, currTrigger, Some(e), dispatchAction);
}

fn callHandler(record: &Record, currTrigger: &str, e: Option<&ElementEvent>, dispatchAction: &Value) {
    // Clone the handler out: it may re-register itself while it runs.
    let handler = record.handler.borrow().clone();
    if let Some(handler) = handler {
        handler(currTrigger, e, dispatchAction);
    }
}

/// (dispatchAction, pendings)
fn makeDispatchAction(api: &Api) -> (Value, Rc<Pendings>) {
    let pendings = Rc::new(Pendings {
        showTip: RefCell::new(Vec::new()),
        hideTip: RefCell::new(Vec::new()),
    });

    // FIXME
    // better approach?
    // 'showTip' and 'hideTip' can be triggered by axisPointer and tooltip,
    // which may be conflict, (axisPointer call showTip but tooltip call hideTip);
    // So we have to add "final stage" to merge those dispatched actions.
    //
    // The function puts itself on the payloads it forwards; it knows itself through
    // a weak slot, which would otherwise be a reference cycle.
    let selfSlot: Rc<RefCell<Option<Weak<dyn Fn(&[Value]) -> Value>>>> = Rc::new(RefCell::new(None));
    let dispatchAction = Value::func({
        let pendings = pendings.clone();
        let selfSlot = selfSlot.clone();
        let api = Rc::downgrade(api);
        move |args: &[Value]| {
            let payload = args.first().cloned().unwrap_or_default();
            let pendingList = match payload.get("type").as_str() {
                Some("showTip") => Some(&pendings.showTip),
                Some("hideTip") => Some(&pendings.hideTip),
                _ => None,
            };
            match pendingList {
                Some(pendingList) => pendingList.borrow_mut().push(payload),
                None => {
                    let mut payload = payload;
                    if let Some(object) = payload.object_mut() {
                        let self_ = selfSlot.borrow().as_ref().and_then(Weak::upgrade);
                        object.set("dispatchAction", self_.map(jsvalue::Func).map(Value::Func).unwrap_or_default());
                    }
                    if let Some(api) = api.upgrade() {
                        api.dispatchAction(payload);
                    }
                }
            }
            Value::Undefined
        }
    });
    let Value::Func(func) = &dispatchAction else { unreachable!() };
    selfSlot.replace(Some(Rc::downgrade(&func.0)));

    (dispatchAction, pendings)
}

pub fn unregister(key: &str, api: &Api) {
    let store = api.innerStore().get::<InnerStore>();
    let mut records = store.records.borrow_mut();
    if let Some((_, record)) = records.iter_mut().find(|(known, _)| *known == *key) {
        *record = None;
    }
}

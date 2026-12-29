// Ported from echarts/src/component/dataZoom/roams.ts — keep in sync with upstream

// Only create one roam controller for each coordinate system.
// one roam controller might be referred by two inside data zoom
// components (for example, one for x and one for y). When user
// pan or zoom, only dispatch one action for those data zoom
// components.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use jsvalue::{Object, Str, Value};
use zrender::ElementEvent;

use crate::component::helper::{
    RoamBehaviorSettings, RoamController, RoamOption, RoamOptionTriggerInfo, RoamOptionZInfo, RoamPointerChecker,
};
use crate::core::{registerUpdateLifecycle, Api, LifecycleEvent, UpdateLifecycleParams};
use crate::model::{ComponentModel, ComponentQuery, GlobalModel};
use crate::util::throttle;

use super::helper::{collectReferCoordSysModelInfo, coordSysOfModel, DataZoomReferCoordSysInfo};
use super::DataZoomGetRangeHandlers;

pub struct DataZoomInfo {
    pub getRange: RefCell<Option<DataZoomGetRangeHandlers>>,
    pub model: Rc<ComponentModel>,
    pub dzReferCoordSysInfo: Rc<DataZoomReferCoordSysInfo>,
}

pub struct CoordSysRecord {
    /// key: dataZoom.uid
    dataZoomInfoMap: RefCell<Option<Vec<(Str, Rc<DataZoomInfo>)>>>,
    model: Rc<ComponentModel>,
    controller: Rc<RoamController>,
    containsPoint: RoamPointerChecker,
    /// upstream: `dispatchAction: Curry1<typeof dispatchAction, ExtensionAPI>`, whose method slot
    /// `throttleUtil.createOrUpdate(coordSysRecord, 'dispatchAction', ...)` replaces. The Rust
    /// throttled call takes no arguments, so `pendingBatch` carries the batch; the last call's
    /// batch wins, exactly as upstream's throttle does with the call arguments.
    dispatchActionOrigin: Rc<dyn Fn()>,
    dispatchActionThrottled: RefCell<Option<Rc<throttle::ThrottledFunction>>>,
    pendingBatch: RefCell<Vec<Value>>,
}

/// upstream: `const inner = makeInner<..., ExtensionAPI>()`
#[derive(Default)]
struct RoamsApiStore {
    /// key: coordSysModel.uid
    coordSysRecordMap: RefCell<Vec<(Str, Rc<CoordSysRecord>)>>,
}

fn inner(api: &Api) -> Rc<RoamsApiStore> {
    api.innerStore().get::<RoamsApiStore>()
}

pub fn setViewInfoToCoordSysRecord(
    api: &Api,
    dataZoomModel: &Rc<ComponentModel>,
    getRange: DataZoomGetRangeHandlers,
) {
    for (_, coordSysRecord) in inner(api).coordSysRecordMap.borrow().iter() {
        if let Some(dataZoomInfoMap) = &*coordSysRecord.dataZoomInfoMap.borrow() {
            if let Some((_, dzInfo)) = dataZoomInfoMap.iter().find(|(uid, _)| *uid == dataZoomModel.uid) {
                dzInfo.getRange.replace(Some(getRange.clone()));
            }
        }
    }
}

pub fn disposeCoordSysRecordIfNeeded(api: &Api, dataZoomModel: &Rc<ComponentModel>) {
    let store = inner(api);
    let coordSysKeyArr: Vec<Str> = store.coordSysRecordMap.borrow().iter().map(|(key, _)| key.clone()).collect();
    for coordSysKey in coordSysKeyArr {
        let coordSysRecord = store
            .coordSysRecordMap
            .borrow()
            .iter()
            .find(|(key, _)| *key == coordSysKey)
            .map(|(_, record)| record.clone());
        let Some(coordSysRecord) = coordSysRecord else {
            continue;
        };
        let mut becameEmpty = false;
        if let Some(dataZoomInfoMap) = &mut *coordSysRecord.dataZoomInfoMap.borrow_mut() {
            let dzUid = &dataZoomModel.uid;
            if let Some(pos) = dataZoomInfoMap.iter().position(|(uid, _)| uid == dzUid) {
                dataZoomInfoMap.remove(pos);
                becameEmpty = dataZoomInfoMap.is_empty();
            }
        }
        if becameEmpty {
            disposeCoordSysRecord(&store, &coordSysRecord);
        }
    }
}

fn disposeCoordSysRecord(store: &RoamsApiStore, coordSysRecord: &Rc<CoordSysRecord>) {
    store.coordSysRecordMap.borrow_mut().retain(|(uid, _)| *uid != coordSysRecord.model.uid);
    coordSysRecord.controller.dispose();
}

fn createCoordSysRecord(api: &Api, coordSysModel: &Rc<ComponentModel>) -> Rc<CoordSysRecord> {
    // These init props will never change after record created.
    let coordSysRecord = Rc::new_cyclic(|this: &Weak<CoordSysRecord>| {
        let containsPointChecker: RoamPointerChecker = {
            let (coordSysModel, api) = (coordSysModel.clone(), Rc::downgrade(api));
            Rc::new(move |e, x, y| api.upgrade().is_some_and(|api| containsPoint(&api, &coordSysModel, e, x, y)))
        };
        let dispatchActionOrigin: Rc<dyn Fn()> = {
            let this = this.clone();
            let api = Rc::downgrade(api);
            Rc::new(move || {
                if let (Some(coordSysRecord), Some(api)) = (this.upgrade(), api.upgrade()) {
                    dispatchAction(&api, coordSysRecord.pendingBatch.take());
                }
            })
        };
        CoordSysRecord {
            model: coordSysModel.clone(),
            containsPoint: containsPointChecker,
            dispatchActionOrigin,
            dispatchActionThrottled: RefCell::new(None),
            pendingBatch: RefCell::new(Vec::new()),
            dataZoomInfoMap: RefCell::new(None),
            // Must not do anything depends on coordSysRecord outside the event handler here,
            // because coordSysRecord not completed yet.
            controller: RoamController::new(&api.getZr()),
        }
    });

    for eventName in ["pan", "zoom", "scrollMove"] {
        let recordWeak = Rc::downgrade(&coordSysRecord);
        coordSysRecord.controller.events.on(eventName, move |event| {
            let Some(coordSysRecord) = recordWeak.upgrade() else {
                return;
            };
            let mut batch: Vec<Value> = Vec::new();

            if let Some(dataZoomInfoMap) = &*coordSysRecord.dataZoomInfoMap.borrow() {
                for (_, dzInfo) in dataZoomInfoMap {
                    // Check whether the behaviors (zoomOnMouseWheel, moveOnMouseMove,
                    // moveOnMouseWheel, ...) enabled.
                    let behavior = {
                        let option = dzInfo.model.option();
                        RoamBehaviorSettings {
                            zoomOnMouseWheel: option.get("zoomOnMouseWheel").clone(),
                            moveOnMouseMove: option.get("moveOnMouseMove").clone(),
                            moveOnMouseWheel: option.get("moveOnMouseWheel").clone(),
                        }
                    };
                    if !event.isAvailableBehavior.as_ref().is_some_and(|isAvailable| isAvailable(&behavior)) {
                        continue;
                    }

                    let getRange = dzInfo.getRange.borrow().clone();
                    let range = getRange.and_then(|handlers| {
                        let method = match eventName {
                            "pan" => handlers.pan,
                            "zoom" => handlers.zoom,
                            _ => handlers.scrollMove,
                        };
                        method(
                            &dzInfo.dzReferCoordSysInfo,
                            &coordSysRecord.model.mainType,
                            &coordSysRecord.controller,
                            event,
                        )
                    });

                    if !dzInfo.model.getShallowIgnoreParent("disabled", true).truthy() {
                        if let Some(range) = range {
                            let mut item = Object::new();
                            item.set("dataZoomId", dzInfo.model.id.clone());
                            item.set("start", range[0]);
                            item.set("end", range[1]);
                            batch.push(item.into());
                        }
                    }
                }
            }

            if !batch.is_empty() {
                // upstream: `coordSysRecord.dispatchAction(batch)`
                coordSysRecord.pendingBatch.replace(batch);
                let throttled = coordSysRecord.dispatchActionThrottled.borrow().clone();
                match throttled {
                    Some(throttled) => throttled.call(),
                    None => (coordSysRecord.dispatchActionOrigin)(),
                }
            }
        });
    }

    coordSysRecord
}

/// This action will be throttled.
fn dispatchAction(api: &Api, batch: Vec<Value>) {
    if !api.isDisposed() {
        let mut payload = Object::new();
        payload.set("type", "dataZoom");
        let mut animation = Object::new();
        animation.set("easing", "cubicOut");
        animation.set("duration", 100.0);
        payload.set("animation", animation);
        payload.set("batch", batch);
        api.dispatchAction(payload.into());
    }
}

fn containsPoint(api: &Api, coordSysModel: &Rc<ComponentModel>, _e: &ElementEvent, x: f64, y: f64) -> bool {
    coordSysOfModel(api, coordSysModel).is_some_and(|coordinateSystem| coordinateSystem.containPoint([x, y]))
}

/// Merge roamController settings when multiple dataZooms share one roamController.
fn mergeControllerParams(
    dataZoomInfoMap: &[(Str, Rc<DataZoomInfo>)],
    coordSysRecord: &Rc<CoordSysRecord>,
    api: &Api,
) -> (Value, RoamOption) {
    let mut controlType = Value::Undefined;
    // DO NOT use reserved word (true, false, undefined) as key literally. Even if encapsulated
    // as string, it is probably revert to reserved word by compress tool. See #7411.
    // (Upstream keys a lookup table with a 'type_' prefix; matched on the value here.)
    fn typePriority(controlType: &Value) -> i32 {
        match controlType {
            Value::Bool(true) => 2,
            Value::Str(move_) if &**move_ == "move" => 1,
            Value::Bool(false) => 0,
            _ => -1,
        }
    }
    let mut preventDefaultMouseMove = true;
    let mut cursorGrab: Option<Str> = None;
    let mut cursorGrabbing: Option<Str> = None;

    for (_, dataZoomInfo) in dataZoomInfoMap {
        let dataZoomModel = &dataZoomInfo.model;
        let oneType: Value = if dataZoomModel.getShallowIgnoreParent("disabled", true).truthy() {
            Value::Bool(false)
        } else if dataZoomModel.getShallowIgnoreParent("zoomLock", true).truthy() {
            "move".into()
        } else {
            Value::Bool(true)
        };
        if typePriority(&oneType) > typePriority(&controlType) {
            controlType = oneType;
        }

        // Prevent default move event by default. If one false, do not prevent. Otherwise
        // users may be confused why it does not work when multiple insideZooms exist.
        preventDefaultMouseMove =
            preventDefaultMouseMove && dataZoomModel.getShallowIgnoreParent("preventDefaultMouseMove", true).truthy();

        // Intuitively, use the last declared setting in ec option when this axis is covered
        // by multiple `dataZoom`s.
        let grab = dataZoomModel.getShallowIgnoreParent("cursorGrab", true);
        if !grab.is_nullish() {
            cursorGrab = Some(grab.to_js_string().into());
        }
        let grabbing = dataZoomModel.getShallowIgnoreParent("cursorGrabbing", true);
        if !grabbing.is_nullish() {
            cursorGrabbing = Some(grabbing.to_js_string().into());
        }
    }

    let mut opt = RoamOption::new(
        RoamOptionZInfo { component: coordSysRecord.model.clone(), z2: None },
        RoamOptionTriggerInfo {
            roamTrigger: Value::Null,
            isInSelf: coordSysRecord.containsPoint.clone(),
            isInClip: None,
        },
        api.clone(),
    );
    // RoamController will enable all of these functionalities,
    // and the final behavior is determined by its event listener
    // provided by each inside zoom.
    opt.zoomOnMouseWheel = Value::Bool(true);
    opt.moveOnMouseMove = Value::Bool(true);
    opt.moveOnMouseWheel = Value::Bool(true);
    opt.preventDefaultMouseMove = Some(preventDefaultMouseMove);
    opt.cursorGrab = cursorGrab;
    opt.cursorGrabbing = cursorGrabbing;

    (controlType, opt)
}

pub fn installDataZoomRoamProcessor() {
    registerUpdateLifecycle(LifecycleEvent::CoordsysAftercreate, dataZoomRoamProcessor);
}

fn dataZoomRoamProcessor(ecModel: &Rc<GlobalModel>, api: &Api, _params: &UpdateLifecycleParams) {
    let store = inner(api);

    // `coordSysRecordMap` always exists (because it holds the `roam controller`, which should
    // better not re-create each time), but clear `dataZoomInfoMap` each round of the workflow.
    for (_, coordSysRecord) in store.coordSysRecordMap.borrow().iter() {
        coordSysRecord.dataZoomInfoMap.replace(None);
    }

    for dataZoomModel in ecModel.queryComponents(&ComponentQuery {
        mainType: "dataZoom".into(),
        subType: Some("inside".into()),
        ..ComponentQuery::default()
    }) {
        let dzReferCoordSysWrap = collectReferCoordSysModelInfo(&dataZoomModel);

        for dzCoordSysInfo in dzReferCoordSysWrap.infoList {
            let coordSysUid = dzCoordSysInfo.model.uid.clone();
            let coordSysRecord = {
                let found = store
                    .coordSysRecordMap
                    .borrow()
                    .iter()
                    .find(|(uid, _)| *uid == coordSysUid)
                    .map(|(_, record)| record.clone());
                match found {
                    Some(coordSysRecord) => coordSysRecord,
                    None => {
                        let coordSysRecord = createCoordSysRecord(api, &dzCoordSysInfo.model);
                        store.coordSysRecordMap.borrow_mut().push((coordSysUid.clone(), coordSysRecord.clone()));
                        coordSysRecord
                    }
                }
            };

            let mut dataZoomInfoMapRef = coordSysRecord.dataZoomInfoMap.borrow_mut();
            let dataZoomInfoMap = dataZoomInfoMapRef.get_or_insert_with(Vec::new);
            // Notice these props might be changed each time for a single dataZoomModel.
            let dzInfo = Rc::new(DataZoomInfo {
                dzReferCoordSysInfo: dzCoordSysInfo.clone(),
                model: dataZoomModel.clone(),
                getRange: RefCell::new(None),
            });
            match dataZoomInfoMap.iter_mut().find(|(uid, _)| *uid == dataZoomModel.uid) {
                Some((_, existing)) => *existing = dzInfo,
                None => dataZoomInfoMap.push((dataZoomModel.uid.clone(), dzInfo)),
            }
        }
    }

    // (1) Merge dataZoom settings for each coord sys and set to the roam controller.
    // (2) Clear coord sys if not referred by any dataZoom.
    let records: Vec<Rc<CoordSysRecord>> =
        store.coordSysRecordMap.borrow().iter().map(|(_, record)| record.clone()).collect();
    for coordSysRecord in records {
        let firstDzInfo = coordSysRecord
            .dataZoomInfoMap
            .borrow()
            .as_ref()
            .and_then(|dataZoomInfoMap| dataZoomInfoMap.first().map(|(_, dzInfo)| dzInfo.clone()));

        let Some(firstDzInfo) = firstDzInfo else {
            disposeCoordSysRecord(&store, &coordSysRecord);
            continue;
        };

        let (controlType, opt) = {
            let dataZoomInfoMapRef = coordSysRecord.dataZoomInfoMap.borrow();
            mergeControllerParams(dataZoomInfoMapRef.as_ref().expect("checked just above"), &coordSysRecord, api)
        };
        coordSysRecord.controller.enable(controlType, opt);

        let existing = coordSysRecord.dispatchActionThrottled.borrow().clone();
        let updated = throttle::createOrUpdate(
            existing.as_ref(),
            coordSysRecord.dispatchActionOrigin.clone(),
            firstDzInfo.model.getShallowIgnoreParent("throttle", true).to_number(),
            throttle::ThrottleType::FixRate,
        );
        coordSysRecord.dispatchActionThrottled.replace(updated);
    }
}

// Ported from echarts/src/component/helper/roamHelper.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::BoundingRect;
use zrender::El;

use super::{RoamController, RoamOption, RoamOptionTriggerInfo, RoamOptionZInfo, RoamPointerChecker};
use crate::coord::view::{
    getOwnRoamViewCoordSys, ownRoamModelCoordSysUpdateInAction, ownRoamViewUpdateDirectlyInAction,
    useLegacyViewCoordSysCenterBase, viewCoordSysSetBoundingRect, viewCoordSysSetRoamOptionFromModel,
    viewCoordSysSetViewRect, View,
};
use crate::core::{registerAction, ActionInfo, Api};
use crate::model::ComponentModel;
use crate::util::graphic::payloadDisableAnimation;
use crate::util::model::makeQueryConditionKindA;
use crate::util::types::{COMPONENT_MAIN_TYPE_SERIES, ROAM_ACTION_TYPE_SUFFIX};

/// An abstraction for some similar impl in roaming.
///
/// Require action like `registerRoamActionSimply`.
///
/// `isInSelf`: Can use `createIsInSelfByPointerCheckerEl`
/// `extraOnRoam` gets `"zoom"` or `"pan"`.
#[allow(clippy::too_many_arguments)]
pub fn updateRoamControllerSimply(
    componentOrSeries: &Rc<ComponentModel>,
    api: &Api,
    controller: &Rc<RoamController>,
    isInSelf: RoamPointerChecker,
    clipRect: Option<BoundingRect>,
    extraOnRoam: Option<Rc<dyn Fn(&str)>>,
    roamTypeDefault: Value,
    geoBackwardCompat: bool,
) {
    let coordSys = getOwnRoamViewCoordSys(componentOrSeries);
    if coordSys.is_none() {
        controller.disable();
        return;
    }

    controller.enable(
        // NOTE:
        //  If roamTypeDefault is null/undefined, roamType will be set as true.
        // PENDING:
        //  In MapSeries case, it has long been retrieving `roam` option from the first MapSeries
        //  that are not filtered out by a legend. But that requires `roam: true` to be set in all
        //  MapSeries option, otherwise if a legend hides the `roam: true` MapSeries, the map can
        //  not be roamed unexpectedly.
        componentOrSeries.get("roam").or(roamTypeDefault),
        RoamOption::new(
            RoamOptionZInfo { component: componentOrSeries.clone(), z2: None },
            RoamOptionTriggerInfo {
                roamTrigger: componentOrSeries.get("roamTrigger"),
                isInSelf,
                isInClip: Some(Rc::new(move |_e, x, y| clipRect.is_none_or(|clipRect| clipRect.contain(x, y)))),
            },
            api.clone(),
        ),
    );

    // (The listeners must not own the chart: they keep a `Weak` of the api.)
    let weakApi = Rc::downgrade(api);
    let componentOrSeries = componentOrSeries.clone();
    let dispatchAction: Rc<dyn Fn(Object)> = Rc::new(move |extra: Object| {
        let Some(api) = weakApi.upgrade() else { return };
        let mainType = &componentOrSeries.mainType;
        let mut payload = extra;
        payload.set(
            "type",
            makeViewCoordSysActionType(mainType, &componentOrSeries.subType, ROAM_ACTION_TYPE_SUFFIX),
        );
        payloadDisableAnimation(&mut payload);
        if geoBackwardCompat {
            payload.set("componentType", mainType.clone());
        }
        // Like `seriesId`, `geoId`.
        payload.set(Str::from(format!("{mainType}Id")), componentOrSeries.id.clone());

        api.dispatchAction(payload.into());
    });

    controller.events.off(Some("pan"), None);
    controller.events.off(Some("zoom"), None);
    // NOTICE: 'pan' and 'zoom' listener should do nothing except `api.dispatchAction`,
    // the rest logic should be performed in the action handler and `updateTransform`;
    // otherwise, it can cause inconsistency if users trigger this action explicitly.
    {
        let extraOnRoam = extraOnRoam.clone();
        let dispatchAction = dispatchAction.clone();
        controller.events.on("pan", move |event| {
            if let Some(extraOnRoam) = &extraOnRoam {
                extraOnRoam("pan");
            }
            dispatchAction(obj! {
                dx: event.dx,
                dy: event.dy,
            });
        });
    }
    controller.events.on("zoom", move |event| {
        if let Some(extraOnRoam) = &extraOnRoam {
            extraOnRoam("zoom");
        }
        dispatchAction(obj! {
            zoom: event.scale,
            originX: event.originX,
            originY: event.originY,
        });
    });
}

pub fn createIsInSelfByPointerCheckerEl(pointerCheckerEl: &El) -> RoamPointerChecker {
    let pointerCheckerEl = pointerCheckerEl.clone();
    Rc::new(move |_e, x, y| {
        let mut tmpRectCII = pointerCheckerEl.getBoundingRect();
        tmpRectCII.applyTransform(pointerCheckerEl.getComputedTransform().as_ref());
        tmpRectCII.contain(x, y)
    })
}

/// `subType`: empty if there is none.
pub fn registerRoamActionSimply(mainType: &'static str, subType: &'static str) {
    let actionType = makeViewCoordSysActionType(mainType, subType, ROAM_ACTION_TYPE_SUFFIX);

    registerAction(
        ActionInfo::new(actionType, move |payload, ecModel, api| {
            let condition = makeQueryConditionKindA(payload, mainType, subType);
            for componentOrSeries in ecModel.queryComponents(&condition) {
                ownRoamModelCoordSysUpdateInAction(payload, &componentOrSeries, &[]);
                ownRoamViewUpdateDirectlyInAction(payload, &componentOrSeries, ecModel, api);
            }
            None
        })
        // If `mainType` is a coord sys, 'update:' should be 'updateTransform' to
        // broadcast the update. But currently there is no such case required.
        // If 'updateTransform' is used, the owner of VIEW_COORD_SYS update firstly
        // in the action handler as follows, and then series and components laid
        // out on this VIEW_COORD_SYS update in `View['updateTransform']`.
        .update("none"),
    );
}

fn makeViewCoordSysActionType(mainType: &str, subType: &str, suffix: &str) -> Str {
    // e.g. 'treeRoam', 'sankeyRoam', 'geoRoam'
    let base = if mainType != COMPONENT_MAIN_TYPE_SERIES {
        mainType
    } else if subType == "map" {
        "geo" // Historical setting.
    } else {
        subType
    };
    format!("{base}{suffix}").into()
}

pub fn isRoamPayloadHasZoom(payload: &Value) -> bool {
    !payload.get("zoom").is_nullish()
}

/// `x`, `y`, `width`, `height`: VIEW_COORD_SYS DataRect init.
/// `viewRect`: VIEW_COORD_SYS ViewRect init.
///  Use DataRect by default, which means DataRect is in pixel space.
#[allow(clippy::too_many_arguments)]
pub fn createViewCoordSysSimply(
    componentOrSeries: &Rc<ComponentModel>,
    api: &Api,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    viewRect: Option<BoundingRect>,
) -> Rc<View> {
    let viewCoordSys = View::new(false, useLegacyViewCoordSysCenterBase(&componentOrSeries.ecModel(), api));

    viewCoordSysSetBoundingRect(&viewCoordSys, x, y, width, height);

    match viewRect {
        Some(viewRect) => viewCoordSysSetViewRect(&viewCoordSys, viewRect.x, viewRect.y, viewRect.width, viewRect.height),
        None => viewCoordSysSetViewRect(&viewCoordSys, x, y, width, height),
    }

    viewCoordSysSetRoamOptionFromModel(&viewCoordSys, componentOrSeries);

    viewCoordSys
}

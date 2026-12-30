// Ported from echarts/src/component/helper/cursorHelper.ts — keep in sync with upstream

use zrender::ElementEvent;

use crate::core::Api;
use crate::model::ComponentModel;
use crate::util::graphic::retrieveZInfo;

const IRRELEVANT_EXCLUDES: [&str; 3] = ["axisPointer", "tooltip", "brush"];

/// Used on roam/brush triggering determination.
/// This is to avoid that: mouse clicking on an elements that is over geo or graph,
/// but roam is triggered unexpectedly.
pub fn onIrrelevantElement(e: &ElementEvent, api: &Api, targetComponent: &ComponentModel) -> bool {
    let eventElComponent = e.topTarget.as_ref().and_then(|topTarget| api.getComponentByElement(topTarget));

    let Some(eventElComponent) = eventElComponent else { return false };
    if std::ptr::eq(&*eventElComponent, targetComponent)
        || IRRELEVANT_EXCLUDES.contains(&&*eventElComponent.mainType)
    {
        return false;
    }

    // At present the `true` return is conservative. That is, the caller, such as a RoamController,
    // is more likely to get a `false` return and start a roam behavior, becuase even if the
    // `model.coordinateSystem` does not exist, the `e.topTarget` may be also a relevant element,
    // such as axis split line/area or series elements, where roam should be available. Otherwise,
    // if a dataZoom-served cartesian is full of series elements, the dataZoom-roaming can hardly
    // be triggered.
    let eventElCoordSys = eventElComponent.coordinateSystem();
    // If eventElComponent is axisModel, it works only if it is injected with coordinateSystem.
    let Some(eventElCoordSys) = eventElCoordSys else { return false };
    if eventElCoordSys.model().is_some_and(|model| std::ptr::eq(&*model, targetComponent)) {
        return false;
    }

    // e.g., if a cartesian is covered by a graph, the graph has a higher presedence in roam.
    // A potential bad case is that RoamController does not prevent the cartesian from handling zr
    // event, such as click and hovering, but it's fine so far.
    // Aslo be conservative, if equals, return false.
    let eventElCmptZInfo = retrieveZInfo(&eventElComponent);
    let targetCmptZInfo = retrieveZInfo(targetComponent);
    let diff = if eventElCmptZInfo[1] - targetCmptZInfo[1] != 0.0 {
        eventElCmptZInfo[1] - targetCmptZInfo[1]
    } else {
        eventElCmptZInfo[0] - targetCmptZInfo[0]
    };
    if diff <= 0.0 {
        return false;
    }

    true
}

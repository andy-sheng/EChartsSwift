// Ported from echarts/src/component/timeline/timelineAction.ts — keep in sync with upstream

use jsvalue::{obj, Value};

use super::timelineModel::{getCurrentIndex, getPlayState, isIndexMax, setCurrentIndex, setPlayState};
use crate::core::{registerAction, ActionInfo};
use crate::model::ResetOptionType;
use crate::util::model::{convertOptionIdName, normalizeToArray};

pub(super) fn installTimelineAction() {
    let timelineChange = ActionInfo::new("timelineChange", |payload, ecModel, api| {
        // (Upstream fails if there is no timeline.)
        let timelineModel = ecModel.getComponent("timeline", None)?;
        let currentIndex = payload.get("currentIndex");
        if !currentIndex.is_nullish() {
            setCurrentIndex(&timelineModel, Some(currentIndex.to_number()));

            if !timelineModel.getIgnoreParent("loop").truthy() && isIndexMax(&timelineModel) && getPlayState(&timelineModel) {
                setPlayState(&timelineModel, false);

                // The timeline has played to the end, trigger event
                api.dispatchAction(obj! { type: "timelinePlayChange", playState: false, from: payload.get("from").clone() }.into());
            }
        }

        // Set normalized currentIndex to payload.
        let replaceMerge = normalizeToArray(&timelineModel.getIgnoreParent("replaceMerge"));
        let replaceMerge: Vec<_> = replaceMerge.iter().filter_map(convertOptionIdName).collect();
        ecModel.resetOption(ResetOptionType::Timeline, &replaceMerge);

        let mut event = obj! { currentIndex: getCurrentIndex(&timelineModel) };
        event.defaults(payload.as_object()?);
        Some(event)
    });
    registerAction(timelineChange.event("timelineChanged").update("prepareAndUpdate"));

    let timelinePlayChange = ActionInfo::new("timelinePlayChange", |payload, ecModel, _| {
        let playState: &Value = payload.get("playState");
        if let Some(timelineModel) = ecModel.getComponent("timeline", None).filter(|_| !playState.is_nullish()) {
            setPlayState(&timelineModel, playState.truthy());
        }
        None
    });
    registerAction(timelinePlayChange.event("timelinePlayChanged").update("update"));
}

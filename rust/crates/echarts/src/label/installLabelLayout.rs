// Ported from echarts/src/label/installLabelLayout.ts — keep in sync with upstream

use super::LabelManager;
use crate::core::{registerUpdateLifecycle, LifecycleEvent};

pub fn installLabelLayout() {
    registerUpdateLifecycle(LifecycleEvent::SeriesBeforeupdate, |_, api, _| {
        // TODO api provide an namespace that can save stuff per instance
        api.innerStore().get::<LabelManager>().clearLabels();
    });

    registerUpdateLifecycle(LifecycleEvent::SeriesLayoutlabels, |_, api, params| {
        let labelManager = api.innerStore().get::<LabelManager>();

        for series in &params.updatedSeries {
            if let Some(chartView) = api.getViewOfModel(series) {
                labelManager.addLabelsOfSeries(&chartView);
            }
        }
        labelManager.updateLayoutConfig(api);
        labelManager.layout(api);
        labelManager.processLabelsOverall(params.remain);
    });
}

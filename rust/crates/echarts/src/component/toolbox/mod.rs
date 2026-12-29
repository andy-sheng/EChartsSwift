// Ported from echarts/src/component/toolbox/install.ts — keep in sync with upstream

pub mod feature;
pub mod featureManager;

#[path = "ToolboxModel.rs"]
mod toolbox_model;
#[path = "ToolboxView.rs"]
mod toolbox_view;

use feature::{DataViewFeature, DataZoomFeature, MagicType, RestoreOption, SaveAsImage};
use featureManager::{registerFeature, ToolboxFeatureCtor};
use toolbox_model::ToolboxModel;
use toolbox_view::ToolboxView;

use crate::component::dataZoom::installDataZoomSelect;
use crate::component::helper::interactionMutex;
use crate::model::{registerClass, ComponentClass, LayoutMode};
use crate::view::registerComponentView;

pub fn install() {
    registerClass(ComponentClass {
        type_: "toolbox".into(),
        dependencies: &[],
        layoutMode: Some(LayoutMode { ignoreSize: [true, true] }),
        defaultOption: include_str!("../../defaults/toolbox.json"),
        hooks: || Box::new(ToolboxModel),
    });
    registerComponentView("toolbox", || Box::new(ToolboxView::default()));

    registerFeature(
        "saveAsImage",
        ToolboxFeatureCtor { new: || Box::new(SaveAsImage), getDefaultOption: SaveAsImage::getDefaultOption },
    );
    registerFeature(
        "magicType",
        ToolboxFeatureCtor { new: || Box::new(MagicType), getDefaultOption: MagicType::getDefaultOption },
    );
    registerFeature(
        "dataView",
        ToolboxFeatureCtor {
            new: || Box::new(DataViewFeature::default()),
            getDefaultOption: DataViewFeature::getDefaultOption,
        },
    );
    registerFeature(
        "dataZoom",
        ToolboxFeatureCtor {
            new: || Box::new(DataZoomFeature::default()),
            getDefaultOption: DataZoomFeature::getDefaultOption,
        },
    );
    registerFeature(
        "restore",
        ToolboxFeatureCtor { new: || Box::new(RestoreOption), getDefaultOption: RestoreOption::getDefaultOption },
    );

    // (Upstream registers these when the modules are imported.)
    feature::installMagicType();
    feature::installDataView();
    feature::installRestore();
    feature::installDataZoom();
    interactionMutex::install();

    crate::extension::install(&[installDataZoomSelect]);
}

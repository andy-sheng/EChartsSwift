// Ported from echarts/src/coord/polar/PolarModel.ts — keep in sync with upstream

use std::rc::Rc;

use crate::model::ComponentModel;

pub const COORD_SYS_TYPE_POLAR: &str = "polar";
pub const COMPONENT_TYPE_POLAR: &str = COORD_SYS_TYPE_POLAR;

/// @param axisType 'angleAxis' or 'radiusAxis'
pub fn findAxisModel(polarModel: &Rc<ComponentModel>, axisType: &str) -> Option<Rc<ComponentModel>> {
    let mut foundAxisModel = None;

    polarModel.ecModel().eachComponent(axisType, |axisModel, _| {
        if axisModel.getCoordSysModel().is_some_and(|coordSysModel| Rc::ptr_eq(&coordSysModel, polarModel)) {
            foundAxisModel = Some(axisModel.clone());
        }
    });
    foundAxisModel
}

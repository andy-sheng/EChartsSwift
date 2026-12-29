// Ported from echarts/src/component/axis/ParallelAxisView.ts — keep in sync with upstream
//!
//! TODO: `_brushController`, with `_refreshBrushController`, `_onBrush` and `getCoverInfoList`, when
//! `component/helper/BrushController` and `brushHelper` are ported: the areas of the axis can not be selected with the
//! mouse, and the areas that the action `axisAreaSelect` has selected are not painted.

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::Value;
use zrender::graphic::Group;
use zrender::El;

use super::{AxisBuilder, AxisBuilderAxisPartMap, AxisBuilderBuildExtraParams, AxisBuilderCfg};
use crate::coord::parallel::{getAreaSelectStyle, parallelOf, COMPONENT_TYPE_PARALLEL};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::graphic::groupTransition;
use crate::util::model::makeQueryConditionKindA;
use crate::view::{View, ViewHooks};

#[derive(Default)]
pub struct ParallelAxisView {
    _axisGroup: RefCell<Option<El>>,
}

impl ViewHooks for ParallelAxisView {
    fn render(
        &self, this: &Rc<View>, axisModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, _: &Api, payload: &Value,
    ) {
        if fromAxisAreaSelect(axisModel, ecModel, payload) {
            return;
        }

        this.group.removeAll();

        let axisGroup = Group::new();
        let oldAxisGroup = self._axisGroup.replace(Some(axisGroup.clone()));
        this.group.add(&axisGroup);

        if !axisModel.get("show").truthy() {
            return;
        }

        let coordSysModel = getCoordSysModel(axisModel, ecModel);
        // (Upstream throws an error if there is no such component.)
        let Some(coordSys) = coordSysModel.and_then(|coordSysModel| parallelOf(&coordSysModel)) else { return };
        let Some(axis) = axisModel.axis() else { return };

        let areaSelectStyle = getAreaSelectStyle(axisModel);
        let areaWidth = areaSelectStyle.at("width").as_f64();

        let axisLayout = coordSys.getAxisLayout(&axis.dim);

        let builderOpt = AxisBuilderCfg {
            strokeContainThreshold: areaWidth,
            position: axisLayout.position,
            rotation: axisLayout.rotation,
            axisNameAvailableWidth: Some(axisLayout.axisNameAvailableWidth),
            axisLabelShow: Some(axisLayout.axisLabelShow),
            nameTruncateMaxWidth: axisLayout.nameTruncateMaxWidth,
            tickDirection: Some(axisLayout.tickDirection),
            labelDirection: Some(axisLayout.labelDirection),
            ..Default::default()
        };

        let axisBuilder = AxisBuilder::new(axisModel, builderOpt, None);

        axisBuilder.build(AxisBuilderAxisPartMap::ALL, AxisBuilderBuildExtraParams::default());

        axisGroup.add(&axisBuilder.group);

        groupTransition(oldAxisGroup.as_ref(), Some(&axisGroup), &**axisModel);
    }
}

fn fromAxisAreaSelect(axisModel: &Rc<ComponentModel>, ecModel: &GlobalModel, payload: &Value) -> bool {
    payload.get("type").is("axisAreaSelect")
        && ecModel
            .queryComponents(&makeQueryConditionKindA(payload, "parallelAxis", ""))
            .first()
            .is_some_and(|found| Rc::ptr_eq(found, axisModel))
}

fn getCoordSysModel(axisModel: &ComponentModel, ecModel: &GlobalModel) -> Option<Rc<ComponentModel>> {
    let parallelIndex = axisModel.get("parallelIndex").as_f64().map(|index| index as usize);
    ecModel.getComponent(COMPONENT_TYPE_PARALLEL, parallelIndex)
}

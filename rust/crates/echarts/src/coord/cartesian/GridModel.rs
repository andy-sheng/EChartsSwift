// Ported from echarts/src/coord/cartesian/GridModel.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Object, Value};

use super::Grid;
use crate::model::{ComponentHooks, ComponentModel, GlobalModel, LayoutMode};
use crate::util::layout::{getLayoutParams, mergeLayoutParam};

// For backward compatibility, do not use a margin. Although the labels might touch the edge of
// the canvas, the chart canvas probably does not have an border or a different background color within a page.
pub(super) fn OUTER_BOUNDS_DEFAULT() -> Object {
    obj! { left: 0.0, right: 0.0, top: 0.0, bottom: 0.0 }
}
pub(super) const OUTER_BOUNDS_CLAMP_DEFAULT: [&str; 2] = ["25%", "25%"];

pub const COORD_SYS_TYPE_CARTESIAN_2D: &str = "cartesian2d";

#[derive(Default)]
pub(super) struct GridModelProps {
    pub coordinateSystem: RefCell<Option<Rc<Grid>>>,
}

/// `gridModel.coordinateSystem`
pub fn gridOfModel(gridModel: &ComponentModel) -> Option<Rc<Grid>> {
    gridModel.inner::<GridModelProps>().coordinateSystem.borrow().clone()
}

/// The grid in which an axis is
pub fn gridOfAxisModel(axisModel: &ComponentModel) -> Option<Rc<Grid>> {
    gridOfModel(&*axisModel.getCoordSysModel()?)
}

pub struct GridModelHooks;

fn mergeOuterBounds(this: &ComponentModel, newOuterBounds: &Object) {
    this.updateOption(|option| {
        if let Some(outerBounds) = option.get_mut("outerBounds").and_then(Value::object_mut) {
            mergeLayoutParam(outerBounds, newOuterBounds, LayoutMode::default());
        }
    });
}

impl ComponentHooks for GridModelHooks {
    fn mergeDefaultAndTheme(&self, this: &Rc<ComponentModel>, ecModel: &GlobalModel) {
        let outerBoundsCp = getLayoutParams(this.option().get("outerBounds"));

        this.superMergeDefaultAndTheme(ecModel);

        mergeOuterBounds(this, &outerBoundsCp);
    }

    fn mergeOption(&self, this: &Rc<ComponentModel>, newOption: &Value, ecModel: &Rc<GlobalModel>) {
        this.superMergeOption(newOption, ecModel);

        if let Some(newOuterBounds) = newOption.get("outerBounds").as_object() {
            mergeOuterBounds(this, newOuterBounds);
        }
    }
}

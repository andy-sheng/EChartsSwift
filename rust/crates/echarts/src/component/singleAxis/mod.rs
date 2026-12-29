// Ported from echarts/src/component/singleAxis/install.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;

use crate::axisModelCreator;
use crate::component::axis::{AxisView, SingleAxisView};
use crate::component::axisPointer::SingleAxisPointer;
use crate::coord::single::singleCreator::createSingle;
use crate::coord::single::{COMPONENT_TYPE_SINGLE_AXIS, COORD_SYS_TYPE_SINGLE, SINGLE_DIMENSIONS};
use crate::core::coordinateSystem::{CoordinateSystemCreator, CoordinateSystemManager};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel, LayoutMode};
use crate::view::{registerComponentView, View, ViewHooks};

struct SingleView;
impl ViewHooks for SingleView {
    fn render(&self, _: &Rc<View>, _: &Rc<ComponentModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value) {}
}

pub fn install() {
    crate::extension::install(&[crate::component::axisPointer::install]);

    AxisView::registerAxisPointerClass("SingleAxisPointer", SingleAxisPointer::new);

    registerComponentView("single", || Box::new(SingleView));

    // Axis
    registerComponentView(COMPONENT_TYPE_SINGLE_AXIS, || Box::<SingleAxisView>::default());

    // (The default options in `defaults` contain those of `SingleAxisModel` of upstream.)
    axisModelCreator!("single", Some(LayoutMode::default()));

    CoordinateSystemManager::register(
        COORD_SYS_TYPE_SINGLE,
        CoordinateSystemCreator { create: createSingle, dimensions: &SINGLE_DIMENSIONS, dimensionTypes: &[] },
    );
}

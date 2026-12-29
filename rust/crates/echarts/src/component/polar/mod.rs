// Ported from echarts/src/component/polar/install.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;

use crate::axisModelCreator;
use crate::component::axis::{AngleAxisView, AxisView, RadiusAxisView};
use crate::component::axisPointer::PolarAxisPointer;
use crate::coord::polar::polarCreator::createPolar;
use crate::coord::polar::{COMPONENT_TYPE_POLAR, COORD_SYS_TYPE_POLAR, POLAR_DIMENSIONS};
use crate::core::coordinateSystem::{CoordinateSystemCreator, CoordinateSystemManager};
use crate::core::{registerLayout, Api, PRIORITY_VISUAL_LAYOUT};
use crate::layout::barCommon::SERIES_TYPE_BAR;
use crate::layout::barPolar::{barLayoutPolarStageHandler, registerBarPolarAxisHandlers};
use crate::model::{registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel};
use crate::view::{registerComponentView, View, ViewHooks};

struct PolarModel;
impl ComponentHooks for PolarModel {}

struct PolarView;
impl ViewHooks for PolarView {
    fn render(&self, _: &Rc<View>, _: &Rc<ComponentModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value) {}
}

pub fn install() {
    crate::extension::install(&[crate::component::axisPointer::install]);

    AxisView::registerAxisPointerClass("PolarAxisPointer", PolarAxisPointer::new);

    CoordinateSystemManager::register(
        COORD_SYS_TYPE_POLAR,
        CoordinateSystemCreator { create: createPolar, dimensions: &POLAR_DIMENSIONS, dimensionTypes: &[] },
    );

    registerClass(ComponentClass {
        type_: COMPONENT_TYPE_POLAR.into(),
        dependencies: &["radiusAxis", "angleAxis"],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/polar.json"),
        hooks: || Box::new(PolarModel),
    });
    registerComponentView(COMPONENT_TYPE_POLAR, || Box::new(PolarView));

    // Model and view for angleAxis and radiusAxis
    // (The default options in `defaults` contain the extra options of upstream.)
    axisModelCreator!("angle", None);
    axisModelCreator!("radius", None);

    registerComponentView("angleAxis", || Box::<AngleAxisView>::default());
    registerComponentView("radiusAxis", || Box::<RadiusAxisView>::default());

    registerLayout(PRIORITY_VISUAL_LAYOUT, barLayoutPolarStageHandler());

    registerBarPolarAxisHandlers(SERIES_TYPE_BAR);
}

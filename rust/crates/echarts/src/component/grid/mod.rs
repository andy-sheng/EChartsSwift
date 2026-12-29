// Ported from echarts/src/component/grid/install.ts and installSimple.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::graphic::shape::RectShape;
use zrender::graphic::Path;

use crate::axisModelCreator;
use crate::component::axis::CartesianAxisView;
use crate::coord::cartesian::{gridOfModel, Grid, GridModelHooks, CARTESIAN_2D_DIMENSIONS, COORD_SYS_TYPE_CARTESIAN_2D};
use crate::core::coordinateSystem::{CoordinateSystemCreator, CoordinateSystemManager};
use crate::core::Api;
use crate::extension::registerPreprocessor;
use crate::model::{registerClass, ComponentClass, ComponentModel, GlobalModel, LayoutMode};
use crate::view::{registerComponentView, View, ViewHooks};

// Grid view
struct GridView;

impl ViewHooks for GridView {
    fn render(
        &self,
        this: &Rc<View>,
        gridModel: &Rc<ComponentModel>,
        _ecModel: &Rc<GlobalModel>,
        _api: &Api,
        _payload: &Value,
    ) {
        this.group.removeAll();
        let Some(grid) = gridOfModel(gridModel).filter(|_| gridModel.get("show").truthy()) else { return };
        let rect = grid.getRect();
        let background =
            Path::new(RectShape { x: rect.x, y: rect.y, width: rect.width, height: rect.height, ..Default::default() });
        let mut style = obj! { fill: gridModel.get("backgroundColor") };
        style.defaults(&gridModel.getItemStyle(&[], None));
        background.setStyle(&style);
        background.silent.set(true);
        background.z2.set(-1.0);
        this.group.add(&background);
    }
}

pub fn install() {
    crate::extension::install(&[installSimple, crate::component::axisPointer::install]);
}

/// Without the axis pointer. The order in which the classes are registered decides the order of the components.
pub fn installSimple() {
    registerComponentView("grid", || Box::new(GridView));
    registerClass(ComponentClass {
        type_: "grid".into(),
        dependencies: &["xAxis", "yAxis"],
        layoutMode: Some(LayoutMode::default()),
        defaultOption: include_str!("../../defaults/grid.json"),
        hooks: || Box::new(GridModelHooks),
    });
    CoordinateSystemManager::register(
        COORD_SYS_TYPE_CARTESIAN_2D,
        CoordinateSystemCreator { create: Grid::create, dimensions: &CARTESIAN_2D_DIMENSIONS, dimensionTypes: &[] },
    );

    axisModelCreator!("x", None);
    axisModelCreator!("y", None);

    registerComponentView("xAxis", || Box::<CartesianAxisView>::default());
    registerComponentView("yAxis", || Box::<CartesianAxisView>::default());

    registerPreprocessor(|option| {
        // Only create grid when need
        if option.at("xAxis").truthy() && option.at("yAxis").truthy() && !option.at("grid").truthy() {
            option.set("grid", obj! {});
        }
    });
}

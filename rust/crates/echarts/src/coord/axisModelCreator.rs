// Ported from echarts/src/coord/axisModelCreator.ts, coord/axisModelCommonMixin.ts and coord/cartesian/AxisModel.ts
// — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{Object, Value};

use super::Axis;
use crate::component::axis::axisBreakHelper::getAxisBreakHelper;
use crate::data::OrdinalMeta;
use crate::model::{ComponentHooks, ComponentModel, GlobalModel};
use crate::util::model::SINGLE_REFERRING;

/// The properties of an axis model, see `ComponentModel::inner`
#[derive(Default)]
struct AxisModelProps {
    axis: RefCell<Option<Rc<Axis>>>,
    __ordinalMeta: RefCell<Option<Rc<OrdinalMeta>>>,
}

/// The methods of an axis model. The default option of its class is already merged with that of its type.
pub struct AxisModelHooks;

impl ComponentHooks for AxisModelHooks {
    fn mergeDefaultAndTheme(&self, this: &Rc<ComponentModel>, ecModel: &GlobalModel) {
        let axisType = &this.subType;
        this.baseMergeDefaultAndTheme(ecModel.getTheme().get([&*format!("{axisType}Axis")]), |option| {
            let type_ = getAxisType(option);
            option.set("type", type_);
        });
    }

    fn optionUpdated(&self, this: &Rc<ComponentModel>, _newCptOption: Option<&Value>, _isInit: bool) {
        if this.option().get("type").is("category") {
            let ordinalMeta = Rc::new(OrdinalMeta::createByAxisModel(this));
            this.inner::<AxisModelProps>().__ordinalMeta.replace(Some(ordinalMeta));
        }
    }
}

impl ComponentModel {
    /// The axis of an axis model
    pub fn axis(&self) -> Option<Rc<Axis>> {
        self.inner::<AxisModelProps>().axis.borrow().clone()
    }

    pub fn setAxis(&self, axis: &Rc<Axis>) {
        self.inner::<AxisModelProps>().axis.replace(Some(axis.clone()));
    }

    /// Should not be called before all of 'getInitailData' finished.
    /// Because categories are collected during initializing data.
    ///
    /// (Upstream's `getCategories(true)` is the option `data`.)
    pub fn getCategories(&self) -> Option<Vec<Value>> {
        // FIXME
        // warning if called before all of 'getInitailData' finished.
        Some(self.getOrdinalMeta()?.categories.borrow().clone())
    }

    pub fn getOrdinalMeta(&self) -> Option<Rc<OrdinalMeta>> {
        if !self.option().get("type").is("category") {
            return None;
        }
        self.inner::<AxisModelProps>().__ordinalMeta.borrow().clone()
    }

    /// Only for a dimension of a matrix, which makes its categories itself
    pub fn setOrdinalMeta(&self, ordinalMeta: &Rc<OrdinalMeta>) {
        self.inner::<AxisModelProps>().__ordinalMeta.replace(Some(ordinalMeta.clone()));
    }

    /// @return upstream: `AxisBreakUpdateResult['breaks']`
    pub fn updateAxisBreaks(&self, payload: &Value) -> Vec<Object> {
        getAxisBreakHelper().map_or_else(Vec::new, |helper| (helper.updateModelAxisBreak)(self, payload))
    }

    pub fn needIncludeZero(&self) -> bool {
        !self.option().get("scale").truthy()
    }

    /// Should be implemented by each axis model if necessary.
    /// @return coordinate system model
    pub fn getCoordSysModel(&self) -> Option<Rc<ComponentModel>> {
        let mainType = match &*self.mainType {
            // A single axis is the component of its own coordinate system.
            "singleAxis" => return self.ecModel().getComponent(&self.mainType, Some(self.componentIndex)),
            "xAxis" | "yAxis" => "grid",
            "angleAxis" | "radiusAxis" => "polar",
            _ => return None,
        };
        self.getReferringComponents(mainType, SINGLE_REFERRING).models.into_iter().next()
    }
}

/// upstream: `getAxisType`, without the option as an object
fn getAxisType(option: &Object) -> Value {
    // Default axis with data is category axis
    option.at("type").clone().or_falsy(if option.at("data").truthy() { "category" } else { "value" })
}

/// The subtype of an axis, see `registerSubTypeDefaulter`
pub fn axisSubTypeDefaulter(option: &Value) -> &'static str {
    match option.get("type").as_str() {
        Some("category") => "category",
        Some("time") => "time",
        Some("log") => "log",
        Some("value") => "value",
        _ if option.get("data").truthy() => "category",
        _ => "value",
    }
}

/// Registers the classes of one kind of axis, one for each type (`AXIS_TYPES`).
///
/// @param $axisName 'x' 'y' 'radius' 'angle' 'parallel' ...
#[macro_export]
macro_rules! axisModelCreator {
    ($axisName:literal, $layoutMode:expr) => {
        $crate::axisModelCreator!(@class $axisName, $layoutMode, "value");
        $crate::axisModelCreator!(@class $axisName, $layoutMode, "category");
        $crate::axisModelCreator!(@class $axisName, $layoutMode, "time");
        $crate::axisModelCreator!(@class $axisName, $layoutMode, "log");
        $crate::model::registerSubTypeDefaulter(
            concat!($axisName, "Axis"),
            $crate::coord::axisModelCreator::axisSubTypeDefaulter,
        );
    };
    (@class $axisName:literal, $layoutMode:expr, $axisType:literal) => {
        $crate::model::registerClass($crate::model::ComponentClass {
            type_: concat!($axisName, "Axis.", $axisType).into(),
            dependencies: &[],
            layoutMode: $layoutMode,
            defaultOption: include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/defaults/", $axisName, "Axis.", $axisType, ".json")),
            hooks: || Box::new($crate::coord::axisModelCreator::AxisModelHooks),
        });
    };
}

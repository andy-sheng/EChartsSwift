// Ported from echarts/src/coord/parallel/ParallelModel.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{Object, Str, Value};

use crate::model::{ComponentHooks, ComponentModel, GlobalModel};

pub const COORD_SYS_TYPE_PARALLEL: &str = "parallel";
pub const COMPONENT_TYPE_PARALLEL: &str = COORD_SYS_TYPE_PARALLEL;

/// upstream: the members of `ParallelModel`
#[derive(Default)]
struct ParallelModelProps {
    /// Each item like: 'dim0', 'dim1', 'dim2', ...
    dimensions: RefCell<Vec<Str>>,

    /// Corresponding to dimensions.
    parallelAxisIndex: RefCell<Vec<usize>>,
}

pub struct ParallelModelHooks;

impl ComponentHooks for ParallelModelHooks {
    fn init(&self, this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
        this.superInit(ecModel);

        self.mergeOption(this, &Object::new().into(), ecModel);
    }

    fn mergeOption(&self, this: &Rc<ComponentModel>, newOption: &Value, _: &Rc<GlobalModel>) {
        if let Some(newOption) = newOption.as_object() {
            this.updateOption(|thisOption| thisOption.merge(newOption, true));
        }

        _initDimensions(this);
    }
}

pub fn getDimensions(this: &ComponentModel) -> Vec<Str> {
    this.inner::<ParallelModelProps>().dimensions.borrow().clone()
}

pub fn getParallelAxisIndex(this: &ComponentModel) -> Vec<usize> {
    this.inner::<ParallelModelProps>().parallelAxisIndex.borrow().clone()
}

/// Whether series or axis is in this coordinate system.
pub fn contains(this: &Rc<ComponentModel>, model: &ComponentModel, ecModel: &GlobalModel) -> bool {
    let parallelIndex = model.get("parallelIndex");
    parallelIndex.as_f64().is_some_and(|parallelIndex| {
        let parallelModel = ecModel.getComponent(COMPONENT_TYPE_PARALLEL, Some(parallelIndex as usize));
        parallelModel.is_some_and(|parallelModel| Rc::ptr_eq(&parallelModel, this))
    })
}

pub fn setAxisExpand(this: &ComponentModel, opt: &Value) {
    let Some(opt) = opt.as_object() else { return };
    this.updateOption(|option| {
        for name in ["axisExpandable", "axisExpandCenter", "axisExpandCount", "axisExpandWidth", "axisExpandWindow"] {
            if let Some(value) = opt.get(name) {
                option.set(name, value.clone());
            }
        }
    });
}

fn _initDimensions(this: &ComponentModel) {
    let mut dimensions = Vec::new();
    let mut parallelAxisIndex = Vec::new();

    this.ecModel().eachComponent("parallelAxis", |axisModel, _| {
        // Can not use this.contains here, because
        // initialization has not been completed yet.
        if axisModel.get("parallelIndex").or_falsy(0.0) != Value::Num(this.componentIndex as f64) {
            return;
        }
        dimensions.push(Str::from(format!("dim{}", axisModel.get("dim").to_js_string())));
        parallelAxisIndex.push(axisModel.componentIndex);
    });

    let props = this.inner::<ParallelModelProps>();
    props.dimensions.replace(dimensions);
    props.parallelAxisIndex.replace(parallelAxisIndex);
}

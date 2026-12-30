// Ported from echarts/src/util/innerStore.ts — keep in sync with upstream

use std::any::Any;
use std::cell::RefCell;
use std::rc::{Rc, Weak};

use jsvalue::{Object, Str, Value};
use zrender::El;

use crate::model::ComponentModel;

/// upstream: `makeInner`. Objects that other modules keep on an object, one for each type.
#[derive(Default)]
pub struct Inner(RefCell<Vec<Rc<dyn Any>>>);

impl Inner {
    /// The object of the type `T`. It is created if it does not exist yet.
    pub fn get<T: Default + 'static>(&self) -> Rc<T> {
        if let Some(found) = self.0.borrow().iter().find_map(|inner| inner.clone().downcast::<T>().ok()) {
            return found;
        }
        let created = Rc::new(T::default());
        self.0.borrow_mut().push(created.clone());
        created
    }

    pub fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

/// ECData stored on graphic element
#[derive(Clone, Default)]
pub struct ECData {
    pub dataIndex: Option<usize>,
    pub dataModel: Option<Weak<ComponentModel>>,
    pub eventData: Option<Object>,
    pub seriesIndex: Option<usize>,
    pub dataType: Option<Str>,
    /// `InnerFocus`
    pub focus: Value,
    /// `BlurScope`
    pub blurScope: Value,
    /// 'chart' or 'legend'
    pub ssrType: Option<&'static str>,

    // Required by `tooltipConfig` and `focus`.
    pub componentMainType: Option<Str>,
    pub componentIndex: Option<usize>,
    pub componentHighDownName: Option<Str>,

    // To make a tooltipConfig, seach `setTooltipConfig`.
    // Used to find component tooltip option, which is used as
    // the parent of tooltipConfig.option for cascading.
    // If not provided, do not use component as its parent.
    // (Set manatary to make developers not to forget them).
    pub tooltipConfig: Option<TooltipConfig>,
}

#[derive(Clone)]
pub struct TooltipConfig {
    // Target item name to locate tooltip.
    pub name: Str,
    /// `ComponentItemTooltipOption`
    pub option: Object,
}

pub fn getECData(el: &El) -> Rc<RefCell<ECData>> {
    el.inner()
}

pub fn setCommonECData(seriesIndex: usize, dataType: Option<Str>, dataIdx: usize, el: &El) {
    let set = |el: &El| {
        let ecData = getECData(el);
        let mut ecData = ecData.borrow_mut();
        // Add data index and series index for indexing the data by element
        // Useful in tooltip
        ecData.dataIndex = Some(dataIdx);
        ecData.dataType = dataType.clone();
        ecData.seriesIndex = Some(seriesIndex);
        ecData.ssrType = Some("chart");
    };
    set(el);

    // TODO: not store dataIndex on children.
    if el.isGroup() {
        el.traverse(&mut |child| {
            set(child);
            false
        });
    }
}

// Ported from echarts/src/coord/radar/IndicatorAxis.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};

use jsvalue::Value;

/// What the axis of an indicator has besides the members of `Axis`: `axis.inner::<IndicatorAxis>()`
#[derive(Default)]
pub struct IndicatorAxis {
    pub angle: Cell<f64>,

    pub name: RefCell<Value>,
}

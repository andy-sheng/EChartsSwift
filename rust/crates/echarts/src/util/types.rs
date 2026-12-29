// Ported from echarts/src/util/types.ts — keep in sync with upstream
//! Only the types that exist at run time in Rust.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::{Str, Value};
use zrender::{El, Element};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SourceFormat {
    Original,
    ArrayRows,
    ObjectRows,
    KeyedColumns,
    TypedArray,
    #[default]
    Unknown,
}

impl SourceFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            SourceFormat::Original => "original",
            SourceFormat::ArrayRows => "arrayRows",
            SourceFormat::ObjectRows => "objectRows",
            SourceFormat::KeyedColumns => "keyedColumns",
            SourceFormat::TypedArray => "typedArray",
            SourceFormat::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SeriesLayoutBy {
    #[default]
    Column,
    Row,
}

impl SeriesLayoutBy {
    pub fn parse(value: &Value) -> Option<SeriesLayoutBy> {
        match value.as_str()? {
            "column" => Some(SeriesLayoutBy::Column),
            "row" => Some(SeriesLayoutBy::Row),
            _ => None,
        }
    }
}

/// Is the same as `DataStoreDimensionType`. `None` is treated as `Float`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DimensionType {
    Float,
    Int,
    Ordinal,
    Number,
    Time,
}

impl DimensionType {
    pub fn parse(value: &Value) -> Option<DimensionType> {
        match value.as_str()? {
            "float" => Some(DimensionType::Float),
            "int" => Some(DimensionType::Int),
            "ordinal" => Some(DimensionType::Ordinal),
            "number" => Some(DimensionType::Number),
            "time" => Some(DimensionType::Time),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            DimensionType::Float => "float",
            DimensionType::Int => "int",
            DimensionType::Ordinal => "ordinal",
            DimensionType::Number => "number",
            DimensionType::Time => "time",
        }
    }
}

pub const VISUAL_DIMENSIONS: [&str; 7] =
    ["tooltip", "label", "itemName", "itemId", "itemGroupId", "itemChildGroupId", "seriesName"];

pub const COMPONENT_MAIN_TYPE_SERIES: &str = "series";

/// The action type is `${mainType or subType}Roam`, see `makeViewCoordSysActionType` in `roamHelper.ts`.
pub const ROAM_ACTION_TYPE_SUFFIX: &str = "Roam";

/// A dimension given by its name or by its index in the data store
#[derive(Debug, Clone, PartialEq)]
pub enum DimensionLoose {
    None,
    Index(f64),
    Name(Str),
}

impl From<&Value> for DimensionLoose {
    fn from(value: &Value) -> Self {
        match value {
            Value::Num(index) => DimensionLoose::Index(*index),
            Value::Str(name) => DimensionLoose::Name(name.clone()),
            _ => DimensionLoose::None,
        }
    }
}
impl From<usize> for DimensionLoose {
    fn from(index: usize) -> Self {
        DimensionLoose::Index(index as f64)
    }
}
impl From<&str> for DimensionLoose {
    fn from(name: &str) -> Self {
        DimensionLoose::Name(Str::new(name))
    }
}
impl From<&Str> for DimensionLoose {
    fn from(name: &Str) -> Self {
        DimensionLoose::Name(name.clone())
    }
}
impl From<Str> for DimensionLoose {
    fn from(name: Str) -> Self {
        DimensionLoose::Name(name)
    }
}
impl From<Option<Str>> for DimensionLoose {
    fn from(name: Option<Str>) -> Self {
        name.map_or(DimensionLoose::None, DimensionLoose::Name)
    }
}

/// Members that ECharts adds to an element.
///
/// upstream: `ECElement`, and `ExtendedProps` in states.ts
#[derive(Default)]
pub struct ECElement {
    pub highDownSilentOnTouch: Cell<bool>,
    /// It gets the element and the name of the state.
    pub onHoverStateChange: RefCell<Option<Rc<dyn Fn(&El, &'static str)>>>,

    // 0: normal
    // 1: blur
    // 2: emphasis
    pub hoverState: Cell<u8>,
    pub selected: Cell<bool>,

    pub z2EmphasisLift: Cell<Option<f64>>,
    pub z2SelectLift: Cell<Option<f64>>,

    /// Force enable animation.
    /// This property is useful when an ignored/invisible/removed element
    /// should have label animation, like the case in the bar-racing charts.
    /// `forceLabelAnimation` has higher priority than `disableLabelAnimation`.
    pub forceLabelAnimation: Cell<bool>,
    /// Force disable animation.
    /// `forceLabelAnimation` has higher priority than `disableLabelAnimation`.
    pub disableLabelAnimation: Cell<bool>,
    /// Force disable overall layout
    pub disableLabelLayout: Cell<bool>,
    /// Force disable morphing
    pub disableMorphing: Cell<bool>,
    /// Force disable triggering tooltip
    pub tooltipDisabled: Cell<bool>,

    /// See `doUpdateZ` in graphic.ts
    pub ignoreModelZ: Cell<bool>,

    pub __highByOuter: Cell<u32>,
    pub __highDownSilentOnTouch: Cell<bool>,
    pub __highDownDispatcher: Cell<bool>,
}

pub fn getECElement(el: &Element) -> Rc<ECElement> {
    el.inner()
}

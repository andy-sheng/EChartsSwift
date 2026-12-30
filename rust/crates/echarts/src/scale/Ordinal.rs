// Ported from echarts/src/scale/Ordinal.ts — keep in sync with upstream
//! Linear continuous scale
//! <http://en.wikipedia.org/wiki/Level_of_measurement>

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{Str, Value};
use zrender::core::jsMath::round as mathRound;

use super::scaleMapper::{Extent, LinearScaleMapper};
use super::ScaleTick;
use crate::data::OrdinalMeta;

pub struct OrdinalScale {
    pub(super) mapper: LinearScaleMapper,

    _ordinalMeta: Rc<OrdinalMeta>,

    sortInfo: RefCell<Option<SortInfo>>,
}

/// For example:
/// Given original ordinal data:
/// ```js
/// option = {
///     xAxis: {
///         // Their raw ordinal numbers are:
///         //      0    1    2    3    4    5
///         data: ['a', 'b', 'c', 'd', 'e', 'f']
///     },
///     yAxis: {}
///     series: {
///         type: 'bar',
///         data: [
///             ['d', 110], // ordinalNumber: 3
///             ['c', 660], // ordinalNumber: 2
///             ['f', 220], // ordinalNumber: 5
///             ['e', 550]  // ordinalNumber: 4
///         ],
///         realtimeSort: true
///     }
/// };
/// ```
/// After realtime sorted (order by yValue desc):
/// ```js
/// _ordinalNumbersByTick: [
///     2, // tick: 0, yValue: 660
///     5, // tick: 1, yValue: 220
///     3, // tick: 2, yValue: 110
///     4, // tick: 3, yValue: 550
///     0, // tick: 4, yValue: -
///     1, // tick: 5, yValue: -
/// ],
/// _ticksByOrdinalNumber: [
///     4, // ordinalNumber: 0, yValue: -
///     5, // ordinalNumber: 1, yValue: -
///     0, // ordinalNumber: 2, yValue: 660
///     2, // ordinalNumber: 3, yValue: 110
///     3, // ordinalNumber: 4, yValue: 550
///     1, // ordinalNumber: 5, yValue: 220
/// ]
/// ```
/// NOTICE:
///  - The index of `_ordinalNumbersByTick` is "tick number", i.e., `tick.value`,
///    rather than the index of `scale.getTicks()`. They are not the same when
///    `_extent[0]` is delibrately set to be not zero, or `axisTick/axisLabel.interval` > 0.
///  - Currently we only support that the index of `_ordinalNumbersByTick` is
///    from `0` to `ordinalMeta.categories.length - 1`.
///  - `OrdinalNumber` is always from `0` to `ordinalMeta.categories.length - 1`.
struct SortInfo {
    /// @see `getRawOrdinalNumber`
    _ordinalNumbersByTick: Vec<f64>,

    /// This is the inverted map of `_ordinalNumbersByTick`.
    /// The index is `OrdinalNumber`, which is from `0` to `ordinalMeta.categories.length - 1`.
    ///
    /// @see `getTickNumber`
    /// (A map, because the ordinal numbers of data beyond the categories may be large.)
    _ticksByOrdinalNumber: HashMap<usize, f64>,
    /// `_ticksByOrdinalNumber.length`
    _ordinalLen: usize,
}

impl OrdinalScale {
    pub fn new(ordinalMeta: Rc<OrdinalMeta>, extent: Option<Extent>) -> OrdinalScale {
        let extent = extent.unwrap_or_else(|| [0.0, ordinalMeta.categories.borrow().len() as f64 - 1.0]);
        OrdinalScale {
            mapper: LinearScaleMapper::new(Some(extent)),
            _ordinalMeta: ordinalMeta,
            sortInfo: RefCell::new(None),
        }
    }

    pub(super) fn parse(&self, val: &Value) -> f64 {
        match val {
            // Caution: Math.round(null) will return `0` rather than `NaN`
            Value::Undefined | Value::Null => f64::NAN,
            Value::Str(_) => self._ordinalMeta.getOrdinal(val).map_or(f64::NAN, |ordinal| ordinal as f64),
            // The val from user input might be float.
            _ => mathRound(val.to_number()),
        }
    }

    pub(super) fn contain(&self, val: f64) -> bool {
        self.mapper.contain(self.getTickNumber(val))
            && val >= 0.0
            && val < self._ordinalMeta.categories.borrow().len() as f64
    }

    pub(super) fn normalize(&self, val: f64) -> f64 {
        self.mapper.normalize(self.getTickNumber(val))
    }

    pub(super) fn scale(&self, val: f64) -> f64 {
        self.getRawOrdinalNumber(mathRound(self.mapper.scale(val)))
    }

    /// @see `Ordinal['_ordinalNumbersByTick']`
    pub fn setSortInfo(&self, infoOrdinalNumbers: Option<&[f64]>) {
        let Some(infoOrdinalNumbers) = infoOrdinalNumbers else {
            self.sortInfo.replace(None);
            return;
        };

        // Unnecessary support negative tick in `realtimeSort`.
        let allCategoryLen = self._ordinalMeta.categories.borrow().len();
        let mut ordinalsByTick = Vec::with_capacity(allCategoryLen);
        let mut ticksByOrdinal = HashMap::new();
        for (tickNum, ordinalNumber) in infoOrdinalNumbers.iter().take(allCategoryLen).enumerate() {
            ordinalsByTick.push(*ordinalNumber);
            if *ordinalNumber >= 0.0 && ordinalNumber.fract() == 0.0 {
                ticksByOrdinal.insert(*ordinalNumber as usize, tickNum as f64);
            }
        }
        // Handle that `series.data` only covers part of the `axis.category.data`.
        let mut unusedOrdinal = 0;
        for tickNum in ordinalsByTick.len()..allCategoryLen {
            while ticksByOrdinal.contains_key(&unusedOrdinal) {
                unusedOrdinal += 1;
            }
            ordinalsByTick.push(unusedOrdinal as f64);
            ticksByOrdinal.insert(unusedOrdinal, tickNum as f64);
        }
        self.sortInfo.replace(Some(SortInfo {
            _ordinalNumbersByTick: ordinalsByTick,
            _ordinalLen: ticksByOrdinal.keys().max().map_or(0, |ordinal| ordinal + 1),
            _ticksByOrdinalNumber: ticksByOrdinal,
        }));
    }

    pub(super) fn getTickNumber(&self, ordinal: f64) -> f64 {
        // also support ordinal out of range of `ordinalMeta.categories.length`,
        // where ordinal numbers are used as tick value directly.
        self.lookUp(ordinal, |info| info._ordinalLen, |info, ordinal| info._ticksByOrdinalNumber.get(&ordinal))
    }

    /// ```js
    /// const ordinalNumber = ordinalScale.getRawOrdinalNumber(tick.value);
    /// // case0
    /// const rawOrdinalValue = axisModel.getCategories()[ordinalNumber];
    /// // case1
    /// const rawOrdinalValue = this._ordinalMeta.categories[ordinalNumber];
    /// // case2
    /// const coord = axis.dataToCoord(ordinalNumber);
    /// ```
    ///
    /// value may be out of range, e.g., when axis max is larger than `ordinalMeta.categories.length`,
    /// where ordinal numbers are used as tick value directly.
    pub fn getRawOrdinalNumber(&self, tickValue: f64) -> f64 {
        self.lookUp(tickValue, |info| info._ordinalNumbersByTick.len(), |info, tick| info._ordinalNumbersByTick.get(tick))
    }

    fn lookUp(
        &self, value: f64, len: impl Fn(&SortInfo) -> usize, get: impl Fn(&SortInfo, usize) -> Option<&f64>,
    ) -> f64 {
        match &*self.sortInfo.borrow() {
            Some(info) if value >= 0.0 && value < len(info) as f64 => {
                // A fraction is not an index of an array.
                let found = if value.fract() == 0.0 { get(info, value as usize) } else { None };
                found.copied().unwrap_or(f64::NAN)
            }
            _ => value,
        }
    }

    /// Get item on tick
    pub(super) fn getLabel(&self, tick: &ScaleTick) -> Str {
        let ordinalNumber = self.getRawOrdinalNumber(tick.value);
        let categories = self._ordinalMeta.categories.borrow();
        let category = Some(ordinalNumber).filter(|n| *n >= 0.0 && n.fract() == 0.0).and_then(|n| categories.get(n as usize));
        // Note that if no data, ordinalMeta.categories is an empty array.
        // Return empty if it's not exist.
        category.filter(|category| !category.is_nullish()).map(|category| category.to_js_string().into()).unwrap_or_default()
    }

    /// NOTICE: This is different from `.getOrdinalMeta().length` when extent
    /// is specified by `xxxAxis.min/max` or by `dataZoom`.
    pub fn count(&self) -> f64 {
        let extent = self.mapper.getExtent();
        extent[1] - extent[0] + 1.0
    }

    pub(super) fn getExtent(&self) -> Extent {
        self.mapper.getExtent()
    }

    pub fn getOrdinalMeta(&self) -> &Rc<OrdinalMeta> {
        &self._ordinalMeta
    }
}

// Ported from echarts/src/data/helper/dataProvider.ts — keep in sync with upstream
// TODO
// ??? refactor? check the outer usage of data provider.
// merge with defaultDimValueGetter?

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::{undefined, Object, Str, Value};

use crate::data::{SeriesData, Source};
use crate::util::log::log;
use crate::util::model::getDataItemValue;
use crate::util::types::{DimensionLoose, SeriesLayoutBy, SourceFormat};

/// If normal array used, mutable chunk size is supported.
/// If typed array used, chunk size must be fixed.
pub struct DefaultDataProvider {
    _source: Rc<Source>,

    /// The data if it is a typed array
    _data: RefCell<Option<Rc<Vec<f64>>>>,

    _offset: Cell<usize>,

    _dimSize: usize,

    /// true: all of the value are in primitive type (in type `OptionDataValue`).
    /// false: Not sure whether any of them is non primitive type (in type `OptionDataItemObject`).
    ///     Like `data: [ { value: xx, itemStyle: {...} }, ...]`
    ///     At present it only happen in `SOURCE_FORMAT_ORIGINAL`.
    pub pure: bool,

    /// If data is persistent and will not be released after use.
    pub persistent: bool,
}

impl DefaultDataProvider {
    pub fn new(source: Rc<Source>, dimSize: usize) -> DefaultDataProvider {
        let data = source.data.borrow().native::<Vec<f64>>();
        DefaultDataProvider {
            _data: RefCell::new(data),
            _offset: Cell::new(0),
            _dimSize: dimSize,
            pure: source.sourceFormat != SourceFormat::Original,
            persistent: source.sourceFormat != SourceFormat::TypedArray,
            _source: source,
        }
    }

    pub fn getSource(&self) -> &Rc<Source> {
        &self._source
    }

    pub fn count(&self) -> usize {
        let source = &self._source;
        if source.sourceFormat == SourceFormat::TypedArray {
            return self._data.borrow().as_ref().map_or(0, |data| data.len() / self._dimSize.max(1));
        }
        let data = source.data.borrow();
        let length = |value: &Value| {
            value.as_array().map(<[Value]>::len).or_else(|| value.native::<Vec<f64>>().map(|array| array.len()))
        };
        match (source.sourceFormat, source.seriesLayoutBy) {
            (SourceFormat::ArrayRows, SeriesLayoutBy::Column) => {
                length(&data).unwrap_or(0).saturating_sub(source.startIndex)
            }
            (SourceFormat::ArrayRows, SeriesLayoutBy::Row) => {
                length(data.at(0)).unwrap_or(0).saturating_sub(source.startIndex)
            }
            (SourceFormat::KeyedColumns, _) => {
                let dimName = source.dimensionsDefine.as_ref().and_then(|dims| dims.first()?.name.clone());
                dimName.and_then(|dimName| length(data.get(&dimName))).unwrap_or(0)
            }
            _ => length(&data).unwrap_or(0),
        }
    }

    pub fn getItem(&self, idx: usize) -> Value {
        let source = &self._source;
        if source.sourceFormat == SourceFormat::TypedArray {
            let offset = self._dimSize * idx.wrapping_sub(self._offset.get());
            let data = self._data.borrow();
            let item = |i| data.as_ref().and_then(|data| data.get(offset + i)).copied().into();
            return (0..self._dimSize).map(item).collect::<Vec<Value>>().into();
        }
        let data = source.data.borrow();
        match (source.sourceFormat, source.seriesLayoutBy) {
            (SourceFormat::ArrayRows, SeriesLayoutBy::Column) => data.at(idx + source.startIndex).clone(),
            (SourceFormat::ArrayRows, SeriesLayoutBy::Row) => {
                let rows = data.as_array().unwrap_or(&[]);
                rows.iter().map(|row| itemAt(row, idx + source.startIndex)).collect::<Vec<_>>().into()
            }
            (SourceFormat::KeyedColumns, _) => {
                let dims = source.dimensionsDefine.as_deref().unwrap_or(&[]);
                let item = |name: &Option<Str>| match name {
                    Some(name) => itemAt(data.get(name), idx),
                    None => Value::Null,
                };
                dims.iter().map(|dim| item(&dim.name)).collect::<Vec<_>>().into()
            }
            _ => data.at(idx).clone(),
        }
    }

    /// Changes an item in place, if it is one of the option.
    ///
    /// upstream: `getItem(idx)`, whose result is the item itself
    pub fn updateItem(&self, idx: usize, change: impl FnOnce(&mut Object)) {
        if !matches!(self._source.sourceFormat, SourceFormat::Original | SourceFormat::ObjectRows) {
            return;
        }
        let mut data = self._source.data.borrow_mut();
        if let Some(item) = data.array_mut().and_then(|data| data.get_mut(idx)?.object_mut()) {
            change(item);
        }
    }

    pub fn appendData(&self, newData: &Value) {
        let source = &self._source;
        if source.sourceFormat == SourceFormat::TypedArray {
            // Added data must be TypedArray if data in initialization is TypedArray
            // (Without its check for development upstream takes an array of numbers as well.)
            let numbers = |list: &[Value]| Rc::new(list.iter().map(Value::to_number).collect());
            self._data.replace(newData.native::<Vec<f64>>().or_else(|| newData.as_array().map(numbers)));
            return;
        }
        if source.sourceFormat == SourceFormat::ArrayRows && source.seriesLayoutBy == SeriesLayoutBy::Row {
            // (Upstream throws the error.)
            log("Do not support appendData when set seriesLayoutBy: \"row\".");
            return;
        }
        let items = |list: &Value| match list.native::<Vec<f64>>() {
            Some(numbers) => numbers.iter().copied().map(Value::Num).collect(),
            None => list.as_array().unwrap_or(&[]).to_vec(),
        };
        let mut data = source.data.borrow_mut();
        if let (SourceFormat::KeyedColumns, Some(columns)) = (source.sourceFormat, newData.as_object()) {
            for (key, newCol) in columns.iter() {
                let Some(data) = data.object_mut() else {
                    return;
                };
                if !data.at(key).truthy() {
                    data.set(key.clone(), Vec::<Value>::new());
                }
                if let Some(oldCol) = data.get_mut(key).and_then(Value::array_mut) {
                    oldCol.extend(items(newCol));
                }
            }
        } else if let Some(data) = data.array_mut() {
            data.extend(items(newData));
        }
    }

    /// Only for a typed array: calls `set(dim, idx, value)` for each value.
    pub fn fillStorage(&self, start: usize, end: usize, mut set: impl FnMut(usize, usize, f64)) {
        let data = self._data.borrow();
        let data = data.as_deref().map_or(&[][..], Vec::as_slice);
        for dim in 0..self._dimSize {
            for i in 0..end - start {
                // appendData with TypedArray will always do replace in provider.
                set(dim, start + i, data.get(i * self._dimSize + dim).copied().unwrap_or(f64::NAN));
            }
        }
    }

    // Clean self if data is already used.
    pub fn clean(&self) {
        // PENDING
        self._offset.set(self._offset.get() + self.count());
        self._data.replace(None);
    }
}

fn itemAt(list: &Value, index: usize) -> Value {
    match (list, list.native::<Vec<f64>>()) {
        (_, Some(list)) => list.get(index).copied().into(),
        (Value::Array(_), _) => list.at(index).clone(),
        _ => Value::Null,
    }
}

/// upstream: `getRawSourceValueGetter`
pub(super) fn getRawSourceValue(
    sourceFormat: SourceFormat, dataItem: &Value, dimIndex: Option<usize>, property: Option<&str>,
) -> Value {
    let at = |value: &Value| dimIndex.map_or(Value::Undefined, |dimIndex| value.at(dimIndex).clone());
    match sourceFormat {
        SourceFormat::ObjectRows => property.map_or(undefined(), |property| dataItem.get(property)).clone(),
        SourceFormat::Original => {
            // FIXME: In some case (markpoint in geo (geo-map.html)),
            // dataItem is {coord: [...]}
            let value = getDataItemValue(dataItem);
            if value.is_array() { at(value) } else { value.clone() }
        }
        _ => at(dataItem),
    }
}

// ??? FIXME can these logic be more neat: getRawValue, getRawDataItem,
// Consider persistent.
// Caution: why use raw value to display on label or tooltip?
// A reason is to avoid format. For example time value we do not know
// how to format is expected. More over, if stack is used, calculated
// value may be 0.91000000001, which have brings trouble to display.
// TODO: consider how to treat null/undefined/NaN when display?
pub fn retrieveRawValue(
    data: &SeriesData,
    dataIndex: usize,
    // If dimIndex is null/undefined, return OptionDataItem.
    // Otherwise, return OptionDataValue.
    dim: impl Into<DimensionLoose>,
) -> Value {
    // Consider data may be not persistent.
    let dataItem = data.getRawDataItem(dataIndex);
    if dataItem.is_nullish() {
        return Value::Undefined;
    }

    let store = data.getStore();
    let sourceFormat = store.getSource().sourceFormat;

    match dim.into() {
        DimensionLoose::None if sourceFormat == SourceFormat::Original => getDataItemValue(&dataItem).clone(),
        DimensionLoose::None => dataItem,
        dim => {
            let dimIndex = data.getDimensionIndex(dim);
            let property = dimIndex.and_then(|dimIndex| store.getDimensionProperty(dimIndex));
            getRawSourceValue(sourceFormat, &dataItem, dimIndex, property.as_deref())
        }
    }
}

/// Compatible with some cases (in pie, map) like:
/// data: [{name: 'xx', value: 5, selected: true}, ...]
/// where only sourceFormat is 'original' and 'objectRows' supported.
///
/// // TODO
/// Supported detail options in data item when using 'arrayRows'.
///
/// @param attr like 'selected'
pub fn retrieveRawAttr(data: &SeriesData, dataIndex: usize, attr: &str) -> Value {
    match data.getStore().getSource().sourceFormat {
        SourceFormat::Original | SourceFormat::ObjectRows => data.getRawDataItem(dataIndex).get(attr).clone(),
        _ => Value::Undefined,
    }
}

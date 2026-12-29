// Ported from echarts/src/visual/LegendVisualProvider.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{Str, Value};

use crate::data::SeriesData;

type GetData = Box<dyn Fn() -> Rc<SeriesData>>;

/// LegendVisualProvider is an bridge that pick encoded color from data and
/// provide to the legend component.
pub struct LegendVisualProvider {
    // Function to get data after filtered. It stores all the encoding info
    _getDataWithEncodedVisual: GetData,
    // Function to get raw data before filtered.
    _getRawData: GetData,
}

impl LegendVisualProvider {
    pub fn new(
        getDataWithEncodedVisual: impl Fn() -> Rc<SeriesData> + 'static,
        getRawData: impl Fn() -> Rc<SeriesData> + 'static,
    ) -> LegendVisualProvider {
        LegendVisualProvider {
            _getDataWithEncodedVisual: Box::new(getDataWithEncodedVisual),
            _getRawData: Box::new(getRawData),
        }
    }

    pub fn getAllNames(&self) -> Vec<Str> {
        let rawData = (self._getRawData)();
        // We find the name from the raw data. In case it's filtered by the legend component.
        // Normally, the name can be found in rawData, but can't be found in filtered data will display as gray.
        (0..rawData.count()).map(|idx| rawData.getName(idx)).collect()
    }

    pub fn containName(&self, name: &str) -> bool {
        (self._getRawData)().indexOfName(name).is_some()
    }

    pub fn indexOfName(&self, name: &str) -> Option<usize> {
        // Only get data when necessary.
        // Because LegendVisualProvider constructor may be new in the stage that data is not prepared yet.
        // Invoking Series#getData immediately will throw an error.
        (self._getDataWithEncodedVisual)().indexOfName(name)
    }

    /// @param dataIndex `None` for an item that has been filtered. It has the visual of the whole data.
    pub fn getItemVisual(&self, dataIndex: Option<usize>, key: &str) -> Value {
        // Get encoded visual properties from final filtered data.
        let dataWithEncodedVisual = (self._getDataWithEncodedVisual)();
        match dataIndex {
            Some(dataIndex) => dataWithEncodedVisual.getItemVisual(dataIndex, key),
            None => dataWithEncodedVisual.getVisual(key),
        }
    }
}

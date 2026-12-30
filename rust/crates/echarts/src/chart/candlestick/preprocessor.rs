// Ported from echarts/src/chart/candlestick/preprocessor.ts — keep in sync with upstream

use jsvalue::{Object, Value};

use super::candlestick_series::SERIES_TYPE_CANDLESTICK;

pub fn candlestickPreprocessor(option: &mut Object) {
    let Some(series) = option.get_mut("series").and_then(Value::array_mut) else {
        return;
    };

    // Translate 'k' to 'candlestick'.
    for seriesItem in series {
        if seriesItem.is_object() && seriesItem.get("type").is("k") {
            if let Some(seriesItem) = seriesItem.object_mut() {
                seriesItem.set("type", SERIES_TYPE_CANDLESTICK);
            }
        }
    }
}

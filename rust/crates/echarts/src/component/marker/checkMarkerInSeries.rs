// Ported from echarts/src/component/marker/checkMarkerInSeries.ts — keep in sync with upstream

use jsvalue::Value;

pub fn checkMarkerInSeries(seriesOpts: &Value, markerType: &str) -> bool {
    let seriesOptArr = seriesOpts.as_array().unwrap_or(std::slice::from_ref(seriesOpts));
    seriesOptArr.iter().any(|seriesOpt| seriesOpt.get(markerType).truthy())
}

// Ported from echarts/src/component/axisPointer/findPointFromSeries.ts — keep in sync with upstream

use jsvalue::Value;
use zrender::El;

use crate::model::GlobalModel;
use crate::util::model::queryDataIndex;

pub struct FoundPoint {
    /// Will not be null (`[]` upstream when nothing is found).
    pub point: Vec<f64>,
    pub el: Option<El>,
}

/// @param finder contains {seriesIndex, dataIndex, dataIndexInside}
/// @param ecModel
/// @return {point: [x, y], el: ...} point Will not be null.
pub fn findPointFromSeries(finder: &Value, ecModel: &GlobalModel) -> FoundPoint {
    let mut point: Vec<f64> = Vec::new();
    let seriesIndex = finder.get("seriesIndex");
    let seriesModel = if seriesIndex.is_nullish() {
        None
    } else {
        ecModel.getSeriesByIndex(seriesIndex.to_number() as usize)
    };
    let Some(seriesModel) = seriesModel else {
        return FoundPoint { point, el: None };
    };

    let data = seriesModel.getData();
    let dataIndex = queryDataIndex(&data, finder);
    // (A list, or a nullish/negative index that `queryDataIndex` leaves out, is not a point.)
    let [Some(dataIndex)] = dataIndex[..] else {
        return FoundPoint { point, el: None };
    };

    let el = data.getItemGraphicEl(dataIndex);
    let coordSys = seriesModel.coordinateSystem();

    if let Some(found) = seriesModel.getTooltipPosition(dataIndex) {
        point = found;
    } else if let Some(coordSys) = coordSys {
        if finder.get("isStacked").truthy() {
            let baseAxis = coordSys.getBaseAxis();
            let valueAxis = baseAxis.as_ref().and_then(|baseAxis| coordSys.getOtherAxis(baseAxis));
            let (Some(baseAxis), Some(valueAxis)) = (baseAxis, valueAxis) else {
                return FoundPoint { point, el };
            };
            let valueAxisDim = &valueAxis.dim;
            let baseAxisDim = &baseAxis.dim;
            let baseDataOffset = if *valueAxisDim == "x" || *valueAxisDim == "radius" { 1 } else { 0 };
            let baseDim = data.mapDimension(baseAxisDim);
            let mut stackedData = [Value::Undefined, Value::Undefined];
            stackedData[baseDataOffset] = baseDim.map_or(f64::NAN, |dim| data.get(&dim, dataIndex)).into();
            let stackResultDimension = data.getCalculationInfo().stackResultDimension.clone();
            stackedData[1 - baseDataOffset] =
                stackResultDimension.map_or(f64::NAN, |dim| data.get(&dim, dataIndex)).into();
            point = coordSys.dataToPoint(&stackedData, false).to_vec();
        } else {
            let dims: Vec<_> =
                coordSys.dimensions().iter().map(|dim| data.mapDimension(dim).unwrap_or_default()).collect();
            point = coordSys.dataToPoint(&data.getValues(&dims, dataIndex), false).to_vec();
        }
    } else if let Some(el) = &el {
        // Use graphic bounding rect
        let mut rect = el.getBoundingRect();
        rect.applyTransform(el.transform().as_ref());
        point = vec![rect.x + rect.width / 2.0, rect.y + rect.height / 2.0];
    }

    FoundPoint { point, el }
}

// Ported from echarts/src/chart/bar/BaseBarSeries.ts — keep in sync with upstream
//! What the bar and the pictorial bar have in common

use jsvalue::Value;

use crate::coord::Axis;
use crate::model::ComponentModel;

pub fn getMarkerPosition(
    this: &ComponentModel, value: &[Value], dims: Option<[&str; 2]>, startingAtTick: bool,
) -> Option<[f64; 2]> {
    let Some(coordSys) = this.coordinateSystem().filter(|coordSys| coordSys.type_() == "cartesian2d") else {
        return Some([f64::NAN; 2]);
    };
    // PENDING if clamp ?
    let clampData = coordSys.clampData(value);
    let mut pt = coordSys.dataToPoint(&clampData.iter().map(|value| Value::Num(*value)).collect::<Vec<_>>(), false);
    if startingAtTick {
        for (idx, axis) in coordSys.getAxes().iter().enumerate() {
            // If axis type is category, use tick coords instead
            let Some(dims) = dims.filter(|_| axis.scale.ordinal().is_some()) else { continue };
            let tickCoords = axis.getTicksCoords(None);
            let alignTicksWithLabel = axis.getTickModel().get("alignWithLabel").truthy();

            let mut targetTickId = clampData[idx];
            // The index of rightmost tick of markArea is 1 larger than x1/y1 index
            let isEnd = dims[idx] == "x1" || dims[idx] == "y1";
            if isEnd && !alignTicksWithLabel {
                targetTickId += 1.0;
            }

            // The only contains one tick, tickCoords is
            // like [{coord: 0, tickValue: 0}, {coord: 0}]
            // to the length should always be larger than 1
            if tickCoords.len() < 2 {
                continue;
            } else if tickCoords.len() == 2 {
                // The left value and right value of the axis are
                // the same. coord is 0 in both items. Use the max
                // value of the axis as the coord
                pt[idx] = axis.toGlobalCoord(axis.getExtent()[if isEnd { 1 } else { 0 }]);
                continue;
            }

            let mut leftCoord = None;
            let mut coord = None;
            let mut stepTickValue = 1.0;
            for (i, tick) in tickCoords.iter().enumerate() {
                let tickCoord = tick.coord;
                // The last item of tickCoords doesn't contain
                // tickValue
                let tickValue =
                    if i == tickCoords.len() - 1 { tickCoords[i - 1].tickValue + stepTickValue } else { tick.tickValue };
                if tickValue == targetTickId {
                    coord = Some(tickCoord);
                    break;
                } else if tickValue < targetTickId {
                    leftCoord = Some(tickCoord);
                } else if let Some(leftCoord) = leftCoord.filter(|_| tickValue > targetTickId) {
                    coord = Some((tickCoord + leftCoord) / 2.0);
                    break;
                }
                if i == 1 {
                    // Here we assume the step of category axes is
                    // the same
                    stepTickValue = tickValue - tickCoords[0].tickValue;
                }
            }
            let coord = coord.unwrap_or_else(|| {
                if leftCoord.is_none_or(|leftCoord| leftCoord == 0.0) {
                    // targetTickId is smaller than all tick ids in the
                    // visible area, use the leftmost tick coord
                    tickCoords[0].coord
                } else {
                    // targetTickId is larger than all tick ids in the
                    // visible area, use the rightmost tick coord
                    tickCoords[tickCoords.len() - 1].coord
                }
            });
            pt[idx] = axis.toGlobalCoord(coord);
        }
    } else {
        let data = this.getData();
        let offset = data.getLayout("offset").to_number();
        let size = data.getLayout("size").to_number();
        let offsetIndex = if coordSys.getBaseAxis().is_some_and(|baseAxis| baseAxis.isHorizontal()) { 0 } else { 1 };
        pt[offsetIndex] += offset + size / 2.0;
    }
    Some(pt)
}

pub fn requireStartValue(this: &ComponentModel, axis: &Axis) -> bool {
    this.getBaseAxis().is_none_or(|baseAxis| !std::ptr::eq(&*baseAxis, axis))
}

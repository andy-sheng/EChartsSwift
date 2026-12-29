// Ported from echarts/src/chart/lines/linesLayout.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;

use super::lines_series::{getLineCoords, getLineCoordsCount};
use crate::core::StageHandler;
use crate::util::vendor::float32;

pub fn linesLayout() -> StageHandler {
    StageHandler::series(Some("lines"), |seriesModel, _, _, _| {
        // The lines series must have a coordinate system.
        let Some(coordSys) = seriesModel.coordinateSystem() else { return };
        let isPolyline = seriesModel.get("polyline").truthy();
        let isLarge = seriesModel.series.pipelineContext.get().large;

        let lineData = seriesModel.getData();
        let count = lineData.count();
        let mut lineCoords: Vec<[Value; 2]> = Vec::new();
        if isLarge {
            let mut points = if isPolyline {
                let totalCoordsCount: usize = (0..count).map(|i| getLineCoordsCount(seriesModel, i)).sum();
                vec![0.0; count + totalCoordsCount * 2]
            } else {
                vec![0.0; count * 4]
            };

            let mut offset = 0;
            let mut put = |value: f64| {
                // A line that is no polyline can have more than two points. What is beyond the end is lost.
                if let Some(point) = points.get_mut(offset) {
                    *point = float32(value);
                }
                offset += 1;
            };
            for i in 0..count {
                let len = getLineCoords(seriesModel, i, &mut lineCoords);
                if isPolyline {
                    put(len as f64);
                }
                for coord in &lineCoords[..len] {
                    let pt = coordSys.dataToPoint(coord, false);
                    put(pt[0]);
                    put(pt[1]);
                }
            }

            lineData.setLayout("linesPoints", Value::Native(Rc::new(points)));
        } else {
            for i in 0..count {
                let itemModel = lineData.getItemModel(i);
                let len = getLineCoords(seriesModel, i, &mut lineCoords);

                let mut pts: Vec<[f64; 2]> = Vec::new();
                if isPolyline {
                    pts.extend(lineCoords[..len].iter().map(|coord| coordSys.dataToPoint(coord, false)));
                } else {
                    let point = |k: usize| {
                        lineCoords.get(k).map_or([f64::NAN; 2], |coord| coordSys.dataToPoint(coord, false))
                    };
                    pts.extend([point(0), point(1)]);

                    let curveness = itemModel.get(["lineStyle", "curveness"]).to_number();
                    if curveness != 0.0 && !curveness.is_nan() {
                        pts.push([
                            (pts[0][0] + pts[1][0]) / 2.0 - (pts[0][1] - pts[1][1]) * curveness,
                            (pts[0][1] + pts[1][1]) / 2.0 - (pts[1][0] - pts[0][0]) * curveness,
                        ]);
                    }
                }
                lineData.setItemLayout(i, pts.iter().map(|pt| Value::from(&pt[..])).collect::<Vec<_>>());
            }
        }
    })
}

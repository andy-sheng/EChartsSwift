// Ported from echarts/src/chart/scatter/jitterLayout.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;

use crate::core::StageHandler;
use crate::coord::cartesian::COORD_SYS_TYPE_CARTESIAN_2D;
use crate::coord::single::COORD_SYS_TYPE_SINGLE;
use crate::util::jitter::{fixJitter, needFixJitter};
use crate::util::layout::LayoutOrient;

pub fn jitterLayout() -> StageHandler {
    StageHandler::series(Some("scatter"), |seriesModel, _, _, _| {
        let Some(coordSys) = seriesModel.coordinateSystem() else { return };
        if coordSys.type_() != COORD_SYS_TYPE_CARTESIAN_2D && coordSys.type_() != COORD_SYS_TYPE_SINGLE {
            return;
        }
        let Some(baseAxis) = coordSys.getBaseAxis() else { return };
        let hasJitter = needFixJitter(seriesModel, &baseAxis);
        if !hasJitter {
            return;
        }

        let dim = &baseAxis.dim;
        let isSingle = *dim == "single";
        let isSingleY = match baseAxis.orient.get() {
            LayoutOrient::Horizontal => baseAxis.type_ != "category",
            LayoutOrient::Vertical => baseAxis.type_ == "category",
        };

        let jitterOnY = *dim == "y" || (isSingle && isSingleY);
        let jitterOnX = *dim == "x" || (isSingle && !isSingleY);
        if !jitterOnY && !jitterOnX {
            return;
        }

        let data = seriesModel.getData();
        let points = data.getLayout("points").native::<Vec<f64>>();
        let hasPoints = points.is_some();
        // Written back below; upstream writes into the typed array.
        let mut points = points.map(|points| (*points).clone());

        for i in 0..data.count() {
            let offset = i * 2;
            let layout = match &points {
                Some(points) => Some(vec![Value::Num(points[offset]), Value::Num(points[offset + 1])]),
                None => data.getItemLayout(i).as_array().map(<[Value]>::to_vec),
            };
            let Some(layout) = layout else { continue };

            let rawSize = data.getItemVisual(i, "symbolSize");
            let size = if rawSize.is_array() {
                (rawSize.at(1).to_number() + rawSize.at(0).to_number()) / 2.0
            } else {
                rawSize.to_number()
            };

            if jitterOnY {
                // x is fixed, and y is floating
                let jittered = fixJitter(&baseAxis, layout[0].to_number(), layout[1].to_number(), size / 2.0);
                match &mut points {
                    Some(points) => points[offset + 1] = jittered,
                    None => data.setItemLayout(i, vec![layout[0].clone(), Value::Num(jittered)]),
                }
            } else if jitterOnX {
                // y is fixed, and x is floating
                let jittered = fixJitter(&baseAxis, layout[1].to_number(), layout[0].to_number(), size / 2.0);
                match &mut points {
                    Some(points) => points[offset] = jittered,
                    None => data.setItemLayout(i, vec![Value::Num(jittered), layout[1].clone()]),
                }
            }
        }

        if hasPoints {
            data.setLayout("points", Value::Native(Rc::new(points.unwrap())));
        }
    })
}

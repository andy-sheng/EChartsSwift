// Ported from echarts/src/chart/graph/createView.ts — keep in sync with upstream
// FIXME Where to create the simple view coordinate system

use std::cell::RefCell;
use std::rc::Rc;

use zrender::core::bbox;
use zrender::core::vector::VectorArray;

use super::graph_series::SERIES_TYPE_GRAPH;
use crate::component::helper::roamHelper::createViewCoordSysSimply;
use crate::coord::{CoordinateSystem, CoordinateSystemMaster, View};
use crate::core::coordinateSystem::{injectCoordSysByOption, InjectCoordSysOpt};
use crate::core::Api;
use crate::model::{GlobalModel, SeriesModel};
use crate::util::layout::{applyPreserveAspect, getLayoutRect, getRefContainer, LayoutRect};

fn getViewRect(seriesModel: &SeriesModel, api: &Api, aspect: f64) -> LayoutRect {
    let refContainer = getRefContainer(seriesModel, api);
    let mut option = seriesModel.getBoxLayoutParams();
    option.set("aspect", aspect);
    let viewRect = getLayoutRect(&option, &refContainer, &jsvalue::Value::Undefined);
    applyPreserveAspect(seriesModel, viewRect, aspect)
}

pub fn createViewCoordSys(ecModel: &Rc<GlobalModel>, api: &Api) -> Vec<Rc<dyn CoordinateSystemMaster>> {
    let viewList: RefCell<Vec<Rc<dyn CoordinateSystemMaster>>> = RefCell::default();
    ecModel.eachSeriesByType(SERIES_TYPE_GRAPH, |seriesModel, _| {
        let createViewCoordSys = || -> Rc<View> {
            let data = seriesModel.getData();
            let positions: Vec<VectorArray> = (0..data.count())
                .map(|idx| {
                    let itemModel = data.getItemModel(idx);
                    [itemModel.get("x").to_number(), itemModel.get("y").to_number()]
                })
                .collect();

            let (mut min, mut max) = bbox::fromPoints(&positions).unwrap_or(([f64::NAN; 2], [f64::NAN; 2]));

            // If width or height is 0
            for dim in 0..2 {
                if max[dim] - min[dim] == 0.0 {
                    max[dim] += 1.0;
                    min[dim] -= 1.0;
                }
            }
            let aspect = (max[0] - min[0]) / (max[1] - min[1]);
            // FIXME If get view rect after data processed?
            let viewRect = getViewRect(seriesModel, api, aspect);
            // Position may be NaN (e.g., in force layout), use view rect instead
            if aspect.is_nan() {
                min = [viewRect.x, viewRect.y];
                max = [viewRect.x + viewRect.width, viewRect.y + viewRect.height];
            }

            let bbWidth = max[0] - min[0];
            let bbHeight = max[1] - min[1];

            createViewCoordSysSimply(seriesModel, api, min[0], min[1], bbWidth, bbHeight, Some(*viewRect))
        };

        injectCoordSysByOption(InjectCoordSysOpt {
            targetModel: seriesModel,
            coordSysType: "view",
            coordSysProvider: &|_, _| {
                let viewCoordSys = createViewCoordSys();
                viewList.borrow_mut().push(viewCoordSys.clone());
                Some(viewCoordSys as Rc<dyn CoordinateSystem>)
            },
            isDefaultDataCoordSys: true,
            allowNotFound: false,
        });
    });

    viewList.into_inner()
}

// Ported from echarts/src/chart/graph/categoryFilter.ts — keep in sync with upstream

use jsvalue::{Str, Value};

use super::graph_series::{getCategoriesData, SERIES_TYPE_GRAPH};
use crate::component::legend::isSelected;
use crate::core::StageHandler;
use crate::util::model::createSimpleOverallStageHandler;

pub fn graphCategoryFilterStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_GRAPH, |ecModel, _, _| {
        let mut legendModels = Vec::new();
        ecModel.eachComponent("legend", |legendModel, _| legendModels.push(legendModel.clone()));
        if legendModels.is_empty() {
            return;
        }
        ecModel.eachSeriesByType(SERIES_TYPE_GRAPH, |graphSeries, _| {
            let categoriesData = getCategoriesData(graphSeries);
            let data = graphSeries.getData();

            let categoryNames: Vec<Str> = (0..categoriesData.count()).map(|idx| categoriesData.getName(idx)).collect();

            data.filterSelf::<&str>(&[], |_, idx| {
                let model = data.getItemModel(idx);
                let mut category = model.getShallow("category");
                if category.is_nullish() {
                    return true;
                }
                if let Some(index) = category.as_f64() {
                    let name = Some(index).filter(|i| *i >= 0.0 && i.fract() == 0.0).and_then(|i| categoryNames.get(i as usize));
                    category = name.map_or(Value::Undefined, |name| name.clone().into());
                }
                // If in any legend component the status is not selected.
                legendModels.iter().all(|legendModel| isSelected(legendModel, &category))
            });
        });
    })
}

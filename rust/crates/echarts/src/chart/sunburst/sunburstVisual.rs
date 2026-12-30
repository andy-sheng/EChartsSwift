// Ported from echarts/src/chart/sunburst/sunburstVisual.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Value;
use zrender::tool::color::lift;

use super::sunburst_series::SERIES_TYPE_SUNBURST;
use crate::core::StageHandler;
use crate::data::TreeNode;
use crate::model::mixin::PaletteScope;
use crate::model::SeriesModel;
use crate::util::model::createSimpleOverallStageHandler;
use crate::visual::tokens;

pub fn sunburstVisualStageHandler() -> StageHandler {
    createSimpleOverallStageHandler(SERIES_TYPE_SUNBURST, |ecModel, _, _| {
        let paletteScope = PaletteScope::default();

        // Default color strategy
        let pickColor = |node: &Rc<TreeNode>, seriesModel: &SeriesModel, treeHeight: usize| -> Value {
            let depth = node.depth.get();
            if depth == 0 {
                // Don't use palette color for the root node, because it's displayed only when drilling down.
                return tokens::color::neutral50.into();
            }

            // Choose color from palette based on the first level.
            let mut current = node.clone();
            while current.depth.get() > 1 {
                let Some(parentNode) = current.parentNode.borrow().upgrade() else { break };
                current = parentNode;
            }
            let name =
                if current.name.is_empty() { current.dataIndex.get().to_string() } else { current.name.to_string() };
            let color = seriesModel.getColorFromPalette(&name, Some(&paletteScope), None);
            match color.as_str() {
                // Lighter on the deeper level.
                Some(color) if depth > 1 => {
                    lift(color, (depth as f64 - 1.0) / (treeHeight as f64 - 1.0) * 0.5).into()
                }
                _ => color,
            }
        };

        ecModel.eachSeriesByType(SERIES_TYPE_SUNBURST, |seriesModel, _| {
            let data = seriesModel.getData();
            let tree = data.tree().expect("the data of a sunburst series hosts a tree");

            tree.eachNodeSimply(|node| {
                let Some(model) = node.getModel() else { return };
                let mut style = model.getModel("itemStyle").getItemStyle(&[], None);

                if !style.at("fill").truthy() {
                    style.set("fill", pickColor(node, seriesModel, tree.root().height.get()));
                }

                data.updateItemVisual(node.dataIndex.get() as usize, "style", |existsStyle| existsStyle.extend(&style));
            });
        });
    })
}

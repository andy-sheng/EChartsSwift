// Ported from echarts/src/chart/helper/enableAriaDecalForTree.ts — keep in sync with upstream

use std::rc::Rc;

use crate::model::mixin::{getDecalFromPalette, PaletteScope};
use crate::model::SeriesModel;

pub fn enableAriaDecalForTree(seriesModel: &Rc<SeriesModel>) {
    let data = seriesModel.getData();
    let tree = data.tree().expect("the series data hosts a tree");
    let decalPaletteScope = PaletteScope::default();

    tree.eachNodeSimply(|node| {
        // Use decal of level 1 node
        let mut current = node.clone();
        while current.depth.get() > 1 {
            let Some(parentNode) = current.parentNode.borrow().upgrade() else { break };
            current = parentNode;
        }

        let name =
            if current.name.is_empty() { current.dataIndex.get().to_string() } else { current.name.to_string() };
        let decal = getDecalFromPalette(&seriesModel.ecModel(), &name, &decalPaletteScope, None);
        node.setVisual("decal", decal);
    });
}

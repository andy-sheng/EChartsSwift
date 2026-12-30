// Ported from echarts/src/chart/graph/install.ts — keep in sync with upstream

pub mod adjustEdge;
pub mod categoryFilter;
pub mod categoryVisual;
pub mod circularLayout;
pub mod circularLayoutHelper;
pub mod createView;
pub mod edgeVisual;
pub mod forceHelper;
pub mod forceLayout;
pub mod graphHelper;
pub mod simpleLayout;
pub mod simpleLayoutHelper;

#[path = "GraphSeries.rs"]
mod graph_series;
#[path = "GraphView.rs"]
mod graph_view;

use crate::component::helper::interactionMutex;
use crate::component::helper::roamHelper::registerRoamActionSimply;
use crate::coord::view::VIEW_COORD_SYS_DIMENSIONS;
use crate::core::coordinateSystem::{CoordinateSystemCreator, CoordinateSystemManager};
use crate::core::{
    registerAction, registerLayout, registerProcessor, registerVisual, ActionInfo, PRIORITY_PROCESSOR_DEFAULT,
    PRIORITY_VISUAL_CHART, PRIORITY_VISUAL_LAYOUT, PRIORITY_VISUAL_POST_CHART_LAYOUT,
};
use crate::util::types::COMPONENT_MAIN_TYPE_SERIES;
use crate::view::registerChartView;

pub use graph_series::SERIES_TYPE_GRAPH;

pub fn install() {
    // (upstream: `RoamController` registers the mutex action when its module loads)
    interactionMutex::install();

    registerChartView(SERIES_TYPE_GRAPH, || Box::<graph_view::GraphView>::default());
    graph_series::register();

    registerProcessor(PRIORITY_PROCESSOR_DEFAULT, categoryFilter::graphCategoryFilterStageHandler());

    registerVisual(PRIORITY_VISUAL_CHART, categoryVisual::graphCategoryVisualStageHandler());
    registerVisual(PRIORITY_VISUAL_CHART, edgeVisual::graphEdgeVisualStageHandler());

    registerLayout(PRIORITY_VISUAL_LAYOUT, simpleLayout::graphSimpleLayoutStageHandler());
    registerLayout(PRIORITY_VISUAL_POST_CHART_LAYOUT, circularLayout::graphCircularLayoutStageHandler());
    registerLayout(PRIORITY_VISUAL_LAYOUT, forceLayout::graphForceLayoutStageHandler());

    CoordinateSystemManager::register(
        "graphView",
        CoordinateSystemCreator {
            dimensions: &VIEW_COORD_SYS_DIMENSIONS,
            dimensionTypes: &[],
            create: createView::createViewCoordSys,
        },
    );

    // Register legacy focus actions
    registerAction(
        ActionInfo::new("focusNodeAdjacency", |_, _, _| None)
            .event("focusNodeAdjacency")
            .update("series:focusNodeAdjacency"),
    );

    registerAction(
        ActionInfo::new("unfocusNodeAdjacency", |_, _, _| None)
            .event("unfocusNodeAdjacency")
            .update("series:unfocusNodeAdjacency"),
    );

    registerRoamActionSimply(COMPONENT_MAIN_TYPE_SERIES, SERIES_TYPE_GRAPH);
}

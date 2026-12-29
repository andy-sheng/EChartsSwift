// Ported from echarts/src/chart/sankey/SankeySeries.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use jsvalue::{Object, Value};

use crate::chart::helper::createGraphFromNodeEdge::createGraphFromNodeEdge;
use crate::component::tooltip::{TooltipMarkupFragment, TooltipMarkupNameValueBlock};
use crate::coord::View;
use crate::data::{Graph, SeriesData};
use crate::model::mixin::TooltipFormatResult;
use crate::model::{registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel, LayoutMode, Model};
use crate::util::layout::LayoutRect;

pub const SERIES_TYPE_SANKEY: &str = "sankey";

/// The members that upstream has on the series model instance.
#[derive(Default)]
pub(super) struct SankeySeriesState {
    /// (It is mirrored into `series.coordinateSystem` as well.)
    pub coordinateSystem: RefCell<Option<Rc<View>>>,

    /// `[depth, model]`
    pub levelModels: RefCell<Vec<(f64, Model)>>,

    pub layoutInfo: Cell<Option<LayoutRect>>,

    /// `localX` and `localY` of the nodes that were dragged since the data was made. (Upstream writes them into the
    /// items of the option, which the data shares.)
    _localPositions: RefCell<BTreeMap<usize, [Value; 2]>>,
}

pub(super) fn sankeySeriesState(this: &ComponentModel) -> Rc<SankeySeriesState> {
    this.inner()
}

struct SankeySeriesModel;

impl ComponentHooks for SankeySeriesModel {
    /// Init a graph data structure from data in option series
    fn getInitialData(&self, this: &Rc<ComponentModel>, _ecModel: &GlobalModel) -> Option<Rc<SeriesData>> {
        let option = this.option().clone();
        let links = option.get("edges").or_falsy_ref(option.get("links"));
        let nodes = option.get("data").or_falsy_ref(option.get("nodes"));
        let levels = option.get("levels").as_array().unwrap_or_default();

        let state = sankeySeriesState(this);
        state._localPositions.borrow_mut().clear();
        let levelModels = levels
            .iter()
            .filter(|level| !level.get("depth").is_nullish() && level.get("depth").to_number() >= 0.0)
            // (Upstream throws an error in dev mode: levels[i].depth is mandatory and should be natural number.)
            .map(|level| (level.get("depth").to_number(), Model::child(level.clone(), this)))
            .collect();
        state.levelModels.replace(levelModels);

        let weakSeriesModel = Rc::downgrade(this);
        let beforeLink = |nodeData: &Rc<SeriesData>, edgeData: &Rc<SeriesData>| {
            let withLevelModel = |model: Model, seriesModel: &ComponentModel, layout: &Value| {
                let depth = layout.get("depth").to_number();
                let state = sankeySeriesState(seriesModel);
                let levelModels = state.levelModels.borrow();
                match levelModels.iter().rfind(|(levelDepth, _)| *levelDepth == depth) {
                    Some((_, levelModel)) => model.withParentModel(levelModel.clone()),
                    None => model,
                }
            };

            let weak = weakSeriesModel.clone();
            nodeData.wrapItemModel(move |model, idx| {
                let Some(seriesModel) = weak.upgrade() else { return model };
                if let Some([localX, localY]) = sankeySeriesState(&seriesModel)._localPositions.borrow().get(&idx) {
                    model.updateOption(|option| {
                        option.set("localX", localX.clone());
                        option.set("localY", localY.clone());
                    });
                }
                let layout = seriesModel.getData().getItemLayout(idx);
                withLevelModel(model, &seriesModel, &layout)
            });

            let weak = weakSeriesModel.clone();
            edgeData.wrapItemModel(move |model, idx| {
                let Some(seriesModel) = weak.upgrade() else { return model };
                let edge = getGraph(&seriesModel).getEdgeByIndex(idx);
                let layout = edge.map(|edge| edge.node1().getLayout()).unwrap_or_default();
                withLevelModel(model, &seriesModel, &layout)
            });
        };

        Some(createGraphFromNodeEdge(nodes, links, this, true, Some(&beforeLink)))
    }

    fn formatTooltip(
        &self, this: &Rc<ComponentModel>, dataIndex: usize, _multipleSeries: bool, dataType: Option<&str>,
    ) -> TooltipFormatResult {
        let noValue = |val: &Value| val.to_number().is_nan() || val.is_nullish();

        let params = this.getDataParams(dataIndex, dataType);
        // dataType === 'node' or empty do not show tooltip by default
        let (name, value) = if dataType == Some("edge") {
            let rawDataOpt = params.at("data");
            let edgeName = format!(
                "{} -- {}",
                rawDataOpt.get("source").to_js_string(),
                rawDataOpt.get("target").to_js_string()
            );
            (edgeName.into(), params.at("value").clone())
        }
        // dataType === 'node'
        else {
            let node = getGraph(this).getNodeByIndex(dataIndex);
            let value = node.map(|node| node.getLayout().get("value").clone()).unwrap_or_default();
            let name = params.at("data").get("name");
            (if name.is_nullish() { Value::Null } else { name.to_js_string().into() }, value)
        };
        TooltipFormatResult::Fragment(TooltipMarkupFragment::NameValue(TooltipMarkupNameValueBlock {
            name,
            noValue: noValue(&value),
            value,
            ..Default::default()
        }))
    }

    // Override Series.getDataParams()
    fn getDataParams(&self, this: &ComponentModel, dataIndex: usize, dataType: Option<&str>) -> Object {
        let mut params = this.baseDataParams(dataIndex, dataType);
        if dataType != Some("edge") {
            if let Some([localX, localY]) = sankeySeriesState(this)._localPositions.borrow().get(&dataIndex) {
                if let Some(data) = params.get_mut("data").and_then(Value::object_mut) {
                    data.set("localX", localX.clone());
                    data.set("localY", localY.clone());
                }
            }
        }
        if params.at("value").is_nullish() && dataType == Some("node") {
            if let Some(node) = getGraph(this).getNodeByIndex(dataIndex) {
                params.set("value", node.getLayout().get("value").clone());
            }
        }
        params
    }

    fn __ownRoamView(&self, this: &Rc<ComponentModel>) -> Option<Rc<View>> {
        sankeySeriesState(this).coordinateSystem.borrow().clone()
    }
}

pub(super) fn setNodePosition(this: &ComponentModel, dataIndex: usize, localPosition: [Value; 2]) {
    this.updateOption(|option| {
        let nodes = if option.at("data").truthy() { "data" } else { "nodes" };
        let dataItem = option.get_mut(nodes).and_then(Value::array_mut).and_then(|nodes| nodes.get_mut(dataIndex));
        if let Some(dataItem) = dataItem.and_then(Value::object_mut) {
            dataItem.set("localX", localPosition[0].clone());
            dataItem.set("localY", localPosition[1].clone());
        }
    });
    sankeySeriesState(this)._localPositions.borrow_mut().insert(dataIndex, localPosition);
}

/// Return the graphic data structure
pub(super) fn getGraph(this: &ComponentModel) -> Rc<Graph> {
    this.getData().graph().expect("the data of a sankey series hosts a graph")
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.sankey".into(),
        dependencies: &[],
        layoutMode: Some(LayoutMode::default()),
        defaultOption: include_str!("../../defaults/series.sankey.json"),
        hooks: || Box::new(SankeySeriesModel),
    });
}

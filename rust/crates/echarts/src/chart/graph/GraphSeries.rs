// Ported from echarts/src/chart/graph/GraphSeries.ts — keep in sync with upstream

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{obj, Str, Value};
use zrender::core::vector::VectorArray;

use super::forceHelper::ForceLayout;
use super::graphHelper::{getViewCoordSys, toArrayIndex};
use crate::chart::helper::createGraphFromNodeEdge::{createGraphFromNodeEdge, inheritEdgeLabel};
use crate::chart::helper::multipleGraphEdgeHelper::{createEdgeMapForCurveness, initCurvenessList};
use crate::component::tooltip::{
    defaultSeriesFormatTooltip, TooltipMarkupFragment, TooltipMarkupNameValueBlock,
};
use crate::coord::View;
use crate::data::{Graph, SeriesData, SeriesDimensionDefine};
use crate::model::mixin::TooltipFormatResult;
use crate::model::{
    fillDataTextStyle, registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel, Model, SeriesProps,
};
use crate::util::model::defaultEmphasis;
use crate::visual::LegendVisualProvider;

pub const SERIES_TYPE_GRAPH: &str = "graph";

/// The members that upstream has on the series model instance.
#[derive(Default)]
pub(super) struct GraphSeriesState {
    _categoriesData: RefCell<Option<Rc<SeriesData>>>,
    _categoriesModels: RefCell<Vec<Model>>,

    /// Preserved points during layouting
    pub preservedPoints: RefCell<Option<Rc<RefCell<HashMap<Str, VectorArray>>>>>,

    pub forceLayout: RefCell<Option<Rc<ForceLayout>>>,
}

pub(super) fn graphSeriesState(this: &ComponentModel) -> Rc<GraphSeriesState> {
    this.inner()
}

struct GraphSeriesModel;

impl ComponentHooks for GraphSeriesModel {
    fn seriesProps(&self) -> SeriesProps {
        SeriesProps { hasSymbolVisual: true, ..Default::default() }
    }

    fn init(&self, this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
        // (Upstream does it after `super.init`, on the items that the data shares with the option. It does it in
        // `mergeOption`, too, but only to the new option, which has been copied by then.)
        this.updateOption(|option| {
            let edges = if option.at("edges").truthy() { "edges" } else { "links" };
            fillDataTextStyle(option.get_mut(edges));
        });
        this.superInit(ecModel);

        // Provide data for legend select
        let getCategoriesDataOf = |this: &Rc<ComponentModel>| {
            let this = Rc::downgrade(this);
            move || getCategoriesData(&this.upgrade().expect("the legend asks for a series that exists"))
        };
        this.series.legendVisualProvider.replace(Some(Rc::new(LegendVisualProvider::new(
            getCategoriesDataOf(this),
            getCategoriesDataOf(this),
        ))));

        _updateCategoriesData(this);
    }

    fn mergeOption(&self, this: &Rc<ComponentModel>, option: &Value, ecModel: &Rc<GlobalModel>) {
        this.superMergeOption(option, ecModel);

        _updateCategoriesData(this);
    }

    fn mergeDefaultAndTheme(&self, this: &Rc<ComponentModel>, ecModel: &GlobalModel) {
        this.superMergeDefaultAndTheme(ecModel);
        this.updateOption(|option| defaultEmphasis(option, "edgeLabel", &["show"]));
    }

    fn getInitialData(&self, this: &Rc<ComponentModel>, _ecModel: &GlobalModel) -> Option<Rc<SeriesData>> {
        let option = this.option().clone();
        let edges = option.get("edges").or_falsy_ref(option.get("links"));
        let nodes = option.get("data").or_falsy_ref(option.get("nodes"));

        let beforeLink = |nodeData: &Rc<SeriesData>, edgeData: &Rc<SeriesData>| {
            let this = Rc::downgrade(this);
            // Overwrite nodeData.getItemModel to
            nodeData.wrapItemModel(move |model, _| {
                let Some(this) = this.upgrade() else { return model };
                let state = graphSeriesState(&this);
                let categoryIdx = toArrayIndex(&model.getShallow("category"));
                let categoryModel = categoryIdx.and_then(|idx| state._categoriesModels.borrow().get(idx).cloned());
                match (categoryModel, model.parentModel()) {
                    (Some(categoryModel), Some(parentModel)) => {
                        model.withParentModel(categoryModel.withParentModel(parentModel.clone()))
                    }
                    _ => model,
                }
            });

            inheritEdgeLabel(edgeData);
        };

        // auto curveness
        initCurvenessList(this);
        let data = createGraphFromNodeEdge(nodes, edges, this, true, Some(&beforeLink));
        let graph = data.graph().expect("the data hosts the graph");
        for edge in graph.edges.borrow().iter() {
            createEdgeMapForCurveness(&edge.node1(), &edge.node2(), this, edge.dataIndex.get().max(0) as usize);
        }
        Some(data)
    }

    fn formatTooltip(
        &self, this: &Rc<ComponentModel>, dataIndex: usize, multipleSeries: bool, dataType: Option<&str>,
    ) -> TooltipFormatResult {
        if dataType == Some("edge") {
            let nodeData = this.getData();
            let params = this.getDataParams(dataIndex, dataType);
            let value = params.at("value").clone();
            let edge = getGraph(this).getEdgeByIndex(dataIndex);
            let nameOf = |dataIndex: isize| nodeData.getName(dataIndex.max(0) as usize).to_string();
            let nameArr = edge
                .map(|edge| [nameOf(edge.node1().dataIndex.get()), nameOf(edge.node2().dataIndex.get())])
                .unwrap_or_default();

            return TooltipFormatResult::Fragment(TooltipMarkupFragment::NameValue(TooltipMarkupNameValueBlock {
                name: nameArr.join(" > ").into(),
                noValue: value.is_nullish(),
                value,
                ..Default::default()
            }));
        }
        // dataType === 'node' or empty
        TooltipFormatResult::Fragment(TooltipMarkupFragment::Section(defaultSeriesFormatTooltip(
            this,
            dataIndex,
            multipleSeries,
        )))
    }

    fn isAnimationEnabled(&self, this: &ComponentModel) -> bool {
        this.superIsAnimationEnabled()
            // Not enable animation when do force layout
            && !(this.get("layout").is("force") && this.get(["force", "layoutAnimation"]).truthy())
    }

    fn __ownRoamView(&self, this: &Rc<ComponentModel>) -> Option<Rc<View>> {
        // Be an exclusive coord sys of graph series iff it is a `View` coord sys.
        // Otherwise graph series is based on an external geo or Cartesian.
        getViewCoordSys(this)
    }
}

pub(super) fn getGraph(this: &ComponentModel) -> Rc<Graph> {
    this.getData().graph().expect("the data of a graph series hosts a graph")
}

pub(super) fn getEdgeData(this: &ComponentModel) -> Rc<SeriesData> {
    getGraph(this).edgeData()
}

pub(super) fn getCategoriesData(this: &ComponentModel) -> Rc<SeriesData> {
    graphSeriesState(this)._categoriesData.borrow().clone().expect("the series has been initialized")
}

fn _updateCategoriesData(this: &Rc<ComponentModel>) {
    let categories = this.option().get("categories").clone();
    let categories: Vec<Value> = categories
        .as_array()
        .unwrap_or_default()
        .iter()
        .map(|category| {
            // Data must has value
            if !category.get("value").is_nullish() {
                return category.clone();
            }
            let mut withValue = obj! { value: 0.0 };
            if let Some(category) = category.as_object() {
                withValue.extend(category);
            }
            withValue.into()
        })
        .collect();
    let valueDimension = SeriesDimensionDefine { name: Some("value".into()), ..Default::default() };
    let categoriesData = Rc::new(SeriesData::fromDimensions(vec![valueDimension], Rc::downgrade(this)));
    categoriesData.initData(&Value::from(categories), Vec::new(), None);

    let state = graphSeriesState(this);
    state._categoriesModels.replace((0..categoriesData.count()).map(|idx| categoriesData.getItemModel(idx)).collect());
    state._categoriesData.replace(Some(categoriesData));
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.graph".into(),
        dependencies: &["grid", "polar", "geo", "singleAxis", "calendar"],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.graph.json"),
        hooks: || Box::new(GraphSeriesModel),
    });
}

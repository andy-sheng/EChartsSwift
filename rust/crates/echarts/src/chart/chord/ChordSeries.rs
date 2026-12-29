// Ported from echarts/src/chart/chord/ChordSeries.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{Object, Value};

use crate::chart::helper::createGraphFromNodeEdge::{createGraphFromNodeEdge, inheritEdgeLabel};
use crate::component::tooltip::{TooltipMarkupFragment, TooltipMarkupNameValueBlock};
use crate::data::{Graph, SeriesData};
use crate::model::mixin::TooltipFormatResult;
use crate::model::{
    fillDataTextStyle, registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel,
};
use crate::visual::LegendVisualProvider;

pub const SERIES_TYPE_CHORD: &str = "chord";

struct ChordSeriesModel;

impl ComponentHooks for ChordSeriesModel {
    fn init(&self, this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
        // (Upstream does it after `super.init`, on the items that the data shares with the option. It does it in
        // `mergeOption`, too, but only to the new option, which has been copied by then.)
        this.updateOption(|option| {
            let edges = if option.at("edges").truthy() { "edges" } else { "links" };
            fillDataTextStyle(option.get_mut(edges));
        });
        this.superInit(ecModel);

        // Enable legend selection for each data item
        let weakData = Rc::downgrade(this);
        let weakRawData = weakData.clone();
        this.series.legendVisualProvider.replace(Some(Rc::new(LegendVisualProvider::new(
            move || weakData.upgrade().expect("the legend asks for a series that exists").getData(),
            move || weakRawData.upgrade().expect("the legend asks for a series that exists").getRawData(),
        ))));
    }

    fn getInitialData(&self, this: &Rc<ComponentModel>, _ecModel: &GlobalModel) -> Option<Rc<SeriesData>> {
        let option = this.option().clone();
        let edges = option.get("edges").or_falsy_ref(option.get("links"));
        let nodes = option.get("data").or_falsy_ref(option.get("nodes"));

        let beforeLink = |_: &Rc<SeriesData>, edgeData: &Rc<SeriesData>| inheritEdgeLabel(edgeData);
        Some(createGraphFromNodeEdge(nodes, edges, this, true, Some(&beforeLink)))
    }

    fn formatTooltip(
        &self, this: &Rc<ComponentModel>, dataIndex: usize, _multipleSeries: bool, dataType: Option<&str>,
    ) -> TooltipFormatResult {
        let params = this.getDataParams(dataIndex, dataType);
        let value = params.at("value").clone();

        let name = if dataType == Some("edge") {
            let nodeData = this.getData();
            let edge = getGraph(this).getEdgeByIndex(dataIndex);
            let nameOf = |dataIndex: isize| nodeData.getName(dataIndex.max(0) as usize).to_string();
            let nameArr = edge.map(|edge| {
                [nameOf(edge.node1().dataIndex.get()), nameOf(edge.node2().dataIndex.get())]
            });
            nameArr.unwrap_or_default().join(" > ").into()
        }
        // dataType === 'node' or empty
        else {
            params.at("name").clone()
        };
        TooltipFormatResult::Fragment(TooltipMarkupFragment::NameValue(TooltipMarkupNameValueBlock {
            name,
            noValue: value.is_nullish(),
            value,
            ..Default::default()
        }))
    }

    fn getDataParams(&self, this: &ComponentModel, dataIndex: usize, dataType: Option<&str>) -> Object {
        let mut params = this.baseDataParams(dataIndex, dataType);
        if dataType == Some("node") {
            let nodeData = this.getData();
            // Set name if not already set
            if params.at("name").is_nullish() {
                params.set("name", nodeData.getName(dataIndex));
            }
            // Set value if not already set
            if params.at("value").is_nullish() {
                if let Some(node) = getGraph(this).getNodeByIndex(dataIndex) {
                    let nodeValue: Value = node.getLayout().get("value").clone();
                    params.set("value", nodeValue);
                }
            }
        }
        params
    }
}

pub(super) fn getGraph(this: &ComponentModel) -> Rc<Graph> {
    this.getData().graph().expect("the data of a chord series hosts a graph")
}

pub(super) fn getEdgeData(this: &ComponentModel) -> Rc<SeriesData> {
    getGraph(this).edgeData()
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.chord".into(),
        dependencies: &[],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.chord.json"),
        hooks: || Box::new(ChordSeriesModel),
    });
}

// Ported from echarts/src/chart/helper/createGraphFromNodeEdge.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{Str, Value};

use super::createSeriesData::createSeriesData;
use crate::core::coordinateSystem::CoordinateSystemManager;
use crate::data::helper::createDimensions::{prepareSeriesDataSchema, PrepareSeriesDataSchemaParams};
use crate::data::helper::linkSeriesData::{linkSeriesData, LinkedStructOpt};
use crate::data::{createSourceFromSeriesDataOption, Graph, SeriesData, SeriesDimensionDefine};
use crate::model::{ResolveParentPath, SeriesModel};
use crate::util::model::convertOptionIdName;

/// Returns the data of the nodes, which has the graph. (Upstream returns the graph, whose data keeps itself alive.)
pub fn createGraphFromNodeEdge(
    nodes: &Value, edges: &Value, seriesModel: &Rc<SeriesModel>, directed: bool,
    beforeLink: Option<&dyn Fn(&Rc<SeriesData>, &Rc<SeriesData>)>,
) -> Rc<SeriesData> {
    // ??? TODO
    // support dataset?
    let graph = Graph::new(directed);
    // `addNode` refuses a node whose id or name is already taken. (Upstream keeps it in the data, and throws in
    // `graph.update`, because the data is longer than `graph.nodes`. Here it is left out.)
    let mut validNodes = Vec::new();
    let nodeList = nodes.as_array().unwrap_or_default();
    for (i, node) in nodeList.iter().enumerate() {
        // Id, name, dataIndex
        let id = node.get("id").clone().or(node.get("name").clone()).or(i as f64);
        if graph.addNode(Some(id.to_js_string().into()), Some(validNodes.len())).is_some() {
            validNodes.push(node.clone());
        }
    }
    let validNodes = (validNodes.len() < nodeList.len()).then(|| Value::from(validNodes));
    let nodes = validNodes.as_ref().unwrap_or(nodes);

    let mut linkNameList: Vec<Option<Str>> = Vec::new();
    let mut validEdges = Vec::new();
    for link in edges.as_array().unwrap_or_default() {
        let source = link.get("source");
        let target = link.get("target");
        // addEdge may fail when source or target not exists
        if graph.addEdge(source, target, Some(validEdges.len())).is_some() {
            validEdges.push(link.clone());
            let name = || format!("{} > {}", source.to_js_string(), target.to_js_string()).into();
            linkNameList.push(Some(convertOptionIdName(link.get("id")).unwrap_or_else(name)));
        }
    }

    let coordSys = seriesModel.get("coordinateSystem");
    let nodeData = if let Some("cartesian2d" | "polar" | "matrix") = coordSys.as_str() {
        createSeriesData(Some(nodes), seriesModel, Default::default())
    } else {
        let coordSysCtor = coordSys.as_str().and_then(CoordinateSystemManager::get);
        let coordDimensions = coordSysCtor.map_or(&[][..], |coordSysCtor| coordSysCtor.dimensions);
        // FIXME: Some geo do not need `value` dimenson, whereas `calendar` needs
        // `value` dimension, but graph need `value` dimension. It's better to
        // uniform this behavior.
        // (Upstream adds `value` to a copy that it does not use.)

        let source = createSourceFromSeriesDataOption(nodes);
        let schema = prepareSeriesDataSchema(
            &source,
            PrepareSeriesDataSchemaParams {
                coordDimensions: coordDimensions.iter().map(|dim| (*dim).into()).collect(),
                encodeDefine: seriesModel.getEncode(),
                ..Default::default()
            },
        );
        let nodeData = Rc::new(SeriesData::fromDimensions(schema.dimensions, Rc::downgrade(seriesModel)));
        nodeData.initData(source, Vec::new(), None);
        nodeData
    };

    let valueDimension = SeriesDimensionDefine { name: Some("value".into()), ..Default::default() };
    let edgeData = Rc::new(SeriesData::fromDimensions(vec![valueDimension], Rc::downgrade(seriesModel)));
    edgeData.initData(createSourceFromSeriesDataOption(&validEdges.into()), linkNameList, None);

    if let Some(beforeLink) = beforeLink {
        beforeLink(&nodeData, &edgeData);
    }

    let weakGraph = Rc::downgrade(&graph);
    let update = Rc::new(move || {
        if let Some(graph) = weakGraph.upgrade() {
            graph.update();
        }
    });
    let weakGraph = Rc::downgrade(&graph);
    let setData = Rc::new(move |dataType: &str, data: &Rc<SeriesData>| {
        if let Some(graph) = weakGraph.upgrade() {
            // datasAttr
            graph.setData(if dataType == "edge" { "edgeData" } else { "data" }, data);
        }
    });
    linkSeriesData(
        &nodeData,
        Rc::new(LinkedStructOpt { struct_: graph.clone(), update, setData }),
        Some(vec![("node".into(), nodeData.clone()), ("edge".into(), edgeData)]),
    );

    // Update dataIndex of nodes and edges because invalid edge may be removed
    graph.update();

    nodeData
}

/// The part of `beforeLink` that `ChordSeries` and `GraphSeries` of upstream have in common: the labels of the edges
/// inherit from `edgeLabel` of the series.
pub fn inheritEdgeLabel(edgeData: &SeriesData) {
    fn resolveParentPath(pathArr: &[&str]) -> Vec<String> {
        let mut newPathArr: Vec<String> = pathArr.iter().map(|path| path.to_string()).collect();
        if pathArr.first() == Some(&"label") {
            newPathArr[0] = "edgeLabel".into();
        } else if pathArr.get(1) == Some(&"label") {
            newPathArr[1] = "edgeLabel".into();
        }
        newPathArr
    }

    // TODO Inherit resolveParentPath by default in Model#getModel?
    let resolve: ResolveParentPath = Rc::new(resolveParentPath);
    edgeData.wrapItemModel(move |model, _| model.withResolveParentPathOfChildren(resolve.clone()));
}

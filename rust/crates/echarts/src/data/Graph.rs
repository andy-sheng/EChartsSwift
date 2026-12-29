// Ported from echarts/src/data/Graph.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::rc::{Rc, Weak};

use jsvalue::{num_to_string, obj, Object, Str, Value};

use super::SeriesData;
use crate::model::Model;
use crate::util::types::DimensionLoose;
use zrender::El;

// id may be function name of Object, add a prefix to avoid this problem.
fn generateNodeKey(id: &str) -> Str {
    format!("_EC_{id}").into()
}

/// The node and edge data indices that belong together, `{node: [...], edge: [...]}`.
/// (A negative dataIndex has no element downstream, so it is not kept.)
#[derive(Default)]
pub struct GraphDataIndices {
    pub node: Vec<usize>,
    pub edge: Vec<usize>,
}

impl From<GraphDataIndices> for Value {
    fn from(indices: GraphDataIndices) -> Value {
        let list = |indices: Vec<usize>| indices.into_iter().map(|idx| Value::from(idx as f64)).collect::<Vec<_>>();
        obj! { edge: list(indices.edge), node: list(indices.node) }.into()
    }
}

pub struct Graph {
    pub nodes: RefCell<Vec<Rc<GraphNode>>>,

    pub edges: RefCell<Vec<Rc<GraphEdge>>>,

    data: RefCell<Weak<SeriesData>>,

    edgeData: RefCell<Weak<SeriesData>>,

    /// Whether directed graph.
    _directed: bool,

    _nodesMap: RefCell<HashMap<Str, Rc<GraphNode>>>,

    _edgesMap: RefCell<HashMap<Str, Rc<GraphEdge>>>,
}

impl Graph {
    pub fn new(directed: bool) -> Rc<Graph> {
        Rc::new(Graph {
            nodes: RefCell::default(),
            edges: RefCell::default(),
            data: RefCell::new(Weak::new()),
            edgeData: RefCell::new(Weak::new()),
            _directed: directed,
            _nodesMap: RefCell::default(),
            _edgesMap: RefCell::default(),
        })
    }

    /// `graph.data`
    pub fn data(&self) -> Rc<SeriesData> {
        self.data.borrow().upgrade().expect("the data of the graph exists")
    }

    /// `graph.edgeData`
    pub fn edgeData(&self) -> Rc<SeriesData> {
        self.edgeData.borrow().upgrade().expect("the edge data of the graph exists")
    }

    /// upstream: `graph.data = data` and `graph.edgeData = data` of `linkSeriesData`
    pub(crate) fn setData(&self, attr: &str, data: &Rc<SeriesData>) {
        match attr {
            "edgeData" => self.edgeData.replace(Rc::downgrade(data)),
            _ => self.data.replace(Rc::downgrade(data)),
        };
    }

    /// If is directed graph
    pub fn isDirected(&self) -> bool {
        self._directed
    }

    /// Add a new node
    pub fn addNode(self: &Rc<Self>, id: Option<Str>, dataIndex: Option<usize>) -> Option<Rc<GraphNode>> {
        let id = id.unwrap_or_else(|| dataIndex.map(|idx| num_to_string(idx as f64).into()).unwrap_or_default());

        let key = generateNodeKey(&id);
        if self._nodesMap.borrow().contains_key(&key) {
            // (Upstream warns in dev mode: Graph nodes have duplicate name or id.)
            return None;
        }

        let node = GraphNode::new(id, dataIndex.map_or(-1, |idx| idx as isize));
        node.hostGraph.replace(Rc::downgrade(self));

        self.nodes.borrow_mut().push(node.clone());

        self._nodesMap.borrow_mut().insert(key, node.clone());
        Some(node)
    }

    /// Get node by data index
    pub fn getNodeByIndex(&self, dataIndex: usize) -> Option<Rc<GraphNode>> {
        let rawIdx = self.data().getRawIndex(dataIndex);
        self.nodes.borrow().get(rawIdx).cloned()
    }

    /// Get node by id
    pub fn getNodeById(&self, id: &str) -> Option<Rc<GraphNode>> {
        self._nodesMap.borrow().get(&generateNodeKey(id)).cloned()
    }

    /// A node of `addEdge`: a node, its index in `nodes`, or its id
    fn nodeOf(&self, n: &GraphNodeArg) -> Option<Rc<GraphNode>> {
        match n {
            GraphNodeArg::Node(node) => Some(node.clone()),
            // PENDING
            GraphNodeArg::Value(Value::Num(index)) => self.nodes.borrow().get(*index as usize).cloned(),
            GraphNodeArg::Value(value) => self._nodesMap.borrow().get(&generateNodeKey(&value.to_js_string())).cloned(),
        }
    }

    /// Add a new edge
    pub fn addEdge(
        self: &Rc<Self>, n1: impl Into<GraphNodeArg>, n2: impl Into<GraphNodeArg>, dataIndex: Option<usize>,
    ) -> Option<Rc<GraphEdge>> {
        let (Some(n1), Some(n2)) = (self.nodeOf(&n1.into()), self.nodeOf(&n2.into())) else { return None };

        let key: Str = format!("{}-{}", n1.id, n2.id).into();

        let edge = GraphEdge::new(&n1, &n2, dataIndex.map_or(-1, |idx| idx as isize));
        edge.hostGraph.replace(Rc::downgrade(self));

        if self._directed {
            n1.outEdges.borrow_mut().push(edge.clone());
            n2.inEdges.borrow_mut().push(edge.clone());
        }
        n1.edges.borrow_mut().push(edge.clone());
        if !Rc::ptr_eq(&n1, &n2) {
            n2.edges.borrow_mut().push(edge.clone());
        }

        self.edges.borrow_mut().push(edge.clone());
        self._edgesMap.borrow_mut().insert(key, edge.clone());

        Some(edge)
    }

    /// Get edge by data index
    pub fn getEdgeByIndex(&self, dataIndex: usize) -> Option<Rc<GraphEdge>> {
        let rawIdx = self.edgeData().getRawIndex(dataIndex);
        self.edges.borrow().get(rawIdx).cloned()
    }

    /// Get edge by two linked nodes
    pub fn getEdge(&self, n1: &str, n2: &str) -> Option<Rc<GraphEdge>> {
        let edgesMap = self._edgesMap.borrow();

        if self._directed {
            edgesMap.get(&Str::from(format!("{n1}-{n2}"))).cloned()
        } else {
            edgesMap
                .get(&Str::from(format!("{n1}-{n2}")))
                .or_else(|| edgesMap.get(&Str::from(format!("{n2}-{n1}"))))
                .cloned()
        }
    }

    /// Iterate all nodes
    pub fn eachNode(&self, mut cb: impl FnMut(&Rc<GraphNode>, usize)) {
        let nodes = self.nodes.borrow().clone();
        for (i, node) in nodes.iter().enumerate() {
            if node.dataIndex.get() >= 0 {
                cb(node, i);
            }
        }
    }

    /// Iterate all edges
    pub fn eachEdge(&self, mut cb: impl FnMut(&Rc<GraphEdge>, usize)) {
        let edges = self.edges.borrow().clone();
        for (i, edge) in edges.iter().enumerate() {
            if edge.dataIndex.get() >= 0 && edge.node1().dataIndex.get() >= 0 && edge.node2().dataIndex.get() >= 0 {
                cb(edge, i);
            }
        }
    }

    /// Breadth first traverse.
    /// `cb` returns true to stop traversing; it gets the node and the node it was come from.
    pub fn breadthFirstTraverse(
        &self, mut cb: impl FnMut(&Rc<GraphNode>, Option<&Rc<GraphNode>>) -> bool, startNode: &GraphNodeArg,
        direction: &str,
    ) {
        let startNode = match startNode {
            GraphNodeArg::Node(node) => Some(node.clone()),
            GraphNodeArg::Value(value) => {
                self._nodesMap.borrow().get(&generateNodeKey(&value.to_js_string())).cloned()
            }
        };
        let Some(startNode) = startNode else { return };

        let edgesOf = |node: &Rc<GraphNode>| match direction {
            "out" => node.outEdges.borrow().clone(),
            "in" => node.inEdges.borrow().clone(),
            _ => node.edges.borrow().clone(),
        };

        for node in self.nodes.borrow().iter() {
            node.__visited.set(false);
        }

        if cb(&startNode, None) {
            return;
        }

        let mut queue = std::collections::VecDeque::from([startNode]);
        while let Some(currentNode) = queue.pop_front() {
            for e in edgesOf(&currentNode) {
                let otherNode = if Rc::ptr_eq(&e.node1(), &currentNode) { e.node2() } else { e.node1() };
                if !otherNode.__visited.get() {
                    if cb(&otherNode, Some(&currentNode)) {
                        // Stop traversing
                        return;
                    }
                    otherNode.__visited.set(true);
                    queue.push_back(otherNode);
                }
            }
        }
    }

    // TODO: depthFirstTraverse

    // Filter update
    pub fn update(&self) {
        let data = self.data();
        let edgeData = self.edgeData();
        let nodes = self.nodes.borrow().clone();
        let edges = self.edges.borrow().clone();

        for node in &nodes {
            node.dataIndex.set(-1);
        }
        for i in 0..data.count() {
            nodes[data.getRawIndex(i)].dataIndex.set(i as isize);
        }

        edgeData.filterSelf::<Str>(&[], |_, idx| {
            let edge = &edges[edgeData.getRawIndex(idx)];
            edge.node1().dataIndex.get() >= 0 && edge.node2().dataIndex.get() >= 0
        });

        // Update edge
        for edge in &edges {
            edge.dataIndex.set(-1);
        }
        for i in 0..edgeData.count() {
            edges[edgeData.getRawIndex(i)].dataIndex.set(i as isize);
        }
    }

    /// upstream: `clone` (which the `Clone` trait name of an `Rc<Graph>` would shadow)
    pub fn cloneGraph(&self) -> Rc<Graph> {
        let graph = Graph::new(self._directed);
        for node in self.nodes.borrow().iter() {
            graph.addNode(Some(node.id.clone()), node.dataIndex.get().try_into().ok());
        }
        for e in self.edges.borrow().iter() {
            graph.addEdge(e.node1().id.clone(), e.node2().id.clone(), e.dataIndex.get().try_into().ok());
        }
        graph
    }
}

/// A node that `addEdge` or `breadthFirstTraverse` accepts: the node itself, or (as a `Value`) its index in
/// `nodes` when a number, else its id
pub enum GraphNodeArg {
    Node(Rc<GraphNode>),
    Value(Value),
}

impl From<Rc<GraphNode>> for GraphNodeArg {
    fn from(node: Rc<GraphNode>) -> Self {
        GraphNodeArg::Node(node)
    }
}
impl From<&Rc<GraphNode>> for GraphNodeArg {
    fn from(node: &Rc<GraphNode>) -> Self {
        GraphNodeArg::Node(node.clone())
    }
}
impl From<&Value> for GraphNodeArg {
    fn from(value: &Value) -> Self {
        GraphNodeArg::Value(value.clone())
    }
}
impl From<Str> for GraphNodeArg {
    fn from(id: Str) -> Self {
        GraphNodeArg::Value(id.into())
    }
}

pub struct GraphNode {
    pub id: Str,

    pub inEdges: RefCell<Vec<Rc<GraphEdge>>>,

    pub outEdges: RefCell<Vec<Rc<GraphEdge>>>,

    pub edges: RefCell<Vec<Rc<GraphEdge>>>,

    pub hostGraph: RefCell<Weak<Graph>>,

    pub dataIndex: Cell<isize>,

    // Used in traverse of Graph
    __visited: Cell<bool>,
}

impl GraphNode {
    pub fn new(id: Str, dataIndex: isize) -> Rc<GraphNode> {
        Rc::new(GraphNode {
            id,
            inEdges: RefCell::default(),
            outEdges: RefCell::default(),
            edges: RefCell::default(),
            hostGraph: RefCell::new(Weak::new()),
            dataIndex: Cell::new(dataIndex),
            __visited: Cell::new(false),
        })
    }

    fn data(&self) -> Rc<SeriesData> {
        self.hostGraph.borrow().upgrade().expect("the host graph of the node exists").data()
    }

    pub fn degree(&self) -> usize {
        self.edges.borrow().len()
    }

    pub fn inDegree(&self) -> usize {
        self.inEdges.borrow().len()
    }

    pub fn outDegree(&self) -> usize {
        self.outEdges.borrow().len()
    }

    pub fn getModel(&self) -> Option<Model> {
        if self.dataIndex.get() < 0 {
            return None;
        }
        Some(self.data().getItemModel(self.dataIndex.get() as usize))
    }

    pub fn getAdjacentDataIndices(&self) -> GraphDataIndices {
        let mut dataIndices = GraphDataIndices::default();
        for adjacentEdge in self.edges.borrow().iter() {
            if adjacentEdge.dataIndex.get() < 0 {
                continue;
            }
            dataIndices.edge.push(adjacentEdge.dataIndex.get() as usize);
            for node in [adjacentEdge.node1(), adjacentEdge.node2()] {
                if node.dataIndex.get() >= 0 {
                    dataIndices.node.push(node.dataIndex.get() as usize);
                }
            }
        }
        dataIndices
    }

    pub fn getTrajectoryDataIndices(&self) -> GraphDataIndices {
        let mut connectedEdgesMap = BTreeSet::new();
        let mut connectedNodesMap = BTreeSet::new();

        for adjacentEdge in self.edges.borrow().iter() {
            if adjacentEdge.dataIndex.get() < 0 {
                continue;
            }

            connectedEdgesMap.insert(adjacentEdge.dataIndex.get() as usize);

            traverseTrajectory(&adjacentEdge.node1(), &adjacentEdge.node2(), &mut connectedEdgesMap, &mut connectedNodesMap);
        }

        GraphDataIndices {
            edge: connectedEdgesMap.into_iter().collect(),
            node: connectedNodesMap.into_iter().collect(),
        }
    }
}

/// The common part of `getTrajectoryDataIndices` of the node and the edge: collect everything that leads into
/// `node1` and out of `node2`.
fn traverseTrajectory(
    node1: &Rc<GraphNode>, node2: &Rc<GraphNode>, connectedEdgesMap: &mut BTreeSet<usize>,
    connectedNodesMap: &mut BTreeSet<usize>,
) {
    let mut sourceNodesQueue = vec![node1.clone()];

    let mut nodeIteratorIndex = 0;
    while nodeIteratorIndex < sourceNodesQueue.len() {
        let sourceNode = sourceNodesQueue[nodeIteratorIndex].clone();
        nodeIteratorIndex += 1;
        if sourceNode.dataIndex.get() >= 0 {
            connectedNodesMap.insert(sourceNode.dataIndex.get() as usize);
        }

        for inEdge in sourceNode.inEdges.borrow().iter() {
            let inEdgeDataIndex = inEdge.dataIndex.get();
            if inEdgeDataIndex >= 0 && connectedEdgesMap.insert(inEdgeDataIndex as usize) {
                sourceNodesQueue.push(inEdge.node1());
            }
        }
    }

    let mut targetNodesQueue = vec![node2.clone()];

    nodeIteratorIndex = 0;
    while nodeIteratorIndex < targetNodesQueue.len() {
        let targetNode = targetNodesQueue[nodeIteratorIndex].clone();
        nodeIteratorIndex += 1;
        if targetNode.dataIndex.get() >= 0 {
            connectedNodesMap.insert(targetNode.dataIndex.get() as usize);
        }

        for outEdge in targetNode.outEdges.borrow().iter() {
            let outEdgeDataIndex = outEdge.dataIndex.get();
            if outEdgeDataIndex >= 0 && connectedEdgesMap.insert(outEdgeDataIndex as usize) {
                targetNodesQueue.push(outEdge.node2());
            }
        }
    }
}

pub struct GraphEdge {
    /// The first node. If directed graph, it represents the source node.
    /// (A `Weak`, because the nodes keep their edges alive; the graph keeps the nodes.)
    node1: Weak<GraphNode>,
    /// The second node. If directed graph, it represents the target node.
    node2: Weak<GraphNode>,

    pub dataIndex: Cell<isize>,

    pub hostGraph: RefCell<Weak<Graph>>,
}

impl GraphEdge {
    pub fn new(n1: &Rc<GraphNode>, n2: &Rc<GraphNode>, dataIndex: isize) -> Rc<GraphEdge> {
        Rc::new(GraphEdge {
            node1: Rc::downgrade(n1),
            node2: Rc::downgrade(n2),
            dataIndex: Cell::new(dataIndex),
            hostGraph: RefCell::new(Weak::new()),
        })
    }

    pub fn node1(&self) -> Rc<GraphNode> {
        self.node1.upgrade().expect("the first node of the edge exists")
    }

    pub fn node2(&self) -> Rc<GraphNode> {
        self.node2.upgrade().expect("the second node of the edge exists")
    }

    fn data(&self) -> Rc<SeriesData> {
        self.hostGraph.borrow().upgrade().expect("the host graph of the edge exists").edgeData()
    }

    pub fn getModel(&self) -> Option<Model> {
        if self.dataIndex.get() < 0 {
            return None;
        }
        Some(self.data().getItemModel(self.dataIndex.get() as usize))
    }

    pub fn getAdjacentDataIndices(&self) -> GraphDataIndices {
        let mut dataIndices = GraphDataIndices::default();
        if self.dataIndex.get() >= 0 {
            dataIndices.edge.push(self.dataIndex.get() as usize);
        }
        for node in [self.node1(), self.node2()] {
            if node.dataIndex.get() >= 0 {
                dataIndices.node.push(node.dataIndex.get() as usize);
            }
        }
        dataIndices
    }

    pub fn getTrajectoryDataIndices(&self) -> GraphDataIndices {
        let mut connectedEdgesMap = BTreeSet::new();
        let mut connectedNodesMap = BTreeSet::new();

        if self.dataIndex.get() >= 0 {
            connectedEdgesMap.insert(self.dataIndex.get() as usize);
        }

        traverseTrajectory(&self.node1(), &self.node2(), &mut connectedEdgesMap, &mut connectedNodesMap);

        GraphDataIndices {
            edge: connectedEdgesMap.into_iter().collect(),
            node: connectedNodesMap.into_iter().collect(),
        }
    }
}

// upstream: `createGraphDataProxyMixin`, mixed into both GraphNode (on `data`) and GraphEdge (on `edgeData`)
macro_rules! graphDataProxyMixin {
    ($host:ident) => {
        impl $host {
            /// @param dimension Default 'value'. can be 'a', 'b', 'c', 'd', 'e'.
            pub fn getValue(&self, dimension: Option<DimensionLoose>) -> f64 {
                if self.dataIndex.get() < 0 {
                    return f64::NAN;
                }
                let data = self.data();
                let dimension = data.getDimensionIndex(dimension.unwrap_or_else(|| "value".into()));
                data.getStore().get(dimension.unwrap_or(usize::MAX), self.dataIndex.get() as usize)
            }

            pub fn setVisual(&self, key: impl Into<Str>, value: impl Into<Value>) {
                if self.dataIndex.get() >= 0 {
                    self.data().setItemVisual(self.dataIndex.get() as usize, key, value);
                }
            }

            /// upstream: `setVisual(obj)`
            pub fn setVisuals(&self, obj: &Object) {
                if self.dataIndex.get() >= 0 {
                    self.data().setItemVisuals(self.dataIndex.get() as usize, obj);
                }
            }

            pub fn getVisual(&self, key: &str) -> Value {
                if self.dataIndex.get() < 0 {
                    return Value::Undefined;
                }
                self.data().getItemVisual(self.dataIndex.get() as usize, key)
            }

            pub fn setLayout(&self, layout: impl Into<Value>, merge: bool) {
                if self.dataIndex.get() >= 0 {
                    let data = self.data();
                    let idx = self.dataIndex.get() as usize;
                    let layout = layout.into();
                    match (merge, layout.as_object()) {
                        (true, Some(layout)) => data.mergeItemLayout(idx, layout),
                        _ => data.setItemLayout(idx, layout),
                    }
                }
            }

            pub fn getLayout(&self) -> Value {
                if self.dataIndex.get() < 0 {
                    return Value::Undefined;
                }
                self.data().getItemLayout(self.dataIndex.get() as usize)
            }

            pub fn getGraphicEl(&self) -> Option<El> {
                if self.dataIndex.get() < 0 {
                    return None;
                }
                self.data().getItemGraphicEl(self.dataIndex.get() as usize)
            }

            pub fn getRawIndex(&self) -> usize {
                self.data().getRawIndex(self.dataIndex.get().max(0) as usize)
            }
        }
    };
}

graphDataProxyMixin!(GraphNode);
graphDataProxyMixin!(GraphEdge);

impl SeriesData {
    /// `data.graph`: the host graph if List is used to store graph nodes or edges
    pub fn graph(&self) -> Option<Rc<Graph>> {
        self.linkedStruct::<Graph>()
    }
}

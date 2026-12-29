// Ported from echarts/src/chart/sankey/SankeyView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Value};
use zrender::core::{jsMath, BoundingRect, PathProxy};
use zrender::graphic::shape::{BuildOptions, RectShape};
use zrender::graphic::{Group, Path};
use zrender::element::Draggable;
use zrender::El;

use super::sankey_series::{getGraph, sankeySeriesState};
use crate::animation::basicTransition::{initProps, AnimateOrSetPropsOption};
use crate::component::helper::roamHelper::{
    createIsInSelfByPointerCheckerEl, createViewCoordSysSimply, updateRoamControllerSimply,
};
use crate::component::helper::RoamController;
use crate::coord::view::{applyViewCoordSysTransToElement, VIEW_COORD_SYS_TRANS_OVERALL};
use crate::core::Api;
use crate::data::{GraphEdge, SeriesData};
use crate::label::labelStyle::{getLabelStatesModels, setLabelStyle, DefaultText, LabelFetcher, SetLabelStyleOpt};
use crate::model::mixin::DataParamsOpt;
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::util::innerStore::getECData;
use crate::util::states::{setStatesStylesFromModel, toggleHoverEmphasis};
use crate::util::types::getECElement;
use crate::view::{View, ViewHooks};

zrender::shape! {
    /// upstream: `SankeyPath`
    SankeyPathShape, "sankey" {
        x1: f64 = 0.0,
        y1: f64 = 0.0,

        x2: f64 = 0.0,
        y2: f64 = 0.0,

        cpx1: f64 = 0.0,
        cpy1: f64 = 0.0,

        cpx2: f64 = 0.0,
        cpy2: f64 = 0.0,

        extent: f64 = 0.0,
        /// `orient === 'vertical'`
        isVertical: bool = false,
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let extent = self.extent;
            ctx.moveTo(self.x1, self.y1);
            ctx.bezierCurveTo(self.cpx1, self.cpy1, self.cpx2, self.cpy2, self.x2, self.y2);
            if self.isVertical {
                ctx.lineTo(self.x2 + extent, self.y2);
                ctx.bezierCurveTo(
                    self.cpx2 + extent, self.cpy2, self.cpx1 + extent, self.cpy1, self.x1 + extent, self.y1,
                );
            } else {
                ctx.lineTo(self.x2, self.y2 + extent);
                ctx.bezierCurveTo(
                    self.cpx2, self.cpy2 + extent, self.cpx1, self.cpy1 + extent, self.x1, self.y1 + extent,
                );
            }
            ctx.closePath();
        }
    }
}

pub struct SankeyView {
    _mainGroup: El,
    // private _focusAdjacencyDisabled = false;
    _data: RefCell<Option<Rc<SeriesData>>>,

    _controller: RefCell<Option<Rc<RoamController>>>,
    _firstRender: Cell<bool>,
}

impl Default for SankeyView {
    fn default() -> SankeyView {
        SankeyView {
            _mainGroup: Group::new(),
            _data: RefCell::default(),
            _controller: RefCell::default(),
            _firstRender: Cell::new(false),
        }
    }
}

impl ViewHooks for SankeyView {
    fn init(&self, this: &Rc<View>, _ecModel: &Rc<GlobalModel>, api: &Api) {
        self._controller.replace(Some(RoamController::new(&api.getZr())));
        this.group.add(&self._mainGroup);
        self._firstRender.set(true);
    }

    fn render(&self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, api: &Api, _: &Value) {
        let graph = getGraph(seriesModel);
        let mainGroup = &self._mainGroup;
        let Some(layoutInfo) = sankeySeriesState(seriesModel).layoutInfo.get() else {
            // The links form a cycle, see `sankeyLayout`.
            mainGroup.removeAll();
            return;
        };
        // view width
        let width = layoutInfo.width;
        // view height
        let height = layoutInfo.height;
        let nodeData = seriesModel.getData();
        let edgeData = seriesModel.getDataOf(Some("edge"));
        let orient = seriesModel.get("orient");
        let isVertical = orient.is("vertical");

        mainGroup.removeAll();

        mainGroup.setPosition(layoutInfo.x, layoutInfo.y);

        self._updateViewCoordSys(this, seriesModel, api);

        updateRoamControllerSimply(
            seriesModel,
            api,
            self._controller.borrow().as_ref().expect("`init` created the controller"),
            createIsInSelfByPointerCheckerEl(mainGroup),
            None,
            None,
            Value::Undefined,
            false,
        );

        // generate a bezire Curve for each edge
        graph.eachEdge(|edge, _| {
            let edgeDataIndex = edge.dataIndex.get() as usize;
            let Some(edgeModel) = edge.getModel() else { return };
            let lineStyleModel = edgeModel.getModel("lineStyle");
            let curvature = lineStyleModel.get("curveness").to_number();
            // The position of a node: `localX` and `localY` are where it was dragged to.
            let positionOf = |node: &Rc<crate::data::GraphNode>| {
                let layout = node.getLayout();
                let model = node.getModel().expect("the nodes of the edge are not removed");
                let [dragX, dragY] = [model.get("localX"), model.get("localY")];
                let number = |key: &str| layout.get(key).to_number();
                (
                    if !dragX.is_nullish() { dragX.to_number() * width } else { number("x") },
                    if !dragY.is_nullish() { dragY.to_number() * height } else { number("y") },
                    number("dx"),
                    number("dy"),
                )
            };
            let (n1X, n1Y, n1Dx, n1Dy) = positionOf(&edge.node1());
            let (n2X, n2Y, _, _) = positionOf(&edge.node2());
            let edgeLayout = edge.getLayout();
            let [edgeDy, edgeSy, edgeTy] = ["dy", "sy", "ty"].map(|key| edgeLayout.get(key).to_number());

            let extent = jsMath::max(1.0, edgeDy);

            let shape = if isVertical {
                let x1 = n1X + edgeSy;
                let y1 = n1Y + n1Dy;
                let x2 = n2X + edgeTy;
                let y2 = n2Y;
                SankeyPathShape {
                    x1,
                    y1,
                    x2,
                    y2,
                    cpx1: x1,
                    cpy1: y1 * (1.0 - curvature) + y2 * curvature,
                    cpx2: x2,
                    cpy2: y1 * curvature + y2 * (1.0 - curvature),
                    extent,
                    isVertical,
                }
            } else {
                let x1 = n1X + n1Dx;
                let y1 = n1Y + edgeSy;
                let x2 = n2X;
                let y2 = n2Y + edgeTy;
                SankeyPathShape {
                    x1,
                    y1,
                    x2,
                    y2,
                    cpx1: x1 * (1.0 - curvature) + x2 * curvature,
                    cpy1: y1,
                    cpx2: x1 * curvature + x2 * (1.0 - curvature),
                    cpy2: y2,
                    extent,
                    isVertical,
                }
            };
            let curve = Path::new(shape);

            let mut style = lineStyleModel.getItemStyle(&[], None);
            // Special color, use source node color or target node color
            applyCurveStyle(&mut style, &orient, edge);
            curve.useStyle(style);

            let defaultEdgeLabelText = Value::from(edgeModel.get("value").to_js_string());
            let edgeLabelStateModels = getLabelStatesModels(&edgeModel, "edgeLabel");

            let labelFetcher: LabelFetcher = {
                let seriesModel = Rc::downgrade(seriesModel);
                let normalFormatter = edgeLabelStateModels.normal.get("formatter");
                let defaultEdgeLabelText = defaultEdgeLabelText.clone();
                Rc::new(move |dataIndex, stateName, opt| {
                    let Some(seriesModel) = seriesModel.upgrade() else { return Value::Undefined };
                    seriesModel.getFormattedLabel(
                        dataIndex,
                        stateName,
                        DataParamsOpt {
                            dataType: Some("edge"),
                            // ensure edgeLabel formatter is provided
                            // to prevent the inheritance from `label.formatter` of the series
                            formatter: opt.formatter.or(normalFormatter.clone()).or(defaultEdgeLabelText.clone()),
                            ..opt
                        },
                    )
                })
            };
            setLabelStyle(
                &curve,
                &edgeLabelStateModels,
                &SetLabelStyleOpt {
                    labelFetcher: Some(labelFetcher),
                    labelDataIndex: edgeDataIndex,
                    defaultText: DefaultText::Text(defaultEdgeLabelText),
                    ..Default::default()
                },
                None,
            );
            curve.setTextConfig(&obj! { position: "inside" });

            let emphasisModel = edgeModel.getModel("emphasis");

            setStatesStylesFromModel(
                &curve,
                &edgeModel,
                "lineStyle",
                Some(&|model| {
                    let mut style = model.getItemStyle(&[], None);

                    applyCurveStyle(&mut style, &orient, edge);

                    style
                }),
            );

            mainGroup.add(&curve);

            edgeData.setItemGraphicEl(edgeDataIndex, Some(&curve));

            let focus = emphasisModel.get("focus");
            toggleHoverEmphasis(
                &curve,
                &match focus.as_str() {
                    Some("adjacency") => edge.getAdjacentDataIndices().into(),
                    Some("trajectory") => edge.getTrajectoryDataIndices().into(),
                    _ => focus,
                },
                &emphasisModel.get("blurScope"),
                emphasisModel.get("disabled").truthy(),
            );
        });

        // Generate a rect for each node
        graph.eachNode(|node, _| {
            let nodeDataIndex = node.dataIndex.get() as usize;
            let layout = node.getLayout();
            let number = |key: &str| layout.get(key).to_number();
            let Some(itemModel) = node.getModel() else { return };
            let dragX = itemModel.get("localX");
            let dragY = itemModel.get("localY");
            let emphasisModel = itemModel.getModel("emphasis");
            let borderRadius = itemModel.get(["itemStyle", "borderRadius"]).or_falsy(0.0);

            let rect = Path::new(RectShape::default());
            rect.setShape(&obj! {
                x: if !dragX.is_nullish() { dragX.to_number() * width } else { number("x") },
                y: if !dragY.is_nullish() { dragY.to_number() * height } else { number("y") },
                width: number("dx"),
                height: number("dy"),
                r: borderRadius
            });
            rect.setStyle(&itemModel.getModel("itemStyle").getItemStyle(&[], None));
            rect.z2.set(10.0);

            let labelFetcher: LabelFetcher = {
                let seriesModel = Rc::downgrade(seriesModel);
                Rc::new(move |dataIndex, stateName, _| {
                    let Some(seriesModel) = seriesModel.upgrade() else { return Value::Undefined };
                    let opt = DataParamsOpt { dataType: Some("node"), ..Default::default() };
                    seriesModel.getFormattedLabel(dataIndex, stateName, opt)
                })
            };
            setLabelStyle(
                &rect,
                &getLabelStatesModels(&itemModel, "label"),
                &SetLabelStyleOpt {
                    labelFetcher: Some(labelFetcher),
                    labelDataIndex: nodeDataIndex,
                    defaultText: DefaultText::Text(node.id.clone().into()),
                    ..Default::default()
                },
                None,
            );

            getECElement(&rect).disableLabelAnimation.set(true);

            rect.setStyleValue("fill", node.getVisual("color"));
            rect.setStyleValue("decal", node.getVisual("style").get("decal").clone());

            setStatesStylesFromModel(&rect, &itemModel, "itemStyle", None);

            mainGroup.add(&rect);

            nodeData.setItemGraphicEl(nodeDataIndex, Some(&rect));

            getECData(&rect).borrow_mut().dataType = Some("node".into());

            let focus = emphasisModel.get("focus");
            toggleHoverEmphasis(
                &rect,
                &match focus.as_str() {
                    Some("adjacency") => node.getAdjacentDataIndices().into(),
                    Some("trajectory") => node.getTrajectoryDataIndices().into(),
                    _ => focus,
                },
                &emphasisModel.get("blurScope"),
                emphasisModel.get("disabled").truthy(),
            );
        });

        nodeData.eachItemGraphicEl(|el, dataIndex| {
            let itemModel = nodeData.getItemModel(dataIndex);
            if itemModel.get("draggable").truthy() {
                let weakApi = Rc::downgrade(api);
                let seriesId = seriesModel.id.clone();
                let rawIndex = nodeData.getRawIndex(dataIndex);
                el.onDrift.replace(Some(Rc::new(move |el, dx, dy| {
                    // sankeyView._focusAdjacencyDisabled = true;
                    let shape = el.shape::<RectShape>().map(|shape| [shape.x + dx, shape.y + dy]);
                    let Some([x, y]) = shape else { return };
                    el.setShape(&obj! { x: x, y: y });
                    let Some(api) = weakApi.upgrade() else { return };
                    api.dispatchAction(
                        obj! {
                            type: "dragNode",
                            seriesId: seriesId.clone(),
                            dataIndex: rawIndex as f64,
                            localX: x / width,
                            localY: y / height
                        }
                        .into(),
                    );
                })));
                // el.ondragend = function () {
                //     sankeyView._focusAdjacencyDisabled = false;
                // };
                el.draggable.set(Draggable::Yes);
                el.cursor.replace("move".into());
            }
        });

        if self._data.borrow().is_none() && seriesModel.isAnimationEnabled() {
            let weakGroup = Rc::downgrade(mainGroup);
            let removeClipPath = move || {
                if let Some(mainGroup) = Weak::upgrade(&weakGroup) {
                    mainGroup.removeClipPath();
                }
            };
            let rect = mainGroup.getBoundingRect();
            mainGroup.setClipPath(&createGridClipShape(&rect, seriesModel, Rc::new(removeClipPath)));
        }

        self._data.replace(Some(nodeData));
        self._firstRender.set(false);
    }

    fn __updateOnOwnRoam(&self, this: &Rc<View>, _payload: &Value, seriesModel: &Rc<ComponentModel>, _api: &Api) {
        let coordSys = sankeySeriesState(seriesModel).coordinateSystem.borrow().clone();
        if let Some(coordSys) = coordSys {
            applyViewCoordSysTransToElement(&this.group, VIEW_COORD_SYS_TRANS_OVERALL, &coordSys, None);
        }
    }

    fn dispose(&self, _this: &Rc<View>, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        if let Some(controller) = self._controller.borrow().as_ref() {
            controller.dispose();
        }
    }
}

impl SankeyView {
    fn _updateViewCoordSys(&self, this: &Rc<View>, seriesModel: &Rc<SeriesModel>, api: &Api) {
        let layoutInfo = sankeySeriesState(seriesModel).layoutInfo.get().expect("the sankey layout has run");

        let ownCoordSys = createViewCoordSysSimply(
            seriesModel,
            api,
            layoutInfo.x,
            layoutInfo.y,
            layoutInfo.width,
            layoutInfo.height,
            // 0, 0, layoutInfo.width, layoutInfo.height
            None,
        );
        sankeySeriesState(seriesModel).coordinateSystem.replace(Some(ownCoordSys.clone()));
        seriesModel.series.coordinateSystem.replace(Some(ownCoordSys.clone()));

        applyViewCoordSysTransToElement(
            &this.group,
            VIEW_COORD_SYS_TRANS_OVERALL,
            &ownCoordSys,
            if self._firstRender.get() { None } else { Some(&**seriesModel) },
        );
    }
}

/// Special color, use source node color or target node color
/// @param curveProps curve's style to parse
/// @param orient direction
/// @param edge current curve data
fn applyCurveStyle(curveProps: &mut Object, orient: &Value, edge: &GraphEdge) {
    match curveProps.at("fill").as_str() {
        Some("source") => {
            curveProps.set("fill", edge.node1().getVisual("color"));
            curveProps.set("decal", edge.node1().getVisual("style").get("decal").clone());
        }
        Some("target") => {
            curveProps.set("fill", edge.node2().getVisual("color"));
            curveProps.set("decal", edge.node2().getVisual("style").get("decal").clone());
        }
        Some("gradient") => {
            let sourceColor = edge.node1().getVisual("color");
            let targetColor = edge.node2().getVisual("color");
            if sourceColor.as_str().is_some() && targetColor.as_str().is_some() {
                let colorStops: Vec<Value> = vec![
                    obj! { color: sourceColor, offset: 0.0 }.into(),
                    obj! { color: targetColor, offset: 1.0 }.into(),
                ];
                // upstream: `new LinearGradient`
                curveProps.set(
                    "fill",
                    obj! {
                        type: "linear",
                        x: 0.0,
                        y: 0.0,
                        x2: if orient.is("horizontal") { 1.0 } else { 0.0 },
                        y2: if orient.is("vertical") { 1.0 } else { 0.0 },
                        colorStops: colorStops,
                        global: false
                    },
                );
            }
        }
        _ => {}
    }
}

// Add animation to the view
fn createGridClipShape(rect: &BoundingRect, seriesModel: &Rc<SeriesModel>, cb: Rc<dyn Fn()>) -> El {
    let rectEl = Path::new(RectShape {
        x: rect.x - 10.0,
        y: rect.y - 10.0,
        width: 0.0,
        height: rect.height + 20.0,
        ..Default::default()
    });
    initProps(
        &rectEl,
        &obj! { shape: obj! { width: rect.width + 20.0 } },
        seriesModel,
        AnimateOrSetPropsOption { cb: Some(cb), ..Default::default() },
    );

    rectEl
}

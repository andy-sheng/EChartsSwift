// Ported from echarts/src/chart/chord/ChordEdge.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::core::vector::VectorArray;
use zrender::core::PathProxy;
use zrender::graphic::shape::BuildOptions;
use zrender::graphic::Path;
use zrender::El;

use super::chord_series::getGraph;
use crate::animation::basicTransition::{saveOldStyle, updateProps};
use crate::data::{GraphEdge, SeriesData};
use crate::model::{Model, SeriesModel};
use crate::util::innerStore::getECData;
use crate::util::states::{setStatesStylesFromModel, toggleHoverEmphasis};

zrender::shape! {
    ChordPathShape, "chordEdge" {
        // Souce node, two points forming an arc
        s1: VectorArray = [0.0, 0.0],
        s2: VectorArray = [0.0, 0.0],
        sStartAngle: f64 = 0.0,
        sEndAngle: f64 = 0.0,

        // Target node, two points forming an arc
        t1: VectorArray = [0.0, 0.0],
        t2: VectorArray = [0.0, 0.0],
        tStartAngle: f64 = 0.0,
        tEndAngle: f64 = 0.0,

        cx: f64 = 0.0,
        cy: f64 = 0.0,
        // series.r0 of ChordSeries
        r: f64 = 0.0,

        clockwise: bool = true,
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let shape = self;
            // Start from n11
            ctx.moveTo(shape.s1[0], shape.s1[1]);

            let ratio = 0.7;
            let clockwise = shape.clockwise;

            // Draw the arc from n11 to n12
            ctx.arc(shape.cx, shape.cy, shape.r, shape.sStartAngle, shape.sEndAngle, !clockwise);

            // Bezier curve to cp1 and then to n21
            ctx.bezierCurveTo(
                (shape.cx - shape.s2[0]) * ratio + shape.s2[0],
                (shape.cy - shape.s2[1]) * ratio + shape.s2[1],
                (shape.cx - shape.t1[0]) * ratio + shape.t1[0],
                (shape.cy - shape.t1[1]) * ratio + shape.t1[1],
                shape.t1[0],
                shape.t1[1],
            );

            // Draw the arc from n21 to n22
            ctx.arc(shape.cx, shape.cy, shape.r, shape.tStartAngle, shape.tEndAngle, !clockwise);

            // Bezier curve back to cp2 and then to n11
            ctx.bezierCurveTo(
                (shape.cx - shape.t2[0]) * ratio + shape.t2[0],
                (shape.cy - shape.t2[1]) * ratio + shape.t2[1],
                (shape.cx - shape.s1[0]) * ratio + shape.s1[0],
                (shape.cy - shape.s1[1]) * ratio + shape.s1[1],
                shape.s1[0],
                shape.s1[1],
            );

            ctx.closePath();
        }
    }
}

pub(super) struct ChordEdge;

impl ChordEdge {
    pub fn new(
        nodeData: &Rc<SeriesData>, edgeData: &Rc<SeriesData>, edgeIdx: usize, seriesModel: &Rc<SeriesModel>,
    ) -> El {
        let el = Path::new(ChordPathShape::default());
        getECData(&el).borrow_mut().dataType = Some("edge".into());
        ChordEdge::updateData(&el, nodeData, edgeData, edgeIdx, seriesModel, true);
        el
    }

    pub fn updateData(
        el: &El, nodeData: &Rc<SeriesData>, edgeData: &Rc<SeriesData>, edgeIdx: usize, seriesModel: &Rc<SeriesModel>,
        firstCreate: bool,
    ) {
        let Some(edge) = getGraph(seriesModel).getEdgeByIndex(edgeIdx) else { return };
        let layout = edge.getLayout();
        let edgeModel = edgeData.getItemModel(edge.dataIndex.get() as usize);
        let lineStyle = edgeModel.getModel("lineStyle");
        let emphasisModel = edgeModel.getModel("emphasis");
        let focus = emphasisModel.get("focus");

        let mut shape = layout.as_object().cloned().unwrap_or_default();
        // (It is not a member of the shape. Neither is `cornerRadius`, which upstream adds and nothing reads.)
        shape.remove("value");

        // Ignore NaN data.
        if shape.at("sStartAngle").to_number().is_nan() || shape.at("tStartAngle").to_number().is_nan() {
            // Use NaN shape to avoid drawing shape.
            el.setShape(&shape);
            return;
        }

        if firstCreate {
            el.setShape(&shape);
            applyEdgeFill(el, &edge, nodeData, &lineStyle);
        } else {
            saveOldStyle(el);

            applyEdgeFill(el, &edge, nodeData, &lineStyle);
            updateProps(el, &obj! { shape: shape }, seriesModel, edgeIdx);
        }

        toggleHoverEmphasis(
            el,
            &if focus.is("adjacency") { edge.getAdjacentDataIndices().into() } else { focus },
            &emphasisModel.get("blurScope"),
            emphasisModel.get("disabled").truthy(),
        );

        setStatesStylesFromModel(el, &edgeModel, "lineStyle", None);

        edgeData.setItemGraphicEl(edge.dataIndex.get() as usize, Some(el));
    }
}

fn applyEdgeFill(edgeShape: &El, edge: &GraphEdge, nodeData: &SeriesData, lineStyleModel: &Model) {
    let styleOf = |node: &crate::data::GraphNode| nodeData.getItemVisual(node.dataIndex.get().max(0) as usize, "style");
    let style1 = styleOf(&edge.node1());
    let style2 = styleOf(&edge.node2());

    edgeShape.setStyle(&lineStyleModel.getLineStyle(&[]));

    let color = lineStyleModel.get("color");
    match color.as_str() {
        Some("source") => {
            // TODO: use visual and node1.getVisual('color');
            edgeShape.setStyleValue("fill", style1.get("fill").clone());
            edgeShape.setStyleValue("decal", style1.get("decal").clone());
        }
        Some("target") => {
            edgeShape.setStyleValue("fill", style2.get("fill").clone());
            edgeShape.setStyleValue("decal", style2.get("decal").clone());
        }
        Some("gradient") => {
            let sourceColor = style1.get("fill").clone();
            let targetColor = style2.get("fill").clone();
            if sourceColor.as_str().is_some() && targetColor.as_str().is_some() {
                // Gradient direction is perpendicular to the mid-angles
                // of source and target nodes.
                let Some(shape) = edgeShape.shape::<ChordPathShape>().map(|shape| shape.clone()) else { return };
                let sMidX = (shape.s1[0] + shape.s2[0]) / 2.0;
                let sMidY = (shape.s1[1] + shape.s2[1]) / 2.0;
                let tMidX = (shape.t1[0] + shape.t2[0]) / 2.0;
                let tMidY = (shape.t1[1] + shape.t2[1]) / 2.0;
                let colorStops: Vec<Value> = vec![
                    obj! { offset: 0.0, color: sourceColor }.into(),
                    obj! { offset: 1.0, color: targetColor }.into(),
                ];
                // upstream: `new LinearGradient`
                edgeShape.setStyleValue(
                    "fill",
                    obj! { type: "linear", x: sMidX, y: sMidY, x2: tMidX, y2: tMidY, colorStops: colorStops, global: true },
                );
            }
        }
        _ => {}
    }
}

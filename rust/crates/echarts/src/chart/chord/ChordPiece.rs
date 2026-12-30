// Ported from echarts/src/chart/chord/ChordPiece.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::graphic::shape::SectorShape;
use zrender::graphic::{Path, ZRText};
use zrender::El;

use super::chord_series::getGraph;
use crate::animation::basicTransition::updateProps;
use crate::chart::helper::sectorHelper::getSectorCornerRadius;
use crate::data::{GraphNode, SeriesData};
use crate::label::labelStyle::{
    getLabelStatesModels, setLabelStyle, DefaultText, LabelFetcher, SetLabelStyleOpt, TextCommonParams,
};
use crate::model::mixin::DataParamsOpt;
use crate::model::{Model, SeriesModel};
use crate::util::innerStore::getECData;
use crate::util::states::{setStatesStylesFromModel, toggleHoverEmphasis};

pub(super) struct ChordPiece;

impl ChordPiece {
    pub fn new(data: &Rc<SeriesData>, idx: usize, seriesModel: &Rc<SeriesModel>) -> El {
        let sector = Path::new(SectorShape::default());
        getECData(&sector).borrow_mut().dataType = Some("node".into());
        sector.z2.set(2.0);

        let text = ZRText::new(Object::new());

        sector.setTextContent(&text);

        ChordPiece::updateData(&sector, data, idx, seriesModel, true);
        sector
    }

    pub fn updateData(
        sector: &El, data: &Rc<SeriesData>, idx: usize, seriesModel: &Rc<SeriesModel>, firstCreate: bool,
    ) {
        let Some(node) = getGraph(seriesModel).getNodeByIndex(idx) else { return };

        let Some(itemModel) = node.getModel() else { return };
        let emphasisModel = itemModel.getModel("emphasis");

        // layout position is the center of the sector
        let mut shape = data.getItemLayout(idx).as_object().cloned().unwrap_or_default();
        // (They are not members of the shape.)
        for key in ["angle", "value", "ratio"] {
            shape.remove(key);
        }
        let [r0, r] = ["r0", "r"].map(|key| shape.at(key).to_number());
        shape.set("cornerRadius", getSectorCornerRadius(&itemModel.getModel("itemStyle"), [r0, r], true));

        let el = sector;

        // Ignore NaN data.
        if shape.at("startAngle").to_number().is_nan() {
            // Use NaN shape to avoid drawing shape.
            el.setShape(&shape);
            return;
        }

        if firstCreate {
            el.setShape(&shape);
        } else {
            updateProps(el, &obj! { shape: shape.clone() }, seriesModel, idx);
        }

        // (sectorShape)
        sector.setShape(&shape);
        sector.useStyle(data.getItemVisual(idx, "style").as_object().cloned().unwrap_or_default());
        setStatesStylesFromModel(sector, &itemModel, "itemStyle", None);

        ChordPiece::_updateLabel(sector, seriesModel, &itemModel, &node);

        data.setItemGraphicEl(idx, Some(el));
        setStatesStylesFromModel(el, &itemModel, "itemStyle", None);

        // Add focus/blur states handling
        let focus = emphasisModel.get("focus");
        toggleHoverEmphasis(
            sector,
            &if focus.is("adjacency") { node.getAdjacentDataIndices().into() } else { focus },
            &emphasisModel.get("blurScope"),
            emphasisModel.get("disabled").truthy(),
        );
    }

    fn _updateLabel(sector: &El, seriesModel: &Rc<SeriesModel>, itemModel: &Model, node: &GraphNode) {
        let label = sector.getTextContent().expect("the constructor has set the text content");
        let layout = node.getLayout();
        let number = |key: &str| layout.get(key).to_number();
        let midAngle = (number("startAngle") + number("endAngle")) / 2.0;
        let dx = midAngle.cos();
        let dy = midAngle.sin();

        let normalLabelModel = itemModel.getModel("label");
        label.ignore.set(!normalLabelModel.get("show").truthy());

        // Set label style
        let labelStateModels = getLabelStatesModels(itemModel, "label");
        let style = node.getVisual("style");
        let labelFetcher: LabelFetcher = {
            let seriesModel = Rc::downgrade(seriesModel);
            // ensure edgeLabel formatter is provided
            // to prevent the inheritance from `label.formatter` of the series
            let formatter = labelStateModels.normal.get("formatter").or(itemModel.get("name"));
            Rc::new(move |dataIndex, stateName, opt| {
                let Some(seriesModel) = seriesModel.upgrade() else { return Value::Undefined };
                let formatter = opt.formatter.or(formatter.clone());
                seriesModel.getFormattedLabel(
                    dataIndex,
                    stateName,
                    DataParamsOpt { dataType: Some("node"), formatter, ..opt },
                )
            })
        };
        setLabelStyle(
            &label,
            &labelStateModels,
            &SetLabelStyleOpt {
                common: TextCommonParams {
                    inheritColor: style.get("fill").clone(),
                    defaultOpacity: style.get("opacity").as_f64(),
                    defaultOutsidePosition: "startArc".into(),
                    ..Default::default()
                },
                labelFetcher: Some(labelFetcher),
                labelDataIndex: node.dataIndex.get().max(0) as usize,
                defaultText: DefaultText::Text(node.dataIndex.get().to_string().into()),
                ..Default::default()
            },
            None,
        );

        // Set label position
        let labelPosition = normalLabelModel.get("position").or_falsy("outside");
        let isOutside = labelPosition.is("outside");
        let labelPadding = normalLabelModel.get("distance").or_falsy(0.0).to_number();

        let r = if isOutside { number("r") + labelPadding } else { (number("r") + number("r0")) / 2.0 };

        sector.setTextConfig(&obj! { inside: !isOutside });

        let align = if !isOutside {
            normalLabelModel.get("align").or_falsy("center")
        } else {
            if dx > 0.0 { "left" } else { "right" }.into()
        };

        let verticalAlign = if !isOutside {
            normalLabelModel.get("verticalAlign").or_falsy("middle")
        } else {
            if dy > 0.0 { "top" } else { "bottom" }.into()
        };

        label.attr(&obj! {
            x: dx * r + number("cx"),
            y: dy * r + number("cy"),
            rotation: 0.0,
            style: obj! { align: align, verticalAlign: verticalAlign }
        });
    }
}

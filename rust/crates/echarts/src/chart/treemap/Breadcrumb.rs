// Ported from echarts/src/chart/treemap/Breadcrumb.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::core::jsMath::max as mathMax;
use zrender::core::vector::VectorArray;
use zrender::core::BoundingRect;
use zrender::graphic::shape::PolygonShape;
use zrender::graphic::{Group, Path, ZRText};
use zrender::El;

use crate::chart::helper::treeHelper::wrapTreePathInfo;
use crate::core::Api;
use crate::data::TreeNode;
use crate::label::labelStyle::{createTextStyle, TextCommonParams};
use crate::model::{Model, SeriesModel};
use crate::util::innerStore::getECData;
use crate::util::layout::{getLayoutRect, getRefContainer, positionElement, PositionElementOpt};
use crate::util::model::convertOptionIdName;
use crate::util::states::{toggleHoverEmphasis, Z2_EMPHASIS_LIFT};
use crate::util::types::getECElement;

const TEXT_PADDING: f64 = 8.0;
const ITEM_GAP: f64 = 8.0;
const ARRAY_LENGTH: f64 = 5.0;

pub(super) type OnSelectCallback = Rc<dyn Fn(&Rc<TreeNode>)>;

struct RenderItem {
    node: Rc<TreeNode>,
    text: String,
    width: f64,
}

struct LayoutParam {
    emptyItemWidth: f64,
    totalWidth: f64,
    renderList: Vec<RenderItem>,
}

pub(super) struct Breadcrumb {
    group: El,
}

impl Breadcrumb {
    pub fn new(containerGroup: &El) -> Breadcrumb {
        let group = Group::new();
        containerGroup.add(&group);
        Breadcrumb { group }
    }

    pub fn render(&self, seriesModel: &Rc<SeriesModel>, api: &Api, targetNode: &Rc<TreeNode>, onSelect: OnSelectCallback) {
        let model = seriesModel.getModel("breadcrumb");
        let thisGroup = &self.group;

        thisGroup.removeAll();

        if !model.get("show").truthy() {
            return;
        }

        let normalStyleModel = model.getModel("itemStyle");
        let emphasisModel = model.getModel("emphasis");
        let textStyleModel = normalStyleModel.getModel("textStyle");
        let emphasisTextStyleModel = emphasisModel.getModel(["itemStyle", "textStyle"]);

        let refContainer = getRefContainer(seriesModel, api);
        let boxLayoutParams = obj! {
            left: model.get("left"),
            right: model.get("right"),
            top: model.get("top"),
            bottom: model.get("bottom")
        };
        let mut layoutParam =
            LayoutParam { emptyItemWidth: model.get("emptyItemWidth").to_number(), totalWidth: 0.0, renderList: Vec::new() };
        let availableSize = getLayoutRect(&boxLayoutParams, &refContainer, &Value::Undefined);

        self._prepare(targetNode, &mut layoutParam, &textStyleModel);
        self._renderContent(
            seriesModel,
            layoutParam,
            &availableSize,
            &normalStyleModel,
            &emphasisModel,
            &textStyleModel,
            &emphasisTextStyleModel,
            onSelect,
        );

        let [x, y] = positionElement(
            thisGroup,
            &boxLayoutParams,
            &refContainer,
            &Value::Undefined,
            PositionElementOpt::default(),
        );
        thisGroup.setPosition(x, y);
    }

    /// Prepare render list and total width
    fn _prepare(&self, targetNode: &Rc<TreeNode>, layoutParam: &mut LayoutParam, textStyleModel: &Model) {
        let mut node = Some(targetNode.clone());
        while let Some(current) = node {
            let name = current.getModel().map(|model| model.get("name")).unwrap_or_default();
            let text = convertOptionIdName(&name).unwrap_or_default().to_string();
            let textRect = textStyleModel.getTextRect(&text);
            let itemWidth = mathMax(textRect.width + TEXT_PADDING * 2.0, layoutParam.emptyItemWidth);
            layoutParam.totalWidth += itemWidth + ITEM_GAP;
            node = current.parentNode.borrow().upgrade();
            layoutParam.renderList.push(RenderItem { node: current, text, width: itemWidth });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn _renderContent(
        &self, seriesModel: &Rc<SeriesModel>, layoutParam: LayoutParam, availableSize: &BoundingRect,
        normalStyleModel: &Model, emphasisModel: &Model, textStyleModel: &Model, emphasisTextStyleModel: &Model,
        onSelect: OnSelectCallback,
    ) {
        // Start rendering.
        let mut lastX = 0.0;
        let emptyItemWidth = layoutParam.emptyItemWidth;
        let height = seriesModel.get(["breadcrumb", "height"]).to_number();
        let mut totalWidth = layoutParam.totalWidth;
        let renderList = layoutParam.renderList;
        let emphasisItemStyle = emphasisModel.getModel("itemStyle").getItemStyle(&[], None);
        let len = renderList.len();

        for (i, item) in renderList.into_iter().enumerate().rev() {
            let itemNode = item.node;
            let mut itemWidth = item.width;
            let mut text = Value::from(item.text);

            // Hdie text and shorten width if necessary.
            if totalWidth > availableSize.width {
                totalWidth -= itemWidth - emptyItemWidth;
                itemWidth = emptyItemWidth;
                text = Value::Null;
            }

            let el = Path::new(PolygonShape {
                points: Some(Rc::new(makeItemPoints(lastX, 0.0, itemWidth, height, i == len - 1, i == 0))),
                ..Default::default()
            });
            let mut style = normalStyleModel.getItemStyle(&[], None);
            style.defaults(&obj! { lineJoin: "bevel" });
            el.setStyle(&style);
            let textStyle =
                |model: &Model| createTextStyle(model, Some(&obj! { text: text.clone() }), &TextCommonParams::default(), false, false);
            let textContent = ZRText::new(textStyle(textStyleModel));
            el.setTextContent(&textContent);
            el.setTextConfig(&obj! { position: "inside" });
            el.z2.set(Z2_EMPHASIS_LIFT * 1e4); // A very large z2
            {
                let onSelect = onSelect.clone();
                let itemNode = itemNode.clone();
                el.events.on("click", move |_| onSelect(&itemNode));
            }
            getECElement(&el).disableLabelAnimation.set(true);

            textContent.ensureState("emphasis", |state| state.set("style", textStyle(emphasisTextStyleModel)));
            el.ensureState("emphasis", |state| state.set("style", emphasisItemStyle.clone()));

            toggleHoverEmphasis(
                &el,
                &emphasisModel.get("focus"),
                &emphasisModel.get("blurScope"),
                emphasisModel.get("disabled").truthy(),
            );

            self.group.add(&el);

            packEventData(&el, seriesModel, &itemNode);

            lastX += itemWidth + ITEM_GAP;
        }
    }

    pub fn remove(&self) {
        self.group.removeAll();
    }
}

fn makeItemPoints(x: f64, y: f64, itemWidth: f64, itemHeight: f64, head: bool, tail: bool) -> Vec<VectorArray> {
    let mut points = vec![
        [if head { x } else { x - ARRAY_LENGTH }, y],
        [x + itemWidth, y],
        [x + itemWidth, y + itemHeight],
        [if head { x } else { x - ARRAY_LENGTH }, y + itemHeight],
    ];
    if !tail {
        points.insert(2, [x + itemWidth + ARRAY_LENGTH, y + itemHeight / 2.0]);
    }
    if !head {
        points.push([x, y + itemHeight / 2.0]);
    }
    points
}

// Package custom mouse event.
fn packEventData(el: &El, seriesModel: &SeriesModel, itemNode: &Rc<TreeNode>) {
    let nodeData: Object = obj! { dataIndex: itemNode.dataIndex.get() as f64, name: itemNode.name.clone() };
    getECData(el).borrow_mut().eventData = Some(obj! {
        componentType: "series",
        componentSubType: "treemap",
        componentIndex: seriesModel.componentIndex,
        seriesIndex: seriesModel.seriesIndex(),
        seriesName: seriesModel.name(),
        seriesType: "treemap",
        selfType: "breadcrumb", // Distinguish with click event on treemap node.
        nodeData: nodeData,
        treePathInfo: wrapTreePathInfo(itemNode, seriesModel)
    });
}

// Ported from echarts/src/chart/sunburst/SunburstPiece.ts — keep in sync with upstream

use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::contain::util::normalizeRadian;
use zrender::graphic::shape::SectorShape;
use zrender::graphic::{Path, ZRText};
use zrender::El;

use crate::animation::basicTransition::{initProps, saveOldStyle, updateProps, AnimateOrSetPropsOption};
use crate::chart::helper::sectorHelper::getSectorCornerRadius;
use crate::core::Api;
use crate::data::TreeNode;
use crate::label::labelStyle::{createTextStyle, TextCommonParams};
use crate::model::{Model, SeriesModel};
use crate::util::decal::createOrUpdatePatternFromDecal;
use crate::util::innerStore::getECData;
use crate::util::number::isRadianAroundZero;
use crate::util::states::{toggleHoverEmphasis, DISPLAY_STATES, SPECIAL_STATES};

const DEFAULT_SECTOR_Z: f64 = 2.0;
const DEFAULT_TEXT_Z: f64 = 4.0;

/// Sunburstce of Sunburst including Sector, Label, LabelLine
///
/// (`node.piece`, which upstream sets on the node, is in the view.)
pub(super) struct SunburstPiece;

impl SunburstPiece {
    pub fn new(node: &Rc<TreeNode>, seriesModel: &Rc<SeriesModel>, api: &Api) -> El {
        let sector = Path::new(SectorShape::default());

        sector.z2.set(DEFAULT_SECTOR_Z);
        sector.setTextConfig(&obj! { inside: true });

        getECData(&sector).borrow_mut().seriesIndex = Some(seriesModel.seriesIndex());

        let text = ZRText::new(Object::new());
        text.z2.set(DEFAULT_TEXT_Z);
        text.silent.set(node.getModel().is_some_and(|model| model.get(["label", "silent"]).truthy()));
        sector.setTextContent(&text);

        SunburstPiece::updateData(&sector, true, node, seriesModel, api);
        sector
    }

    pub fn updateData(
        sector: &El, firstCreate: bool, node: &Rc<TreeNode>,
        // state: 'emphasis' | 'normal' | 'highlight' | 'downplay',
        seriesModel: &Rc<SeriesModel>, api: &Api,
    ) {
        let dataIndex = node.dataIndex.get() as usize;
        getECData(sector).borrow_mut().dataIndex = Some(dataIndex);

        let Some(itemModel) = node.getModel() else { return };
        let emphasisModel = itemModel.getModel("emphasis");
        let mut layout = node.getLayout().as_object().cloned().unwrap_or_default();
        // (It is not a member of the shape.)
        layout.remove("angle");
        let [r0, r] = ["r0", "r"].map(|key| layout.at(key).to_number());

        let mut sectorShape = layout;

        let mut normalStyle = node.getVisual("style").as_object().cloned().unwrap_or_default();
        normalStyle.set("lineJoin", "bevel");

        let decal = node.getVisual("decal");
        if decal.truthy() {
            normalStyle.set("decal", createOrUpdatePatternFromDecal(&decal, api));
        }

        sectorShape.set("cornerRadius", getSectorCornerRadius(&itemModel.getModel("itemStyle"), [r0, r], true));

        for stateName in SPECIAL_STATES {
            let itemStyleModel = itemModel.getModel([stateName, "itemStyle"]);
            // border radius
            let cornerRadius = getSectorCornerRadius(&itemStyleModel, [r0, r], false);
            sector.ensureState(stateName, |state| {
                state.set("style", itemStyleModel.getItemStyle(&[], None));
                if !cornerRadius.is_nullish() {
                    state.set("shape", obj! { cornerRadius: cornerRadius });
                }
            });
        }

        if firstCreate {
            sector.setShape(&sectorShape);
            sector.setShapeValue("r", r0);
            initProps(sector, &obj! { shape: obj! { r: r } }, seriesModel, dataIndex);
        } else {
            // Disable animation for gradient since no interpolation method
            // is supported for gradient
            updateProps(sector, &obj! { shape: sectorShape }, seriesModel, AnimateOrSetPropsOption::default());

            saveOldStyle(sector);
        }

        sector.useStyle(normalStyle);

        SunburstPiece::_updateLabel(sector, node, &itemModel, seriesModel);

        let cursorStyle = itemModel.getShallow("cursor");
        if cursorStyle.truthy() {
            sector.attrKey("cursor", cursorStyle);
        }

        let focus = emphasisModel.get("focus");

        let indices = |indices: Vec<isize>| Value::from(indices.into_iter().map(|idx| Value::from(idx as f64)).collect::<Vec<_>>());
        let focusOrIndices = match focus.as_str() {
            Some("relative") => indices([node.getAncestorsIndices(), node.getDescendantIndices()].concat()),
            Some("ancestor") => indices(node.getAncestorsIndices()),
            Some("descendant") => indices(node.getDescendantIndices()),
            _ => focus,
        };

        toggleHoverEmphasis(
            sector,
            &focusOrIndices,
            &emphasisModel.get("blurScope"),
            emphasisModel.get("disabled").truthy(),
        );
    }

    fn _updateLabel(sector: &El, node: &Rc<TreeNode>, itemModel: &Model, seriesModel: &Rc<SeriesModel>) {
        let normalLabelModel = itemModel.getModel("label");

        let layout = node.getLayout();
        let number = |key: &str| layout.get(key).to_number();
        let [cx, cy, layoutR0, layoutR] = ["cx", "cy", "r0", "r"].map(number);
        let [startAngle, endAngle] = ["startAngle", "endAngle"].map(number);
        let angle = endAngle - startAngle;

        let midAngle = (startAngle + endAngle) / 2.0;
        let dx = midAngle.cos();
        let dy = midAngle.sin();

        let label = sector.getTextContent().expect("the constructor has set the text content");
        let dataIndex = node.dataIndex.get() as usize;
        let labelMinAngle = normalLabelModel.get("minAngle").to_number() / 180.0 * PI;
        // (It is NaN, without which the angle is not less, if there is none.)
        let isTooSmall = angle.abs() < labelMinAngle;
        let isNormalShown = normalLabelModel.get("show").truthy() && !isTooSmall;
        label.ignore.set(!isNormalShown);

        let getLabelAttr = |model: &Model, name: &'static str| model.get(name).or(normalLabelModel.get(name));

        // TODO use setLabelStyle
        for stateName in DISPLAY_STATES {
            let isNormal = stateName == "normal";
            let labelStateModel =
                if isNormal { itemModel.getModel("label") } else { itemModel.getModel([stateName, "label"]) };

            let mut text = seriesModel.getFormattedLabel(dataIndex, stateName, Default::default());
            if isNormal {
                text = text.or_falsy(node.name.clone());
            }

            let mut style =
                createTextStyle(&labelStateModel, None, &TextCommonParams::default(), !isNormal, true);
            if text.truthy() {
                style.set("text", text);
            }
            // Not displaying text when angle is too small
            let isShown = labelStateModel.get("show");

            let labelPosition = getLabelAttr(&labelStateModel, "position");

            let labelColor = if isNormal {
                sector.styleValue("fill")
            } else {
                sector.getState(stateName).map(|state| state.at("style").get("fill").clone()).unwrap_or_default()
            };
            let textConfig = obj! {
                outsideFill: if labelStateModel.get("color").is("inherit") { labelColor } else { Value::Null },
                inside: !labelPosition.is("outside")
            };
            if isNormal {
                sector.setTextConfig(&textConfig);
            } else {
                sector.ensureState(stateName, |state| state.set("textConfig", textConfig));
            }

            let mut r = f64::NAN;
            let labelPadding = getLabelAttr(&labelStateModel, "distance").or_falsy(0.0).to_number();
            let mut textAlign = getLabelAttr(&labelStateModel, "align");
            let rotateType = getLabelAttr(&labelStateModel, "rotate");
            let flipStartAngle = PI * 0.5;
            let flipEndAngle = PI * 1.5;
            let midAngleNormal =
                normalizeRadian(if rotateType.is("tangential") { PI / 2.0 - midAngle } else { midAngle });

            // For text that is up-side down, rotate 180 degrees to make sure
            // it's readable
            let needsFlip = midAngleNormal > flipStartAngle
                && !isRadianAroundZero(midAngleNormal - flipStartAngle)
                && midAngleNormal < flipEndAngle;

            if labelPosition.is("outside") {
                r = layoutR + labelPadding;
                textAlign = if needsFlip { "right" } else { "left" }.into();
            } else if !textAlign.truthy() || textAlign.is("center") {
                // Put label in the center if it's a circle
                if layoutR0 == 0.0 && isRadianAroundZero(angle - 2.0 * PI) {
                    r = 0.0;
                } else {
                    r = (layoutR + layoutR0) / 2.0;
                }
                textAlign = "center".into();
            } else if textAlign.is("left") {
                r = layoutR0 + labelPadding;
                textAlign = if needsFlip { "right" } else { "left" }.into();
            } else if textAlign.is("right") {
                r = layoutR - labelPadding;
                textAlign = if needsFlip { "left" } else { "right" }.into();
            }

            style.set("align", textAlign);
            style.set("verticalAlign", getLabelAttr(&labelStateModel, "verticalAlign").or_falsy("middle"));

            let x = r * dx + cx;
            let y = r * dy + cy;

            let mut rotate = 0.0;
            if rotateType.is("radial") {
                rotate = normalizeRadian(-midAngle) + if needsFlip { PI } else { 0.0 };
            } else if rotateType.is("tangential") {
                rotate = normalizeRadian(PI / 2.0 - midAngle) + if needsFlip { PI } else { 0.0 };
            } else if let Value::Num(rotateType) = rotateType {
                rotate = rotateType * PI / 180.0;
            }
            let rotation = normalizeRadian(rotate);

            if isNormal {
                label.useStyle(style);
                label.setPosition(x, y);
                label.tfMut().rotation = rotation;
            } else {
                label.ensureState(stateName, |state| {
                    state.set("style", style);
                    if !isShown.is_nullish() {
                        state.set("ignore", !isShown.truthy());
                    }
                    state.extend(&obj! { x: x, y: y, rotation: rotation });
                });
            }
        }

        label.dirtyStyle(false);
    }
}

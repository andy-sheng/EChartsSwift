// Ported from echarts/src/label/LabelManager.ts — keep in sync with upstream
//! TODO: move labels out of viewport.

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::contain::util::normalizeRadian;
use zrender::core::vector::VectorArray;
use zrender::core::BoundingRect;
use zrender::element::Draggable;
use zrender::El;

use super::labelGuideHelper::{getLabelLineStatesModels, setLabelLineStyle, updateLabelLinePoints};
use super::labelLayoutHelper::{
    hideOverlap, newLabelLayoutWithGeometry, restoreIgnore, shiftLayoutOnXY, LabelDefaultAttr, LabelLayoutBase,
    LabelLayoutData,
};
use super::labelStyle::{animateLabelValue, labelInner, seriesLabelFetcher};
use crate::animation::basicTransition::{initProps, isElementRemoved, updateProps};
use crate::core::Api;
use crate::model::{Model, SeriesModel};
use crate::util::graphic::{decomposeTransform, rectToObject};
use crate::util::innerStore::getECData;
use crate::util::number::parsePercent;
use crate::util::types::getECElement;
use crate::view::View;

struct LabelDesc {
    label: El,
    labelLine: Option<El>,

    seriesModel: Rc<SeriesModel>,
    // Can be null if label doesn't represent any data.
    dataIndex: Option<usize>,
    // Can be null if label doesn't represent any data.
    dataType: Option<Str>,

    /// A `LabelLayoutOptionCallback` or a `LabelLayoutOption`
    layoutOptionOrCb: Value,
    // Computed (cb called) layout option.
    layoutOption: Value,

    hostRect: BoundingRect,
    rect: BoundingRect,

    priority: f64,

    defaultAttr: SavedLabelAttr,
}

/// Save the original value determined in a pass of echarts main process. That refers to the values
/// rendered by `SeriesView`, before `series:layoutlabels` is triggered in `renderSeries`.
///
/// 'series:layoutlabels' may be triggered during some EC_PARTIAL_UPDATE passes, such as zooming in series.graph/geo
/// (`updateLabelLayout`), where the modified `Element` props should be restorable by the original value here.
///
/// Regarding `Element` state, simply consider the values here as the normal state values.
struct SavedLabelAttr {
    ignore: LabelDefaultAttr,

    x: f64,
    y: f64,
    scaleX: f64,
    scaleY: f64,
    rotation: f64,

    /// x, y and `LABEL_OPTION_TO_STYLE_KEYS`
    style: Object,

    cursor: Str,

    // Configuration in attached element
    attachedPos: Value,
    attachedRot: Value,
}

fn cloneArr(points: &[VectorArray]) -> Value {
    points.iter().map(|[x, y]| Value::from(vec![Value::Num(*x), Value::Num(*y)])).collect::<Vec<_>>().into()
}

fn prepareLayoutCallbackParams(labelItem: &LabelDesc, hostEl: Option<&El>) -> Object {
    let labelLine = hostEl.and_then(|hostEl| hostEl.getTextGuideLine());
    let style = labelItem.label.style();
    let labelLinePoints = labelLine.and_then(|labelLine| {
        let points = labelLine.shapeValue("points");
        let points: Vec<VectorArray> =
            points.as_array()?.iter().map(|point| [point.at(0).to_number(), point.at(1).to_number()]).collect();
        Some(cloneArr(&points))
    });
    obj! {
        dataIndex: labelItem.dataIndex.map(|dataIndex| dataIndex as f64),
        dataType: labelItem.dataType.clone(),
        seriesIndex: labelItem.seriesModel.seriesIndex() as f64,
        text: style.at("text").clone(),
        rect: rectToObject(&labelItem.hostRect),
        labelRect: rectToObject(&labelItem.rect),
        // x: labelAttr.x,
        // y: labelAttr.y,
        align: style.at("align").clone(),
        verticalAlign: style.at("verticalAlign").clone(),
        labelLinePoints: labelLinePoints
    }
}

const LABEL_OPTION_TO_STYLE_KEYS: [&str; 5] = ["align", "verticalAlign", "width", "height", "fontSize"];

/// Kept on the label
#[derive(Default)]
struct LabelLayoutInnerStore {
    // Each of them has x, y and rotation.
    oldLayout: RefCell<Option<Object>>,
    oldLayoutSelect: RefCell<Object>,
    oldLayoutEmphasis: RefCell<Object>,

    needsUpdateLabelLine: Cell<bool>,
}

/// Kept on the label line
#[derive(Default)]
struct LabelLineAnimationStore {
    /// `{points}`
    oldLayout: RefCell<Option<Object>>,
}

fn extendWithKeys(target: &mut Object, source: &Object, keys: &[&'static str]) {
    for key in keys {
        let value = source.at(key);
        if !value.is_nullish() {
            target.set(*key, value.clone());
        }
    }
}

const LABEL_LAYOUT_PROPS: [&str; 3] = ["x", "y", "rotation"];

#[derive(Default)]
pub struct LabelManager {
    _labelList: RefCell<Vec<LabelDesc>>,
    _chartViewList: RefCell<Vec<Rc<View>>>,
}

impl LabelManager {
    pub fn clearLabels(&self) {
        self._labelList.borrow_mut().clear();
        self._chartViewList.borrow_mut().clear();
    }

    /// Add label to manager
    fn _addLabel(
        &self, dataIndex: Option<usize>, dataType: Option<Str>, seriesModel: &Rc<SeriesModel>, hostEl: &El, label: &El,
        layoutOptionOrCb: Value,
    ) {
        let textConfig = hostEl.textConfig.borrow().clone().unwrap_or_default();

        // TODO: If label is in other state.
        let labelTransform = label.getComputedTransform();
        let mut labelRect = label.getBoundingRect();
        labelRect.applyTransform(labelTransform.as_ref());

        let transformable = decomposeTransform(labelTransform.as_ref());

        let mut hostRect = hostEl.getBoundingRect();
        hostRect.applyTransform(hostEl.getComputedTransform().as_ref());

        let labelGuide = hostEl.getTextGuideLine();

        let style = {
            let style = label.style();
            ["x", "y"].iter().chain(&LABEL_OPTION_TO_STYLE_KEYS).map(|key| (*key, style.at(key).clone())).collect()
        };

        self._labelList.borrow_mut().push(LabelDesc {
            label: label.clone(),

            seriesModel: seriesModel.clone(),
            dataIndex,
            dataType,

            layoutOptionOrCb,
            layoutOption: Value::Undefined,

            rect: labelRect,

            hostRect,

            // Label with lower priority will be hidden when overlapped
            // Use rect size as default priority
            priority: hostRect.width * hostRect.height,

            // Save default label attributes.
            // For restore if developers want get back to default value in callback.
            defaultAttr: SavedLabelAttr {
                ignore: LabelDefaultAttr {
                    ignore: label.ignore.get(),
                    labelGuideIgnore: labelGuide.as_ref().is_some_and(|labelGuide| labelGuide.ignore.get()),
                },

                x: transformable.x,
                y: transformable.y,
                scaleX: transformable.scaleX,
                scaleY: transformable.scaleY,
                rotation: normalizeRadian(transformable.rotation),

                style,

                cursor: label.cursor.borrow().clone(),

                attachedPos: textConfig.at("position").clone(),
                attachedRot: textConfig.at("rotation").clone(),
            },

            labelLine: labelGuide,
        });
    }

    pub fn addLabelsOfSeries(&self, chartView: &Rc<View>) {
        self._chartViewList.borrow_mut().push(chartView.clone());

        let Some(seriesModel) = chartView.model() else { return };

        let layoutOption = seriesModel.get("labelLayout");

        // Ignore layouting if it's not specified anything.
        if layoutOption.as_func().is_none() && layoutOption.as_object().is_none_or(Object::is_empty) {
            return;
        }

        chartView.group.traverse(&mut |child| {
            if child.ignore.get() {
                return true; // Stop traverse descendants.
            }

            // Only support label being hosted on graphic elements.
            let Some(textEl) = child.getTextContent() else { return false };
            // Can only attach the text on the element with dataIndex
            if !getECElement(&textEl).disableLabelLayout.get() {
                let (dataIndex, dataType) = {
                    let ecData = getECData(child);
                    let ecData = ecData.borrow();
                    (ecData.dataIndex, ecData.dataType.clone())
                };
                self._addLabel(dataIndex, dataType, &seriesModel, child, &textEl, layoutOption.clone());
            }
            false
        });
    }

    pub fn updateLayoutConfig(&self, api: &Api) {
        let width = api.getWidth();
        let height = api.getHeight();

        for labelItem in self._labelList.borrow_mut().iter_mut() {
            let label = labelItem.label.clone();
            let hostEl = label.hostTarget();
            // TODO A global layout option?
            let layoutOption = match &labelItem.layoutOptionOrCb {
                Value::Func(callback) => (callback.0)(&[prepareLayoutCallbackParams(labelItem, hostEl.as_ref()).into()]),
                layoutOption => layoutOption.clone(),
            };
            let layoutOption = layoutOption.or_falsy(Object::new());
            labelItem.layoutOption = layoutOption.clone();
            let defaultLabelAttr = &labelItem.defaultAttr;
            let option = |key: &str| Some(layoutOption.get(key)).filter(|value| !value.is_nullish());

            const degreeToRadian: f64 = PI / 180.0;
            let rotate = option("rotate").map(|rotate| rotate.to_number() * degreeToRadian);
            let [x, y] = ["x", "y"].map(option);
            // TODO hostEl should always exists.
            // Or label should not have parent because the x, y is all in global space.
            if let Some(hostEl) = &hostEl {
                hostEl.setTextConfig(&obj! {
                    // Force to set local false.
                    local: false,
                    // Ignore position and rotation config on the host el if x or y is changed.
                    position: if x.is_some() || y.is_some() { Value::Null } else { defaultLabelAttr.attachedPos.clone() },
                    // Ignore rotation config on the host el if rotation is changed.
                    rotation: rotate.map_or_else(|| defaultLabelAttr.attachedRot.clone(), Value::Num),
                    offset: vec![
                        layoutOption.get("dx").clone().or_falsy(0.0),
                        layoutOption.get("dy").clone().or_falsy(0.0)
                    ]
                });
            }
            let mut needsUpdateLabelLine = false;
            let mut attr = Object::new();
            // TODO width of chart view.
            for (key, value, size, default) in
                [("x", x, width, defaultLabelAttr.x), ("y", y, height, defaultLabelAttr.y)]
            {
                if let Some(value) = value {
                    attr.set(key, parsePercent(value, size, 0.0));
                    label.setStyleValue(key, 0.0); // Ignore movement in style. TODO: origin.
                    needsUpdateLabelLine = true;
                } else {
                    attr.set(key, default);
                    label.setStyleValue(key, defaultLabelAttr.style.at(key).clone());
                }
            }

            let labelLinePoints = layoutOption.get("labelLinePoints");
            if labelLinePoints.truthy() {
                if let Some(guideLine) = hostEl.as_ref().and_then(|hostEl| hostEl.getTextGuideLine()) {
                    guideLine.setShape(&obj! { points: labelLinePoints.clone() });
                    // Not update
                    needsUpdateLabelLine = false;
                }
            }

            label.inner::<LabelLayoutInnerStore>().needsUpdateLabelLine.set(needsUpdateLabelLine);

            attr.set("rotation", rotate.unwrap_or(defaultLabelAttr.rotation));

            attr.set("scaleX", defaultLabelAttr.scaleX);
            attr.set("scaleY", defaultLabelAttr.scaleY);
            label.attr(&attr);

            for key in LABEL_OPTION_TO_STYLE_KEYS {
                label.setStyleValue(key, option(key).unwrap_or(defaultLabelAttr.style.at(key)).clone());
            }

            if layoutOption.get("draggable").truthy() {
                label.draggable.set(Draggable::Yes);
                label.cursor.replace("move".into());
                if let Some(hostEl) = &hostEl {
                    let hostModel: Model = match labelItem.dataIndex {
                        Some(dataIndex) => {
                            labelItem.seriesModel.getDataOf(labelItem.dataType.as_deref()).getItemModel(dataIndex)
                        }
                        None => labelItem.seriesModel.model.clone(),
                    };
                    let labelLineModel = hostModel.getModel("labelLine");
                    let el = Rc::downgrade(hostEl);
                    label.events.on("drag", move |_| {
                        if let Some(el) = el.upgrade() {
                            updateLabelLinePoints(&el, &labelLineModel);
                        }
                    });
                }
            } else {
                // TODO Other drag functions?
                label.events.off(Some("drag"), None);
                label.cursor.replace(defaultLabelAttr.cursor.clone());
            }
        }
    }

    pub fn layout(&self, api: &Api) {
        let width = api.getWidth();
        let height = api.getHeight();

        let mut labelList: Vec<LabelLayoutData> = (self._labelList.borrow().iter())
            .filter(|inputItem| !inputItem.defaultAttr.ignore.ignore)
            .map(|inputItem| {
                newLabelLayoutWithGeometry(LabelLayoutBase {
                    labelLine: inputItem.labelLine.clone(),
                    layoutOption: inputItem.layoutOption.clone(),
                    priority: inputItem.priority,
                    defaultAttr: inputItem.defaultAttr.ignore,
                    ..LabelLayoutBase::new(&inputItem.label)
                })
            })
            .collect();

        // The labels keep their order in the list. `shiftLayoutOnXY` sorts, so it gets references.
        for (moveOverlap, xyDimIdx, maxBound) in [("shiftX", 0, width), ("shiftY", 1, height)] {
            let mut labelsNeedsAdjust: Vec<&mut LabelLayoutData> = (labelList.iter_mut())
                .filter(|item| item.base.layoutOption.get("moveOverlap").is(moveOverlap))
                .collect();
            shiftLayoutOnXY(&mut labelsNeedsAdjust, xyDimIdx, 0.0, maxBound, false);
        }

        labelList.retain(|item| item.base.layoutOption.get("hideOverlap").truthy());
        let mut labelsNeedsHideOverlap = labelList;

        restoreIgnore(&labelsNeedsHideOverlap);
        hideOverlap(&mut labelsNeedsHideOverlap);
    }

    /// Process all labels. Not only labels with layoutOption.
    /// `remain`: only what is new has changed, unless labels have been laid out together.
    pub fn processLabelsOverall(&self, remain: bool) {
        let remain = remain && self._labelList.borrow().is_empty();
        for chartView in self._chartViewList.borrow().iter() {
            let Some(seriesModel) = chartView.model() else { continue };
            let ignoreLabelLineUpdate = chartView.hooks.ignoreLabelLineUpdate();
            let animationEnabled = seriesModel.isAnimationEnabled();

            let process = &mut |child: &El| {
                if child.ignore.get() && !getECElement(child).forceLabelAnimation.get() {
                    return true; // Stop traverse descendants.
                }

                let mut needsUpdateLabelLine = !ignoreLabelLineUpdate;
                if !needsUpdateLabelLine {
                    let store = child.getTextContent().and_then(|label| label.tryInner::<LabelLayoutInnerStore>());
                    needsUpdateLabelLine = store.is_some_and(|store| store.needsUpdateLabelLine.get());
                }
                if needsUpdateLabelLine {
                    _updateLabelLine(child, &seriesModel);
                }

                if animationEnabled {
                    _animateLabels(child, &seriesModel);
                }
                false
            };
            if remain && !animationEnabled {
                chartView.eachRendered(process);
            } else {
                chartView.group.traverse(process);
            }
        }
    }
}

fn _updateLabelLine(el: &El, seriesModel: &SeriesModel) {
    // Only support label being hosted on graphic elements.
    if el.getTextContent().is_none() {
        return;
    }
    // Update label line style.
    let (dataIndex, dataType) = {
        let ecData = getECData(el);
        let ecData = ecData.borrow();
        (ecData.dataIndex, ecData.dataType.clone())
    };

    // Only support labelLine on the labels represent data.
    let Some(dataIndex) = dataIndex else { return };
    let data = seriesModel.getDataOf(dataType.as_deref());
    let itemModel = data.getItemModel(dataIndex);

    let mut defaultStyle = Object::new();
    let visualStyle = data.getItemVisual(dataIndex, "style");
    if visualStyle.truthy() {
        let visualType = data.getVisual("drawType").to_js_string();
        // Default to be same with main color
        defaultStyle.set("stroke", visualStyle.get(&visualType).clone());
    }
    let labelLineModel = itemModel.getModel("labelLine");

    setLabelLineStyle(el, &getLabelLineStatesModels(&itemModel, None), &defaultStyle);

    updateLabelLinePoints(el, &labelLineModel);
}

fn _animateLabels(el: &El, seriesModel: &Rc<SeriesModel>) {
    let ecElement = getECElement(el);
    // Animate
    // `forceLabelAnimation` has the highest priority
    let textEl = el.getTextContent().filter(|textEl| {
        ecElement.forceLabelAnimation.get()
            || !textEl.ignore.get()
                && !textEl.invisible.get()
                && !ecElement.disableLabelAnimation.get()
                && !isElementRemoved(el)
    });
    if let Some(textEl) = textEl {
        let layoutStore = textEl.inner::<LabelLayoutInnerStore>();
        let (dataIndex, dataType) = {
            let ecData = getECData(el);
            let ecData = ecData.borrow();
            (ecData.dataIndex, ecData.dataType.clone())
        };
        let newProps = {
            let transformable = textEl.tf();
            obj! { x: transformable.x, y: transformable.y, rotation: transformable.rotation }
        };
        let data = seriesModel.getDataOf(dataType.as_deref());

        let oldLayout = layoutStore.oldLayout.borrow().clone();
        if let Some(oldLayout) = oldLayout {
            textEl.attr(&oldLayout);

            // Make sure the animation from is in the right status.
            for prevState in el.prevStates.borrow().clone() {
                if prevState == "select" {
                    textEl.attr(&layoutStore.oldLayoutSelect.borrow());
                }
            }
            for prevState in el.prevStates.borrow().clone() {
                if prevState == "emphasis" {
                    textEl.attr(&layoutStore.oldLayoutEmphasis.borrow());
                }
            }
            updateProps(&textEl, &newProps, seriesModel, dataIndex);
        } else {
            textEl.attr(&newProps);
            // Disable fade in animation if value animation is enabled.
            if !labelInner(&textEl).borrow().valueAnimation {
                let oldOpacity = textEl.styleValue("opacity").or(1.0);
                // Fade in animation
                textEl.setStyleValue("opacity", 0.0);
                initProps(&textEl, &obj! { style: obj! { opacity: oldOpacity } }, seriesModel, dataIndex);
            }
        }
        for (stateName, layoutOfState) in
            [("select", &layoutStore.oldLayoutSelect), ("emphasis", &layoutStore.oldLayoutEmphasis)]
        {
            let state = textEl.states.borrow().at(stateName).clone();
            if let Some(state) = state.as_object() {
                let mut layout = Object::new();
                extendWithKeys(&mut layout, &newProps, &LABEL_LAYOUT_PROPS);
                extendWithKeys(&mut layout, state, &LABEL_LAYOUT_PROPS);
                *layoutOfState.borrow_mut() = layout;
            }
        }
        *layoutStore.oldLayout.borrow_mut() = Some(newProps);

        if let Some(dataIndex) = dataIndex {
            animateLabelValue(&textEl, dataIndex, &data, seriesModel, seriesLabelFetcher(seriesModel));
        }
    }

    let guideLine = el.getTextGuideLine().filter(|guideLine| !guideLine.ignore.get() && !guideLine.invisible.get());
    if let Some(guideLine) = guideLine {
        let layoutStore = guideLine.inner::<LabelLineAnimationStore>();
        let oldLayout = layoutStore.oldLayout.borrow().clone();
        let newLayout = obj! { points: guideLine.shapeValue("points") };
        if let Some(oldLayout) = oldLayout {
            guideLine.setShape(&oldLayout);
            updateProps(&guideLine, &obj! { shape: newLayout.clone() }, seriesModel, None);
        } else {
            guideLine.setShape(&newLayout);
            guideLine.setStyleValue("strokePercent", 0.0);
            initProps(&guideLine, &obj! { style: obj! { strokePercent: 1.0 } }, seriesModel, None);
        }

        *layoutStore.oldLayout.borrow_mut() = Some(newLayout);
    }
}

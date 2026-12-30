// Ported from echarts/src/label/labelStyle.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Str, Value};
use zrender::core::BoundingRect;
use zrender::graphic::{normalizeCssArray, ZRText};
use zrender::El;

use crate::animation::basicTransition::{initProps, updateProps, AnimatableModel, AnimateOrSetPropsOption};
use crate::data::SeriesData;
use crate::model::mixin::DataParamsOpt;
use crate::model::{GlobalModel, Model, SeriesModel};
use crate::util::graphic::rectToObject;
use crate::util::model::{getOrdinalDims, interpolateRawValues};
use crate::util::states::{DISPLAY_STATES, SPECIAL_STATES};

#[derive(Clone, Default)]
pub struct TextCommonParams {
    /// Whether disable drawing box of block (outer most).
    pub disableBox: bool,
    /// Specify a color when color is 'inherit',
    /// If inheritColor specified, it is used as default textFill.
    pub inheritColor: Value,

    /// Specify a opacity when opacity is not given.
    pub defaultOpacity: Option<f64>,

    /// `LabelOption['position']`
    pub defaultOutsidePosition: Value,

    pub autoOverflowArea: Option<bool>,
    pub layoutRect: Option<BoundingRect>,
}

/// Fetches the text of a label, like `getFormattedLabel(labelDataIndex, status, …)` of a series.
pub type LabelFetcher = Rc<dyn Fn(usize, &str, DataParamsOpt) -> Value>;

/// The series as a `labelFetcher`
pub fn seriesLabelFetcher(seriesModel: &Rc<SeriesModel>) -> LabelFetcher {
    // An element keeps the fetcher and the series keeps the elements.
    let seriesModel: Weak<SeriesModel> = Rc::downgrade(seriesModel);
    Rc::new(move |labelDataIndex, status, opt| {
        seriesModel
            .upgrade()
            .map_or(Value::Undefined, |seriesModel| seriesModel.getFormattedLabel(labelDataIndex, status, opt))
    })
}

#[derive(Clone)]
pub enum DefaultText {
    Text(Value),
    /// It gets the `interpolatedValue`.
    Func(Rc<dyn Fn(Option<&Value>) -> Value>),
}

impl Default for DefaultText {
    fn default() -> Self {
        DefaultText::Text(Value::Undefined)
    }
}

#[derive(Clone, Default)]
pub struct SetLabelStyleOpt {
    pub common: TextCommonParams,
    pub defaultText: DefaultText,
    // Fetch text by:
    // opt.labelFetcher.getFormattedLabel(
    //     opt.labelDataIndex, 'normal'/'emphasis', null, opt.labelDimIndex, opt.labelProp
    // )
    pub labelFetcher: Option<LabelFetcher>,
    // In MapDraw case it can be string (region name)
    // (Here `MapDraw` has its own fetcher that knows the name.)
    pub labelDataIndex: usize,
    pub labelDimIndex: Option<usize>,

    /// Inject a setter of text for the text animation case.
    pub enableTextSetter: bool,
}

/// The label models of the states. The normal one always exists, except for a label that is not to be shown.
#[derive(Clone)]
pub struct LabelStatesModels {
    pub normal: Model,
    pub emphasis: Option<Model>,
    pub blur: Option<Model>,
    pub select: Option<Model>,
}

impl LabelStatesModels {
    /// Only for the normal state
    pub fn normal(normal: Model) -> LabelStatesModels {
        LabelStatesModels { normal, emphasis: None, blur: None, select: None }
    }

    pub fn get(&self, stateName: &str) -> Option<&Model> {
        match stateName {
            "normal" => Some(&self.normal),
            "emphasis" => self.emphasis.as_ref(),
            "blur" => self.blur.as_ref(),
            _ => self.select.as_ref(),
        }
    }
}

/// The text for each of `DISPLAY_STATES`
type StatesText = [Value; 4];

pub fn setLabelText(label: &El, labelTexts: &StatesText) {
    let [normal, special @ ..] = labelTexts;
    for (stateName, text) in SPECIAL_STATES.into_iter().zip(special) {
        label.ensureState(stateName, |state| {
            if !state.at("style").is_object() {
                state.set("style", Object::new());
            }
            if let Some(style) = state.get_mut("style").and_then(Value::object_mut) {
                style.set("text", text.clone());
            }
        });
    }

    let oldStates = label.currentStates.borrow().clone();
    label.clearStates(true);
    label.setStyleValue("text", normal.clone());
    label.useStates(&oldStates, true, false);
}

fn getLabelText(opt: &SetLabelStyleOpt, stateModels: &LabelStatesModels, interpolatedValue: Option<&Value>) -> StatesText {
    let interpolatedValue = interpolatedValue.filter(|value| !value.is_nullish());
    let fetch = |stateName: &str, interpolatedValue: Option<&Value>| {
        let Some(labelFetcher) = &opt.labelFetcher else { return Value::Undefined };
        let stateModel = stateModels.get(stateName);
        labelFetcher(
            opt.labelDataIndex,
            stateName,
            DataParamsOpt {
                dataType: None,
                labelDimIndex: opt.labelDimIndex,
                formatter: stateModel.map_or(Value::Undefined, |model| model.get("formatter")),
                interpolatedValue: interpolatedValue.cloned(),
            },
        )
    };
    let mut baseText = fetch("normal", interpolatedValue);
    if baseText.is_nullish() {
        baseText = match &opt.defaultText {
            DefaultText::Func(defaultText) => defaultText(interpolatedValue),
            DefaultText::Text(defaultText) => defaultText.clone(),
        };
    }

    let [emphasis, blur, select] = SPECIAL_STATES.map(|stateName| fetch(stateName, None).or(baseText.clone()));
    [baseText, emphasis, blur, select]
}

/// Set normal styles and emphasis styles about text on target element
/// If target is a ZRText. It will create a new style object.
/// If target is other Element. It will create or reuse ZRText which is attached on the target.
/// And create a new style object.
///
/// NOTICE: Because the style on ZRText will be replaced with new(only x, y are keeped).
/// So please update the style on ZRText after use this method.
///
/// `stateSpecified`: Fixed style in the code for each of `DISPLAY_STATES`
pub fn setLabelStyle(
    targetEl: &El,
    labelStatesModels: &LabelStatesModels,
    opt: &SetLabelStyleOpt,
    stateSpecified: Option<&[Object; 4]>,
    // TODO specified position?
) {
    let isSetOnText = targetEl.asText().is_some();
    let needsCreateText = DISPLAY_STATES.iter().any(|stateName| {
        labelStatesModels.get(stateName).is_some_and(|stateModel| stateModel.getShallow("show").truthy())
    });
    let textContent = if isSetOnText { Some(targetEl.clone()) } else { targetEl.getTextContent() };
    if needsCreateText {
        // Reuse the previous
        let textContent = textContent.unwrap_or_else(|| {
            let textContent = ZRText::new(Object::new());
            targetEl.setTextContent(&textContent);
            textContent
        });
        if !isSetOnText {
            // Use same state proxy
            let stateProxy = targetEl.stateProxy.borrow().clone();
            if stateProxy.is_some() {
                *textContent.stateProxy.borrow_mut() = stateProxy;
            }
        }
        let labelStatesTexts = getLabelText(opt, labelStatesModels, None);

        let normalModel = &labelStatesModels.normal;
        let showNormal = normalModel.getShallow("show").truthy();
        let mut normalStyle =
            createTextStyle(normalModel, stateSpecified.map(|specified| &specified[0]), &opt.common, false, !isSetOnText);
        normalStyle.set("text", labelStatesTexts[0].clone());
        if !isSetOnText {
            // Always create new
            targetEl.setTextConfig(&createTextConfig(normalModel, &opt.common, false));
        }

        for (i, stateName) in SPECIAL_STATES.into_iter().enumerate() {
            let Some(stateModel) = labelStatesModels.get(stateName) else { continue };
            let stateShow = stateModel.getShallow("show").or(showNormal).truthy();
            let mut stateStyle = createTextStyle(
                stateModel,
                stateSpecified.map(|specified| &specified[i + 1]),
                &opt.common,
                true,
                !isSetOnText,
            );
            stateStyle.set("text", labelStatesTexts[i + 1].clone());
            textContent.ensureState(stateName, |stateObj| {
                if stateShow != showNormal {
                    stateObj.set("ignore", !stateShow);
                }
                stateObj.set("style", stateStyle);
            });

            if !isSetOnText {
                let textConfig = createTextConfig(stateModel, &opt.common, true);
                targetEl.ensureState(stateName, |state| state.set("textConfig", textConfig));
            }
        }

        // PENDING: if there is many requirements that emphasis position
        // need to be different from normal position, we might consider
        // auto silent is those cases.
        textContent.silent.set(normalModel.getShallow("silent").truthy());
        // Keep x and y
        for key in ["x", "y"] {
            let value = textContent.style().at(key).clone();
            if !value.is_nullish() {
                normalStyle.set(key, value);
            }
        }
        textContent.ignore.set(!showNormal);
        // Always create new style.
        textContent.useStyle(normalStyle);
        textContent.dirty();

        if opt.enableTextSetter {
            labelInner(&textContent).borrow_mut().setLabelText = Some((opt.clone(), labelStatesModels.clone()));
        }
    } else if let Some(textContent) = textContent {
        // Not display rich text.
        textContent.ignore.set(true);
    }
    targetEl.dirty();
}

/// upstream: `labelInner(textContent).setLabelText(interpolatedValue)`. Only with `enableTextSetter`.
pub fn setInterpolatedLabelText(textContent: &El, interpolatedValue: &Value) {
    let setter = labelInner(textContent).borrow().setLabelText.clone();
    if let Some((opt, labelStatesModels)) = setter {
        let labelStatesTexts = getLabelText(&opt, &labelStatesModels, Some(interpolatedValue));
        setLabelText(textContent, &labelStatesTexts);
    }
}

/// @param labelName `label` in most cases
pub fn getLabelStatesModels(itemModel: &Model, labelName: &str) -> LabelStatesModels {
    LabelStatesModels {
        normal: itemModel.getModel(labelName),
        emphasis: Some(itemModel.getModel(["emphasis", labelName])),
        blur: Some(itemModel.getModel(["blur", labelName])),
        select: Some(itemModel.getModel(["select", labelName])),
    }
}

/// Set basic textStyle properties.
///
/// @param specifiedTextStyle Fixed style in the code. Can't be set by model.
/// @param isAttached If text is attached on an element. If so, auto color will handling in zrender.
pub fn createTextStyle(
    textStyleModel: &Model,
    specifiedTextStyle: Option<&Object>,
    opt: &TextCommonParams,
    isNotNormal: bool,
    isAttached: bool,
) -> Object {
    let mut textStyle = Object::new();
    setTextStyleCommon(&mut textStyle, textStyleModel, opt, isNotNormal, isAttached);
    if let Some(specifiedTextStyle) = specifiedTextStyle {
        textStyle.extend(specifiedTextStyle);
    }
    textStyle
}

pub fn createTextConfig(textStyleModel: &Model, opt: &TextCommonParams, isNotNormal: bool) -> Object {
    let mut textConfig = Object::new();
    let labelRotate = textStyleModel.getShallow("rotate");
    let labelDistance = textStyleModel.getShallow("distance").or(if isNotNormal { Value::Null } else { 5.0.into() });
    let labelOffset = textStyleModel.getShallow("offset");
    let mut labelPosition =
        textStyleModel.getShallow("position").or_falsy(if isNotNormal { Value::Null } else { "inside".into() });
    // 'outside' is not a valid zr textPostion value, but used
    // in bar series, and magic type should be considered.
    if labelPosition.is("outside") {
        labelPosition = opt.defaultOutsidePosition.clone().or_falsy("top");
    }
    if !labelPosition.is_nullish() {
        textConfig.set("position", labelPosition);
    }
    if !labelOffset.is_nullish() {
        textConfig.set("offset", labelOffset);
    }
    if !labelRotate.is_nullish() {
        textConfig.set("rotation", labelRotate.to_number() * (std::f64::consts::PI / 180.0));
    }
    if !labelDistance.is_nullish() {
        textConfig.set("distance", labelDistance);
    }
    // fill and auto is determined by the color of path fill if it's not specified by developers.
    textConfig.set(
        "outsideFill",
        if textStyleModel.get("color").is("inherit") { opt.inheritColor.clone().or_falsy(Value::Null) } else { "auto".into() },
    );
    if let Some(autoOverflowArea) = opt.autoOverflowArea {
        textConfig.set("autoOverflowArea", autoOverflowArea);
    }
    if let Some(layoutRect) = &opt.layoutRect {
        textConfig.set("layoutRect", rectToObject(layoutRect));
    }
    textConfig
}

/// The uniform entry of set text style, that is, retrieve style definitions
/// from `model` and set to `textStyle` object.
///
/// Never in merge mode, but in overwrite mode, that is, all of the text style
/// properties will be set. (Consider the states of normal and emphasis and
/// default value can be adopted, merge would make the logic too complicated
/// to manage.)
fn setTextStyleCommon(
    textStyle: &mut Object,
    textStyleModel: &Model,
    opt: &TextCommonParams,
    isNotNormal: bool,
    isAttached: bool,
) {
    // Consider there will be abnormal when merge hover style to normal style if given default value.
    let ecModel = textStyleModel.ecModel();
    let globalTextStyle = ecModel.as_ref().map_or(Value::Undefined, |ecModel| ecModel.option().get("textStyle").clone());
    // Consider case:
    // {
    //     data: [{
    //         value: 12,
    //         label: {
    //             rich: {
    //                 // no 'a' here but using parent 'a'.
    //             }
    //         }
    //     }],
    //     rich: {
    //         a: { ... }
    //     }
    // }
    let richItemNames = getRichItemNames(textStyleModel);
    if let Some(richItemNames) = richItemNames {
        let mut richResult = Object::new();
        let richInheritPlainLabel = textStyleModel
            .get("richInheritPlainLabel")
            .or(ecModel.as_ref().map_or(Value::Undefined, |ecModel| ecModel.get("richInheritPlainLabel")));
        for name in richItemNames {
            // Cascade is supported in rich.
            let richTextStyle = textStyleModel.getModel(["rich", &*name]);
            // In rich, never `disableBox`.
            // consider `label: {formatter: '{a|xx}', color: 'blue', rich: {a: {}}}`,
            // the default color `'blue'` will not be adopted if no color declared in `rich`.
            // That might confuses users. So probably we should put `textStyleModel` as the
            // root ancestor of the `richTextStyle`. But that would be a break change.
            // Since v6, the rich style inherits plain label by default
            // but this behavior can be disabled by setting `richInheritPlainLabel` to `false`.
            let mut token = Object::new();
            let plainTextModel = Some(textStyleModel).filter(|_| richInheritPlainLabel.as_bool() != Some(false));
            setTokenTextStyle(
                &mut token, &richTextStyle, &globalTextStyle, plainTextModel, opt, isNotNormal, isAttached, false, true,
            );
            richResult.set(name, token);
        }
        textStyle.set("rich", richResult);
    }

    for key in ["overflow", "lineOverflow"] {
        let value = textStyleModel.get(key);
        if value.truthy() {
            textStyle.set(key, value);
        }
    }

    // `minMargin` has a higher precedence than `textMargin`, because `textMargin` is allowed
    // to be set in `defaultOption`.
    let minMargin = textStyleModel.get("minMargin");
    if !minMargin.is_nullish() {
        // `minMargin` only support number value.
        let minMargin = Value::from(minMargin.as_f64().map_or(0.0, |minMargin| minMargin / 2.0));
        textStyle.set("margin", vec![minMargin; 4]);
        textStyle.set("__marginType", LABEL_MARGIN_TYPE_MIN_MARGIN);
    } else {
        let textMargin = textStyleModel.get("textMargin");
        if !textMargin.is_nullish() {
            textStyle.set("margin", normalizeCssArray(&textMargin));
            textStyle.set("__marginType", LABEL_MARGIN_TYPE_TEXT_MARGIN);
        }
    }

    setTokenTextStyle(textStyle, textStyleModel, &globalTextStyle, None, opt, isNotNormal, isAttached, true, false);
}

// Consider case:
// {
//     data: [{
//         value: 12,
//         label: {
//             rich: {
//                 // no 'a' here but using parent 'a'.
//             }
//         }
//     }],
//     rich: {
//         a: { ... }
//     }
// }
// TODO TextStyleModel
fn getRichItemNames(textStyleModel: &Model) -> Option<Vec<Str>> {
    let mut richItemNames: Option<Vec<Str>> = None;
    let ecModel = textStyleModel.ecModel();
    let mut current = Some(textStyleModel);
    while let Some(model) = current.filter(|model| !ecModel.as_ref().is_some_and(|ecModel| model.ptr_eq(ecModel))) {
        if let Value::Object(rich) = model.option().get("rich") {
            let names = richItemNames.get_or_insert_default();
            for richKey in rich.keys() {
                if !names.contains(richKey) {
                    names.push(richKey.clone());
                }
            }
        }
        current = model.parentModel();
    }
    richItemNames
}

const TEXT_PROPS_WITH_GLOBAL: [&str; 8] = [
    "fontStyle", "fontWeight", "fontSize", "fontFamily",
    "textShadowColor", "textShadowBlur", "textShadowOffsetX", "textShadowOffsetY",
];
const TEXT_PROPS_SELF: [&str; 7] = ["align", "lineHeight", "width", "height", "tag", "verticalAlign", "ellipsis"];
const TEXT_PROPS_BOX: [&str; 10] = [
    "padding", "borderWidth", "borderRadius", "borderDashOffset",
    "backgroundColor", "borderColor",
    "shadowColor", "shadowBlur", "shadowOffsetX", "shadowOffsetY",
];

/// `plainTextModel`: `None` also stands for a `richInheritPlainLabel` of `false`.
fn setTokenTextStyle(
    textStyle: &mut Object,
    // FIXME: check/refactor for ellipsis handling of rich text.
    textStyleModel: &Model,
    globalTextStyle: &Value,
    plainTextModel: Option<&Model>,
    opt: &TextCommonParams,
    isNotNormal: bool,
    isAttached: bool,
    isBlock: bool,
    inRich: bool,
) {
    // In merge mode, default value should not be given.
    let globalTextStyle = if isNotNormal { jsvalue::undefined() } else { globalTextStyle };
    let shallow = |key: &str| textStyleModel.getShallow(key);
    // upstream logs that 'auto' is deprecated.
    let isInherit = |color: &Value| color.is("inherit") || color.is("auto");
    let inherited = |color: Value| {
        if !isInherit(&color) {
            color
        } else if opt.inheritColor.truthy() {
            opt.inheritColor.clone()
        } else {
            Value::Null
        }
    };
    let mut fillColor = inherited(shallow("color"));
    let mut strokeColor = inherited(shallow("textBorderColor"));
    let mut opacity = shallow("opacity").or(globalTextStyle.get("opacity").clone());
    if !isAttached {
        // Only use default global textStyle.color if text is individual.
        // Otherwise it will use the strategy of attached text color because text may be on a path.
        fillColor = fillColor.or_falsy(globalTextStyle.get("color").clone());
        strokeColor = strokeColor.or_falsy(globalTextStyle.get("textBorderColor").clone());
    }
    let mut set = |key: &'static str, value: Value| {
        if !value.is_nullish() {
            textStyle.set(key, value);
        }
    };
    // Might not be a string, e.g, it's a function in axisLabel case; but assume that it will
    // be erased by a correct value outside.
    set("fill", fillColor);
    set("stroke", strokeColor);
    for (key, optionKey) in [
        ("lineWidth", "textBorderWidth"),
        ("lineDash", "textBorderType"),
        ("lineDashOffset", "textBorderDashOffset"),
    ] {
        set(key, shallow(optionKey).or(globalTextStyle.get(optionKey).clone()));
    }

    if !isNotNormal && opacity.is_nullish() && !inRich {
        opacity = opt.defaultOpacity.into();
    }
    set("opacity", opacity);

    // Do not use `getFont` here, because merge should be supported, where
    // part of these properties may be changed in emphasis style, and the
    // others should remain their original value got from normal style.
    for key in TEXT_PROPS_WITH_GLOBAL {
        // props width, height, padding, margin, tag, backgroundColor, borderColor,
        // borderWidth, borderRadius, shadowColor, shadowBlur, shadowOffsetX, shadowOffsetY
        // may inappropriate to inherit from plainTextStyle.
        // And if some props is specified in default options, users may have to reset them one by one.
        // Therefore, we only allow these props to inherit from plainTextStyle.
        // `richInheritPlainLabel` is switch for backward compatibility
        let mut val = shallow(key);
        if let (true, Some(plainTextModel)) = (val.is_nullish(), plainTextModel) {
            val = plainTextModel.getShallow(key);
        }
        set(key, val.or(globalTextStyle.get(key).clone()));
    }
    for key in TEXT_PROPS_SELF {
        set(key, shallow(key));
    }
    if !isBlock || !opt.disableBox {
        for key in TEXT_PROPS_BOX {
            set(key, shallow(key));
        }
        set("borderDash", shallow("borderType"));
    }

    // TODO
    if !isNotNormal && !isAttached {
        // Set default finally.
        if textStyle.at("fill").is_nullish() && opt.inheritColor.truthy() {
            textStyle.set("fill", opt.inheritColor.clone());
        }
    }
    if textStyle.at("verticalAlign").is_nullish() {
        let baseline = shallow("baseline");
        if !baseline.is_nullish() {
            textStyle.set("verticalAlign", baseline);
        }
    }
    if (!isBlock || !opt.disableBox) && opt.inheritColor.truthy() {
        for key in ["backgroundColor", "borderColor"] {
            if isInherit(textStyle.at(key)) {
                textStyle.set(key, opt.inheritColor.clone());
            }
        }
    }
}

pub fn getFont(opt: &Object, ecModel: Option<&GlobalModel>) -> Str {
    let gTextStyleModel = ecModel.map(|ecModel| ecModel.getModel("textStyle"));
    let text = |name: &str, default: &str| {
        // FIXME in node-canvas fontWeight is before fontStyle
        let own = opt.at(name);
        let inherited = || gTextStyleModel.as_ref().map(|model| model.getShallow(name)).filter(|value| value.truthy());
        if own.truthy() {
            own.to_js_string()
        } else {
            inherited().map_or(default.to_string(), |value| value.to_js_string())
        }
    };
    let size = text("fontSize", "12");
    let font = format!(
        "{} {} {size}px {}",
        text("fontStyle", ""),
        text("fontWeight", ""),
        text("fontFamily", "sans-serif")
    );
    Str::new(font.trim())
}

#[derive(Default)]
pub struct LabelInner {
    /// Previous target value stored used for label.
    /// It's mainly for text animation
    pub prevValue: Value,
    /// Target value stored used for label.
    pub value: Value,
    /// Current value in text animation.
    pub interpolatedValue: Value,
    /// If enable value animation
    pub valueAnimation: bool,
    /// Label value precision during animation. A number or 'auto'
    pub precision: Value,

    /// If enable value animation
    pub statesModels: Option<LabelStatesModels>,
    /// Default text getter during interpolation
    pub defaultInterpolatedText: Option<Rc<dyn Fn(&Value) -> Value>>,
    /// Change label text from interpolated text during animation, see `setInterpolatedLabelText`
    pub setLabelText: Option<(SetLabelStyleOpt, LabelStatesModels)>,
}

pub fn labelInner(label: &El) -> Rc<RefCell<LabelInner>> {
    label.inner()
}

pub fn setLabelValueAnimation(
    label: Option<&El>,
    labelStatesModels: &LabelStatesModels,
    value: Value,
    getDefaultText: Rc<dyn Fn(&Value) -> Value>,
) {
    let Some(label) = label else { return };

    let obj = labelInner(label);
    let mut obj = obj.borrow_mut();
    obj.prevValue = std::mem::replace(&mut obj.value, value);
    let normalLabelModel = &labelStatesModels.normal;

    obj.valueAnimation = normalLabelModel.get("valueAnimation").truthy();

    if obj.valueAnimation {
        obj.precision = normalLabelModel.get("precision");
        obj.defaultInterpolatedText = Some(getDefaultText);
        obj.statesModels = Some(labelStatesModels.clone());
    }
}

pub fn animateLabelValue(
    textEl: &El,
    dataIndex: usize,
    data: &SeriesData,
    animatableModel: &dyn AnimatableModel,
    labelFetcher: LabelFetcher,
) {
    let labelInnerStore = labelInner(textEl);
    let (isInit, during) = {
        let store = labelInnerStore.borrow();
        if !store.valueAnimation || store.prevValue.strict_eq(&store.value) {
            // Value not changed, no new label animation
            return;
        }
        let Some(statesModels) = store.statesModels.clone() else { return };

        let defaultInterpolatedText = store.defaultInterpolatedText.clone();
        // Consider the case that being animating, do not use the `obj.value`,
        // Otherwise it will jump to the `obj.value` when this new animation started.
        let currValue = store.interpolatedValue.clone().or(store.prevValue.clone());
        let targetValue = store.value.clone();
        let precision = store.precision.clone();

        let weakEl = Rc::downgrade(textEl);
        let ordinalDims = getOrdinalDims(data);
        let during = move |percent: f64| {
            let Some(textEl) = weakEl.upgrade() else { return };
            let interpolated = interpolateRawValues(&ordinalDims, &precision, &currValue, &targetValue, percent);

            labelInner(&textEl).borrow_mut().interpolatedValue =
                if percent == 1.0 { Value::Null } else { interpolated.clone() };

            let defaultText = match &defaultInterpolatedText {
                Some(defaultInterpolatedText) => defaultInterpolatedText(&interpolated),
                None => interpolated.to_js_string().into(),
            };
            let opt = SetLabelStyleOpt {
                labelDataIndex: dataIndex,
                labelFetcher: Some(labelFetcher.clone()),
                defaultText: DefaultText::Text(defaultText),
                ..Default::default()
            };
            setLabelText(&textEl, &getLabelText(&opt, &statesModels, Some(&interpolated)));
        };
        (store.prevValue.is_nullish(), during)
    };

    textEl.setProp("percent", 0.0.into());
    let animate = if isInit { initProps } else { updateProps };
    animate(
        textEl,
        // percent is used to prevent animation from being aborted #15916
        &obj! { percent: 1.0 },
        animatableModel,
        AnimateOrSetPropsOption { dataIndex: Some(dataIndex), during: Some(Rc::new(during)), ..Default::default() },
    );
}

/// PENDING: Temporary impl. unify them?
/// @see `LabelCommonOption['textMargin']`
/// @see `LabelCommonOption['minMargin']`
///
/// The style has them in `__marginType`, and `margin` is then a list of four numbers.
pub const LABEL_MARGIN_TYPE_MIN_MARGIN: f64 = 1.0;
pub const LABEL_MARGIN_TYPE_TEXT_MARGIN: f64 = 2.0;

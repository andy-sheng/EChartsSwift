// Ported from echarts/src/component/toolbox/ToolboxView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::contain::text as textContain;
use zrender::core::platform::DEFAULT_FONT;
use zrender::core::BoundingRect;
use zrender::graphic::makeFont;
use zrender::graphic::ZRText;
use zrender::El;

use super::featureManager::{getFeature, ToolboxFeature, ToolboxFeatureModel, UserDefinedToolboxFeature};
use crate::component::helper as listComponentHelper;
use crate::core::Api;
use crate::data::{DataDiffMode, DataDiffer, DiffOp};
use crate::label::labelStyle::getFont;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::graphic;
use crate::util::layout::{boxLayout, getLayoutRect, getRefContainer, positionElement, LayoutOrient};
use crate::util::states::{enterEmphasis, leaveEmphasis};
use crate::view::{View, ViewHooks};
use crate::visual::tokens;

/// upstream: `ExtendedPath`
#[derive(Default)]
struct ExtendedPath {
    __title: RefCell<Value>,
}

#[derive(Default)]
pub struct ToolboxView {
    /// Current enabled features, including only features having `show: true`.
    _features: RefCell<Vec<(Str, Rc<ToolboxFeature>)>>,

    /// Current enabled feature names, including only features having `show: true`.
    _featureNames: RefCell<Vec<Str>>,
}

impl ViewHooks for ToolboxView {
    fn render(
        &self, this: &Rc<View>, toolboxModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) {
        let group = &this.group;
        group.removeAll();

        if !toolboxModel.get("show").truthy() {
            return;
        }

        let itemSize = toolboxModel.get("itemSize").to_number();
        let isVertical = toolboxModel.get("orient").is("vertical");
        let featureOpts = toolboxModel.get("feature").as_object().cloned().unwrap_or_default();

        // Includes both `show: true/false`.
        let newFeatureNames: Vec<Str> = featureOpts.keys().cloned().collect();

        // Diff by feature name.
        let oldFeatureNames = self._featureNames.take();
        let differ = DataDiffer::new(oldFeatureNames.clone(), newFeatureNames.clone(), DataDiffMode::OneToOne);
        for op in differ.execute() {
            let (featureName, isDiffAdd, isDiffRemove) = match op {
                DiffOp::Add(newIndex) => (&newFeatureNames[newIndex], true, false),
                DiffOp::Update(newIndex, _) => (&newFeatureNames[newIndex], false, false),
                // (Upstream looks up `newFeatureNames[oldIndex]`, so it disposes another feature or none.)
                DiffOp::Remove(oldIndex) => (&oldFeatureNames[oldIndex], false, true),
                _ => continue,
            };
            let context = Context { group, itemSize, isVertical, toolboxModel, ecModel, api, payload };
            self.processFeature(&context, featureName, featureOpts.at(featureName), isDiffAdd, isDiffRemove);
        }

        // Keep for diff.
        let has = |name: &Str| self._features.borrow().iter().any(|(known, _)| known == name);
        self._featureNames.replace(newFeatureNames.into_iter().filter(has).collect());

        let refContainer = getRefContainer(toolboxModel, api);
        let boxLayoutParams = toolboxModel.getBoxLayoutParams();
        let padding = toolboxModel.get("padding");
        let viewRect = getLayoutRect(&boxLayoutParams, &refContainer, &padding);
        boxLayout(
            LayoutOrient::parse(&toolboxModel.get("orient")),
            group,
            toolboxModel.get("itemGap").to_number(),
            viewRect.width,
            viewRect.height,
        );
        let [x, y] = positionElement(group, &boxLayoutParams, &refContainer, &padding, Default::default());
        group.setPosition(x, y);
        group.markRedraw();

        // Render background after group is layout
        // FIXME
        group.add(&listComponentHelper::makeBackground(&group.getBoundingRect(), toolboxModel));

        // Adjust icon title positions to avoid them out of screen
        if !isVertical {
            for icon in group.children() {
                adjustTitlePosition(&icon, group, itemSize, api);
            }
        }
    }

    fn updateView(
        &self, _this: &Rc<View>, _toolboxModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) {
        let features = self._features.borrow().clone();
        for (_, feature) in features {
            if let Some(featureModel) = feature.model() {
                feature.hooks.updateView(&feature, &featureModel, ecModel, api, payload);
            }
        }
    }

    fn dispose(&self, _this: &Rc<View>, ecModel: &Rc<GlobalModel>, api: &Api) {
        let features = self._features.borrow().clone();
        for (_, feature) in features {
            feature.hooks.dispose(ecModel, api);
        }
    }
}

/// What the functions inside `render` of upstream capture
struct Context<'a> {
    group: &'a El,
    itemSize: f64,
    isVertical: bool,
    toolboxModel: &'a Rc<ComponentModel>,
    ecModel: &'a Rc<GlobalModel>,
    api: &'a Api,
    payload: &'a Value,
}

impl ToolboxView {
    fn processFeature(
        &self, context: &Context, featureName: &Str, featureOpt: &Value, isDiffAdd: bool, isDiffRemove: bool,
    ) {
        let &Context { toolboxModel, ecModel, api, payload, .. } = context;

        let featureModel =
            (!isDiffRemove).then(|| ToolboxFeatureModel::new(featureOpt.clone(), toolboxModel, featureName));
        // `.get('show')` Also considered UserDefinedToolboxFeature
        let shownFeatureModel = featureModel.filter(|featureModel| featureModel.get("show").truthy());

        let feature = if isDiffAdd {
            // DIFF_ADD
            let Some(featureModel) = &shownFeatureModel else { return };
            let feature = if isUserFeatureName(featureName) {
                let onclick = featureModel.option().get("onclick").clone();
                ToolboxFeature::new(Box::new(UserDefinedToolboxFeature { onclick }))
            } else {
                let Some(Feature) = getFeature(featureName) else { return };
                ToolboxFeature::new((Feature.new)())
            };
            self._features.borrow_mut().push((featureName.clone(), feature.clone()));
            feature
        } else {
            // DIFF_UPDATE or DIFF_REMOVE
            let feature = self._features.borrow().iter().find(|(name, _)| name == featureName).map(|(_, f)| f.clone());
            let Some(feature) = feature else { return };
            feature
        };

        let Some(featureModel) = shownFeatureModel else {
            feature.hooks.dispose(ecModel, api);
            self._features.borrow_mut().retain(|(name, _)| name != featureName);
            return;
        };

        // FIX#11236, merge feature title from MagicType newOption. TODO: consider seriesIndex ?
        let newTitle = payload.get("newTitle");
        if !newTitle.is_nullish() && payload.get("featureName").is(featureName) {
            // FIXME: ec option should not be modified here.
            featureModel.setFeatureOption("title", newTitle.clone());
        }

        feature.setModel(&featureModel, ecModel, api);

        createIconPaths(context, &featureModel, &feature, featureName);

        feature.hooks.render(&feature, &featureModel, ecModel, api, payload);
    }
}

fn createIconPaths(
    context: &Context, featureModel: &Rc<ToolboxFeatureModel>, feature: &Rc<ToolboxFeature>, featureName: &Str,
) {
    let &Context { group, itemSize, isVertical, toolboxModel, ecModel, api, .. } = context;

    let iconStyleModel = featureModel.getModel("iconStyle");
    let iconStyleEmphasisModel = featureModel.getModel(["emphasis", "iconStyle"]);

    // If one feature has multiple icons, they are organized as
    // {
    //     icon: {
    //         foo: '',
    //         bar: ''
    //     },
    //     title: {
    //         foo: '',
    //         bar: ''
    //     }
    // }
    let icons = match feature.hooks.getIcons(featureModel) {
        Some(icons) => icons.into(),
        None => featureModel.get("icon"),
    };
    // A string is the one of the feature.
    let toMap = |value: Value| match value {
        Value::Str(_) => Object::from_iter([(featureName.clone(), value)]),
        value => value.as_object().cloned().unwrap_or_default(),
    };
    let iconsMap = toMap(icons);
    let titlesMap = toMap(featureModel.get("title"));

    for (iconName, iconStr) in iconsMap.iter() {
        let rect = BoundingRect { x: -itemSize / 2.0, y: -itemSize / 2.0, width: itemSize, height: itemSize };
        // TODO handling image
        let Some(path) = iconStr.as_str().and_then(|iconStr| graphic::createIcon(iconStr, &Object::new(), Some(rect)))
        else {
            continue;
        };
        let title = titlesMap.at(iconName);
        path.setStyle(&iconStyleModel.getItemStyle(&[], None));

        let emphasisStyle = iconStyleEmphasisModel.getItemStyle(&[], None);
        path.ensureState("emphasis", |pathEmphasisState| pathEmphasisState.set("style", emphasisStyle));

        // Text position calculation
        // TODO: extract `textStyle` from `iconStyle` and use `createTextStyle`
        let font = getFont(
            &obj! {
                fontStyle: iconStyleEmphasisModel.get("textFontStyle"),
                fontFamily: iconStyleEmphasisModel.get("textFontFamily"),
                fontSize: iconStyleEmphasisModel.get("textFontSize"),
                fontWeight: iconStyleEmphasisModel.get("textFontWeight")
            },
            Some(ecModel),
        );
        let textContent = ZRText::new(obj! {
            text: title.clone(),
            align: iconStyleEmphasisModel.get("textAlign"),
            borderRadius: iconStyleEmphasisModel.get("textBorderRadius"),
            padding: iconStyleEmphasisModel.get("textPadding"),
            fill: Value::Null,
            font: font
        });
        textContent.ignore.set(true);
        path.setTextContent(&textContent);

        graphic::setTooltipConfig(&path, toolboxModel, iconName, &Value::Undefined, Some(&obj! { title: title.clone() }));

        path.inner::<ExtendedPath>().__title.replace(title.clone());
        {
            let (toolboxModel, api) = (Rc::downgrade(toolboxModel), Rc::downgrade(api));
            let (this, textContent) = (Rc::downgrade(&path), Rc::downgrade(&textContent));
            let iconStyleEmphasisModel = iconStyleEmphasisModel.clone();
            path.events.on("mouseover", move |_| {
                let (Some(toolboxModel), Some(api), Some(this), Some(textContent)) =
                    (toolboxModel.upgrade(), api.upgrade(), this.upgrade(), textContent.upgrade())
                else {
                    return;
                };
                // Should not reuse above hoverStyle, which might be modified.
                let hoverStyle = iconStyleEmphasisModel.getItemStyle(&[], None);
                let defaultTextPosition = if isVertical {
                    let onLeft = toolboxModel.get("right").is_nullish() && !toolboxModel.get("left").is("right");
                    if onLeft { "right" } else { "left" }
                } else {
                    let onTop = toolboxModel.get("bottom").is_nullish() && !toolboxModel.get("top").is("bottom");
                    if onTop { "bottom" } else { "top" }
                };
                textContent.setStyle(&obj! {
                    fill: iconStyleEmphasisModel.get("textFill")
                        .or_falsy(hoverStyle.at("fill").clone())
                        .or_falsy(hoverStyle.at("stroke").clone())
                        .or_falsy(tokens::color::neutral99),
                    backgroundColor: iconStyleEmphasisModel.get("textBackgroundColor")
                });
                this.setTextConfig(&obj! {
                    position: iconStyleEmphasisModel.get("textPosition").or_falsy(defaultTextPosition)
                });
                textContent.ignore.set(!toolboxModel.get("showTitle").truthy());

                // Use enterEmphasis and leaveEmphasis provide by ec.
                // There are flags managed by the echarts.
                api.enterEmphasis(&this, None);
            });
        }
        {
            let (featureModel, api, iconName) = (Rc::downgrade(featureModel), Rc::downgrade(api), iconName.clone());
            let (this, textContent) = (Rc::downgrade(&path), Rc::downgrade(&textContent));
            path.events.on("mouseout", move |_| {
                let (Some(featureModel), Some(api), Some(this), Some(textContent)) =
                    (featureModel.upgrade(), api.upgrade(), this.upgrade(), textContent.upgrade())
                else {
                    return;
                };
                if !featureModel.get(["iconStatus", &*iconName]).is("emphasis") {
                    api.leaveEmphasis(&this, None);
                }
                textContent.hide();
            });
        }
        let isEmphasis = featureModel.get(["iconStatus", &**iconName]).is("emphasis");
        (if isEmphasis { enterEmphasis } else { leaveEmphasis })(&path, None);

        group.add(&path);
        {
            let (feature, iconName) = (Rc::downgrade(feature), iconName.clone());
            path.events.on("click", move |_| {
                let Some(feature) = feature.upgrade() else { return };
                if let (Some(ecModel), Some(api)) = (feature.ecModel(), feature.api()) {
                    feature.hooks.onclick(&feature, &ecModel, &api, &iconName);
                }
            });
        }

        featureModel.iconPaths.borrow_mut().push((iconName.clone(), path));
    }
}

fn adjustTitlePosition(icon: &El, group: &El, itemSize: f64, api: &Api) {
    let titleText = icon.inner::<ExtendedPath>().__title.borrow().clone();
    // const hoverStyle = icon.hoverStyle;

    // TODO simplify code?
    icon.ensureState("emphasis", |emphasisState| {
        if !emphasisState.at("textConfig").truthy() {
            emphasisState.set("textConfig", Object::new());
        }
    });
    let Some(textContent) = icon.getTextContent() else { return };
    // May be background element
    let mut emphasisTextStyle =
        textContent.ensureState("emphasis", |state| state.at("style").as_object().cloned().unwrap_or_default());
    if titleText.truthy() {
        let font = makeFont(&emphasisTextStyle);
        let rect =
            textContain::getBoundingRect(&titleText.to_js_string(), font.as_str().unwrap_or(DEFAULT_FONT), None, None);
        let (offsetX, offsetY) = {
            let (icon, group) = (icon.tf(), group.tf());
            (icon.x + group.x, icon.y + group.y + itemSize)
        };

        let mut position = Value::Undefined;
        let mut needPutOnTop = false;
        if offsetY + rect.height > api.getHeight() {
            position = "top".into();
            needPutOnTop = true;
        }
        let topOffset = if needPutOnTop { -5.0 - rect.height } else { itemSize + 10.0 };
        if offsetX + rect.width / 2.0 > api.getWidth() {
            position = vec![Value::from("100%"), topOffset.into()].into();
            emphasisTextStyle.set("align", "right");
        } else if offsetX - rect.width / 2.0 < 0.0 {
            position = vec![Value::from(0.0), topOffset.into()].into();
            emphasisTextStyle.set("align", "left");
        }

        textContent.ensureState("emphasis", |state| state.set("style", emphasisTextStyle));
        if !position.is_nullish() {
            icon.ensureState("emphasis", |emphasisState| {
                if let Some(textConfig) = emphasisState.get_mut("textConfig").and_then(Value::object_mut) {
                    textConfig.set("position", position);
                }
            });
        }
    }
}

fn isUserFeatureName(featureName: &str) -> bool {
    featureName.starts_with("my")
}

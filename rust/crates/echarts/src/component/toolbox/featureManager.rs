// Ported from echarts/src/component/toolbox/featureManager.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::ops::Deref;
use std::rc::{Rc, Weak};

use jsvalue::{obj, Func, Object, Str, Value};
use zrender::El;

use crate::core::{Api, ExtensionAPI};
use crate::model::{ComponentModel, GlobalModel, Model};
use crate::util::states::{enterEmphasis, leaveEmphasis};

pub struct ToolboxFeatureModel {
    model: Model,

    /// The toolbox with the option of this feature, which is the same object as the option of this model in upstream
    toolboxModel: Weak<ComponentModel>,
    featureName: Str,

    /// Collection of icon paths.
    /// Will be injected during rendering in the view.
    pub iconPaths: RefCell<Vec<(Str, El)>>,
}

impl Deref for ToolboxFeatureModel {
    type Target = Model;
    fn deref(&self) -> &Model {
        &self.model
    }
}

impl ToolboxFeatureModel {
    pub fn new(featureOpt: Value, toolboxModel: &Rc<ComponentModel>, featureName: &Str) -> Rc<ToolboxFeatureModel> {
        Rc::new(ToolboxFeatureModel {
            model: Model::child(featureOpt, toolboxModel),
            toolboxModel: Rc::downgrade(toolboxModel),
            featureName: featureName.clone(),
            iconPaths: RefCell::default(),
        })
    }

    /// Sets a member of the option of this feature, also in the option of the toolbox.
    pub fn setFeatureOption(&self, key: &'static str, value: Value) {
        self.model.updateOption(|option| option.set(key, value.clone()));
        if let Some(toolboxModel) = self.toolboxModel.upgrade() {
            toolboxModel.updateOption(|option| {
                let feature = option.get_mut("feature").and_then(Value::object_mut);
                let featureOpt = feature.and_then(|feature| feature.get_mut(&self.featureName)).and_then(Value::object_mut);
                if let Some(featureOpt) = featureOpt {
                    featureOpt.set(key, value);
                }
            });
        }
    }

    pub fn setIconStatus(&self, iconName: &str, status: &'static str) {
        let mut iconStatus = self.option().get("iconStatus").as_object().cloned().unwrap_or_default();
        iconStatus.set(Str::new(iconName), status);
        self.setFeatureOption("iconStatus", iconStatus.into());

        let iconPath = self.iconPaths.borrow().iter().find(|(name, _)| *name == iconName).map(|(_, path)| path.clone());
        if let Some(iconPath) = iconPath {
            (if status == "emphasis" { enterEmphasis } else { leaveEmphasis })(&iconPath, None);
        }
    }
}

/// The methods of a feature
///
/// upstream: `interface ToolboxFeature`
#[allow(unused_variables)]
pub trait ToolboxFeatureHooks {
    /// `None` if the feature does not have this method: the icons are those of the option.
    fn getIcons(&self, featureModel: &ToolboxFeatureModel) -> Option<Object> {
        None
    }

    fn onclick(&self, this: &Rc<ToolboxFeature>, ecModel: &Rc<GlobalModel>, api: &Api, type_: &Str);

    fn dispose(&self, ecModel: &Rc<GlobalModel>, api: &Api) {}

    fn render(
        &self, this: &Rc<ToolboxFeature>, featureModel: &Rc<ToolboxFeatureModel>, ecModel: &Rc<GlobalModel>, api: &Api,
        payload: &Value,
    ) {
    }

    fn updateView(
        &self, this: &Rc<ToolboxFeature>, featureModel: &Rc<ToolboxFeatureModel>, ecModel: &Rc<GlobalModel>, api: &Api,
        payload: &Value,
    ) {
    }
}

pub struct ToolboxFeature {
    pub uid: Str,

    pub hooks: Box<dyn ToolboxFeatureHooks>,

    model: RefCell<Option<Rc<ToolboxFeatureModel>>>,
    ecModel: RefCell<Weak<GlobalModel>>,
    api: RefCell<Option<Weak<dyn ExtensionAPI>>>,
}

thread_local!(static NEXT_UID: Cell<u32> = const { Cell::new(0) });

impl ToolboxFeature {
    pub fn new(hooks: Box<dyn ToolboxFeatureHooks>) -> Rc<ToolboxFeature> {
        Rc::new(ToolboxFeature {
            // upstream: `getUID('toolbox-feature')`
            uid: format!("toolbox-feature_{}", NEXT_UID.replace(NEXT_UID.get() + 1)).into(),
            hooks,
            model: RefCell::default(),
            ecModel: RefCell::default(),
            api: RefCell::default(),
        })
    }

    /// upstream: `feature.model = featureModel; feature.ecModel = ecModel; feature.api = api;`
    pub fn setModel(&self, featureModel: &Rc<ToolboxFeatureModel>, ecModel: &Rc<GlobalModel>, api: &Api) {
        self.model.replace(Some(featureModel.clone()));
        self.ecModel.replace(Rc::downgrade(ecModel));
        self.api.replace(Some(Rc::downgrade(api)));
    }

    pub fn model(&self) -> Option<Rc<ToolboxFeatureModel>> {
        self.model.borrow().clone()
    }

    pub fn ecModel(&self) -> Option<Rc<GlobalModel>> {
        self.ecModel.borrow().upgrade()
    }

    pub fn api(&self) -> Option<Api> {
        self.api.borrow().as_ref().and_then(Weak::upgrade)
    }
}

/// A feature whose name starts with `my`: its icon, title and `onclick` are in the option.
pub struct UserDefinedToolboxFeature {
    pub onclick: Value,
}

impl ToolboxFeatureHooks for UserDefinedToolboxFeature {
    fn onclick(&self, this: &Rc<ToolboxFeature>, _ecModel: &Rc<GlobalModel>, _api: &Api, type_: &Str) {
        if let Some(onclick) = self.onclick.as_func() {
            // (ecModel, api, type). A callback of an option cannot have the first two. The `this` of upstream comes last.
            (onclick.0)(&[Value::Undefined, Value::Undefined, type_.clone().into(), thisOfCallback(this)]);
        }
    }
}

/// The feature with what an `onclick` of an option needs of it: `this.model.option`, and
/// `this.model.setIconStatus(iconName, status)` to mark a button.
fn thisOfCallback(feature: &Rc<ToolboxFeature>) -> Value {
    let option = feature.model().map(|model| model.option().clone());
    let feature = Rc::downgrade(feature);
    let setIconStatus = Func(Rc::new(move |args: &[Value]| {
        let (Some(iconName), Some(status)) = (args.first().and_then(Value::as_str), args.get(1)) else {
            return Value::Undefined;
        };
        if let Some(featureModel) = feature.upgrade().and_then(|feature| feature.model()) {
            featureModel.setIconStatus(iconName, if status.is("emphasis") { "emphasis" } else { "normal" });
        }
        Value::Undefined
    }));
    obj! { model: obj! { option: option, setIconStatus: Value::Func(setIconStatus) } }.into()
}

#[derive(Clone, Copy)]
pub struct ToolboxFeatureCtor {
    pub new: fn() -> Box<dyn ToolboxFeatureHooks>,
    pub getDefaultOption: fn(&GlobalModel) -> Object,
}

thread_local! {
    static features: RefCell<Vec<(&'static str, ToolboxFeatureCtor)>> = const { RefCell::new(Vec::new()) };
}

pub fn registerFeature(name: &'static str, ctor: ToolboxFeatureCtor) {
    features.with_borrow_mut(|all| {
        all.retain(|(known, _)| *known != name);
        all.push((name, ctor));
    });
}

pub fn getFeature(name: &str) -> Option<ToolboxFeatureCtor> {
    features.with_borrow(|all| all.iter().find(|(known, _)| *known == name).map(|(_, ctor)| *ctor))
}

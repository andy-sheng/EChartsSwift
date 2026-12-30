// Ported from echarts/src/component/toolbox/ToolboxModel.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{Object, Value};

use super::featureManager;
use crate::model::{ComponentHooks, ComponentModel, GlobalModel};

pub struct ToolboxModel;

#[derive(Default)]
struct ToolboxModelProps {
    _themeFeatureOption: RefCell<Option<Object>>,
}

impl ComponentHooks for ToolboxModel {
    /// upstream: in `init`, which takes the features out of the theme while the theme is merged
    fn mergeDefaultAndTheme(&self, this: &Rc<ComponentModel>, ecModel: &GlobalModel) {
        // An historical behavior:
        //  An initial ec option
        //       chart.setOption( {toolbox: {feature: { featureA: {}, featureB: {}, }} } )
        //  indicates the declared toolbox features need to be enabled regardless of whether property
        //  "show" is explicity specified. But the subsequent `setOption` in merge mode requires property
        //  "show: false" to be explicity specified if intending to remove features, for example:
        //       chart.setOption( {toolbox: {feature: { featureA: {show: false}, featureC: {} } )
        // We keep backward compatibility and perform specific processing to prevent theme
        // settings from breaking it.
        let mut toolboxOptionInTheme = ecModel.getTheme().get("toolbox");
        let themeFeatureOption = toolboxOptionInTheme.get("feature").as_object().cloned();
        if themeFeatureOption.is_some() {
            this.inner::<ToolboxModelProps>()._themeFeatureOption.replace(themeFeatureOption);
            if let Some(toolboxOptionInTheme) = toolboxOptionInTheme.object_mut() {
                toolboxOptionInTheme.set("feature", Object::new());
            }
        }

        this.baseMergeDefaultAndTheme(toolboxOptionInTheme, |_| {});
    }

    fn optionUpdated(&self, this: &Rc<ComponentModel>, _newCptOption: Option<&Value>, _isInit: bool) {
        let ecModel = this.ecModel();
        let props = this.inner::<ToolboxModelProps>();
        let mut themeFeatureOption = props._themeFeatureOption.borrow_mut();
        this.updateOption(|option| {
            let Some(feature) = option.get_mut("feature").and_then(Value::object_mut) else { return };
            let featureNames: Vec<_> = feature.keys().cloned().collect();
            for featureName in featureNames {
                let Some(Feature) = featureManager::getFeature(&featureName) else { continue };
                let defaultOption = (Feature.getDefaultOption)(&ecModel);
                let Some(featureOpt) = feature.get_mut(&featureName).and_then(Value::object_mut) else { continue };
                let themeFeature = themeFeatureOption.as_mut().and_then(|option| option.get_mut(&featureName));
                if let Some(themeFeature) = themeFeature {
                    if let Some(themeFeature) = themeFeature.as_object() {
                        featureOpt.merge(themeFeature, false);
                    }
                    // Follow the previous behavior, theme is only be merged once.
                    *themeFeature = Value::Null;
                }
                featureOpt.merge(&defaultOption, false);
            }
        });
    }
}

// Ported from echarts/src/model/Global.ts — keep in sync with upstream
//! Caution: If the mechanism should be changed some day, these cases
//! should be considered:
//!
//! (1) In `merge option` mode, if using the same option to call `setOption`
//! many times, the result should be the same (try our best to ensure that).
//! (2) In `merge option` mode, if a component has no id/name specified, it
//! will be merged by index, and the result sequence of the components is
//! consistent to the original sequence.
//! (3) In `replaceMerge` mode, keep the result sequence of the components is
//! consistent to the original sequence, even though there might result in "hole".
//! (4) `reset` feature (in toolbox). Find detailed info in comments about
//! `mergeOption` in module:echarts/model/OptionManager.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Deref;
use std::rc::{Rc, Weak};

use jsvalue::{Object, Str, Value};
use zrender::core::platform;

use super::component::KeyInfo;
use super::internalComponentCreator::concatInternalOptions;
use super::mixin::PaletteScope;
use super::{
    determineSubType, getClass, hasClass, inheritDefaultOption, topologicalTravel, ComponentModel, Model, OptionManager,
    OptionPreprocessor, SeriesModel,
};
use crate::core::Api;
use crate::data::helper::sourceHelper::DatasetRecord;
use crate::util::cycleCache::CycleCache;
use crate::util::innerStore::Inner;
use crate::util::model::{
    convertOptionIdName, isComponentIdInternal, mappingToExists, normalizeToArray, MappingToExistsMode,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetOptionType {
    Recreate,
    Timeline,
    Media,
}

/// upstream: `QueryConditionKindA` and `QueryConditionKindB`. Each of `index`, `id` and `name` can be a list.
#[derive(Debug, Clone, Default)]
pub struct ComponentQuery {
    pub mainType: Str,
    pub subType: Option<Str>,
    pub index: Value,
    pub id: Value,
    pub name: Value,
}

type Components = Vec<Option<Rc<ComponentModel>>>;

pub struct GlobalModel {
    pub model: Model,
    this: Weak<GlobalModel>,

    _theme: RefCell<Model>,

    _locale: Model,

    _optionManager: RefCell<OptionManager>,
    _api: Api,

    /// In the order in which the main types have been added
    _componentsMap: RefCell<Vec<(Str, Option<Components>)>>,

    /// Mapping between filtered series list and raw series list.
    /// key: filtered series indices, value: raw series indices.
    /// Items of `_seriesIndices` never be null/empty/-1.
    /// If series has been removed by `replaceMerge`, those series
    /// also won't be in `_seriesIndices`, just like be filtered.
    _seriesIndices: RefCell<Vec<usize>>,

    /// Model for store update payload
    _payload: RefCell<Value>,

    /// What an action has made of its payload. (Upstream changes the payload itself, and goes on with it.)
    pub changedPayload: RefCell<Option<Value>>,

    // If in ssr mode.
    // TODO put in a better place?
    pub ssr: Cell<bool>,

    palette: PaletteScope,

    pub(crate) cycleCache: CycleCache,

    /// upstream: `innerGlobalModel(ecModel).datasetMap` of `sourceHelper.ts`. It is used to make default encode.
    pub(crate) datasetMap: RefCell<HashMap<String, DatasetRecord>>,

    innerStore: Inner,
}

impl Deref for GlobalModel {
    type Target = Model;
    fn deref(&self) -> &Model {
        &self.model
    }
}

impl GlobalModel {
    pub fn new(theme: Value, locale: Value, api: Api) -> Rc<GlobalModel> {
        let model = |option| Model::new(option, None, Weak::new());
        Rc::new_cyclic(|this| GlobalModel {
            model: model(Value::Null), // Mark as not initialized.
            this: this.clone(),
            _theme: RefCell::new(model(theme)),
            _locale: model(locale),
            _optionManager: RefCell::default(),
            _api: api,
            _componentsMap: RefCell::default(),
            _seriesIndices: RefCell::default(),
            _payload: RefCell::default(),
            changedPayload: RefCell::default(),
            ssr: Cell::new(false),
            palette: PaletteScope::default(),
            cycleCache: CycleCache::default(),
            datasetMap: RefCell::default(),
            innerStore: Inner::default(),
        })
    }

    /// What a module keeps on the model. upstream: `makeInner()(ecModel)`
    pub fn inner<T: Default + 'static>(&self) -> Rc<T> {
        self.innerStore.get()
    }

    fn this(&self) -> Rc<GlobalModel> {
        self.this.upgrade().expect("the global model exists")
    }

    /// @param replaceMerge main types
    pub fn setOption(&self, option: Value, replaceMerge: &[Str], optionPreprocessorFuncs: &[OptionPreprocessor]) {
        self._optionManager.borrow_mut().setOption(option, optionPreprocessorFuncs);
        self._resetOption(None, replaceMerge);
    }

    /// @param type null/undefined: reset all.
    ///        'recreate': force recreate all.
    ///        'timeline': only reset timeline option
    ///        'media': only reset media query option
    /// @return Whether option changed.
    pub fn resetOption(&self, type_: ResetOptionType, replaceMerge: &[Str]) -> bool {
        self._resetOption(Some(type_), replaceMerge)
    }

    fn _resetOption(&self, type_: Option<ResetOptionType>, replaceMerge: &[Str]) -> bool {
        let mut optionChanged = false;
        let isRecreate = type_ == Some(ResetOptionType::Recreate);
        let isAll = type_.is_none() || isRecreate;

        if isAll {
            let baseOption = self._optionManager.borrow_mut().mountOption(isRecreate);
            // TODO: `checkMissingComponents`

            if self.isEmpty() || isRecreate {
                self._initBase(baseOption);
            } else {
                self.restoreData(None);
                self._mergeOption(baseOption, replaceMerge);
            }
            optionChanged = true;
        } else {
            self.restoreData(None);
        }

        // By design, if `setOption(option2)` at the second time, and `option2` is a `ECUnitOption`,
        // it should better not have the same props with `MediaUnit['option']`.
        // Because either `option2` or `MediaUnit['option']` will be always merged to "current option"
        // rather than original "baseOption". If they both override a prop, the result might be
        // unexpected when media state changed after `setOption` called.
        // If we really need to modify a props in each `MediaUnit['option']`, use the full version
        // (`{baseOption, media}`) in `setOption`.
        // For `timeline`, the case is the same.

        if isAll || type_ == Some(ResetOptionType::Timeline) {
            let timelineOption = self._optionManager.borrow().getTimelineOption(self);
            if let Some(timelineOption) = timelineOption {
                optionChanged = true;
                self._mergeOption(timelineOption, replaceMerge);
            }
        }

        if isAll || type_ == Some(ResetOptionType::Media) {
            let mediaOptions = self._optionManager.borrow_mut().getMediaOption(&self._api);
            for mediaOption in mediaOptions {
                optionChanged = true;
                self._mergeOption(mediaOption, replaceMerge);
            }
        }

        optionChanged
    }

    pub fn mergeOption(&self, option: Value) {
        self._mergeOption(option, &[]);
    }

    fn _mergeOption(&self, newOption: Value, replaceMergeMainTypeMap: &[Str]) {
        let mut newCmptTypes: Vec<Str> = Vec::new();

        self.datasetMap.borrow_mut().clear(); // resetSourceDefaulter

        // If no component class, merge directly.
        // For example: color, animaiton options, etc.
        let empty = Object::new();
        for (mainType, componentOption) in newOption.as_object().unwrap_or(&empty).iter() {
            if componentOption.is_nullish() {
                continue;
            }

            if !hasClass(mainType) {
                self.updateOption(|option| {
                    let old = option.at(mainType).clone();
                    let merged =
                        if old.is_nullish() { componentOption.clone() } else { old.merge(componentOption, true) };
                    option.set(mainType.clone(), merged);
                });
            } else if !mainType.is_empty() {
                newCmptTypes.push(mainType.clone());
            }
        }

        // If there is a mainType `xxx` in `replaceMerge` but not declared in option,
        // we trade it as it is declared in option as `{xxx: []}`. Because:
        // (1) for normal merge, `{xxx: null/undefined}` are the same meaning as `{xxx: []}`.
        // (2) some preprocessor may convert some of `{xxx: null/undefined}` to `{xxx: []}`.
        for mainTypeInReplaceMerge in replaceMergeMainTypeMap {
            if hasClass(mainTypeInReplaceMerge) && !newCmptTypes.contains(mainTypeInReplaceMerge) {
                newCmptTypes.push(mainTypeInReplaceMerge.clone());
            }
        }

        topologicalTravel(&newCmptTypes, |mainType| {
            self._visitComponent(mainType, newOption.get(mainType), replaceMergeMainTypeMap.contains(mainType));
        });
    }

    fn _visitComponent(&self, mainType: &Str, newOption: &Value, isReplaceMerge: bool) {
        let this = self.this();
        let newCmptOptionList = concatInternalOptions(self, mainType, normalizeToArray(newOption));

        // Empty it before the travel, in order to prevent `this._componentsMap`
        // from being used in the `init`/`mergeOption`/`optionUpdated` of some
        // components, which is probably incorrect logic.
        let oldCmptList = self._setComponents(mainType, None);
        let mergeMode = match &oldCmptList {
            // `!oldCmptList` means init. See the comment in `mappingToExists`
            None => MappingToExistsMode::ReplaceAll,
            Some(_) if isReplaceMerge => MappingToExistsMode::ReplaceMerge,
            Some(_) => MappingToExistsMode::NormalMerge,
        };
        let mappingResult = mappingToExists(oldCmptList.unwrap_or_default(), newCmptOptionList, mergeMode);

        let mut cmptsByMainType: Components = Vec::new();

        for (index, resultItem) in mappingResult.into_iter().enumerate() {
            let mut componentModel = resultItem.existing;

            let Some(newCmptOption) = resultItem.newOption else {
                if let Some(componentModel) = &componentModel {
                    // Consider where is no new option and should be merged using {},
                    // see removeEdgeAndAdd in topologicalTravel and
                    // ComponentModel.getAllClassMainTypes.
                    let empty = Object::new().into();
                    componentModel.mergeOption(&empty, &this);
                    componentModel.optionUpdated(Some(&empty), false);
                }
                // If no both `resultItem.exist` and `resultItem.option`,
                // either it is in `replaceMerge` and not matched by any id,
                // or it has been removed in previous `replaceMerge` and left a "hole" in this component index.
                cmptsByMainType.push(componentModel);
                continue;
            };

            // Set mainType and complete subType. (upstream: `setComponentTypeToKeyInfo`)
            let subType = match (newCmptOption.get("type").as_str(), &componentModel) {
                (Some(type_), _) if !type_.is_empty() => Str::new(type_),
                (_, Some(existing)) => existing.subType.clone(),
                // Use determineSubType only when there is no existComponent.
                // tooltip, markline, markpoint may always has no subType
                _ => determineSubType(mainType, &newCmptOption),
            };
            let Some(class) = getClass(mainType, &subType) else {
                // (Upstream throws an error if it is not a series.)
                platform::log(&format!("Unknown component {mainType}.{subType}"));
                // A "hole", as above: the components behind it are found by their `componentIndex`.
                // (Upstream leaves it out, and throws if there are components behind it.)
                cmptsByMainType.push(None);
                continue;
            };

            // TODO Before multiple tooltips get supported, we do this check to avoid unexpected exception.
            if *mainType == "tooltip" && !cmptsByMainType.is_empty() {
                platform::log("Currently only one tooltip component is allowed.");
                continue;
            }

            match &componentModel {
                Some(componentModel) if Rc::ptr_eq(&componentModel.class, &class) => {
                    componentModel.name.replace(resultItem.name);
                    componentModel.mergeOption(&newCmptOption, &this);
                    componentModel.optionUpdated(Some(&newCmptOption), false);
                }
                _ => {
                    // PENDING Global as parent ?
                    let keyInfo =
                        KeyInfo { name: resultItem.name, id: resultItem.id, mainType: mainType.clone(), subType };
                    let created =
                        ComponentModel::new(class, newCmptOption, self, self.this.clone(), index, keyInfo);
                    if resultItem.brandNew {
                        created.__requireNewView.set(true);
                    }
                    created.init(&this);

                    // Call optionUpdated after init.
                    // newCmptOption has been used as componentModel.option
                    // and may be merged with theme and default, so pass null
                    // to avoid confusion.
                    created.optionUpdated(None, true);
                    componentModel = Some(created);
                }
            }
            cmptsByMainType.push(componentModel);
        }

        self._setComponents(mainType, Some(cmptsByMainType));

        // Backup series for filtering.
        if *mainType == "series" {
            self._reCreateSeriesIndices();
        }
    }

    /// Returns the old ones.
    fn _setComponents(&self, mainType: &Str, components: Option<Components>) -> Option<Components> {
        let mut componentsMap = self._componentsMap.borrow_mut();
        match componentsMap.iter_mut().find(|(type_, _)| type_ == mainType) {
            Some((_, known)) => std::mem::replace(known, components),
            None => {
                componentsMap.push((mainType.clone(), components));
                None
            }
        }
    }

    /// With holes
    fn _getComponents(&self, mainType: &str) -> Components {
        let componentsMap = self._componentsMap.borrow();
        componentsMap.iter().find(|(type_, _)| **type_ == *mainType).and_then(|(_, list)| list.clone()).unwrap_or_default()
    }

    /// Get option for output (cloned option and inner info removed)
    /// The options of the components of a main type, with a null for each one that is not there.
    ///
    /// upstream: `this.option[mainType]`
    pub fn getComponentOptions(&self, mainType: &str) -> Value {
        let componentsMap = self._componentsMap.borrow();
        let components = componentsMap.iter().find(|(type_, _)| **type_ == *mainType);
        let optionOf = |component: &Option<Rc<ComponentModel>>| {
            component.as_ref().map_or(Value::Null, |component| component.option().clone())
        };
        components.map_or(Value::Undefined, |(_, components)| {
            components.iter().flatten().map(optionOf).collect::<Vec<Value>>().into()
        })
    }

    pub fn getOption(&self) -> Value {
        let mut option = self.option().as_object().cloned().unwrap_or_default();

        for (mainType, components) in self._componentsMap.borrow().iter() {
            // Inner cmpts need to be removed.
            // Inner cmpts might not be at last since ec5.0, but still
            // compatible for users: if inner cmpt at last, splice the returned array.
            let mut opts: Vec<Value> = components
                .iter()
                .flatten()
                .map(|component| match component {
                    // Remove options with inner id.
                    Some(component) if !isComponentIdInternal(component.option().get("id")) => {
                        component.option().clone()
                    }
                    _ => Value::Null,
                })
                .collect();
            while opts.last().is_some_and(Value::is_nullish) {
                opts.pop();
            }
            option.set(mainType.clone(), opts);
        }

        option.into()
    }

    pub fn setTheme(&self, theme: Value) {
        self._theme.replace(Model::new(theme, None, Weak::new()));
        self._resetOption(Some(ResetOptionType::Recreate), &[]);
    }

    pub fn getTheme(&self) -> Model {
        self._theme.borrow().clone()
    }

    pub fn getLocaleModel(&self) -> &Model {
        &self._locale
    }

    pub fn setUpdatePayload(&self, payload: Value) {
        self._payload.replace(payload);
    }

    pub fn getUpdatePayload(&self) -> Value {
        self._payload.borrow().clone()
    }

    /// @param idx If not specified, return the first one.
    pub fn getComponent(&self, mainType: &str, idx: Option<usize>) -> Option<Rc<ComponentModel>> {
        let list = self._getComponents(mainType);
        match idx {
            Some(idx) => list.get(idx)?.clone(),
            None => list.into_iter().flatten().next(),
        }
    }

    /// upstream: `queryComponents` and `findComponents`
    pub fn queryComponents(&self, condition: &ComponentQuery) -> Vec<Rc<ComponentModel>> {
        let cmpts = self._getComponents(&condition.mainType);

        let result: Vec<_> = if !condition.index.is_nullish() {
            let at = |idx: &Value| cmpts.get(idx.as_f64().filter(|idx| *idx >= 0.0)? as usize)?.clone();
            normalizeToArray(&condition.index).iter().filter_map(at).collect()
        } else if !condition.id.is_nullish() {
            queryByIdOrName(&condition.id, cmpts, |cmpt| cmpt.id.clone())
        } else if !condition.name.is_nullish() {
            queryByIdOrName(&condition.name, cmpts, |cmpt| cmpt.name())
        } else {
            // Return all non-empty components in that mainType
            cmpts.into_iter().flatten().collect()
        };

        match &condition.subType {
            Some(subType) => result.into_iter().filter(|cmpt| cmpt.subType == *subType).collect(),
            None => result,
        }
    }

    /// Travel components (before filtered).
    pub fn eachComponent(&self, mainType: &str, mut cb: impl FnMut(&Rc<ComponentModel>, usize)) {
        self._getComponents(mainType).iter().flatten().for_each(|cmpt| cb(cmpt, cmpt.componentIndex));
    }

    /// `eachComponent` for all main types
    pub fn eachComponentOfAll(&self, mut cb: impl FnMut(&Str, &Rc<ComponentModel>, usize)) {
        let mainTypes: Vec<Str> = self._componentsMap.borrow().iter().map(|(type_, _)| type_.clone()).collect();
        for componentType in mainTypes {
            self.eachComponent(&componentType, |cmpt, index| cb(&componentType, cmpt, index));
        }
    }

    /// Get series list before filtered by name.
    pub fn getSeriesByName(&self, name: &str) -> Vec<Rc<SeriesModel>> {
        self.getSeries().into_iter().filter(|oneSeries| *oneSeries.name() == *name).collect()
    }

    /// Get series list before filtered by index.
    pub fn getSeriesByIndex(&self, seriesIndex: usize) -> Option<Rc<SeriesModel>> {
        self.getComponent("series", Some(seriesIndex))
    }

    /// Get series list before filtered by type.
    /// FIXME: rename to getRawSeriesByType?
    pub fn getSeriesByType(&self, subType: &str) -> Vec<Rc<SeriesModel>> {
        self.getSeries().into_iter().filter(|oneSeries| oneSeries.subType == *subType).collect()
    }

    /// Get all series before filtered.
    pub fn getSeries(&self) -> Vec<Rc<SeriesModel>> {
        self._getComponents("series").into_iter().flatten().collect()
    }

    /// Count series before filtered.
    pub fn getSeriesCount(&self) -> usize {
        self.getSeries().len()
    }

    /// After filtering, series may be different
    /// from raw series.
    pub fn eachSeries(&self, mut cb: impl FnMut(&Rc<SeriesModel>, usize)) {
        let series = self._getComponents("series");
        for rawSeriesIndex in self.getCurrentSeriesIndices() {
            if let Some(Some(oneSeries)) = series.get(rawSeriesIndex) {
                cb(oneSeries, rawSeriesIndex);
            }
        }
    }

    /// Iterate raw series before filtered.
    pub fn eachRawSeries(&self, cb: impl FnMut(&Rc<SeriesModel>, usize)) {
        self.eachComponent("series", cb);
    }

    /// After filtering, series may be different.
    /// from raw series.
    pub fn eachSeriesByType(&self, subType: &str, mut cb: impl FnMut(&Rc<SeriesModel>, usize)) {
        self.eachSeries(|series, rawSeriesIndex| {
            if series.subType == *subType {
                cb(series, rawSeriesIndex);
            }
        });
    }

    /// Iterate raw series before filtered of given type.
    pub fn eachRawSeriesByType(&self, subType: &str, mut cb: impl FnMut(&Rc<SeriesModel>, usize)) {
        self.getSeriesByType(subType).iter().enumerate().for_each(|(index, series)| cb(series, index));
    }

    /// It means "filtered out".
    pub fn isSeriesFiltered(&self, seriesModel: &SeriesModel) -> bool {
        !self._seriesIndices.borrow().contains(&seriesModel.componentIndex)
    }

    pub fn getCurrentSeriesIndices(&self) -> Vec<usize> {
        self._seriesIndices.borrow().clone()
    }

    pub fn filterSeries(&self, mut cb: impl FnMut(&Rc<SeriesModel>, usize) -> bool) {
        let mut newSeriesIndices = Vec::new();
        self.eachSeries(|series, seriesRawIdx| {
            if cb(series, seriesRawIdx) {
                newSeriesIndices.push(seriesRawIdx);
            }
        });
        self._seriesIndices.replace(newSeriesIndices);
    }

    pub fn restoreData(&self, payload: Option<&Value>) {
        self._reCreateSeriesIndices();

        let componentTypes: Vec<Str> = self._componentsMap.borrow().iter().map(|(type_, _)| type_.clone()).collect();

        topologicalTravel(&componentTypes, |componentType| {
            self.eachComponent(componentType, |component, _| {
                if *componentType != "series" || !payload.is_some_and(|payload| isNotTargetSeries(component, payload)) {
                    component.restoreData();
                }
            });
        });
    }

    fn _reCreateSeriesIndices(&self) {
        // series may have been removed by `replaceMerge`.
        self._seriesIndices.replace(self.getSeries().iter().map(|series| series.componentIndex).collect());
    }

    fn _initBase(&self, baseOption: Value) {
        self.setOption_(Object::new());

        // Init with series: [], in case of calling findSeries method
        // before series initialized.
        // (So the mode of the first series is 'normalMerge'.)
        self._componentsMap.replace(vec![("series".into(), Some(Vec::new()))]);
        self._seriesIndices.replace(Vec::new());

        let mut baseOption = baseOption;
        // If user spefied `option.aria`, aria will be enable. This detection should be
        // performed before theme and globalDefault merge.
        if let Some(airaOption) = baseOption.object_mut().and_then(|option| option.get_mut("aria")?.object_mut()) {
            if airaOption.at("enabled").is_nullish() {
                airaOption.set("enabled", true);
            }
        }

        mergeTheme(&mut baseOption, &self._theme.borrow().option());

        // TODO Needs clone when merging to the unexisted property
        let baseOption = baseOption.merge(&inheritDefaultOption(include_str!("../defaults/globalDefault.json"), None), false);

        self._mergeOption(baseOption, &[]);
    }

    fn setOption_(&self, option: Object) {
        self.model.setOption(option.into());
    }

    /// @param scope By default the global model
    pub fn getColorFromPalette(&self, name: &str, scope: Option<&PaletteScope>, requestNum: Option<usize>) -> Value {
        super::mixin::getColorFromPalette(&self.model, name, scope.unwrap_or(&self.palette), requestNum)
    }

    pub fn clearColorPalette(&self) {
        self.palette.clear();
    }
}

fn isNotTargetSeries(seriesModel: &SeriesModel, payload: &Value) -> bool {
    let differs = |key: &str, value: Value| {
        let expected = payload.get(key);
        !expected.is_nullish() && !expected.strict_eq(&value)
    };
    differs("seriesIndex", seriesModel.componentIndex.into())
        || differs("seriesId", seriesModel.id.clone().into())
        || differs("seriesName", seriesModel.name().into())
}

fn mergeTheme(option: &mut Value, theme: &Value) {
    let (Some(option), Some(theme)) = (option.object_mut(), theme.as_object()) else {
        return;
    };
    // PENDING
    // NOT use `colorLayer` in theme if option has `color`
    let hasColor = option.at("color").truthy();
    let notMergeColorLayer = hasColor && !option.at("colorLayer").truthy();

    for (name, themeItem) in theme.iter() {
        if *name == "colorLayer" && notMergeColorLayer || *name == "color" && hasColor {
            continue;
        }

        // If it is component model mainType, the model handles that merge later.
        // otherwise, merge them here.
        if !hasClass(name) {
            let old = option.at(name).clone();
            if themeItem.is_object() || themeItem.is_array() {
                let merged = if old.truthy() { old.merge(themeItem, false) } else { themeItem.clone() };
                option.set(name.clone(), merged);
            } else if old.is_nullish() {
                option.set(name.clone(), themeItem.clone());
            }
        }
    }
}

fn queryByIdOrName(
    idOrName: &Value,
    cmpts: Components,
    attr: impl Fn(&ComponentModel) -> Str,
) -> Vec<Rc<ComponentModel>> {
    // Here is a break from echarts4: string and number are
    // treated as equal.
    let keys: Vec<Str> = normalizeToArray(idOrName).iter().filter_map(convertOptionIdName).collect();
    cmpts.into_iter().flatten().filter(|cmpt| keys.contains(&attr(cmpt))).collect()
}

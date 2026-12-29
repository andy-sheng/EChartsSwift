// Ported from echarts/src/animation/universalTransition.ts — keep in sync with upstream
//! Universal transitions that can animate between any shapes(series) and any properties in any amounts.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::{El, ElementAnimateConfig};

use super::basicTransition::{
    getAnimationConfig, getOldStyle, initProps, AnimateOrSetPropsOption, AnimatableModel, AnimationType,
};
use super::morphTransitionHelper::{applyMorphAnimation, getPathList, MorphPaths};
use crate::core::{registerUpdateLifecycle, Api, LifecycleEvent, UpdateLifecycleParams};
use crate::data::{DataDiffMode, DataDiffer, DiffOp, SeriesData};
use crate::model::{GlobalModel, SeriesModel};
use crate::util::log::log;
use crate::util::model::normalizeToArray;

const DATA_COUNT_THRESHOLD: usize = 10_000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum TransitionDirection {
    None,
    /// parent -> child
    P2C,
    /// child -> parent
    C2P,
}

/// upstream: `getUniversalTransitionGlobalStore`. `None` before the first update
#[derive(Default)]
struct GlobalStore(RefCell<Option<Rc<OldSeries>>>);

#[derive(Default)]
struct OldSeries {
    oldSeries: Vec<Rc<SeriesModel>>,
    oldDataGroupIds: Vec<Value>,
    oldData: Vec<Rc<SeriesData>>,
    /// The groups of the views. An element does not own its parent, so without them an element of a view that does not
    /// exist any more has no transform of its ancestors. (In upstream, the data keeps them.)
    _oldGroups: Vec<El>,
}

struct DiffItem {
    data: Rc<SeriesData>,
    groupId: Value,
    childGroupId: Value,
    /// `UniversalTransitionOption['divideShape']`
    divide: Value,
    dataIndex: usize,
}

impl DiffItem {
    fn id(&self) -> Str {
        self.data.getId(self.dataIndex)
    }
    fn el(&self) -> Option<El> {
        self.data.getItemGraphicEl(self.dataIndex)
    }
}

// (`groupIdDim`, the member `dimension` of a finder in the option `transition`, is not used in upstream.)
#[derive(Clone)]
struct TransitionSeries {
    dataGroupId: Value,
    data: Rc<SeriesData>,
    divide: Value,
}

impl TransitionSeries {
    fn new(dataGroupId: &Value, data: &Rc<SeriesData>) -> TransitionSeries {
        TransitionSeries { dataGroupId: dataGroupId.clone(), data: data.clone(), divide: getDivideShapeFromData(data) }
    }
}

fn getDimension<'a>(data: &'a SeriesData, visualDimension: &str) -> Option<&'a Str> {
    data.dimensions.iter().find(|dimension| {
        let dimInfo = data.getDimensionInfo(&***dimension);
        dimInfo.is_some_and(|dimInfo| dimInfo.otherDims.at(visualDimension).as_f64() == Some(0.0))
    })
}

// get value by dimension. (only get value of itemGroupId or childGroupId, so convert it to string)
fn getValueByDimension(data: &SeriesData, dataIndex: usize, dimension: &str) -> Value {
    let Some(dimInfo) = data.getDimensionInfo(dimension) else { return Value::Undefined };
    // (A string, if the dimension has no ordinalMeta)
    let value = data.getStore().getValue(dimInfo.storeDimIndex, dataIndex);
    let category = dimInfo.ordinalMeta.as_ref().zip(value.as_f64()).and_then(|(dimOrdinalMeta, ordinal)| {
        let categories = dimOrdinalMeta.categories.borrow();
        categories.get(ordinal as usize).filter(|category| ordinal >= 0.0 && category.truthy()).cloned()
    });
    category.unwrap_or_else(|| value.to_js_string().into())
}

fn getGroupId(data: &SeriesData, dataIndex: usize, dataGroupId: &Value, isChild: bool) -> Value {
    // try to get groupId from encode
    let visualDimension = if isChild { "itemChildGroupId" } else { "itemGroupId" };
    if let Some(groupIdDim) = getDimension(data, visualDimension) {
        return getValueByDimension(data, dataIndex, groupIdDim);
    }
    // try to get groupId from raw data item
    let rawDataItem = data.getRawDataItem(dataIndex);
    let groupId = rawDataItem.get(if isChild { "childGroupId" } else { "groupId" });
    if groupId.truthy() {
        return groupId.to_js_string().into();
    }
    // fallback
    if isChild {
        return Value::Undefined;
    }
    // try to use series.dataGroupId as groupId, otherwise use dataItem's id as groupId
    if dataGroupId.truthy() { dataGroupId.clone() } else { data.getId(dataIndex).into() }
}

// flatten all data items from different serieses into one arrary
fn flattenDataDiffItems(list: &[TransitionSeries]) -> Vec<DiffItem> {
    let mut items = Vec::new();

    for TransitionSeries { data, dataGroupId, divide } in list {
        if data.count() > DATA_COUNT_THRESHOLD {
            log("Universal transition is disabled on large data > 10k.");
            continue;
        }
        items.extend((0..data.count()).map(|dataIndex| DiffItem {
            data: data.clone(),
            // either of groupId or childGroupId will be used as diffItem's key,
            // depending on the transition direction (see below)
            groupId: getGroupId(data, dataIndex, dataGroupId, false),
            childGroupId: getGroupId(data, dataIndex, dataGroupId, true),
            divide: divide.clone(),
            dataIndex,
        }));
    }

    items
}

fn fadeInElement(newEl: &El, newSeries: &Rc<SeriesModel>, newIndex: usize) {
    newEl.traverse(&mut |el| {
        if el.asPath().is_some() {
            // TODO use fade in animation for target element.
            let opt = AnimateOrSetPropsOption { dataIndex: Some(newIndex), isFrom: true, ..Default::default() };
            initProps(el, &obj! { style: obj! { opacity: 0.0 } }, newSeries, opt);
        }
        false
    });
}

fn removeEl(el: &El) {
    if let Some(parent) = el.parent() {
        // Bake parent transform to element.
        // So it can still have proper transform to transition after it's removed.
        if let Some(computedTransform) = el.getComputedTransform() {
            el.tfMut().setLocalTransform(&computedTransform);
        }
        parent.remove(el);
    }
}

fn stopAnimation(el: &El) {
    el.stopAnimation(None, false);
    if el.isGroup() {
        el.traverse(&mut |child| {
            child.stopAnimation(None, false);
            false
        });
    }
}

fn animateElementStyles(el: &El, dataIndex: usize, seriesModel: &Rc<SeriesModel>) {
    let animationConfig =
        getAnimationConfig(AnimationType::Update, seriesModel, Some(dataIndex), None, || Value::Undefined);
    let Some(animationConfig) = animationConfig.map(ElementAnimateConfig::from) else { return };
    el.traverse(&mut |child| {
        if !child.isGroup() {
            if let Some(oldStyle) = getOldStyle(child) {
                child.animateFrom(&obj! { style: oldStyle }, &animationConfig, None);
            }
        }
        false
    });
}

fn isAllIdSame(oldDiffItems: &[DiffItem], newDiffItems: &[DiffItem]) -> bool {
    oldDiffItems.len() == newDiffItems.len()
        && oldDiffItems.iter().zip(newDiffItems).all(|(oldItem, newItem)| oldItem.id() == newItem.id())
}

fn updateMorphingPathProps(
    from: &El, to: &El, rawFrom: Option<&El>, _rawTo: Option<&El>, animationCfg: &ElementAnimateConfig,
) {
    let mut style = Object::new();
    // dividingMethod like clone may override the style(opacity)
    // So extend it to raw style.
    if let Some(rawFrom) = rawFrom.filter(|rawFrom| !Rc::ptr_eq(rawFrom, from)) {
        style.extend(&rawFrom.style());
    }
    style.extend(&from.style());
    to.animateFrom(&obj! { style: style }, animationCfg, None);
}

/// The host of the data
fn hostSeries(item: &DiffItem) -> Option<Rc<SeriesModel>> {
    item.data.hostModel.upgrade()
}

fn transitionBetween(oldList: &[TransitionSeries], newList: &[TransitionSeries], api: &Api) {
    let oldDiffItems = flattenDataDiffItems(oldList);
    let newDiffItems = flattenDataDiffItems(newList);

    let mut hasMorphAnimation = false;

    // With groupId and childGroupId, we can build parent-child relationships between dataItems.
    // However, we should mind the parent-child "direction" between old and new options.
    //
    // For example, suppose we have two dataItems from two series.data:
    //
    // dataA: [                          dataB: [
    //   {                                 {
    //     value: 5,                         value: 3,
    //     groupId: 'creatures',             groupId: 'animals',
    //     childGroupId: 'animals'           childGroupId: 'dogs'
    //   },                                },
    //   ...                               ...
    // ]                                 ]
    //
    // where dataA is belong to optionA and dataB is belong to optionB.
    //
    // When we `setOption(optionB)` from optionA, we choose childGroupId of dataItemA and groupId of
    // dataItemB as keys so the two keys are matched (both are 'animals'), then universalTransition
    // will work. This derection is "parent -> child".
    //
    // If we `setOption(optionA)` from optionB, we also choose groupId of dataItemB and childGroupId
    // of dataItemA as keys and universalTransition will work. This derection is "child -> parent".
    //
    // If there is no childGroupId specified, which means no multiLevelDrillDown/Up is needed and no
    // parent-child relationship exists. This direction is "none".
    //
    // So we need to know whether to use groupId or childGroupId as the key when we call the keyGetter
    // functions. Thus, we need to decide the direction first.
    //
    // The rule is:
    //
    // if (all childGroupIds in oldDiffItems and all groupIds in newDiffItems have common value) {
    //   direction = 'parent -> child';
    // } else if (all groupIds in oldDiffItems and all childGroupIds in newDiffItems have common value) {
    //   direction = 'child -> parent';
    // } else {
    //   direction = 'none';
    // }
    let mut direction = TransitionDirection::None;

    // find all groupIds and childGroupIds from oldDiffItems
    // (Only a string is equal to one of the other kind of ids, `dataGroupId` can be a number.)
    let oldGroupIds: HashSet<&str> = oldDiffItems.iter().filter_map(|item| item.groupId.as_str()).collect();
    let oldChildGroupIds: HashSet<&str> = oldDiffItems.iter().filter_map(|item| item.childGroupId.as_str()).collect();
    let isIn = |ids: &HashSet<&str>, id: &Value| id.as_str().is_some_and(|id| !id.is_empty() && ids.contains(id));
    // traverse newDiffItems and decide the direction according to the rule
    for newItem in &newDiffItems {
        if isIn(&oldChildGroupIds, &newItem.groupId) {
            direction = TransitionDirection::P2C;
            break;
        }
        if isIn(&oldGroupIds, &newItem.childGroupId) {
            direction = TransitionDirection::C2P;
            break;
        }
    }

    let getKey = |diffItem: &DiffItem, isOld: bool, onlyGetId: bool| -> Str {
        // TODO if specified dim
        if onlyGetId {
            return diffItem.id();
        }
        let childDirection = if isOld { TransitionDirection::P2C } else { TransitionDirection::C2P };
        let key = if direction == childDirection { &diffItem.childGroupId } else { &diffItem.groupId };
        key.to_js_string().into()
    };

    // Use id if it's very likely to be an one to one animation
    // It's more robust than groupId
    // TODO Check if key dimension is specified.
    let useId = isAllIdSame(&oldDiffItems, &newDiffItems);
    let mut elementsStillInChart: HashSet<u32> = HashSet::new();

    if !useId {
        // We may have different diff strategy with basicTransition if we use other dimension as key.
        // If so, we can't simply check if oldEl is same with newEl. We need a map to check if oldEl is still being used in the new chart.
        // We can't use the elements that already being morphed. Let it keep it's original basic transition.
        elementsStillInChart.extend(newDiffItems.iter().filter_map(|newItem| Some(newItem.el()?.id)));
    }
    let isElementStillInChart = |el: &El| elementsStillInChart.contains(&el.id);

    // It returns whether there is a morphing animation.
    let updateOneToOne = |newIndex: usize, oldIndex: usize| -> bool {
        let oldItem = &oldDiffItems[oldIndex];
        let newItem = &newDiffItems[newIndex];

        // TODO Mark this elements is morphed and don't morph them anymore
        let oldEl = oldItem.el();
        let Some((newEl, newSeries)) = newItem.el().zip(hostSeries(newItem)) else {
            // keep oldEl leaving animation.
            return false;
        };

        // Can't handle same elements.
        if oldEl.as_ref().is_some_and(|oldEl| Rc::ptr_eq(oldEl, &newEl)) {
            animateElementStyles(&newEl, newItem.dataIndex, &newSeries);
            return false;
        }

        // We can't use the elements that already being morphed
        if oldEl.as_ref().is_some_and(isElementStillInChart) {
            return false;
        }

        // TODO: If keep animating the group in case
        // some of the elements don't want to be morphed.
        // TODO Label?
        stopAnimation(&newEl);

        let Some(oldEl) = oldEl else {
            fadeInElement(&newEl, &newSeries, newIndex);
            return false;
        };
        stopAnimation(&oldEl);

        // If old element is doing leaving animation. stop it and remove it immediately.
        removeEl(&oldEl);

        applyMorphAnimation(
            &MorphPaths::Single(getPathList(&oldEl)),
            &MorphPaths::Single(getPathList(&newEl)),
            &newItem.divide,
            &newSeries,
            newIndex,
            &updateMorphingPathProps,
        );
        true
    };

    let updateManyToOne = |newIndex: usize, oldIndices: &[usize]| -> bool {
        let newItem = &newDiffItems[newIndex];
        let Some((newEl, newSeries)) = newItem.el().zip(hostSeries(newItem)) else {
            // keep oldEl leaving animation.
            return false;
        };
        let oldElsList: Vec<El> = oldIndices
            .iter()
            .filter_map(|idx| oldDiffItems[*idx].el())
            .filter(|oldEl| !Rc::ptr_eq(oldEl, &newEl) && !isElementStillInChart(oldEl))
            .collect();

        stopAnimation(&newEl);
        if oldElsList.is_empty() {
            fadeInElement(&newEl, &newSeries, newItem.dataIndex);
            return false;
        }
        // If old element is doing leaving animation. stop it and remove it immediately.
        for oldEl in &oldElsList {
            stopAnimation(oldEl);
            removeEl(oldEl);
        }

        applyMorphAnimation(
            &MorphPaths::Multiple(oldElsList.iter().map(getPathList).collect()),
            &MorphPaths::Single(getPathList(&newEl)),
            &newItem.divide,
            &newSeries,
            newIndex,
            &updateMorphingPathProps,
        );
        true
    };

    let updateOneToMany = |newIndices: &[usize], oldIndex: usize| -> bool {
        let oldItem = &oldDiffItems[oldIndex];
        let oldEl = oldItem.el();

        // We can't use the elements that already being morphed
        if oldEl.as_ref().is_some_and(isElementStillInChart) {
            return false;
        }

        let isOldEl = |el: &El| oldEl.as_ref().is_some_and(|oldEl| Rc::ptr_eq(el, oldEl));
        let newElsList: Vec<El> =
            newIndices.iter().filter_map(|idx| newDiffItems[*idx].el()).filter(|el| !isOldEl(el)).collect();
        let Some(newSeris) = hostSeries(&newDiffItems[newIndices[0]]).filter(|_| !newElsList.is_empty()) else {
            // keep oldEl leaving animation.
            return false;
        };

        newElsList.iter().for_each(stopAnimation);
        let Some(oldEl) = &oldEl else {
            newElsList.iter().for_each(|newEl| fadeInElement(newEl, &newSeris, newIndices[0]));
            return false;
        };
        stopAnimation(oldEl);
        // If old element is doing leaving animation. stop it and remove it immediately.
        removeEl(oldEl);

        applyMorphAnimation(
            &MorphPaths::Single(getPathList(oldEl)),
            &MorphPaths::Multiple(newElsList.iter().map(getPathList).collect()),
            &oldItem.divide, // Use divide on old.
            &newSeris,
            newIndices[0],
            &updateMorphingPathProps,
        );
        true
    };

    let keys = |items: &[DiffItem], isOld: bool| items.iter().map(|item| getKey(item, isOld, useId)).collect();
    let differ = DataDiffer::new(keys(&oldDiffItems, true), keys(&newDiffItems, false), DataDiffMode::Multiple);
    for op in differ.execute() {
        match op {
            DiffOp::Update(newIndex, oldIndex) => hasMorphAnimation |= updateOneToOne(newIndex, oldIndex),
            DiffOp::UpdateManyToOne(newIndex, oldIndices) => {
                hasMorphAnimation |= updateManyToOne(newIndex, &oldIndices);
            }
            DiffOp::UpdateOneToMany(newIndices, oldIndex) => {
                hasMorphAnimation |= updateOneToMany(&newIndices, oldIndex);
            }
            DiffOp::UpdateManyToMany(newIndices, oldIndices) => {
                // If two data are same and both have groupId.
                // Normally they should be diff by id.
                let ids = |items: &[DiffItem], indices: &[usize]| indices.iter().map(|idx| items[*idx].id()).collect();
                let oldKeys = ids(&oldDiffItems, &oldIndices);
                let newKeys = ids(&newDiffItems, &newIndices);
                for op in DataDiffer::new(oldKeys, newKeys, DataDiffMode::OneToOne).execute() {
                    if let DiffOp::Update(newIndex, oldIndex) = op {
                        // Use the original index
                        hasMorphAnimation |= updateOneToOne(newIndices[newIndex], oldIndices[oldIndex]);
                    }
                }
            }
            DiffOp::Add(_) | DiffOp::Remove(_) => {}
        }
    }

    if hasMorphAnimation {
        for TransitionSeries { data, .. } in newList {
            let Some(seriesModel) = data.hostModel.upgrade() else { continue };
            let Some(view) = api.getViewOfModel(&seriesModel) else { continue };
            // use 0 index.
            let animationCfg =
                getAnimationConfig(AnimationType::Update, &seriesModel, Some(0), None, || Value::Undefined);
            let Some(animationCfg) = animationCfg.filter(|config| config.duration > 0.0) else { continue };
            let animationCfg = ElementAnimateConfig::from(animationCfg);
            view.group.traverse(&mut |el| {
                if el.asPath().is_some() && el.animators.borrow().is_empty() {
                    // We can't accept there still exists element that has no animation
                    // if universalTransition is enabled
                    el.animateFrom(&obj! { style: obj! { opacity: 0.0 } }, &animationCfg, None);
                }
                false
            });
        }
    }
}

/// `seriesKey`: a string, or an array of them in order (Upstream sorts the array of the option itself.)
fn getSeriesTransitionKey(series: &Rc<SeriesModel>) -> Value {
    let seriesKey = series.getModel("universalTransition").get("seriesKey");
    if !seriesKey.truthy() {
        // Use series id by default.
        return series.id.clone().into();
    }
    if let Value::Array(keys) = &seriesKey {
        // Order independent.
        let mut keys = keys.to_vec();
        keys.sort_by_cached_key(|key| key.to_js_string().encode_utf16().collect::<Vec<_>>());
        return keys.into();
    }
    seriesKey
}

/// A key of the maps, where the number 1 is not the string '1'
fn mapKey(key: &Value) -> Str {
    match key {
        Value::Str(key) => key.clone(),
        key => format!("\0{}", key.to_js_string()).into(),
    }
}

fn convertArraySeriesKeyToString(seriesKey: &Value) -> Str {
    match seriesKey.as_array() {
        Some(keys) => {
            let text = |key: &Value| if key.is_nullish() { String::new() } else { key.to_js_string() };
            keys.iter().map(text).collect::<Vec<_>>().join(",").into()
        }
        None => mapKey(seriesKey),
    }
}

struct SeriesTransitionBatch {
    key: Str,
    oldSeries: Vec<TransitionSeries>,
    newSeries: Vec<TransitionSeries>,
}

fn getDivideShapeFromData(data: &SeriesData) -> Value {
    let hostModel = data.hostModel.upgrade();
    hostModel.map_or(Value::Undefined, |hostModel| hostModel.getModel("universalTransition").get("divideShape"))
}

fn findTransitionSeriesBatches(globalStore: &OldSeries, params: &UpdateLifecycleParams) -> Vec<SeriesTransitionBatch> {
    // In the order in which they are found
    let mut updateBatches: Vec<SeriesTransitionBatch> = Vec::new();

    // The index of the old series
    let mut oldDataMap: HashMap<Str, usize> = HashMap::new();
    // Map that only store key in array seriesKey.
    // Which is used to query the old data when transition from one to multiple series.
    let mut oldDataMapForSplit: HashMap<Str, (Str, usize)> = HashMap::new();

    for (idx, series) in globalStore.oldSeries.iter().enumerate() {
        let transitionKey = getSeriesTransitionKey(series);
        let transitionKeyStr = convertArraySeriesKeyToString(&transitionKey);
        // Same key can't in different array seriesKey.
        for key in transitionKey.as_array().unwrap_or_default() {
            oldDataMapForSplit.insert(mapKey(key), (transitionKeyStr.clone(), idx));
        }
        oldDataMap.insert(transitionKeyStr, idx);
    }
    let oldTransitionSeries =
        |idx: usize| TransitionSeries::new(&globalStore.oldDataGroupIds[idx], &globalStore.oldData[idx]);

    fn setBatch(updateBatches: &mut Vec<SeriesTransitionBatch>, batch: SeriesTransitionBatch) {
        match updateBatches.iter_mut().find(|known| known.key == batch.key) {
            Some(known) => {
                log(&format!("Duplicated seriesKey in universalTransition {}", batch.key));
                *known = batch;
            }
            None => updateBatches.push(batch),
        }
    }

    for series in &params.updatedSeries {
        if !(series.isUniversalTransitionEnabled() && AnimatableModel::isAnimationEnabled(series)) {
            continue;
        }
        let newSeries = TransitionSeries::new(&series.get("dataGroupId"), &series.getData());
        let transitionKey = getSeriesTransitionKey(series);
        let transitionKeyStr = convertArraySeriesKeyToString(&transitionKey);
        // Only transition between series with same id.
        // string transition key is the best match.
        if let Some(oldData) = oldDataMap.get(&transitionKeyStr) {
            // TODO check if data is same?
            let oldSeries = vec![oldTransitionSeries(*oldData)];
            let batch = SeriesTransitionBatch { key: transitionKeyStr, oldSeries, newSeries: vec![newSeries] };
            setBatch(&mut updateBatches, batch);
        }
        // Transition from multiple series.
        // e.g. 'female', 'male' -> ['female', 'male']
        else if let Some(transitionKey) = transitionKey.as_array() {
            // (Upstream throws an error if there is no old series for one of the keys.)
            let oldSeries: Vec<TransitionSeries> = transitionKey
                .iter()
                .filter_map(|key| oldDataMap.get(&mapKey(key)))
                .map(|oldData| oldTransitionSeries(*oldData))
                .collect();
            if !oldSeries.is_empty() {
                let batch = SeriesTransitionBatch { key: transitionKeyStr, oldSeries, newSeries: vec![newSeries] };
                setBatch(&mut updateBatches, batch);
            }
        }
        // Try transition to multiple series.
        // e.g. ['female', 'male'] -> 'female', 'male'
        else if let Some((key, oldData)) = oldDataMapForSplit.get(&mapKey(&transitionKey)) {
            match updateBatches.iter_mut().find(|batch| batch.key == *key) {
                Some(batch) => batch.newSeries.push(newSeries),
                None => updateBatches.push(SeriesTransitionBatch {
                    key: key.clone(),
                    oldSeries: vec![oldTransitionSeries(*oldData)],
                    newSeries: vec![newSeries],
                }),
            }
        }
    }

    updateBatches
}

/// `finder`: `UpdateLifecycleTransitionSeriesFinder`
fn isFound(series: &SeriesModel, finder: &Value) -> bool {
    finder.get("seriesIndex").as_f64() == Some(series.seriesIndex() as f64) || finder.get("seriesId").is(&series.id)
}

fn querySeries(series: &[Rc<SeriesModel>], finder: &Value) -> Option<usize> {
    series.iter().position(|series| isFound(series, finder))
}

/// `transitionOpt`: `UpdateLifecycleTransitionItem`
fn transitionSeriesFromOpt(transitionOpt: &Value, globalStore: &OldSeries, params: &UpdateLifecycleParams, api: &Api) {
    let mut from: Vec<TransitionSeries> = Vec::new();
    let mut to: Vec<TransitionSeries> = Vec::new();
    for finder in normalizeToArray(transitionOpt.get("from")) {
        if let Some(idx) = querySeries(&globalStore.oldSeries, &finder) {
            // TODO can specify divideShape in transition.
            from.push(TransitionSeries::new(&globalStore.oldDataGroupIds[idx], &globalStore.oldData[idx]));
        }
    }
    for finder in normalizeToArray(transitionOpt.get("to")) {
        if let Some(idx) = querySeries(&params.updatedSeries, &finder) {
            // (The old id at the index of the new series, as in upstream.)
            let dataGroupId = globalStore.oldDataGroupIds.get(idx).cloned().unwrap_or_default();
            to.push(TransitionSeries::new(&dataGroupId, &params.updatedSeries[idx].getData()));
        }
    }
    if !from.is_empty() && !to.is_empty() {
        transitionBetween(&from, &to, api);
    }
}

fn beforeUpdate(_ecModel: &Rc<GlobalModel>, _api: &Api, params: &UpdateLifecycleParams) {
    for transOpt in normalizeToArray(&params.seriesTransition) {
        for finder in normalizeToArray(transOpt.get("to")) {
            for series in params.updatedSeries.iter().filter(|series| isFound(series, &finder)) {
                series.series.__universalTransitionEnabled.set(true);
            }
        }
    }
}

fn transition(ecModel: &Rc<GlobalModel>, api: &Api, params: &UpdateLifecycleParams) {
    // TODO api provide an namespace that can save stuff per instance
    let store = api.innerStore().get::<GlobalStore>();
    let globalStore = store.0.borrow().clone();

    // TODO multiple to multiple series.
    if let Some(globalStore) = globalStore.filter(|_| params.optionChanged) {
        // TODO transitionOpt was used in an old implementation and can be removed now
        // Use give transition config if its' give;
        let transitionOpt = &params.seriesTransition;
        if transitionOpt.truthy() {
            for opt in normalizeToArray(transitionOpt) {
                transitionSeriesFromOpt(&opt, &globalStore, params, api);
            }
        } else { // Else guess from series based on transition series key.
            for batch in findTransitionSeriesBatches(&globalStore, params) {
                transitionBetween(&batch.oldSeries, &batch.newSeries, api);
            }
        }

        // Reset
        for series in &params.updatedSeries {
            series.series.__universalTransitionEnabled.set(false);
        }
    }

    // Save all series of current update. Not only the updated one.
    let mut saved = OldSeries::default();
    for series in ecModel.getSeries() {
        let data = series.getData();
        // Only save the data that can have transition.
        // Avoid large data costing too much extra memory
        if data.count() < DATA_COUNT_THRESHOLD {
            if let Some(view) = api.getViewOfModel(&series) {
                saved._oldGroups.push(view.group.clone());
                view.group.traverse(&mut |el| {
                    if el.isGroup() {
                        saved._oldGroups.push(el.clone());
                    }
                    false
                });
            }
            saved.oldDataGroupIds.push(series.get("dataGroupId"));
            saved.oldSeries.push(series);
            saved.oldData.push(data);
        }
    }
    store.0.replace(Some(Rc::new(saved)));
}

pub fn installUniversalTransition() {
    registerUpdateLifecycle(LifecycleEvent::SeriesBeforeupdate, beforeUpdate);
    registerUpdateLifecycle(LifecycleEvent::SeriesTransition, transition);
}

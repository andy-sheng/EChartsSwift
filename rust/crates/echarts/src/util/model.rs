// Ported from echarts/src/util/model.ts — keep in sync with upstream

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

use jsvalue::{num_to_string, Object, Str, Value};
use zrender::core::env;

use super::number::{getPrecision, round};
use super::types::DimensionType;
use crate::core::{Api, Pipeline, StageHandler, TaskProgressParams};
use crate::data::SeriesData;
use crate::model::{ComponentModel, ComponentQuery, GlobalModel, PipelineContext, SeriesModel};
use crate::view::View;

fn interpolateNumber(p0: f64, p1: f64, percent: f64) -> f64 {
    (p1 - p0) * percent + p0
}

/// Make the name displayable. But we should
/// make sure it is not duplicated with user
/// specified name, so use '\0';
const DUMMY_COMPONENT_NAME_PREFIX: &str = "series\0";

const INTERNAL_COMPONENT_ID_PREFIX: &str = "\0_ec_\0";

/// Sorts what upstream has in an object like `for in` visits its keys: integers first, and then the others in the order in
/// which they were added.
pub fn sortForIn<T>(list: &mut [T], getKey: impl Fn(&T) -> &Str) {
    let arrayIndex = |key: &Str| key.parse::<u32>().ok().filter(|index| *index != u32::MAX && *index.to_string() == **key);
    // (The sort is stable.)
    list.sort_by_key(|item| arrayIndex(getKey(item)).map_or((1, 0), |index| (0, index)));
}

/// If value is not array, then translate it to array.
pub fn normalizeToArray(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(list) => list.to_vec(),
        Value::Undefined | Value::Null => Vec::new(),
        value => vec![value.clone()],
    }
}

/// Sync default option between normal and emphasis like `position` and `show`
/// In case some one will write code like
/// ```js
///     label: {
///          show: false,
///          position: 'outside',
///          fontSize: 18
///     },
///     emphasis: {
///          label: { show: true }
///     }
/// ```
pub fn defaultEmphasis(opt: &mut Object, key: &'static str, subOpts: &[&'static str]) {
    // Caution: performance sensitive.
    fn ensure<'a>(object: &'a mut Object, key: &'static str) -> Option<&'a mut Object> {
        if !object.at(key).truthy() {
            object.set(key, Object::new());
        }
        object.get_mut(key)?.object_mut()
    }
    let Some(normal) = ensure(opt, key).map(|normal| normal.clone()) else {
        return;
    };
    let Some(emphasis) = ensure(opt, "emphasis").and_then(|emphasis| ensure(emphasis, key)) else {
        return;
    };
    // Default emphasis option from normal
    for subOptName in subOpts {
        if !emphasis.contains_key(subOptName) && normal.contains_key(subOptName) {
            emphasis.set(*subOptName, normal.at(subOptName).clone());
        }
    }
}

pub const TEXT_STYLE_OPTIONS: [&str; 28] = [
    "fontStyle",
    "fontWeight",
    "fontSize",
    "fontFamily",
    "rich",
    "tag",
    "color",
    "textBorderColor",
    "textBorderWidth",
    "width",
    "height",
    "lineHeight",
    "align",
    "verticalAlign",
    "baseline",
    "shadowColor",
    "shadowBlur",
    "shadowOffsetX",
    "shadowOffsetY",
    "textShadowColor",
    "textShadowBlur",
    "textShadowOffsetX",
    "textShadowOffsetY",
    "backgroundColor",
    "borderColor",
    "borderWidth",
    "borderRadius",
    "padding",
];

/// The method does not ensure performance.
/// data could be [12, 2323, {value: 223}, [1221, 23], {value: [2, 23]}]
/// This helper method retrieves value from data.
pub fn getDataItemValue(dataItem: &Value) -> &Value {
    if dataItem.is_object() { dataItem.get("value") } else { dataItem }
}

/// data could be [12, 2323, {value: 223}, [1221, 23], {value: [2, 23]}]
/// This helper method determine if dataItem has extra option besides value
pub fn isDataItemOption(dataItem: &Value) -> bool {
    dataItem.is_object()
}

// Compatible with previous definition: id could be number (but not recommended).
// number and string are treated the same when compared.
// number id will not be converted to string in option.
// number id will be converted to string in component instance id.
pub trait MappingExistingItem: Clone {
    fn id(&self) -> Option<Str>;
    fn name(&self) -> Option<Str>;
}

impl MappingExistingItem for Rc<ComponentModel> {
    fn id(&self) -> Option<Str> {
        Some(self.id.clone())
    }
    fn name(&self) -> Option<Str> {
        Some(ComponentModel::name(self))
    }
}

/// An option
impl MappingExistingItem for Value {
    fn id(&self) -> Option<Str> {
        convertOptionIdName(self.get("id"))
    }
    fn name(&self) -> Option<Str> {
        convertOptionIdName(self.get("name"))
    }
}

/// The list `Vec<MappingResultItem<T>>` exactly represents the content of the result
/// components array after merge.
/// The indices are the same as the `existings`.
/// There are items even if the corresponding `existings` will be removed.
pub struct MappingResultItem<T> {
    // Existing component instance.
    pub existing: Option<T>,
    // The mapped new component option.
    pub newOption: Option<Value>,
    // Mark that the new component has nothing to do with any of the old components.
    // So they won't share view. Also see `__requireNewView`.
    pub brandNew: bool,
    // upstream: `keyInfo`. Both are empty if there is no new option.
    pub name: Str,
    pub id: Str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingToExistsMode {
    NormalMerge,
    ReplaceMerge,
    ReplaceAll,
}

/// Mapping to existings for merge.
///
/// Mode "normalMege":
///     The mapping result (merge result) will keep the order of the existing
///     component, rather than the order of new option. Because we should ensure
///     some specified index reference (like xAxisIndex) keep work.
///     And in most cases, "merge option" is used to update partial option but not
///     be expected to change the order.
///
/// Mode "replaceMege":
///     (1) Only the id mapped components will be merged.
///     (2) Other existing components (except internal components) will be removed.
///     (3) Other new options will be used to create new component.
///     (4) The index of the existing components will not be modified.
///     That means their might be "hole" after the removal.
///     The new components are created first at those available index.
///
/// Mode "replaceAll":
///     This mode try to support that reproduce an echarts instance from another
///     echarts instance (via `getOption`) in some simple cases.
///     In this scenario, the `result` index are exactly the consistent with the `newCmptOptions`,
///     which ensures the component index referring (like `xAxisIndex: ?`) corrent. That is,
///     the "hole" in `newCmptOptions` will also be kept.
///     On the contrary, other modes try best to eliminate holes.
///     PENDING: This is an experimental mode yet.
///
/// @param existings With holes
pub fn mappingToExists<T: MappingExistingItem>(
    existings: Vec<Option<T>>,
    newCmptOptions: Vec<Value>,
    mode: MappingToExistsMode,
) -> Vec<MappingResultItem<T>> {
    // What is taken from the list has been mapped.
    let mut newCmptOptions: Vec<Option<Value>> =
        newCmptOptions.into_iter().map(|option| option.is_object().then_some(option)).collect();

    let mut result = prepareResult(&existings, mode);

    if mode != MappingToExistsMode::ReplaceAll {
        mappingById(&mut result, &existings, &mut newCmptOptions);
    }
    if mode == MappingToExistsMode::NormalMerge {
        mappingByName(&mut result, &mut newCmptOptions);
    }
    if mode != MappingToExistsMode::ReplaceAll {
        mappingByIndex(&mut result, newCmptOptions, mode == MappingToExistsMode::ReplaceMerge);
    } else {
        // The feature "reproduce" requires "hole" will also reproduced
        // in case that component index referring are broken.
        result.extend(newCmptOptions.into_iter().map(|newOption| MappingResultItem {
            existing: None,
            newOption,
            brandNew: true,
            name: Str::default(),
            id: Str::default(),
        }));
    }

    makeIdAndName(&mut result);

    result
}

fn prepareResult<T: MappingExistingItem>(
    existings: &[Option<T>],
    mode: MappingToExistsMode,
) -> Vec<MappingResultItem<T>> {
    if mode == MappingToExistsMode::ReplaceAll {
        return Vec::new();
    }
    // Because of replaceMerge, `existing` may be null/undefined.
    let item = |existing: &Option<T>| MappingResultItem {
        // For non-internal-componnets:
        //     Mode "normalMerge": all existings kept.
        //     Mode "replaceMerge": all existing removed unless mapped by id.
        // For internal-components:
        //     go with "replaceMerge" approach in both mode.
        existing: existing
            .clone()
            .filter(|existing| mode != MappingToExistsMode::ReplaceMerge && !isInternal(&existing.id())),
        newOption: None,
        brandNew: false,
        name: Str::default(),
        id: Str::default(),
    };
    existings.iter().map(item).collect()
}

fn mappingById<T: MappingExistingItem>(
    result: &mut [MappingResultItem<T>],
    existings: &[Option<T>],
    newCmptOptions: &mut [Option<Value>],
) {
    // Mapping by id if specified.
    for cmptOption in newCmptOptions {
        let Some(optionId) = cmptOption.as_ref().and_then(MappingExistingItem::id) else {
            continue;
        };
        let hasId = |existing: &Option<T>| existing.as_ref().and_then(T::id).as_ref() == Some(&optionId);
        if let Some(existingIdx) = existings.iter().rposition(hasId) {
            // (Upstream throws an error if two options have the same id.)
            // In both mode, if id matched, new option will be merged to
            // the existings rather than creating new component model.
            result[existingIdx].newOption = cmptOption.take();
            result[existingIdx].existing = existings[existingIdx].clone();
        }
    }
}

fn mappingByName<T: MappingExistingItem>(result: &mut [MappingResultItem<T>], newCmptOptions: &mut [Option<Value>]) {
    // Mapping by name if specified.
    for option in newCmptOptions {
        let Some(cmptOption) = option.as_ref().filter(|option| option.name().is_some()) else {
            continue;
        };
        let matches = |item: &&mut MappingResultItem<T>| {
            // Consider name: two map to one.
            item.newOption.is_none()
                && item.existing.as_ref().is_some_and(|existing| {
                    // Can not match when both ids existing but different.
                    (existing.id().is_none() || cmptOption.id().is_none())
                        && !isInternal(&cmptOption.id())
                        && !isInternal(&existing.id())
                        && existing.name() == cmptOption.name()
                })
        };
        if let Some(item) = result.iter_mut().find(matches) {
            item.newOption = option.take();
        }
    }
}

fn mappingByIndex<T: MappingExistingItem>(
    result: &mut Vec<MappingResultItem<T>>,
    newCmptOptions: Vec<Option<Value>>,
    brandNew: bool,
) {
    for cmptOption in newCmptOptions.into_iter().flatten() {
        // Find the first place that not mapped by id and not internal component (consider the "hole").
        // (1) Existing models that already have id should be able to mapped to. Because
        // after mapping performed, model will always be assigned with an id if user not given.
        // After that all models have id.
        // (2) If new option has id, it can only set to a hole or append to the last. It should
        // not be merged to the existings with different id. Because id should not be overwritten.
        // (3) Name can be overwritten, because axis use name as 'show label text'.
        let free = |item: &&mut MappingResultItem<T>| {
            item.newOption.is_none()
                && item.existing.as_ref().is_none_or(|existing| {
                    let id = cmptOption.id();
                    !isInternal(&existing.id()) && (cmptOption.get("id").is_nullish() || id.is_some() && id == existing.id())
                })
        };
        if let Some(item) = result.iter_mut().find(free) {
            item.newOption = Some(cmptOption);
            item.brandNew = brandNew;
        } else {
            let (name, id) = <_>::default();
            result.push(MappingResultItem { existing: None, newOption: Some(cmptOption), brandNew, name, id });
        }
    }
}

/// Make id and name for mapping result (result of mappingToExists)
/// into `keyInfo` field.
fn makeIdAndName<T: MappingExistingItem>(mapResult: &mut [MappingResultItem<T>]) {
    // We use this id to hash component models and view instances
    // in echarts. id can be specified by user, or auto generated.

    // The id generation rule ensures new view instance are able
    // to mapped to old instance when setOption are called in
    // no-merge mode. So we generate model id by name and plus
    // type in view id.

    // name can be duplicated among components, which is convenient
    // to specify multi components (like series) by one name.

    // Ensure that each id is distinct.
    let mut idMap: HashSet<Str> = HashSet::new();
    for item in mapResult.iter() {
        idMap.extend(item.existing.as_ref().and_then(T::id));
        // (Upstream throws an error if an id is duplicated.)
        idMap.extend(item.newOption.as_ref().and_then(MappingExistingItem::id));
    }

    // Make name and id.
    for (index, item) in mapResult.iter_mut().enumerate() {
        let Some(opt) = &item.newOption else {
            continue;
        };

        // Name can be overwritten. Consider case: axis.name = '20km'.
        // But id generated by name will not be changed, which affect
        // only in that case: setOption with 'not merge mode' and view
        // instance will be recreated, which can be accepted.
        item.name = match (opt.get("name"), &item.existing) {
            (name, _) if !name.is_nullish() => convertOptionIdName(name).unwrap_or_default(),
            (_, Some(existing)) => existing.name().unwrap_or_default(),
            // Avoid that different series has the same name,
            // because name may be used like in color pallet.
            _ => format!("{DUMMY_COMPONENT_NAME_PREFIX}{index}").into(),
        };

        item.id = if let Some(existing) = &item.existing {
            existing.id().unwrap_or_default()
        } else if !opt.get("id").is_nullish() {
            opt.id().unwrap_or_default()
        } else {
            // Consider this situatoin:
            //  optionA: [{name: 'a'}, {name: 'a'}, {..}]
            //  optionB [{..}, {name: 'a'}, {name: 'a'}]
            // Series with the same name between optionA and optionB
            // should be mapped.
            let name = &item.name;
            let candidate = |idNum: u32| Str::from(format!("\0{name}\0{idNum}"));
            (0..).map(candidate).find(|id| !idMap.contains(id)).expect("there are enough numbers")
        };
        idMap.insert(item.id.clone());
    }
}

/// @return return null if not exist.
pub fn convertOptionIdName(idOrName: &Value) -> Option<Str> {
    match idOrName {
        Value::Str(name) => Some(name.clone()),
        Value::Num(number) => Some(num_to_string(*number).into()),
        _ => None,
    }
}

pub fn isNameSpecified(name: &str) -> bool {
    // Is specified when `indexOf` get -1 or > 0.
    !name.is_empty() && !name.starts_with(DUMMY_COMPONENT_NAME_PREFIX)
}

fn isInternal(id: &Option<Str>) -> bool {
    id.as_ref().is_some_and(|id| id.starts_with(INTERNAL_COMPONENT_ID_PREFIX))
}

/// @param id The id of the option of the component
pub fn isComponentIdInternal(id: &Value) -> bool {
    isInternal(&convertOptionIdName(id))
}

pub fn makeInternalComponentId(idSuffix: &str) -> String {
    format!("{INTERNAL_COMPONENT_ID_PREFIX}{idSuffix}")
}

/// A helper for removing duplicate items between batchA and batchB,
/// and in themselves, and categorize by series.
///
/// @param batchA Like: [{seriesId: 2, dataIndex: [32, 4, 5]}, ...]
/// @param batchB Like: [{seriesId: 2, dataIndex: [32, 4, 5]}, ...]
/// @return result: [resultBatchA, resultBatchB]
pub fn compressBatches(batchA: &[Value], batchB: &[Value]) -> [Vec<Value>; 2] {
    /// `false`: it has been removed
    type InnerMap = Vec<(Str, Vec<(i64, bool)>)>;

    fn makeMap(sourceBatch: &[Value], map: &mut InnerMap, mut otherMap: Option<&mut InnerMap>) {
        for item in sourceBatch {
            let Some(seriesId) = convertOptionIdName(item.get("seriesId")) else {
                return;
            };
            for dataIndex in normalizeToArray(item.get("dataIndex")) {
                let dataIndex = dataIndex.to_number() as i64;
                let other = otherMap
                    .as_mut()
                    .and_then(|otherMap| otherMap.iter_mut().find(|(id, _)| *id == seriesId))
                    .and_then(|(_, indices)| indices.iter_mut().find(|(index, kept)| *index == dataIndex && *kept));
                if let Some((_, kept)) = other {
                    *kept = false;
                    continue;
                }
                let at = map.iter().position(|(id, _)| *id == seriesId).unwrap_or_else(|| {
                    map.push((seriesId.clone(), Vec::new()));
                    map.len() - 1
                });
                let indices = &mut map[at].1;
                if !indices.iter().any(|(index, _)| *index == dataIndex) {
                    indices.push((dataIndex, true));
                }
            }
        }
    }

    fn mapToArray(map: InnerMap) -> Vec<Value> {
        let mut result = Vec::new();
        for (seriesId, indices) in map {
            // (The keys of an object in JavaScript that are integers are sorted.)
            let mut dataIndices: Vec<i64> = indices.iter().filter(|(_, kept)| *kept).map(|(index, _)| *index).collect();
            dataIndices.sort_unstable();
            if !dataIndices.is_empty() {
                let dataIndex: Vec<Value> = dataIndices.iter().map(|index| Value::from(*index as f64)).collect();
                result.push(jsvalue::obj! { seriesId: seriesId, dataIndex: dataIndex }.into());
            }
        }
        result
    }

    let mut mapA = Vec::new();
    let mut mapB = Vec::new();
    makeMap(batchA, &mut mapA, None);
    makeMap(batchB, &mut mapB, Some(&mut mapA));
    [mapToArray(mapA), mapToArray(mapB)]
}

/// @param payload Contains dataIndex (means rawIndex) / dataIndexInside / name
///                         each of which can be Array or primary type.
/// @return dataIndex. `None` is an index that has not been found.
pub fn queryDataIndex(data: &SeriesData, payload: &Value) -> Vec<Option<usize>> {
    let index = |value: &Value| value.as_f64().filter(|index| *index >= 0.0).map(|index| index as usize);
    let query = |key: &str, find: &dyn Fn(&Value) -> Option<usize>| {
        let value = payload.get(key);
        (!value.is_nullish()).then(|| normalizeToArray(value).iter().map(find).collect::<Vec<_>>())
    };
    query("dataIndexInside", &|value| index(value))
        .or_else(|| query("dataIndex", &|value| data.indexOfRawIndex(index(value)?)))
        .or_else(|| query("name", &|value| data.indexOfName(&value.to_js_string())))
        .unwrap_or_default()
}

/// upstream: `ParsedModelFinder`
#[derive(Default)]
pub struct ParsedModelFinder {
    /// `xAxisModels`, `seriesModels`, … by their main type
    models: Vec<(Str, Vec<Rc<ComponentModel>>)>,
    pub dataIndex: Value,
    pub dataIndexInside: Value,
}

impl ParsedModelFinder {
    /// The first model
    pub fn model(&self, mainType: &str) -> Option<&Rc<ComponentModel>> {
        self.models(mainType).first()
    }

    pub fn models(&self, mainType: &str) -> &[Rc<ComponentModel>] {
        self.models.iter().find(|(type_, _)| **type_ == *mainType).map_or(&[], |(_, models)| models)
    }

    pub fn iter(&self) -> impl Iterator<Item = &(Str, Vec<Rc<ComponentModel>>)> {
        self.models.iter()
    }
}

#[derive(Default)]
pub struct ParseFinderOpt<'a> {
    // If no main type specified, use this main type.
    pub defaultMainType: Option<&'a str>,
    // If pervided, types out of this list will be ignored.
    pub includeMainTypes: Option<&'a [&'a str]>,
}

/// If string, e.g., 'geo', means {geoIndex: 0}.
/// If Object, could contain some of these properties below:
/// {
///     seriesIndex, seriesId, seriesName,
///     geoIndex, geoId, geoName,
///     bmapIndex, bmapId, bmapName,
///     xAxisIndex, xAxisId, xAxisName,
///     yAxisIndex, yAxisId, yAxisName,
///     gridIndex, gridId, gridName,
///     ... (can be extended)
/// }
/// Each properties can be number|string|Array.<number>|Array.<string>
/// For example, a finder could be
/// {
///     seriesIndex: 3,
///     geoId: ['aa', 'cc'],
///     gridName: ['xx', 'rr']
/// }
/// xxxIndex can be set as 'all' (means all xxx) or 'none' (means not specify)
/// If nothing or null/undefined specified, return nothing.
/// If both `abcIndex`, `abcId`, `abcName` specified, only one work.
/// The priority is: index > id > name, the same with `ecModel.queryComponents`.
///
/// The same behavior as `component.getReferringComponents`.
pub fn parseFinder(ecModel: &GlobalModel, finderInput: &Value, opt: ParseFinderOpt) -> ParsedModelFinder {
    let mut parsed = preParseFinder(finderInput, opt.includeMainTypes);
    if let Some(defaultMainType) = opt.defaultMainType.filter(|_| parsed.queryOptionMap.is_empty()) {
        parsed.queryOptionMap.push((Str::new(defaultMainType), <_>::default()));
    }

    let mut result = parsed.others;
    for (mainType, [index, id, name]) in parsed.queryOptionMap {
        let opt = QueryReferringOpt {
            useDefault: opt.defaultMainType == Some(&mainType),
            enableAll: true,
            enableNone: true,
        };
        let models = queryReferringComponents(ecModel, &mainType, index, id, name, opt).models;
        result.models.push((mainType, models));
    }
    result
}

pub struct PreParsedFinder {
    /// main type → index, id, name
    pub queryOptionMap: Vec<(Str, [Value; 3])>,
    /// Without the models
    pub others: ParsedModelFinder,
}

pub fn preParseFinder(finderInput: &Value, includeMainTypes: Option<&[&str]>) -> PreParsedFinder {
    let mut queryOptionMap: Vec<(Str, [Value; 3])> = Vec::new();
    let mut others = ParsedModelFinder::default();

    let finder = match finderInput {
        Value::Str(mainType) => Object::from_iter([(Str::from(format!("{mainType}Index")), 0.0)]),
        finder => finder.as_object().cloned().unwrap_or_default(),
    };

    for (key, value) in finder.iter() {
        // Exclude 'dataIndex' and other illegal keys.
        if *key == "dataIndex" {
            others.dataIndex = value.clone();
            continue;
        }
        if *key == "dataIndexInside" {
            others.dataIndexInside = value.clone();
            continue;
        }

        let parsedKey = ["Index", "Id", "Name"].iter().enumerate().find_map(|(i, type_)| Some((key.strip_suffix(type_)?, i)));
        let Some((mainType, queryType)) = parsedKey.filter(|(mainType, _)| !mainType.is_empty()) else {
            continue;
        };
        #[allow(clippy::manual_contains)] // `contains` would need equal lifetimes.
        if includeMainTypes.is_some_and(|types| !types.iter().any(|type_| *type_ == mainType)) {
            continue;
        }

        let at = queryOptionMap.iter().position(|(type_, _)| **type_ == *mainType).unwrap_or_else(|| {
            queryOptionMap.push((Str::new(mainType), <_>::default()));
            queryOptionMap.len() - 1
        });
        queryOptionMap[at].1[queryType] = value.clone();
    }

    PreParsedFinder { queryOptionMap, others }
}

pub const SINGLE_REFERRING: QueryReferringOpt =
    QueryReferringOpt { useDefault: true, enableAll: false, enableNone: false };
pub const MULTIPLE_REFERRING: QueryReferringOpt =
    QueryReferringOpt { useDefault: false, enableAll: true, enableNone: true };

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueryReferringOpt {
    // Whether to use the first component as the default if none of index/id/name are specified.
    pub useDefault: bool,
    // Whether to enable `'all'` on index option.
    pub enableAll: bool,
    // Whether to enable `'none'`/`false` on index option.
    pub enableNone: bool,
}

/// The result of `queryReferringComponents`
pub struct Referring {
    pub models: Vec<Rc<ComponentModel>>,
    // Whether there is indexOption/id/name specified
    pub specified: bool,
}

pub fn queryReferringComponents(
    ecModel: &GlobalModel,
    mainType: &str,
    mut index: Value,
    mut id: Value,
    mut name: Value,
    opt: QueryReferringOpt,
) -> Referring {
    let specified = !(index.is_nullish() && id.is_nullish() && name.is_nullish());
    if !specified {
        // Use the first as default if `useDefault`.
        let firstCmpt = if opt.useDefault { ecModel.getComponent(mainType, None) } else { None };
        return Referring { models: firstCmpt.into_iter().collect(), specified };
    }

    if index.is("none") || index.as_bool() == Some(false) {
        if opt.enableNone {
            return Referring { models: Vec::new(), specified };
        }
        // Do not throw; consider if some component previously does not use this method,
        // and start to use it, need to be fault-tolerant for backward compatibility.
        index = (-1.0).into(); // Can not query by index but may still query by id/name if specified.
    }

    // `queryComponents` will return all components if
    // both all of index/id/name are null/undefined.
    if index.is("all") {
        if opt.enableAll {
            (index, id, name) = <_>::default();
        } else {
            index = (-1.0).into();
        }
    }
    let models = ecModel.queryComponents(&ComponentQuery { mainType: Str::new(mainType), subType: None, index, id, name });
    Referring { models, specified }
}

/// `{{mainType}Id, {mainType}Index, {mainType}Name}` takes precedence if provided in `payload`;
/// otherwise, query by `mainType`.
/// `subType` performs futher filtering if provided.
pub fn makeQueryConditionKindA(payload: &Value, mainType: &str, subType: &str) -> ComponentQuery {
    let get = |suffix: &str| payload.get(&format!("{mainType}{suffix}")).clone();
    ComponentQuery {
        mainType: Str::new(mainType),
        subType: (!subType.is_empty()).then(|| Str::new(subType)),
        index: get("Index"),
        id: get("Id"),
        name: get("Name"),
    }
}

pub fn getTooltipRenderMode(renderModeOption: &Value) -> Str {
    if renderModeOption.is("auto") {
        // Using html when `document` exists, use richText otherwise
        if env::domSupported() { "html".into() } else { "richText".into() }
    } else {
        renderModeOption.clone().or_falsy("html").to_js_string().into()
    }
}

/// Group a list by key.
///
/// @return The buckets in the order of their first item
pub fn groupData<T, R: Eq + Hash + Clone>(array: impl IntoIterator<Item = T>, getKey: impl Fn(&T) -> R) -> Vec<(R, Vec<T>)> {
    let mut indices: HashMap<R, usize> = HashMap::new();
    let mut buckets: Vec<(R, Vec<T>)> = Vec::new();
    for item in array {
        let key = getKey(&item);
        let index = *indices.entry(key.clone()).or_insert_with(|| {
            buckets.push((key, Vec::new()));
            buckets.len() - 1
        });
        buckets[index].1.push(item);
    }
    buckets
}

/// Interpolate raw values of a series with percent
///
/// @param data         data
/// @param precision    `Undefined` is 'auto'
/// @param sourceValue  start value. May be null/undefined when init.
/// @param targetValue  end value
/// @param percent      0~1 percentage; 0 uses start value while 1 uses end value
/// @return             interpolated values
///                     If `sourceValue` and `targetValue` are `number`, return `number`.
///                     If `sourceValue` and `targetValue` are `string`, return `string`.
///                     If `sourceValue` and `targetValue` are `(string | number)[]`, return `(string | number)[]`.
///                     Other cases do not supported.
/// @param ordinalDims see `getOrdinalDims`. (Upstream gets the data, which an animation should not keep alive.)
pub fn interpolateRawValues(
    ordinalDims: &[bool],
    precision: &Value,
    sourceValue: &Value,
    targetValue: &Value,
    percent: f64,
) -> Value {
    let isAutoPrecision = precision.is_nullish() || precision.is("auto");
    let interpolate = |source: &Value, target: f64| {
        let source = source.as_f64().filter(|source| !source.is_nan()).unwrap_or(0.0);
        let value = interpolateNumber(source, target, percent);
        let precision =
            if isAutoPrecision { getPrecision(source).max(getPrecision(target)) } else { precision.to_number() };
        round(value, precision)
    };

    match targetValue {
        Value::Num(target) => interpolate(sourceValue, *target).into(),
        Value::Str(_) => if percent < 1.0 { sourceValue } else { targetValue }.clone(),
        Value::Array(rightArr) => {
            let leftArr = sourceValue.as_array();
            let length = leftArr.map_or(0, <[Value]>::len).max(rightArr.len());
            let interpolated = (0..length).map(|i| {
                // Don't interpolate ordinal dims
                if ordinalDims.get(i) == Some(&true) {
                    // In init, there is no `sourceValue`, but should better not to get undefined result.
                    let from = leftArr.filter(|_| percent < 1.0).unwrap_or(rightArr);
                    return from.get(i).cloned().unwrap_or_default();
                }
                let source = leftArr.and_then(|leftArr| leftArr.get(i)).unwrap_or(jsvalue::undefined());
                interpolate(source, rightArr.get(i).map_or(f64::NAN, Value::to_number)).into()
            });
            interpolated.collect::<Vec<Value>>().into()
        }
        _ => targetValue.clone(),
    }
}

/// Which dimensions of the data are ordinal, for `interpolateRawValues`
pub fn getOrdinalDims(data: &SeriesData) -> Vec<bool> {
    (0..).map_while(|i| data.getDimensionInfo(i)).map(|info| info.type_ == Some(DimensionType::Ordinal)).collect()
}

pub fn initExtentForUnion() -> [f64; 2] {
    [f64::INFINITY, f64::NEG_INFINITY]
}

/// NOTICE:
///  - `extent` should be initialized as `initExtentForUnion()`.
pub fn unionExtentFromNumber(extent: &mut [f64; 2], val: f64) {
    unionExtentStartFromNumber(extent, val);
    unionExtentEndFromNumber(extent, val);
}

/// NOTICE:
///  - `extent` should be initialized as `initExtentForUnion()`.
pub fn unionExtentStartFromNumber(extent: &mut [f64; 2], val: f64) {
    if isValidNumberForExtent(val) && val < extent[0] {
        extent[0] = val;
    }
}

/// NOTICE:
///  - `extent` should be initialized as `initExtentForUnion()`.
pub fn unionExtentEndFromNumber(extent: &mut [f64; 2], val: f64) {
    if isValidNumberForExtent(val) && val > extent[1] {
        extent[1] = val;
    }
}

/// NOTICE:
///  - `extent` should be initialized as `initExtentForUnion()`.
pub fn unionExtentFromExtent(tarExtent: &mut [f64; 2], srcExtent: [f64; 2]) {
    // Accept both or neither.
    if isValidBoundsForExtent(srcExtent[0], srcExtent[1]) {
        tarExtent[0] = tarExtent[0].min(srcExtent[0]);
        tarExtent[1] = tarExtent[1].max(srcExtent[1]);
    }
}

/// PENDING: `Infinity` from user data is not necessarily meaningless, but visualizing it requires
/// special handling and it will not be supported until required. So we simply ignore it here.
pub fn isValidNumberForExtent(val: f64) -> bool {
    // Considered that number could be `NaN` and `Infinity` and should not write into the extent.
    // Note that `Infinity` is the initialized value from `initExtentForUnion` and may be inputted.
    val.is_finite()
}

pub fn isValidBoundsForExtent(start: f64, end: f64) -> bool {
    isValidNumberForExtent(start) && isValidNumberForExtent(end) && start <= end
}

/// `extent` should be initialized by `initExtentForUnion()`, and unioned by `unionExtent()`.
/// `extent` may contain `Infinity` / `NaN`, but assume no `null`/`undefined`.
pub fn extentHasValue(extent: [f64; 2]) -> bool {
    // Also considered extent may have `NaN` and `Infinity`.
    let span = extent[1] - extent[0];
    span.is_finite() && span >= 0.0
}

/// NOTE: considered items are null/undefined/NaN - do nothing for this case.
///
/// (`isValidBoundsForExtent` requires `start <= end` while the body requires `extent[0] > extent[1]`,
/// so the branch never fires; kept faithful to upstream.)
pub fn ensureExtentAscSimply(extent: &mut [f64; 2]) {
    if isValidBoundsForExtent(extent[0], extent[1]) && extent[0] > extent[1] {
        extent[0] = extent[1];
    }
}

/// - The earlier item takes precedence for duplicate items.
pub fn removeDuplicates<TItem, K: Eq + Hash>(arr: &mut Vec<TItem>, getKey: impl Fn(&TItem) -> K) {
    let mut dupMap = HashSet::new();
    arr.retain(|item| dupMap.insert(getKey(item)));
}

/// @return For `Element::incremental`. 0 means disable incremental. 1 is preserved for backward compatibility.
pub fn getIncrementalId(seriesModel: &SeriesModel, useIncremental: Option<bool>) -> u32 {
    if useIncremental.unwrap_or(true) {
        seriesModel.seriesIndex() as u32 + 2
    } else {
        0
    }
}

/// Whether the series is rendered in steps, or as one big path
pub fn preparePipelineContext(seriesModel: &SeriesModel, view: &View, pipeline: &Pipeline) -> PipelineContext {
    let dataLen = seriesModel.getData().count();
    PipelineContext {
        progressiveRender: pipeline.progressiveEnabled
            && view.hooks.hasIncrementalRender()
            && dataLen as f64 >= pipeline.threshold,
        large: seriesModel.get("large").truthy() && dataLen as f64 >= seriesModel.get("largeThreshold").to_number(),
        // TODO: modDataCount should not updated if `appendData`, otherwise cause whole repaint.
        // see `test/candlestick-large3.html`
        modDataCount: seriesModel.get("progressiveChunkMode").is("mod").then_some(dataLen),
    }
}

/// When some task "blocks" the upstream part of the pipeline, the upstream output (typically, a TypedArray
/// to carry layout points, e.g., `data.getLayout('points')`) range is from the start to the final end.
/// A downstream comsumer should either properly record cursors when reading from the upstream output,
/// or fail fast on that usage.
/// Otherwise, take the `data.getLayout('points')` as an example, repeatedly merging it with the existing
/// shape path can create a big path, which degrades performance but is hard to detect.
///
/// This method provides an assertion for that.
///
/// @param upstreamOutputRange `{start, end}`
pub fn validateUpstreamOutputRange(upstreamOutputRange: &Value, thisTaskPlannedRange: &TaskProgressParams) {
    debug_assert!(
        upstreamOutputRange.get("start").as_f64() == Some(thisTaskPlannedRange.start as f64)
            && upstreamOutputRange.get("end").as_f64() == Some(thisTaskPlannedRange.end as f64)
    );
}

pub fn createSimpleOverallStageHandler(
    seriesType: &'static str,
    overallReset: impl Fn(&Rc<GlobalModel>, &Api, &Value) + 'static,
) -> StageHandler {
    StageHandler::overall(overallReset).seriesType(seriesType)
}

// Ported from echarts/src/visual/visualSolution.ts — keep in sync with upstream

//! Visual solution, for consistent option specification.

use std::rc::Rc;

use jsvalue::{Object, Str, Value};

use super::helper::{getItemVisualFromData, setItemVisualFromData};
use super::VisualMapping::{isValidType, prepareVisualTypes, VisualMapping, VisualMappingOption};
use crate::core::StageHandlerProgressExecutor;
use crate::data::SeriesData;

/// The mappings of one state, `{[visualType]: VisualMapping}` with the hidden `__alphaForOpacity`
#[derive(Default, Clone)]
pub struct StateVisualMappings {
    /// visualType → mapping, in creation order
    pub mappings: Vec<(Str, Rc<VisualMapping>)>,
    /// upstream: `__alphaForOpacity`, on `__hidden` so that object iteration does not visit it.
    /// Prepared for some case that opacity is not supported, such as rendering using gradient color.
    pub alphaForOpacity: Option<Rc<VisualMapping>>,
}

impl StateVisualMappings {
    pub fn get(&self, visualType: &str) -> Option<&Rc<VisualMapping>> {
        self.mappings.iter().find(|(type_, _)| *type_ == visualType).map(|(_, mapping)| mapping)
    }

    /// The visual types ordered by `VisualMapping.prepareVisualTypes`
    pub fn preparedVisualTypes(&self) -> Vec<Str> {
        let mut visualTypes: Vec<Str> = self.mappings.iter().map(|(type_, _)| type_.clone()).collect();
        prepareVisualTypes(&mut visualTypes);
        visualTypes
    }
}

/// upstream: `VisualMappingCollection<VisualState>`, keyed by the state
#[derive(Default, Clone)]
pub struct VisualMappingCollection(pub Vec<(Str, StateVisualMappings)>);

impl VisualMappingCollection {
    pub fn get(&self, state: &str) -> Option<&StateVisualMappings> {
        self.0.iter().find(|(name, _)| *name == state).map(|(_, mappings)| mappings)
    }
}

pub fn createVisualMappings(
    option: &Value, stateList: &[&str], supplementVisualOption: impl Fn(&mut VisualMappingOption, &str),
) -> VisualMappingCollection {
    let mut visualMappings = VisualMappingCollection::default();

    for state in stateList {
        let mut mappings = StateVisualMappings::default();

        if let Some(stateOption) = option.get(state).as_object() {
            for (visualType, visualData) in stateOption.iter() {
                if !isValidType(visualType) {
                    continue;
                }
                let mut mappingOption = VisualMappingOption {
                    type_: visualType.clone(),
                    visual: visualData.clone(),
                    ..VisualMappingOption::default()
                };
                supplementVisualOption(&mut mappingOption, state);
                let alphaOption = VisualMappingOption { type_: "colorAlpha".into(), ..mappingOption.clone() };
                mappings.mappings.push((visualType.clone(), VisualMapping::new(mappingOption)));

                // Prepare a alpha for opacity, for some case that opacity
                // is not supported, such as rendering using gradient color.
                if *visualType == "opacity" {
                    mappings.alphaForOpacity = Some(VisualMapping::new(alphaOption));
                }
            }
        }

        visualMappings.0.push((Str::new(state), mappings));
    }

    visualMappings
}

fn hasKeys(obj: &Value) -> bool {
    obj.as_object().is_some_and(|obj| !obj.is_empty()) || obj.as_array().is_some_and(|list| !list.is_empty())
}

pub fn replaceVisualOption(thisOption: &mut Object, newOption: &Value, keys: &[&str]) {
    // Visual attributes merge is not supported, otherwise it
    // brings overcomplicated merge logic. See #2853. So if
    // newOption has anyone of these keys, all of these keys
    // will be reset. Otherwise, all keys remain.
    let has = keys.iter().any(|key| hasKeys(newOption.get(key)));
    if !has {
        return;
    }
    for key in keys {
        if hasKeys(newOption.get(key)) {
            thisOption.set(Str::new(key), newOption.get(key).clone());
        } else {
            thisOption.remove(key);
        }
    }
}

type VisualTypesMap = Vec<(Str, Vec<Str>)>;

fn prepareVisualTypesMap(stateList: &[&str], visualMappings: &VisualMappingCollection) -> VisualTypesMap {
    let prepare = |state: &&str| {
        let mappings = visualMappings.get(state);
        (Str::new(state), mappings.map(StateVisualMappings::preparedVisualTypes).unwrap_or_default())
    };
    stateList.iter().map(prepare).collect()
}

fn applyToItem(
    visualMappings: &VisualMappingCollection, visualTypesMap: &VisualTypesMap, data: &SeriesData, dataIndex: usize,
    valueOrIndex: &Value, getValueState: &dyn Fn(&Value) -> Str,
) {
    let rawDataItem = data.getRawDataItem(dataIndex);
    // Consider performance
    if rawDataItem.get("visualMap").as_bool() == Some(false) {
        return;
    }

    let valueState = getValueState(valueOrIndex);
    let Some(mappings) = visualMappings.get(&valueState) else { return };
    let Some((_, visualTypes)) = visualTypesMap.iter().find(|(state, _)| *state == valueState) else { return };

    let getVisual = |key: &str| getItemVisualFromData(data, dataIndex, key);
    let mut setVisual = |key: &str, value: Value| setItemVisualFromData(data, dataIndex, key, value);

    for type_ in visualTypes {
        if let Some(mapping) = mappings.get(type_) {
            mapping.applyVisual(valueOrIndex, &getVisual, &mut setVisual);
        }
    }
}

/// @param getValueState param: valueOrIndex, return: state.
/// @param dimension Concrete dimension, if used.
// ???! handle brush?
pub fn applyVisual(
    stateList: &[&str], visualMappings: &VisualMappingCollection, data: &SeriesData,
    getValueState: &dyn Fn(&Value) -> Str, dimension: Option<&str>,
) {
    let visualTypesMap = prepareVisualTypesMap(stateList, visualMappings);
    let dimIndex = dimension.map(|dimension| data.getDimensionIndex(dimension));
    let store = data.getStore();

    for dataIndex in 0..data.count() {
        let valueOrIndex = match dimIndex {
            Some(dimIndex) => dimIndex.map_or(Value::Undefined, |dim| store.getValue(dim, dataIndex)),
            None => (dataIndex as f64).into(),
        };
        applyToItem(visualMappings, &visualTypesMap, data, dataIndex, &valueOrIndex, getValueState);
    }
}

/// @param getValueState param: valueOrIndex, return: state.
/// @param dim dimension or dimension index.
pub fn incrementalApplyVisual(
    stateList: &[&str], visualMappings: VisualMappingCollection, getValueState: Rc<dyn Fn(&Value) -> Str>,
    dim: Option<usize>,
) -> StageHandlerProgressExecutor {
    let visualTypesMap = prepareVisualTypesMap(stateList, &visualMappings);
    StageHandlerProgressExecutor::progress(move |params, data| {
        let store = data.getStore();
        while let Some(dataIndex) = params.next() {
            let value = match dim {
                Some(dimIndex) => store.getValue(dimIndex, dataIndex),
                None => (dataIndex as f64).into(),
            };
            applyToItem(&visualMappings, &visualTypesMap, data, dataIndex, &value, &*getValueState);
        }
    })
}

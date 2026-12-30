// Ported from echarts/src/component/graphic/GraphicModel.ts — keep in sync with upstream
//!
//! The option of an element (`GraphicComponentElementOption`):
//!
//! - `type`: a shape, `group`, `image` or `text`; `id`, `name`, `$action`: `merge`, `replace` or `remove`
//! - `left`, `right`, `top`, `bottom` (like 12, '22%', 'center', default undefined): If left/right is set,
//!   shape.x/shape.cx/position will not be used. If top/bottom is set, shape.y/shape.cy/position will not be used. This
//!   mechanism is useful when you want to position a group/element against the right side or the center of this
//!   container. Note that width/height can only be pixel value, default 0. Is only used to specify container (group)
//!   size, if needed. And cannot be a percentage value (like '33%'). See the reason in the layout algorithm below.
//! - `bounding`: (enum: 'all' (default) | 'raw') Specify how to calculate boundingRect when locating, see
//!   `BoundingMode`.
//! - `info`: custom info of the user, which the handlers of events get
//! - `textContent`, `textConfig`, `clipPath`, `transition`, `enterFrom`, `leaveTo`, `keyframeAnimation`, …
//! - Properties which this component adds: `parentId`, `parentOption` (here the index of the parent in the list of all
//!   elements, because a value cannot refer to another one), `hv` (whether the element is located horizontally and
//!   vertically)

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{Object, Str, Value};

use crate::model::{ComponentHooks, ComponentModel, GlobalModel, LayoutMode};
use crate::util::layout::{getLayoutParams, mergeLayoutParam};
use crate::util::model::{convertOptionIdName, mappingToExists, MappingResultItem, MappingToExistsMode};

/// @param parentIds The ids of the elements as far as they are known. An ancestor comes first, except if only its child
///     exists already.
fn setKeyInfoToNewElOption(resultItem: &MappingResultItem<Value>, newElOption: &mut Object, parentIds: &[Value]) {
    let existElOption = &resultItem.existing;

    newElOption.set("id", resultItem.id.clone());
    if let (false, Some(existElOption)) = (newElOption.at("type").truthy(), existElOption) {
        newElOption.set("type", existElOption.get("type").clone());
    }

    if newElOption.at("parentId").is_nullish() {
        if let Some(newElParentOption) = newElOption.at("parentOption").as_f64() {
            newElOption.set("parentId", parentIds[newElParentOption as usize].clone());
        } else if let Some(existElOption) = existElOption {
            newElOption.set("parentId", existElOption.get("parentId").clone());
        }
    }

    // Clear
    newElOption.set("parentOption", Value::Null);
}

/// @return `true` or `undefined`
fn isSetLoc(obj: &Object, props: [&str; 2]) -> Value {
    let isSet = props.iter().any(|prop| !obj.at(prop).is_nullish() && !obj.at(prop).is("auto"));
    if isSet { true.into() } else { Value::Undefined }
}

/// @param existElOption upstream: `existList[index]`
/// @return See `ElOptionToUpdate::sharesStyle`
fn mergeNewElOptionToExist(existElOption: &mut Value, newElOption: &mut Object) -> bool {
    // Update existing options, for `getOption` feature.
    // (Upstream makes a flat copy, see `ElOptionToUpdate::sharesStyle`.)
    let newElOptCopy = newElOption.clone();

    let action = newElOption.at("$action").clone().or_falsy("merge");
    let sharesStyle = action.is("replace") || action.is("merge") && !existElOption.truthy();
    match action.as_str() {
        Some("merge") => {
            if let Some(existElOption) = existElOption.object_mut() {
                // (Upstream throws in development if the type changes: Please set $action: "replace" to change `type`)

                existElOption.merge(&newElOptCopy, true);
                // Rigid body, use ignoreSize.
                mergeLayoutParam(existElOption, &newElOptCopy, LayoutMode { ignoreSize: [true, true] });
                // Will be used in render. (upstream: `copyLayoutParams`)
                newElOption.extend(&getLayoutParams(&existElOption.clone().into()));

                // Copy transition info to new option so it can be used in the transition.
                // DO IT AFTER merge
                copyTransitionInfo(newElOption, existElOption, &ROOT_TRANSITION_PROPS_TO_COPY);
                for targetProp in ["shape", "style", "extra"] {
                    copyTransitionInfoOf(newElOption, existElOption, targetProp);
                }

                // Copy clipPath
                newElOption.set("clipPath", existElOption.at("clipPath").clone());
            } else {
                *existElOption = newElOptCopy.into();
            }
        }
        Some("replace") => *existElOption = newElOptCopy.into(),
        // null will be cleaned later.
        Some("remove") => *existElOption = Value::Null,
        _ => {}
    }
    sharesStyle
}

const TRANSITION_PROPS_TO_COPY: [&str; 3] = ["transition", "enterFrom", "leaveTo"];
const ROOT_TRANSITION_PROPS_TO_COPY: [&str; 6] =
    ["transition", "enterFrom", "leaveTo", "enterAnimation", "updateAnimation", "leaveAnimation"];

fn copyTransitionInfo(target: &mut Object, source: &Object, props: &[&'static str]) {
    for prop in props {
        if target.at(prop).is_nullish() && !source.at(prop).is_nullish() {
            target.set(*prop, source.at(prop).clone());
        }
    }
}

/// upstream: `copyTransitionInfo` with `targetProp`
fn copyTransitionInfoOf(target: &mut Object, source: &Object, targetProp: &'static str) {
    if !target.at(targetProp).truthy() && source.at(targetProp).truthy() {
        // TODO avoid creating this empty object when there is no transition configuration.
        target.set(targetProp, Object::new());
    }
    let target = target.get_mut(targetProp).and_then(Value::object_mut);
    if let (Some(target), Some(source)) = (target, source.at(targetProp).as_object()) {
        copyTransitionInfo(target, source, &TRANSITION_PROPS_TO_COPY);
    }
}

fn setLayoutInfoToExist(existItem: &mut Value, newElOption: &mut Object) {
    let Some(existItem) = existItem.object_mut() else { return };
    let hv: Vec<Value> = vec![
        // Rigid body, don't care about `width`.
        isSetLoc(newElOption, ["left", "right"]),
        // Rigid body, don't care about `height`.
        isSetLoc(newElOption, ["top", "bottom"]),
    ];
    existItem.set("hv", hv.clone());
    newElOption.set("hv", hv);
    // Give default group size. Otherwise layout error may occur.
    if existItem.at("type").is("group") {
        for size in ["width", "height"] {
            if existItem.at(size).is_nullish() {
                existItem.set(size, 0.0);
                newElOption.set(size, 0.0);
            }
        }
    }
}

#[derive(Default)]
struct GraphicModelInner {
    /// Save el options for the sake of the performance (only update modified graphics).
    /// The order is the same as those in option. (ancesters -> descendants)
    _elOptionsToUpdate: RefCell<Vec<ElOptionToUpdate>>,
}

pub struct ElOptionToUpdate {
    pub option: Object,
    /// Whether `getOption` shows what the view does with the style, like converting one in the format of ECharts 4.
    ///
    /// upstream: the option of a new element and its copy in the option of the component have the same object `style`.
    pub sharesStyle: bool,
}

pub struct GraphicComponentModel;

impl ComponentHooks for GraphicComponentModel {
    fn init(&self, this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
        this.preventAutoZ.set(true);
        this.superInit(ecModel);
    }

    fn mergeOption(&self, this: &Rc<ComponentModel>, option: &Value, ecModel: &Rc<GlobalModel>) {
        // Prevent default merge to elements
        let elements = this.option().get("elements").clone();
        this.updateOption(|thisOption| thisOption.set("elements", Value::Null));

        this.superMergeOption(option, ecModel);

        this.updateOption(|thisOption| thisOption.set("elements", elements));
    }

    fn optionUpdated(&self, this: &Rc<ComponentModel>, newOption: Option<&Value>, isInit: bool) {
        let thisElements = this.option().get("elements").clone();
        let newList = if isInit { thisElements.clone() } else { newOption.map_or(Value::Undefined, |o| o.get("elements").clone()) };
        let mut existList = if isInit { Vec::new() } else { thisElements.as_array().unwrap_or_default().to_vec() };

        let mut flattenedList = Vec::new();
        _flatten(&newList, &mut flattenedList, None);

        // The user can give an id, otherwise it is made below.
        let mut ids: Vec<Value> = flattenedList.iter().map(|option| option.get("id").clone()).collect();
        let existings = existList.iter().cloned().map(Some).collect();
        let mappingResult = mappingToExists(existings, flattenedList, MappingToExistsMode::NormalMerge);

        // Clear elOptionsToUpdate
        let mut elOptionsToUpdate = Vec::new();

        existList.resize(mappingResult.len(), Value::Undefined);
        for (resultItem, existElOption) in mappingResult.iter().zip(&mut existList) {
            let Some(newElOption) = resultItem.newOption.as_ref().and_then(Value::as_object) else { continue };
            let mut newElOption = newElOption.clone();
            let index = newElOption.remove(INDEX_IN_LIST).and_then(|index| index.as_f64());

            setKeyInfoToNewElOption(resultItem, &mut newElOption, &ids);
            if let Some(index) = index {
                ids[index as usize] = newElOption.at("id").clone();
            }

            let sharesStyle = mergeNewElOptionToExist(existElOption, &mut newElOption);

            setLayoutInfoToExist(existElOption, &mut newElOption);

            elOptionsToUpdate.push(ElOptionToUpdate { option: newElOption, sharesStyle });
        }

        this.inner::<GraphicModelInner>()._elOptionsToUpdate.replace(elOptionsToUpdate);

        // Clean
        existList.retain(|item| !item.is_nullish());
        for item in &mut existList {
            // $action should be volatile, otherwise option gotten from
            // `getOption` will contain unexpected $action.
            if let Some(item) = item.object_mut() {
                item.remove("$action");
            }
        }
        this.updateOption(|thisOption| thisOption.set("elements", existList));
    }
}

/// Where a new option is in the list of all of them, while they are mapped to the existing ones
const INDEX_IN_LIST: &str = "\0index";

/// Convert
/// ```js
/// [{
///  type: 'group',
///  id: 'xx',
///  children: [{type: 'circle'}, {type: 'polygon'}]
/// }]
/// ```
/// to
/// ```js
/// [
///  {type: 'group', id: 'xx'},
///  {type: 'circle', parentId: 'xx'},
///  {type: 'polygon', parentId: 'xx'}
/// ]
/// ```
fn _flatten(optionList: &Value, result: &mut Vec<Value>, parentOption: Option<usize>) {
    for option in optionList.as_array().unwrap_or_default() {
        let Some(mut option) = option.as_object().cloned() else { continue };

        if let Some(parentOption) = parentOption {
            option.set("parentOption", parentOption);
        }

        let index = result.len();
        option.set(INDEX_IN_LIST, index);
        // Deleting for JSON output, and for not affecting group creation.
        let children = option.remove("children");

        result.push(option.into());

        // here we don't judge if option.type is `group`
        // when new option doesn't provide `type`, it will cause that the children can't be updated.
        if let Some(children) = children {
            _flatten(&children, result, Some(index));
        }
    }
}

// FIXME
// Pass to view using payload? setOption has a payload?
pub fn useElOptionsToUpdate(this: &ComponentModel) -> Vec<ElOptionToUpdate> {
    // Clear to avoid render duplicately when zooming.
    this.inner::<GraphicModelInner>()._elOptionsToUpdate.take()
}

/// Puts the styles that the view has changed into the option, by the id of their elements. See `sharesStyle`.
pub fn setSharedStyles(this: &ComponentModel, mut styles: HashMap<Str, Value>) {
    if styles.is_empty() {
        return;
    }
    this.updateOption(|thisOption| {
        let elements = thisOption.get_mut("elements").and_then(Value::array_mut);
        for element in elements.into_iter().flatten().filter_map(Value::object_mut) {
            if let Some(style) = convertOptionIdName(element.at("id")).and_then(|id| styles.remove(&id)) {
                element.set("style", style);
            }
        }
    });
}

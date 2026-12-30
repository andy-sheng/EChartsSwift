// Ported from echarts/src/coord/calendar/CalendarModel.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{Object, Value};

use crate::model::{ComponentHooks, ComponentModel, GlobalModel, LayoutMode};
use crate::util::layout::{getLayoutParams, mergeLayoutParam, sizeCalculable};

pub struct CalendarModelHooks;

impl ComponentHooks for CalendarModelHooks {
    fn init(&self, this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
        let inputPositionParams = getLayoutParams(&this.option());

        this.superInit(ecModel);

        this.updateOption(|option| mergeAndNormalizeLayoutParams(option, &inputPositionParams));
    }

    fn mergeOption(&self, this: &Rc<ComponentModel>, option: &Value, ecModel: &Rc<GlobalModel>) {
        this.superMergeOption(option, ecModel);

        let option = option.as_object().cloned().unwrap_or_default();
        this.updateOption(|own| mergeAndNormalizeLayoutParams(own, &option));
    }
}

/// Has been normalized
///
/// upstream: `CalendarModel['getCellSize']`
pub fn getCellSize(this: &ComponentModel) -> [Value; 2] {
    let cellSize = this.getIgnoreParent("cellSize");
    [cellSize.at(0).clone(), cellSize.at(1).clone()]
}

fn mergeAndNormalizeLayoutParams(target: &mut Object, raw: &Object) {
    // Normalize cellSize
    let cellSize = target.at("cellSize");
    let mut cellSizeArr = match cellSize.as_array() {
        None => vec![cellSize.clone(), cellSize.clone()],
        Some(cellSize) => cellSize.to_vec(),
    };

    if cellSizeArr.len() == 1 {
        cellSizeArr.push(cellSizeArr[0].clone());
    }
    cellSizeArr.resize(cellSizeArr.len().max(2), Value::Undefined);

    let ignoreSize = [0, 1].map(|hvIdx| {
        // If user have set `width` or both `left` and `right`, cellSizeArr
        // will be automatically set to 'auto', otherwise the default
        // setting of cellSizeArr will make `width` setting not work.
        if sizeCalculable(raw, hvIdx) {
            cellSizeArr[hvIdx] = "auto".into();
        }
        !cellSizeArr[hvIdx].is_nullish() && !cellSizeArr[hvIdx].is("auto")
    });
    target.set("cellSize", cellSizeArr);

    mergeLayoutParam(target, raw, LayoutMode { ignoreSize });
}

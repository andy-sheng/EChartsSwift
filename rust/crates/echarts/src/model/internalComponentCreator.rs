// Ported from echarts/src/model/internalComponentCreator.ts — keep in sync with upstream

use std::cell::RefCell;

use jsvalue::Value;

use super::GlobalModel;

// PNEDING:
// (1) Only Internal usage at present, do not export to uses.
// (2) "Internal components" are generated internally during the `Global.ts#_mergeOption`.
//     It is added since echarts 3.
// (3) Why keep supporting "internal component" in global model rather than
//     make each type components manage their models themselves?
//     Because a potential feature that reproduces a chart from a different chart instance
//     might be useful in some BI analysis scenario, where the entire state needs to be
//     retrieved from the current chart instance. So we'd better manage all of the
//     state universally.
// (4) Internal component always merged in "replaceMerge" approach, that is, if the existing
//     internal components does not matched by a new option with the same id, it will be
//     removed.
// (5) In `InternalOptionCreator`, only the previous component models (dependencies) can be read.

type InternalOptionCreator = fn(&GlobalModel) -> Option<Vec<Value>>;

thread_local! {
    static internalOptionCreatorMap: RefCell<Vec<(&'static str, InternalOptionCreator)>> = const { RefCell::new(Vec::new()) };
}

pub fn registerInternalOptionCreator(mainType: &'static str, creator: InternalOptionCreator) {
    internalOptionCreatorMap.with(|map| map.borrow_mut().push((mainType, creator)));
}

pub fn concatInternalOptions(ecModel: &GlobalModel, mainType: &str, mut newCmptOptionList: Vec<Value>) -> Vec<Value> {
    let creator = internalOptionCreatorMap
        .with(|map| map.borrow().iter().find(|(type_, _)| *type_ == mainType).map(|(_, creator)| *creator));
    newCmptOptionList.extend(creator.and_then(|creator| creator(ecModel)).unwrap_or_default());
    newCmptOptionList
}

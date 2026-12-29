// Ported from echarts/src/extension.ts and the registration functions of core/echarts.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::{obj, parse, Object, Value};

use crate::core::*;
use crate::label::installLabelLayout::installLabelLayout;
use crate::loading::defaultLoading;
use crate::model::{registerClass, ComponentClass, ComponentHooks, GlobalModel, OptionPreprocessor};
use crate::preprocessor::backwardCompat::globalBackwardCompat;
use crate::processor::dataStack::dataStackStageHandler;
use crate::util::states::*;
use crate::visual::decal::decalVisualStageHandler;
use crate::visual::style::{dataColorPaletteTask, dataStyleTask, seriesStyleTask};
use crate::visual::symbol::{dataSymbolTask, seriesSymbolTask};

thread_local! {
    static optionPreprocessorFuncs: RefCell<Vec<OptionPreprocessor>> = const { RefCell::new(Vec::new()) };
    static extensions: RefCell<Vec<fn()>> = const { RefCell::new(Vec::new()) };
    static hasBuiltins: Cell<bool> = const { Cell::new(false) };
}

/// Register option preprocessor
pub fn registerPreprocessor(preprocessorFunc: impl Fn(&mut Object) + 'static) {
    registerPreprocessorWithIsNew(move |option, _isNew| preprocessorFunc(option));
}

/// Register option preprocessor that needs the second argument
pub fn registerPreprocessorWithIsNew(preprocessorFunc: impl Fn(&mut Object, bool) + 'static) {
    let func: OptionPreprocessor = Rc::new(move |option, isNew| {
        if let Some(option) = option.object_mut() {
            preprocessorFunc(option, isNew);
        }
    });
    optionPreprocessorFuncs.with_borrow_mut(|funcs| funcs.push(func));
}

pub fn getPreprocessors() -> Vec<OptionPreprocessor> {
    optionPreprocessorFuncs.with_borrow(Clone::clone)
}

/// Installs charts and components. What has been installed is not installed again. An extension calls it for others that
/// it needs.
///
/// upstream: `use`
pub fn install(ext: &[fn()]) {
    installBuiltins();
    for ext in ext {
        #[allow(unpredictable_function_pointer_comparisons)] // An extension that runs twice is a waste, not an error.
        let isNew = extensions.with_borrow_mut(|known| {
            let isNew = !known.contains(ext);
            if isNew {
                known.push(*ext);
            }
            isNew
        });
        if isNew {
            ext();
        }
    }
}

struct BaseSeries;

impl ComponentHooks for BaseSeries {}

/// What core/echarts.ts registers itself
pub(crate) fn installBuiltins() {
    if hasBuiltins.replace(true) {
        return;
    }

    // The base class. So there is always the main type `series`.
    registerClass(ComponentClass {
        type_: "series.__base__".into(),
        dependencies: &[],
        layoutMode: None,
        defaultOption: "{}",
        hooks: || Box::new(BaseSeries),
    });

    // Builtin global visual
    registerVisual(PRIORITY_VISUAL_GLOBAL, seriesStyleTask());
    registerVisual(PRIORITY_VISUAL_CHART_DATA_CUSTOM, dataStyleTask());
    registerVisual(PRIORITY_VISUAL_CHART_DATA_CUSTOM, dataColorPaletteTask());

    registerVisual(PRIORITY_VISUAL_GLOBAL, seriesSymbolTask());
    registerVisual(PRIORITY_VISUAL_CHART_DATA_CUSTOM, dataSymbolTask());

    registerVisual(PRIORITY_VISUAL_DECAL, decalVisualStageHandler());

    registerPreprocessor(|option| globalBackwardCompat(option, false));
    registerProcessor(PRIORITY_PROCESSOR_DATASTACK, dataStackStageHandler());

    // Import label layout by default (`export/core.ts`).
    installLabelLayout();

    // Default actions
    for action in [HIGHLIGHT_ACTION_TYPE, DOWNPLAY_ACTION_TYPE] {
        registerAction(ActionInfo::new(action, |_, _, _| None).update(action));
    }
    for action in [SELECT_ACTION_TYPE, UNSELECT_ACTION_TYPE, TOGGLE_SELECT_ACTION_TYPE] {
        registerAction(
            ActionInfo::new(action, |_, _, _| None)
                .event(SELECT_CHANGED_EVENT_TYPE)
                .update(action)
                // Backward compat but deprecated.
                .refineEvent(makeSelectChangedEvent, true),
        );
    }

    // Default loading effect
    registerLoading("default", defaultLoading);

    // Default theme, so that we can use `chart.setTheme('default')` to revert to
    // the default theme after changing to other themes.
    registerTheme("default", Object::new().into());
    registerTheme("dark", parse(include_str!("defaults/theme.dark.json")).expect("the file is JSON"));
}

fn makeSelectChangedEvent(_: &[Object], payload: &Value, ecModel: &Rc<GlobalModel>, _: &Api) -> Object {
    obj! {
        selected: getAllSelectedIndices(ecModel),
        isFromClick: payload.get("isFromClick").truthy(),
    }
}

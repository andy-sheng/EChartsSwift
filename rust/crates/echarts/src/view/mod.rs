// Ported from echarts/src/view/{Chart,Component}.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use jsvalue::{Str, Value};
use zrender::graphic::Group;
use zrender::El;

use crate::core::Api;
use crate::data::SeriesData;
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::util::graphic::traverseElements;
use crate::util::innerStore::Inner;
use crate::util::model::queryDataIndex;
use crate::util::states::{enterEmphasis, getHighlightDigit, isHighDownDispatcher, leaveEmphasis};

/// The methods of a chart or a component. The object that has them keeps the elements it reuses.
///
/// TODO: progressive rendering (`incrementalPrepareRender`, `incrementalRender`)
#[allow(unused_variables)]
pub trait ViewHooks {
    fn init(&self, this: &Rc<View>, ecModel: &Rc<GlobalModel>, api: &Api) {}

    fn render(&self, this: &Rc<View>, model: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value);

    /// Highlight series or specified data item.
    fn highlight(&self, this: &Rc<View>, seriesModel: &Rc<SeriesModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value) {
        this.superHighlight(seriesModel, payload);
    }

    /// Downplay series or specified data item.
    fn downplay(&self, this: &Rc<View>, seriesModel: &Rc<SeriesModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value) {
        this.superDownplay(seriesModel, payload);
    }

    /// `remove` only occurs when series is filtered out, typically by legend.
    /// And theirafter the view can only be rendered again via `render`.
    fn remove(&self, this: &Rc<View>, ecModel: &Rc<GlobalModel>, api: &Api) {
        this.group.removeAll();
    }

    /// Dispose self.
    fn dispose(&self, this: &Rc<View>, ecModel: &Rc<GlobalModel>, api: &Api) {}

    /// Update transform directly. `None` if the view does not have this method, else whether it needs an `update`.
    fn updateTransform(
        &self, this: &Rc<View>, model: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) -> Option<bool> {
        None
    }

    fn updateView(&self, this: &Rc<View>, model: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value) {
        if this.isChart {
            self.render(this, model, ecModel, api, payload);
        }
    }

    fn updateLayout(&self, this: &Rc<View>, model: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value) {}

    fn updateVisual(&self, this: &Rc<View>, model: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value) {
        if this.isChart {
            self.render(this, model, ecModel, api, payload);
        }
    }

    /// Update directly, without animation, on the roam action of the component or series itself.
    ///
    /// upstream: `ChartComponentRoamHostView['__updateOnOwnRoam']`, only on views that have it
    fn __updateOnOwnRoam(&self, this: &Rc<View>, payload: &Value, model: &Rc<ComponentModel>, api: &Api) {}

    /// Whether upstream's view has `incrementalPrepareRender` and `incrementalRender`, and this one does in `render` what
    /// they do if the series has `pipelineContext.progressiveRender`.
    fn hasIncrementalRender(&self) -> bool {
        false
    }

    /// The other methods that an action can call, see `ActionInfo::update`: `manuallyShowTip`, `updateAxisPointer`, …
    fn callMethod(
        &self, this: &Rc<View>, method: &str, model: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api,
        payload: &Value,
    ) {
    }

    /// The view contains the given point. `None` if the view does not have this method.
    fn containPoint(&self, this: &Rc<View>, point: [f64; 2], seriesModel: &Rc<SeriesModel>) -> Option<bool> {
        None
    }

    /// Pass only when return `true`.
    fn filterForExposedEvent(
        &self, this: &Rc<View>, eventType: &str, query: &Value, targetEl: Option<&El>, packedEvent: &Value,
    ) -> bool {
        true
    }

    /// Hook for toggle blur target series.
    /// Can be used in marker for blur or leave blur the markers
    fn toggleBlurSeries(&self, this: &Rc<View>, seriesModels: &[Rc<SeriesModel>], isBlur: bool, ecModel: &Rc<GlobalModel>) {}

    /// Find dispatchers for highlight/downplay by name.
    /// If this methods provided, hover link (within the same name) is enabled in component.
    /// That is, in component, a name can correspond to multiple dispatchers.
    /// Those dispatchers can have no common ancestor.
    /// The highlight/downplay state change will be applied on the
    /// dispatchers and their descendents.
    ///
    /// `None` if the view does not have this method.
    fn findHighDownDispatchers(&self, this: &Rc<View>, name: &str) -> Option<Vec<El>> {
        None
    }

    fn focusBlurEnabled(&self) -> bool {
        false
    }

    /// Ignore label line update in global stage. Will handle it in chart itself.
    /// Used in pie / funnel
    fn ignoreLabelLineUpdate(&self) -> bool {
        false
    }
}

/// The view of a component or of a series.
///
/// upstream: `ComponentView` and `ChartView`
pub struct View {
    pub hooks: Box<dyn ViewHooks>,
    /// upstream: `getUID('viewComponent')` or `getUID('viewChart')`
    pub uid: Str,
    pub isChart: bool,
    pub group: El,

    // ----------------------
    // Injectable properties
    // ----------------------
    pub __alive: Cell<bool>,
    pub __model: RefCell<Weak<ComponentModel>>,
    pub __id: RefCell<Str>,

    inner: Inner,
}

thread_local!(static NEXT_UID: Cell<u32> = const { Cell::new(0) });

impl View {
    pub fn new(hooks: Box<dyn ViewHooks>, isChart: bool) -> Rc<View> {
        let uid = NEXT_UID.replace(NEXT_UID.get() + 1);
        Rc::new(View {
            hooks,
            uid: format!("{}_{uid}", if isChart { "viewChart" } else { "viewComponent" }).into(),
            isChart,
            group: Group::new(),
            __alive: Cell::new(false),
            __model: RefCell::default(),
            __id: RefCell::default(),
            inner: Inner::default(),
        })
    }

    pub fn inner<T: Default + 'static>(&self) -> Rc<T> {
        self.inner.get()
    }

    pub fn model(&self) -> Option<Rc<ComponentModel>> {
        self.__model.borrow().upgrade()
    }

    pub fn superHighlight(&self, seriesModel: &SeriesModel, payload: &Value) {
        toggleHighlight(&seriesModel.getDataOf(payload.get("dataType").as_str()), payload, true);
    }

    pub fn superDownplay(&self, seriesModel: &SeriesModel, payload: &Value) {
        toggleHighlight(&seriesModel.getDataOf(payload.get("dataType").as_str()), payload, false);
    }

    /// Traverse the new rendered elements.
    pub fn eachRendered(&self, cb: &mut dyn FnMut(&El) -> bool) {
        if self.isChart {
            traverseElements(&self.group, cb);
        } else {
            self.group.traverse(cb);
        }
    }
}

/// Set state of single element
fn elSetState(el: &El, emphasis: bool, highlightDigit: Option<u32>) {
    if isHighDownDispatcher(el) {
        if emphasis {
            enterEmphasis(el, highlightDigit);
        } else {
            leaveEmphasis(el, highlightDigit);
        }
    }
}

fn toggleHighlight(data: &SeriesData, payload: &Value, emphasis: bool) {
    let dataIndex = queryDataIndex(data, payload);

    let highlightKey = payload.get("highlightKey");
    let highlightDigit =
        if highlightKey.is_nullish() { None } else { getHighlightDigit(&highlightKey.to_js_string()) };

    if ["dataIndexInside", "dataIndex", "name"].iter().any(|key| !payload.get(key).is_nullish()) {
        for el in dataIndex.into_iter().flatten().filter_map(|dataIdx| data.getItemGraphicEl(dataIdx)) {
            elSetState(&el, emphasis, highlightDigit);
        }
    } else {
        data.eachItemGraphicEl(|el, _| elSetState(el, emphasis, highlightDigit));
    }
}

// ------------------------------------------------------------------ The classes, by the type of the model

type ViewClass = fn() -> Box<dyn ViewHooks>;

thread_local! {
    static CHART_VIEWS: RefCell<HashMap<&'static str, ViewClass>> = RefCell::default();
    static COMPONENT_VIEWS: RefCell<HashMap<&'static str, ViewClass>> = RefCell::default();
}

/// `type_`: the sub type of the series, for example `bar`
pub fn registerChartView(type_: &'static str, class: ViewClass) {
    CHART_VIEWS.with_borrow_mut(|views| views.insert(type_, class));
}

/// `type_`: the main type of the component, for example `title`, or with its sub type, like `legend.plain`
pub fn registerComponentView(type_: &'static str, class: ViewClass) {
    COMPONENT_VIEWS.with_borrow_mut(|views| views.insert(type_, class));
}

/// The view for a model. `None` if there is no class for it.
pub fn createView(model: &ComponentModel) -> Option<Rc<View>> {
    if model.isSeries() {
        let class = CHART_VIEWS.with_borrow(|views| views.get(&*model.subType).copied())?;
        return Some(View::new(class(), true));
    }
    let class = COMPONENT_VIEWS.with_borrow(|views| {
        let withSubType = format!("{}.{}", model.mainType, model.subType);
        views.get(&*model.mainType).or_else(|| views.get(&*withSubType)).copied()
    })?;
    Some(View::new(class(), false))
}

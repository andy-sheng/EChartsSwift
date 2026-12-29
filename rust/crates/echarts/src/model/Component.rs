// Ported from echarts/src/model/Component.ts, util/component.ts and util/clazz.ts — keep in sync with upstream
//! All components are of one type. What a component overrides is in its `ComponentHooks`, what belongs to its class
//! (the static members in upstream) is in its `ComponentClass`.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Deref;
use std::rc::{Rc, Weak};

use jsvalue::{Object, Str, Value};
use zrender::El;

use super::mixin::{DataParamsOpt, PaletteScope};
use super::{GlobalModel, Model, PipelineContext, SeriesProps, SeriesState};
use crate::coord::CoordinateSystem;
use crate::core::Pipeline;
use crate::data::helper::sourceManager::SourceManager;
use crate::data::SeriesData;
use crate::util::innerStore::Inner;
use crate::util::layout::{getLayoutParams, mergeLayoutParam};
use crate::util::model::{preparePipelineContext, queryReferringComponents, QueryReferringOpt, Referring};
use crate::view::View;

/// upstream: `ComponentLayoutMode`, of the type `box`
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LayoutMode {
    /// horizontal, vertical
    pub ignoreSize: [bool; 2],
}

pub struct ComponentClass {
    /// Like `series.line`, `xAxis.category` or `title`
    pub type_: Str,
    pub dependencies: &'static [&'static str],
    /// Support merge layout params.
    /// Only support 'box' now (left/right/top/bottom/width/height).
    pub layoutMode: Option<LayoutMode>,
    /// JSON
    pub defaultOption: &'static str,
    pub hooks: fn() -> Box<dyn ComponentHooks>,
}

/// `(dataIndex, data, selectors)`
pub type BrushSelector = fn(usize, &SeriesData, &crate::component::brush::selector::BrushCommonSelectorsForSeries) -> bool;

/// See `ComponentHooks::getAxisTooltipData`
pub struct AxisTooltipData {
    pub dataIndices: Vec<usize>,
    pub nestestValue: Value,
}

/// The methods that components override. The default implementations are the ones of upstream's `ComponentModel`,
/// or those of `SeriesModel` if the component is a series.
#[allow(unused_variables)]
pub trait ComponentHooks {
    fn init(&self, this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
        this.superInit(ecModel);
    }

    fn mergeDefaultAndTheme(&self, this: &Rc<ComponentModel>, ecModel: &GlobalModel) {
        this.superMergeDefaultAndTheme(ecModel);
    }

    fn mergeOption(&self, this: &Rc<ComponentModel>, option: &Value, ecModel: &Rc<GlobalModel>) {
        this.superMergeOption(option, ecModel);
    }

    /// Called immediately after `init` or `mergeOption` of this instance called.
    fn optionUpdated(&self, this: &Rc<ComponentModel>, newCptOption: Option<&Value>, isInit: bool) {}

    fn getDefaultOption(&self, this: &ComponentModel) -> Value {
        inheritDefaultOption(this.class.defaultOption, None)
    }

    fn restoreData(&self, this: &Rc<ComponentModel>) {
        this.superRestoreData();
    }

    /// If developers don't configure zlevel. We will assign zlevel to series based on the key, if provided.
    /// For example, lines with trail effect is expected to be in an individual zlevel.
    ///
    /// See `GET_ZLEVEL_KEY_FOR_PROGRESSIVE` in upstream.
    fn getZLevelKey(&self, this: &ComponentModel) -> Str {
        "".into()
    }

    fn getDataParams(&self, this: &ComponentModel, dataIndex: usize, dataType: Option<&str>) -> Object {
        this.baseDataParams(dataIndex, dataType)
    }

    /// upstream: the parameter `el` of `getDataParams`, which only the custom series uses
    fn addDataParamsOfElement(&self, params: &mut Object, el: &El) {}

    /// Get raw value in option
    fn getRawValue(&self, this: &ComponentModel, dataIndex: usize, dataType: Option<&str>) -> Value {
        this.baseRawValue(dataIndex, dataType)
    }

    fn getFormattedLabel(&self, this: &ComponentModel, dataIndex: usize, status: &str, opt: DataParamsOpt) -> Value {
        this.baseFormattedLabel(dataIndex, status, opt)
    }

    // ------------------------------------------------------------------ Series

    /// The members of the prototype
    fn seriesProps(&self) -> SeriesProps {
        SeriesProps::default()
    }

    /// Init a data structure from data related option in series
    /// Must be overridden.
    fn getInitialData(&self, this: &Rc<ComponentModel>, ecModel: &GlobalModel) -> Option<Rc<SeriesData>> {
        None
    }

    /// Append data to list
    fn appendData(&self, this: &Rc<ComponentModel>, data: &Value) {
        this.superAppendData(data);
    }

    fn isAnimationEnabled(&self, this: &ComponentModel) -> bool {
        this.superIsAnimationEnabled()
    }

    /// Get progressive rendering count each step. 0 is `false` in upstream.
    fn getProgressive(&self, this: &ComponentModel) -> f64 {
        this.get("progressive").to_number()
    }

    /// Get progressive rendering count each step
    fn getProgressiveThreshold(&self, this: &ComponentModel) -> f64 {
        this.get("progressiveThreshold").to_number()
    }

    fn preventIncremental(&self, this: &ComponentModel) -> bool {
        false
    }

    fn __preparePipelineContext(&self, this: &ComponentModel, view: &View, pipeline: &Pipeline) -> PipelineContext {
        preparePipelineContext(this, view, pipeline)
    }

    /// The axis that the data of the series is distributed on. `whiskerBoxCommon.ts` overrides it.
    fn getBaseAxis(&self, this: &ComponentModel) -> Option<Rc<crate::coord::Axis>> {
        this.superGetBaseAxis()
    }

    /// If `true`, a default `startValue` (`0`) is used if not specified in ec option,
    /// and axis extent will union it.
    /// Otherwise, `startValue` will be included in the union of axis extent only if
    /// it is explicitly specified in ec option.
    fn __requireStartValue(&self, this: &ComponentModel, axis: &crate::coord::Axis) -> bool {
        false
    }

    /// The `coord/View` that this component or series roams itself, if it is such a roam host.
    ///
    /// upstream: `RoamHostComponentOrSeries['__ownRoamView']`, only on models that have it
    fn __ownRoamView(&self, this: &Rc<ComponentModel>) -> Option<Rc<crate::coord::View>> {
        None
    }

    /// The dimension that the data shadow of a slider data zoom shows, instead of the one of the other axis.
    ///
    /// upstream: `SeriesModel['getShadowDim']`, which only candlestick has
    fn getShadowDim(&self, this: &ComponentModel) -> Option<Str> {
        None
    }

    /// Whether an item is in an area of the brush component. `None` if the brush does not support the series.
    ///
    /// upstream: `SeriesModel['brushSelector']`
    fn brushSelector(&self) -> Option<BrushSelector> {
        None
    }

    /// Get position for marker
    fn getMarkerPosition(
        &self,
        this: &ComponentModel,
        value: &[Value],
        dims: Option<[&str; 2]>,
        startingAtTick: bool,
    ) -> Option<[f64; 2]> {
        None
    }

    /// Default tooltip formatter
    ///
    /// @param dataIndex
    /// @param multipleSeries
    /// @param dataType
    fn formatTooltip(
        &self,
        this: &Rc<ComponentModel>,
        dataIndex: usize,
        multipleSeries: bool,
        dataType: Option<&str>,
    ) -> super::mixin::TooltipFormatResult {
        use crate::component::tooltip::{defaultSeriesFormatTooltip, TooltipMarkupFragment};
        super::mixin::TooltipFormatResult::Fragment(TooltipMarkupFragment::Section(defaultSeriesFormatTooltip(
            this,
            dataIndex,
            multipleSeries,
        )))
    }

    /// The data items that the tooltip of an axis shows. `None` if the series does not have this method.
    ///
    /// upstream: `SeriesModel['getAxisTooltipData']`, which only themeRiver has
    fn getAxisTooltipData(
        &self, this: &ComponentModel, dim: &[Str], value: f64, baseAxis: &crate::coord::Axis,
    ) -> Option<AxisTooltipData> {
        None
    }

    /// Where the tooltip of a data item is shown. `None` if the series does not have this method.
    ///
    /// upstream: `SeriesModel['getTooltipPosition']`, which only some series have (map, radar, …)
    fn getTooltipPosition(&self, this: &ComponentModel, dataIndex: usize) -> Option<Vec<f64>> {
        None
    }

    /// Sets the decals of the items itself. False if the series does not have this method.
    ///
    /// upstream: `SeriesModel['enableAriaDecal']`, which `visual/aria.ts` calls
    fn enableAriaDecal(&self, this: &Rc<ComponentModel>) -> bool {
        false
    }

    /// Get legend icon symbol according to each series type
    fn getLegendIcon(&self, this: &ComponentModel, opt: &crate::component::legend::LegendIconParams) -> Option<zrender::El> {
        None
    }
}

pub struct ComponentModel {
    pub model: Model,

    pub class: Rc<ComponentClass>,
    pub hooks: Box<dyn ComponentHooks>,

    pub id: Str,

    /// Because simplified concept is probably better, series.name (or component.name)
    /// has been having too many responsibilities:
    /// (1) Generating id (which requires name in option should not be modified).
    /// (2) As an index to mapping series when merging option or calling API (a name
    /// can refer to more than one component, which is convenient is some cases).
    /// (3) Display.
    pub(super) name: RefCell<Str>,

    pub mainType: Str,

    /// It is empty if there is none.
    pub subType: Str,

    pub componentIndex: usize,

    pub uid: Str,

    // Determine the layout box based on that coordinate system, if specified.
    // Will be injected.
    // @see injectCoordinateSystem
    pub boxCoordinateSystem: RefCell<Option<Rc<dyn CoordinateSystem>>>,

    /// Prevent from auto set z, zlevel, z2 by the framework.
    pub preventAutoZ: Cell<bool>,

    // Injectable properties:
    pub __viewId: RefCell<Str>,
    pub __requireNewView: Cell<bool>,

    /// What `makeInner` stores in upstream
    inner: Inner,
    pub(super) palette: PaletteScope,
    pub(crate) sourceManager: OnceCell<Rc<SourceManager>>,

    pub series: SeriesState,
}

impl Deref for ComponentModel {
    type Target = Model;
    fn deref(&self) -> &Model {
        &self.model
    }
}

/// See `ComponentModel::newWithoutClass`
struct ComponentWithoutClass;

impl ComponentHooks for ComponentWithoutClass {}

thread_local! {
    static base: Cell<u32> = const { Cell::new(0) };
}

fn getUID(type_: &str) -> Str {
    let id = base.with(|id| id.replace(id.get() + 1));
    format!("{type_}_{id}").into()
}

pub(super) struct KeyInfo {
    pub name: Str,
    pub id: Str,
    pub mainType: Str,
    pub subType: Str,
}

impl ComponentModel {
    pub(super) fn new(
        class: Rc<ComponentClass>,
        option: Value,
        ecModel: &GlobalModel,
        ecModelRef: Weak<GlobalModel>,
        componentIndex: usize,
        keyInfo: KeyInfo,
    ) -> Rc<ComponentModel> {
        let model = Model::new(option, Some(ecModel.model.clone()), ecModelRef);
        ComponentModel::fromModel(class, model, componentIndex, keyInfo, getUID("ec_cpt_model"))
    }

    fn fromModel(
        class: Rc<ComponentClass>, model: Model, componentIndex: usize, keyInfo: KeyInfo, uid: Str,
    ) -> Rc<ComponentModel> {
        Rc::new(ComponentModel {
            model,
            hooks: (class.hooks)(),
            class,
            id: keyInfo.id,
            name: RefCell::new(keyInfo.name),
            mainType: keyInfo.mainType,
            subType: keyInfo.subType,
            componentIndex,
            uid,
            boxCoordinateSystem: RefCell::default(),
            preventAutoZ: Cell::new(false),
            __viewId: RefCell::default(),
            __requireNewView: Cell::new(false),
            inner: Inner::default(),
            palette: PaletteScope::default(),
            sourceManager: OnceCell::new(),
            series: SeriesState::default(),
        })
    }

    /// The model of an axis that belongs to another component (`owner`) and is not a component of the option itself,
    /// like that of an indicator of a radar. It has no parent.
    ///
    /// upstream: `new Model(option, null, ecModel)`, which then gets `mainType`, `componentIndex` and `uid`
    pub fn newWithoutClass(
        mainType: &'static str, uidType: &str, option: Value, owner: &ComponentModel,
    ) -> Rc<ComponentModel> {
        let class = ComponentClass {
            type_: mainType.into(),
            dependencies: &[],
            layoutMode: None,
            defaultOption: "{}",
            hooks: || Box::new(ComponentWithoutClass),
        };
        let model = Model::new(option, None, Rc::downgrade(&owner.ecModel()));
        let keyInfo =
            KeyInfo { name: Str::default(), id: Str::default(), mainType: mainType.into(), subType: Str::default() };
        ComponentModel::fromModel(Rc::new(class), model, owner.componentIndex, keyInfo, getUID(uidType))
    }

    /// A model that is not in the global model, with a component as its parent. It has the class of that component, and
    /// `init` is not called.
    ///
    /// upstream: `new MarkPointModel(option, masterMarkerModel, ecModel)`, which then gets `mainType`, `seriesIndex`
    /// (here `componentIndex`) and `name`
    pub fn newWithParent(
        class: Rc<ComponentClass>, option: Value, parentModel: &ComponentModel, componentIndex: usize, name: Str,
    ) -> Rc<ComponentModel> {
        let model = Model::child(option, parentModel);
        let keyInfo = KeyInfo {
            name,
            id: Str::default(),
            mainType: parentModel.mainType.clone(),
            subType: parentModel.subType.clone(),
        };
        ComponentModel::fromModel(class, model, componentIndex, keyInfo, getUID("ec_cpt_model"))
    }

    pub fn type_(&self) -> &Str {
        &self.class.type_
    }

    pub fn name(&self) -> Str {
        self.name.borrow().clone()
    }

    pub fn isSeries(&self) -> bool {
        self.mainType == "series"
    }

    /// upstream: `makeInner()(model)`. The object of the type `T` that belongs to this component.
    pub fn inner<T: Default + 'static>(&self) -> Rc<T> {
        self.inner.get()
    }

    /// The global model. A component does not live longer than it (a caller that holds a component has its chart).
    pub fn ecModel(&self) -> Rc<GlobalModel> {
        self.model.ecModel().expect("the chart exists")
    }

    // ------------------------------------------------------------------ What calls the hooks

    pub fn init(self: &Rc<Self>, ecModel: &Rc<GlobalModel>) {
        self.hooks.init(self, ecModel);
    }

    pub fn mergeOption(self: &Rc<Self>, option: &Value, ecModel: &Rc<GlobalModel>) {
        self.hooks.mergeOption(self, option, ecModel);
    }

    pub fn optionUpdated(self: &Rc<Self>, newCptOption: Option<&Value>, isInit: bool) {
        self.hooks.optionUpdated(self, newCptOption, isInit);
    }

    pub fn restoreData(self: &Rc<Self>) {
        self.hooks.restoreData(self);
    }

    pub fn getDataParams(&self, dataIndex: usize, dataType: Option<&str>) -> Object {
        self.hooks.getDataParams(self, dataIndex, dataType)
    }

    pub fn getFormattedLabel(&self, dataIndex: usize, status: &str, opt: DataParamsOpt) -> Value {
        self.hooks.getFormattedLabel(self, dataIndex, status, opt)
    }

    pub fn formatTooltip(
        self: &Rc<Self>,
        dataIndex: usize,
        multipleSeries: bool,
        dataType: Option<&str>,
    ) -> super::mixin::TooltipFormatResult {
        self.hooks.formatTooltip(self, dataIndex, multipleSeries, dataType)
    }

    pub fn getAxisTooltipData(&self, dim: &[Str], value: f64, baseAxis: &crate::coord::Axis) -> Option<AxisTooltipData> {
        self.hooks.getAxisTooltipData(self, dim, value, baseAxis)
    }

    pub fn getTooltipPosition(&self, dataIndex: usize) -> Option<Vec<f64>> {
        self.hooks.getTooltipPosition(self, dataIndex)
    }

    pub fn isAnimationEnabled(&self) -> bool {
        self.hooks.isAnimationEnabled(self)
    }

    // ------------------------------------------------------------------ What the hooks can call: `super`

    pub fn superInit(self: &Rc<Self>, ecModel: &Rc<GlobalModel>) {
        if self.isSeries() {
            self.seriesInit(ecModel);
        } else {
            self.hooks.mergeDefaultAndTheme(self, ecModel);
        }
    }

    pub fn superMergeDefaultAndTheme(self: &Rc<Self>, ecModel: &GlobalModel) {
        if self.isSeries() {
            self.seriesMergeDefaultAndTheme(ecModel);
        } else {
            self.baseMergeDefaultAndTheme(ecModel.getTheme().get([&*self.mainType]), |_| {});
        }
    }

    pub(crate) fn baseMergeDefaultAndTheme(&self, theme: Value, beforeLayout: impl FnOnce(&mut Object)) {
        let layoutMode = self.class.layoutMode;
        let inputPositionParams = getLayoutParams(&self.option());

        let option = self.option().clone().merge(&theme, false).merge(&self.hooks.getDefaultOption(self), false);
        self.setOption(option);
        self.updateOption(|option| {
            beforeLayout(option);
            if let Some(layoutMode) = layoutMode {
                mergeLayoutParam(option, &inputPositionParams, layoutMode);
            }
        });
    }

    pub fn superMergeOption(self: &Rc<Self>, option: &Value, ecModel: &Rc<GlobalModel>) {
        if self.isSeries() {
            self.seriesMergeOption(option, ecModel);
        } else {
            self.baseMergeOption(option);
        }
    }

    pub(super) fn baseMergeOption(&self, option: &Value) {
        self.model.mergeOption(option);
        if let (Some(layoutMode), Some(newOption)) = (self.class.layoutMode, option.as_object()) {
            self.updateOption(|own| mergeLayoutParam(own, newOption, layoutMode));
        }
    }

    pub fn superRestoreData(self: &Rc<Self>) {
        if self.isSeries() {
            self.seriesRestoreData();
        }
    }

    pub fn superIsAnimationEnabled(&self) -> bool {
        if self.isSeries() { self.seriesIsAnimationEnabled() } else { self.model.isAnimationEnabled() }
    }

    /// Notice: always force to input param `useDefault` in case that forget to consider it.
    /// The same behavior as `modelUtil.parseFinder`.
    ///
    /// `opt.useDefault`: In many cases like series refer axis and axis refer grid,
    ///        If axis index / axis id not specified, use the first target as default.
    ///        In other cases like dataZoom refer axis, if not specified, measn no refer.
    pub fn getReferringComponents(&self, mainType: &str, opt: QueryReferringOpt) -> Referring {
        let index = self.getIgnoreParent([&*format!("{mainType}Index")]);
        let id = self.getIgnoreParent([&*format!("{mainType}Id")]);
        queryReferringComponents(&self.ecModel(), mainType, index, id, Value::Undefined, opt)
    }

    /// Consider itself having box layout configs.
    /// For backward compatibility, by default do not `ignoreParent`.
    pub fn getBoxLayoutParams(&self) -> Object {
        crate::util::layout::getBoxLayoutParams(self, false)
    }

    pub fn setZLevel(&self, zlevel: f64) {
        self.updateOption(|option| option.set("zlevel", zlevel));
    }
}

// ------------------------------------------------------------------ util/clazz.ts

type SubTypeDefaulter = fn(&Value) -> &'static str;

#[derive(Default)]
struct Storage {
    /// In the order of the registration: main type, and its classes with their subtypes
    classes: Vec<(Str, Vec<(Str, Rc<ComponentClass>)>)>,
    subTypeDefaulters: HashMap<&'static str, SubTypeDefaulter>,
}

thread_local! {
    static storage: RefCell<Storage> = RefCell::default();
}

pub fn parseClassType(componentType: &str) -> (&str, &str) {
    componentType.split_once('.').unwrap_or((componentType, ""))
}

pub fn registerClass(class: ComponentClass) {
    let (main, sub) = parseClassType(&class.type_);
    let (main, sub) = (Str::new(main), Str::new(sub));
    let class = Rc::new(class);
    storage.with(|all| {
        let classes = &mut all.borrow_mut().classes;
        let index = classes.iter().position(|(name, _)| *name == main).unwrap_or_else(|| {
            classes.push((main, Vec::new()));
            classes.len() - 1
        });
        let subTypes = &mut classes[index].1;
        match subTypes.iter_mut().find(|(name, _)| *name == sub) {
            Some((_, known)) => *known = class,
            None => subTypes.push((sub, class)),
        }
    });
}

fn withClasses<R>(mainType: &str, f: impl FnOnce(&[(Str, Rc<ComponentClass>)]) -> R) -> R {
    storage.with(|all| {
        let all = all.borrow();
        f(all.classes.iter().find(|(main, _)| **main == *mainType).map_or(&[], |(_, classes)| classes))
    })
}

pub fn getClass(mainType: &str, subType: &str) -> Option<Rc<ComponentClass>> {
    withClasses(mainType, |classes| {
        // (If the main type has no sub types, the sub type is ignored.)
        let find = |(sub, _): &&(Str, _)| sub.is_empty() || **sub == *subType;
        classes.iter().find(find).map(|(_, class)| class.clone())
    })
}

pub fn hasClass(componentType: &str) -> bool {
    // Just consider componentType.main.
    withClasses(parseClassType(componentType).0, |classes| !classes.is_empty())
}

/// @return Like ['aa', 'bb'], but can not be ['aa.xx']
pub fn getAllClassMainTypes() -> Vec<Str> {
    storage.with(|all| all.borrow().classes.iter().map(|(main, _)| main.clone()).collect())
}

// ------------------------------------------------------------------ util/component.ts

pub fn registerSubTypeDefaulter(componentType: &'static str, defaulter: SubTypeDefaulter) {
    storage.with(|all| all.borrow_mut().subTypeDefaulters.insert(componentType, defaulter));
}

pub fn determineSubType(mainType: &str, option: &Value) -> Str {
    if let Some(type_) = option.get("type").as_str().filter(|type_| !type_.is_empty()) {
        return Str::new(type_);
    }
    let defaulter = storage.with(|all| all.borrow().subTypeDefaulters.get(mainType).copied());
    defaulter.map(|defaulter| defaulter(option).into()).unwrap_or_default()
}

fn getDependencies(componentType: &str) -> Vec<&'static str> {
    // Ensure main type.
    let mut deps: Vec<&str> = withClasses(componentType, |classes| {
        classes.iter().flat_map(|(_, class)| class.dependencies).map(|type_| parseClassType(type_).0).collect()
    });
    // Hack dataset for convenience.
    if componentType != "dataset" && deps.iter().position(|dep| *dep == "dataset").is_none_or(|index| index == 0) {
        deps.insert(0, "dataset");
    }
    deps
}

/// Topological travel on Activity Network (Activity On Vertices).
/// Dependencies is defined in Model.prototype.dependencies, like ['xAxis', 'yAxis'].
/// If 'xAxis' or 'yAxis' is absent in componentTypeList, just ignore it in topology.
///
/// @param targetNameList Target Component type list.
/// @param callback Params: componentType
pub fn topologicalTravel(targetNameList: &[Str], mut callback: impl FnMut(&Str)) {
    #[derive(Default)]
    struct DepGraphItem {
        successor: Vec<usize>,
        entryCount: usize,
    }

    // By which we can build dependency graph.
    let fullNameList = getAllClassMainTypes();
    let mut graph: Vec<DepGraphItem> = fullNameList.iter().map(|_| DepGraphItem::default()).collect();
    let mut noEntryList = Vec::new();
    for (i, name) in fullNameList.iter().enumerate() {
        let deps = getDependencies(name);
        let availableDeps: Vec<usize> =
            deps.iter().filter_map(|dep| fullNameList.iter().position(|name| *name == *dep)).collect();
        graph[i].entryCount = availableDeps.len();
        if availableDeps.is_empty() {
            noEntryList.push(i);
        }
        for dependent in availableDeps {
            graph[dependent].successor.push(i);
        }
    }

    let mut targetNameSet: HashSet<Str> = targetNameList.iter().cloned().collect();
    while let Some(current) = noEntryList.pop() {
        let isInTargetNameSet = targetNameSet.remove(&fullNameList[current]);
        if isInTargetNameSet {
            callback(&fullNameList[current]);
        }
        for succ in std::mem::take(&mut graph[current].successor) {
            // Consider this case: legend depends on series, and we call
            // chart.setOption({series: [...]}), where only series is in option.
            // If we do not have 'removeEdgeAndAdd', legendModel.mergeOption will
            // not be called, but only sereis.mergeOption is called. Thus legend
            // have no chance to update its local record about series (like which
            // name of series is available in legend).
            if isInTargetNameSet {
                targetNameSet.insert(fullNameList[succ].clone());
            }
            graph[succ].entryCount -= 1;
            if graph[succ].entryCount == 0 {
                noEntryList.push(succ);
            }
        }
    }
    debug_assert!(targetNameSet.is_empty(), "Circular dependency may exists: {targetNameSet:?}");
}

/// @param superOption, subOption JSON
pub fn inheritDefaultOption(superOption: &str, subOption: Option<&str>) -> Value {
    // See also `model/Component.ts#getDefaultOption`
    let parse = |text| jsvalue::parse(text).expect("the default option is valid");
    match subOption {
        Some(subOption) => parse(superOption).merge(&parse(subOption), true),
        None => parse(superOption),
    }
}

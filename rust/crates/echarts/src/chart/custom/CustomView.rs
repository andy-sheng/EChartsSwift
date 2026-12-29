// Ported from echarts/src/chart/custom/CustomView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::BoundingRect;
use zrender::graphic::{CompoundPath, Group, ZRImage, ZRText};
use zrender::El;

use super::custom_series::{customInnerStore, NON_STYLE_VISUAL_PROPS, STYLE_VISUAL_TYPE};
use super::customSeriesRegister::getCustomSeries;
use crate::animation::customGraphicKeyframeAnimation::{applyKeyframeAnimation, stopPreviousKeyframeAnimationAndRestore};
use crate::animation::customGraphicTransition::{applyLeaveTransition, applyUpdateTransition, ApplyUpdateTransitionOpt};
use crate::chart::helper::createClipPathFromCoordSys::createClipPath;
use crate::chart::helper::labelHelper::getDefaultLabel;
use crate::coord::calendar::prepareCustom::calendarPrepareCustom;
use crate::coord::cartesian::prepareCustom::cartesianPrepareCustom;
use crate::coord::geo::prepareCustom::geoPrepareCustom;
use crate::coord::matrix::prepareCustom::matrixPrepareCustom;
use crate::coord::polar::prepareCustom::polarPrepareCustom;
use crate::coord::single::prepareCustom::singlePrepareCustom;
use crate::coord::{downcast, CoordinateSystem};
use crate::core::{Api, TaskProgressParams};
use crate::data::{DataDiffMode, DataDiffer, DiffOp, SeriesData};
use crate::label::labelStyle::{createTextConfig, createTextStyle, getFont, TextCommonParams};
use crate::layout::barGrid::{computeBarLayoutForCustomSeries, BarGridLayoutOption};
use crate::model::mixin::DataParamsOpt;
use crate::model::{ComponentModel, GlobalModel, Model, SeriesModel};
use crate::util::decal::createOrUpdatePatternFromDecal;
use crate::util::graphic::{
    getShapeClass, makePath, setIncrementalAndHoverLayer, traverseRenderedElements, GraphicLayout,
};
use crate::util::model::getIncrementalId;
use crate::util::states::{setDefaultStateProxy, toggleHoverEmphasis};
use crate::util::styleCompat::{convertFromEC4CompatibleStyle, convertToEC4StyleForCustomSerise, isEC4CompatibleStyle};
use crate::util::types::{getECElement, DimensionLoose};
use crate::view::{View, ViewHooks};
use crate::visual::tokens;

const EMPHASIS: &str = "emphasis";
const NORMAL: &str = "normal";
const BLUR: &str = "blur";
const SELECT: &str = "select";
/// `STATES` without `NORMAL`
const OTHER_STATES: [&str; 3] = [EMPHASIS, BLUR, SELECT];
const DEFAULT_TRANSITION: [&str; 2] = ["x", "y"];
// Use prefix to avoid index to be the same as el.name,
// which will cause weird update animation.
const GROUP_DIFF_PREFIX: &str = "e\0\0";

/// `null`, or `textConfig` and the option of the text in one state
#[derive(Default)]
struct TxInfo {
    cfg: Value,
    conOpt: Value,
}

#[derive(Default)]
struct AttachedTxInfo {
    isLegacy: bool,
    normal: TxInfo,
    emphasis: TxInfo,
    // (`blur` and `select` are never filled in upstream.)
}

impl AttachedTxInfo {
    fn cfg(&self, state: &str) -> &Value {
        if state == EMPHASIS { &self.emphasis.cfg } else { &Value::Null }
    }
    fn conOpt(&self, state: &str) -> &Value {
        if state == EMPHASIS { &self.emphasis.conOpt } else { &Value::Null }
    }
}

/// To reduce total package size of each coordinate systems, the modules `prepareCustom`
/// of each coordinate systems are not required by each coordinate systems directly, but
/// required by the module `custom`.
///
/// @return `coordSys: {...}` and `api: {
///         coord: function (data, clamp) {}, // return point in global.
///         size: function (dataSize, dataItem) {} // return size of each axis in coordSys.
///     }`
fn prepareCustoms(coordSys: &Rc<dyn CoordinateSystem>) -> Option<(Object, Object)> {
    // `coordSys.prepareCustoms` is used for external coord sys like bmap.
    if let Some(prepared) = coordSys.clone().prepareCustoms() {
        return Some(prepared);
    }
    // (Upstream throws if the coordinate system does not support custom series.)
    match coordSys.type_() {
        "cartesian2d" => downcast(coordSys.clone()).map(cartesianPrepareCustom),
        "geo" => downcast(coordSys.clone()).map(geoPrepareCustom),
        "single" => downcast(coordSys.clone()).map(singlePrepareCustom),
        "polar" => downcast(coordSys.clone()).map(polarPrepareCustom),
        "calendar" => downcast(coordSys.clone()).map(calendarPrepareCustom),
        "matrix" => downcast(coordSys.clone()).map(matrixPrepareCustom),
        _ => None,
    }
}

fn copyElement(sourceEl: &El, targetEl: &El) {
    targetEl.tfMut().copyTransform(&sourceEl.tf());
    if !targetEl.isGroup() && !sourceEl.isGroup() {
        targetEl.setStyle(&sourceEl.style());
        targetEl.z.set(sourceEl.z.get());
        targetEl.z2.set(sourceEl.z2.get());
        targetEl.zlevel.set(sourceEl.zlevel.get());
        targetEl.invisible.set(sourceEl.invisible.get());
        targetEl.ignore.set(sourceEl.ignore.get());

        if targetEl.asPath().is_some() && sourceEl.asPath().is_some() {
            // (Not the parts of a compound path. In upstream they replace the new ones, even if those have other types, and
            // there is no morphing between two compound paths, because they have the same parts.)
            targetEl.setShape(&sourceEl.shapeObject());
        }
    }
}

#[derive(Default)]
pub struct CustomChartView {
    _data: RefCell<Option<Rc<SeriesData>>>,
    _progressiveEls: RefCell<Option<Vec<El>>>,
}

impl ViewHooks for CustomChartView {
    fn render(
        &self, this: &Rc<View>, customSeries: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) {
        // Clear previously rendered progressive elements.
        self._progressiveEls.replace(None);

        let oldData = self._data.borrow().clone();
        let data = customSeries.getData();
        let group = &this.group;
        let renderItem = makeRenderItem(customSeries, &data, ecModel, api);

        if oldData.is_none() {
            // Previous render is incremental render or first render.
            // Needs remove the incremental rendered elements.
            group.removeAll();
        }

        let context = RenderContext::new(Some(api), customSeries);
        let oldElOf = |oldIdx: usize| oldData.as_ref().and_then(|oldData| oldData.getItemGraphicEl(oldIdx));
        for op in data.diff(oldData.as_deref()).execute() {
            match op {
                DiffOp::Add(newIdx) => {
                    createOrUpdateItem(&context, None, newIdx, &renderItem(newIdx, payload), group, &data);
                }
                DiffOp::Remove(oldIdx) => {
                    if let Some(el) = oldElOf(oldIdx) {
                        applyLeaveTransition(&el, None, customSeries, None);
                    }
                }
                DiffOp::Update(newIdx, oldIdx) => {
                    let oldEl = oldElOf(oldIdx);
                    createOrUpdateItem(&context, oldEl, newIdx, &renderItem(newIdx, payload), group, &data);
                }
                _ => {}
            }
        }

        // Do clipping
        let clipPath = if customSeries.getIgnoreParent("clip").truthy() {
            createClipPath(customSeries.coordinateSystem().as_ref(), false, customSeries, None, None)
        } else {
            None
        };
        match clipPath {
            Some(clipPath) => group.setClipPath(&clipPath),
            None => group.removeClipPath(),
        }

        self._data.replace(Some(data));
    }

    fn hasIncrementalRender(&self) -> bool {
        true
    }

    fn incrementalPrepareRender(&self, this: &Rc<View>, _: &Rc<SeriesModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value) {
        this.group.removeAll();
        self._data.replace(None);
    }

    fn incrementalRender(
        &self, params: &TaskProgressParams, this: &Rc<View>, customSeries: &Rc<SeriesModel>, ecModel: &Rc<GlobalModel>,
        api: &Api, payload: &Value,
    ) {
        let data = customSeries.getData();
        let renderItem = makeRenderItem(customSeries, &data, ecModel, api);
        let context = RenderContext::new(None, customSeries);
        let mut progressiveEls = Vec::new();

        for idx in params.start..params.end {
            let el = createOrUpdateItem(&context, None, idx, &renderItem(idx, payload), &this.group, &data);
            if let Some(el) = el {
                el.traverse(&mut |el| {
                    if !el.isGroup() {
                        setIncrementalAndHoverLayer(el, getIncrementalId(customSeries, None));
                    }
                    false
                });
                progressiveEls.push(el);
            }
        }

        self._progressiveEls.replace(Some(progressiveEls));
    }

    fn eachRendered(&self, this: &View, cb: &mut dyn FnMut(&El) -> bool) {
        traverseRenderedElements(&self._progressiveEls, &this.group, cb);
    }

    fn filterForExposedEvent(
        &self, this: &Rc<View>, _: &str, query: &Value, targetEl: Option<&El>, _: &Value,
    ) -> bool {
        let elementName = query.get("element");
        let isNamed = |el: &El| elementName.as_str() == Some(&**el.name.borrow());
        let Some(targetEl) = targetEl.filter(|_| !elementName.is_nullish()) else { return elementName.is_nullish() };
        if isNamed(targetEl) {
            return true;
        }

        // Enable to give a name on a group made by `renderItem`, and listen
        // events that are triggered by its descendents.
        let parentOf = |el: &El| el.hostTarget().or_else(|| el.parent()).filter(|parent| !parent.is(&this.group));
        let mut targetEl = parentOf(targetEl);
        while let Some(el) = targetEl {
            if isNamed(&el) {
                return true;
            }
            targetEl = parentOf(&el);
        }

        false
    }
}

/// @return `None` if there is no such graphic type. Upstream throws.
fn createEl(elOption: &Object) -> Option<El> {
    let graphicType = elOption.at("type");
    let store;
    let el;

    // Those graphic elements are not shapes. They should not be
    // overwritten by users, so do them first.
    match graphicType.as_str().unwrap_or_default() {
        "path" => {
            let shape = elOption.at("shape");
            // Using pathRect brings convenience to users sacle svg path.
            let number = |key: &str| shape.get(key).clone().or_falsy(0.0).to_number();
            let pathRect = (!shape.get("width").is_nullish() && !shape.get("height").is_nullish()).then(|| BoundingRect {
                x: number("x"),
                y: number("y"),
                width: number("width"),
                height: number("height"),
            });
            let pathData = getPathData(shape);
            // Path is also used for icon, so layout 'center' by default.
            let layout = shape.get("layout");
            let isCover = layout.truthy() && !layout.is("center");
            let layout = if isCover { GraphicLayout::Cover } else { GraphicLayout::Center };
            el = makePath(pathData.as_str().unwrap_or_default(), pathRect.as_ref(), layout);
            store = customInnerStore(&el);
            store.customPathData.replace(pathData.clone());
        }
        "image" => {
            el = ZRImage::new(Object::new());
            store = customInnerStore(&el);
            store.customImagePath.replace(elOption.at("style").get("image").clone());
        }
        "text" => {
            el = ZRText::new(Object::new());
            store = customInnerStore(&el);
        }
        "group" => {
            el = Group::new();
            store = customInnerStore(&el);
        }
        "compoundPath" => {
            // (Upstream throws without `shape.paths`.)
            let paths = elOption.at("shape").get("paths").as_array()?.iter().map(|path| {
                let type_ = path.get("type").as_str()?;
                if type_ == "path" {
                    let pathData = path.get("shape").get("pathData").as_str().unwrap_or_default();
                    return Some(makePath(pathData, None, GraphicLayout::default()));
                }
                Some(getShapeClass(type_)?())
            });
            el = CompoundPath::new(paths.collect::<Option<Vec<El>>>()?);
            store = customInnerStore(&el);
        }
        graphicType => {
            el = getShapeClass(graphicType)?();
            store = customInnerStore(&el);
        }
    }

    store.customGraphicType.replace(graphicType.clone());
    let name = elOption.at("name");
    if !name.is_nullish() {
        el.name.replace(Str::new(&name.to_js_string()));
    }

    // Compat ec4: the default z2 lift is 1. If changing the number,
    // some cases probably be broken: hierarchy layout along z, like circle packing,
    // where emphasis only intending to modify color/border rather than lift z2.
    let ecEl = getECElement(&el);
    ecEl.z2EmphasisLift.set(Some(1.0));
    ecEl.z2SelectLift.set(Some(1.0));

    Some(el)
}

/// What the functions below need in one round of rendering
struct RenderContext<'a> {
    /// None while the rendering is progressive
    api: Option<&'a Api>,
    seriesModel: &'a Rc<SeriesModel>,
    currentZ: f64,
    currentZLevel: f64,
}

impl<'a> RenderContext<'a> {
    fn new(api: Option<&'a Api>, seriesModel: &'a Rc<SeriesModel>) -> RenderContext<'a> {
        RenderContext {
            api,
            seriesModel,
            currentZ: seriesModel.getIgnoreParent("z").or(0.0).to_number(),
            currentZLevel: seriesModel.getIgnoreParent("zlevel").or(0.0).to_number(),
        }
    }
}

/// ----------------------------------------------------------
/// [STRATEGY_MERGE] Merge properties or erase all properties:
///
/// Based on the fact that the existing zr element probably is reused, we now consider whether
/// merge or erase all properties to the existing elements.
/// That is, if a certain props is not specified in the latest return of `renderItem`:
/// + "Merge" means that do not modify the value on the existing element.
/// + "Erase all" means that use a default value to the existing element.
///
/// "Merge" might bring some unexpected state retaining for users and "erase all" seems to be
/// more safe. "erase all" forces users to specify all of the props each time, which is recommended
/// in most cases.
/// But "erase all" theoretically disables the chance of performance optimization (e.g., just
/// generete shape and style at the first time rather than always do that).
/// So we still use "merge" rather than "erase all". If users need "erase all", they can
/// simply always set all of the props each time.
/// Some "object-like" config like `textConfig`, `textContent`, `style` which are not needed for
/// every element, so we replace them only when users specify them. And that is a total replace.
///
/// TODO: There is no hint of 'isFirst' to users. So the performance enhancement cannot be
/// performed yet. Consider the case:
/// (1) setOption to "mergeChildren" with a smaller children count
/// (2) Use dataZoom to make an item disappear.
/// (3) User dataZoom to make the item display again. At that time, renderItem need to return the
/// full option rather than partial option to recreate the element.
///
/// ----------------------------------------------
/// [STRATEGY_NULL] `hasOwnProperty` or `== null`:
///
/// Ditinguishing "own property" probably bring little trouble to user when make el options.
/// So we  trade a {xx: null} or {xx: undefined} as "not specified" if possible rather than
/// "set them to null/undefined". In most cases, props can not be cleared. Some typicall
/// clearable props like `style`/`textConfig`/`textContent` we enable `false` to means
/// "clear". In some other special cases that the prop is able to set as null/undefined,
/// but not suitable to use `false`, `hasOwnProperty` is checked.
///
/// ---------------------------------------------
/// [STRATEGY_TRANSITION] The rule of transition:
/// + For props on the root level of a element:
///      If there is no `transition` specified, tansform props will be transitioned by default,
///      which is the same as the previous setting in echarts4 and suitable for the scenario
///      of dataZoom change.
///      If `transition` specified, only the specified props will be transitioned.
/// + For props in `shape` and `style`:
///      Only props specified in `transition` will be transitioned.
/// + Break:
///      Since ec5, do not make transition to shape by default, because it might result in
///      performance issue (especially `points` of polygon) and do not necessary in most cases.
///
/// @param api `None` if there is no decal.
fn updateElNormal(
    api: Option<&Api>, el: &El, dataIndex: usize, elOption: &Object, txCfgOpt: &Value, seriesModel: &Rc<SeriesModel>,
    isInit: bool,
) {
    // Stop and restore before update any other attributes.
    stopPreviousKeyframeAnimationAndRestore(el);

    if let Some(txCfgOpt) = txCfgOpt.as_object() {
        // PENDING: whether use user object directly rather than clone?
        // TODO:5.0 textConfig transition animation?
        el.setTextConfig(txCfgOpt);
    }

    // (Upstream changes the object of the user.)
    let mut elOption = elOption.clone();
    // Default transition ['x', 'y']
    if elOption.at("transition").is_nullish() {
        elOption.set("transition", DEFAULT_TRANSITION.map(Value::from).to_vec());
    }

    // Do some normalization on style.
    if let Some(styleOpt) = elOption.get_mut("style").and_then(Value::object_mut) {
        if &*el.type_ == "text" {
            // Compatible with ec4: if `textFill` or `textStroke` exists use them.
            for (key, ofEC4) in [("fill", "textFill"), ("stroke", "textStroke")] {
                if let Some(value) = styleOpt.get(ofEC4).cloned() {
                    styleOpt.set(key, value);
                }
            }
        }

        let decalObj = if el.asPath().is_some() { styleOpt.at("decal").clone() } else { Value::Null };
        if let Some(api) = api.filter(|_| decalObj.truthy()) {
            let decalPattern = createOrUpdatePatternFromDecal(&decalObj, api);
            if decalPattern.truthy() {
                styleOpt.set("decal", decalPattern);
            }
        }
    }

    let opts = ApplyUpdateTransitionOpt { dataIndex: Some(dataIndex), isInit, clearStyle: true };
    applyUpdateTransition(el, &elOption, seriesModel, opts);

    applyKeyframeAnimation(el, elOption.at("keyframeAnimation"), seriesModel);
}

fn updateElOnState(state: &str, el: &El, styleOpt: &Value, txCfgOpt: &Value) {
    // PENDING:5.0 support customize scale change and transition animation?

    if !el.isGroup() {
        // By default support auto lift color when hover whether `emphasis` specified.
        el.ensureState(state, |stateObj| {
            // If `elOption.styleEmphasis` or `elOption.emphasis.style` is `false`,
            // remove hover style.
            // style is needed to enable default emphasis.
            stateObj.set("style", styleOpt.clone().or_falsy(Value::Null));
            // If `elOption.textConfig` or `elOption.emphasis.textConfig` is null/undefined, it does not
            // make sense. So for simplicity, we do not ditinguish `hasOwnProperty` and null/undefined.
            if txCfgOpt.truthy() {
                stateObj.set("textConfig", txCfgOpt.clone());
            }
        });

        setDefaultStateProxy(el);
    }
}

fn updateZ(context: &RenderContext, el: &El, elOption: &Object) {
    // Group not support textContent and not support z yet.
    if el.isGroup() {
        return;
    }

    // Always erase.
    el.z.set(context.currentZ);
    el.zlevel.set(context.currentZLevel);
    // z2 must not be null/undefined, otherwise sort error may occur.
    let optZ2 = elOption.at("z2");
    if !optZ2.is_nullish() {
        el.z2.set(optZ2.clone().or_falsy(0.0).to_number());
    }

    for state in OTHER_STATES {
        let optZ2 = elOption.at(state).get("z2");
        if !optZ2.is_nullish() {
            // Do not `ensureState` until required.
            el.ensureState(state, |stateObj| stateObj.set("z2", optZ2.clone().or_falsy(0.0)));
        }
    }
}

/// The variables of `makeRenderItem`, which the functions of `api` share
struct RenderItemScope {
    customSeries: Rc<SeriesModel>,
    data: Rc<SeriesData>,
    ecModel: Rc<GlobalModel>,

    // If someday intending to refactor them to a class, should consider do not
    // break change: currently these attribute member are encapsulated in a closure
    // so that do not need to force user to call these method with a scope.

    // Do not support call `api` asynchronously without dataIndexInside input.
    currDataIndexInside: Cell<usize>,
    currItemModel: RefCell<Option<Model>>,
}

impl RenderItemScope {
    fn getItemModel(&self, dataIndexInside: usize) -> Model {
        if dataIndexInside != self.currDataIndexInside.get() {
            return self.data.getItemModel(dataIndexInside);
        }
        self.currItemModel.borrow_mut().get_or_insert_with(|| self.data.getItemModel(dataIndexInside)).clone()
    }

    /// upstream: `getItemStyleModel` and `getLabelModel`
    fn getSubModel(&self, dataIndexInside: usize, state: &str, name: &str) -> Model {
        let model: Model = if self.data.hasItemOption.get() {
            self.getItemModel(dataIndexInside)
        } else {
            (**self.customSeries).clone()
        };
        if state == NORMAL { model.getModel(name) } else { model.getModel([state, name]) }
    }

    /// The argument `dataIndexInside` of a function. By default `currDataIndexInside`.
    fn indexOf(&self, args: &[Value], index: usize) -> usize {
        let index = args.get(index).filter(|index| !index.is_nullish());
        index.map_or(self.currDataIndexInside.get(), |index| index.to_number() as usize)
    }

    /// @param dim by default 0.
    /// @param dataIndexInside by default `currDataIndexInside`.
    fn value(&self, args: &[Value]) -> Value {
        let dataIndexInside = self.indexOf(args, 1);
        match self.data.getDimensionIndex(dimOf(args)) {
            Some(dimIndex) => self.data.getStore().getValue(dimIndex, dataIndexInside),
            None => f64::NAN.into(),
        }
    }

    /// @param dim by default 0.
    /// @param dataIndexInside by default `currDataIndexInside`.
    fn ordinalRawValue(&self, args: &[Value]) -> Value {
        let dataIndexInside = self.indexOf(args, 1);
        let dim = dimOf(args);
        let data = &self.data;
        let Some(dimInfo) = data.getDimensionInfo(dim.clone()) else {
            return data.getDimensionIndex(dim).map(|dimIndex| data.getStore().getValue(dimIndex, dataIndexInside)).into();
        };
        let val = data.getStore().getValue(dimInfo.storeDimIndex, dataIndexInside);
        match &dimInfo.ordinalMeta {
            // (`categories[NaN]` is undefined.)
            Some(ordinalMeta) => match val.as_f64() {
                Some(val) if val >= 0.0 => ordinalMeta.categories.borrow().get(val as usize).cloned().unwrap_or_default(),
                _ => Value::Undefined,
            },
            None => val,
        }
    }

    /// @deprecated The original intention of `api.style` is enable to set itemStyle
    /// like other series. But it is not necessary and not easy to give a strict definition
    /// of what it returns. And since echarts5 it needs to be make compat work. So
    /// deprecates it since echarts5.
    ///
    /// By default, `visual` is applied to style (to support visualMap).
    /// `visual.color` is applied at `fill`. If user want apply visual.color on `stroke`,
    /// it can be implemented as:
    /// `api.style({stroke: api.visual('color'), fill: null})`;
    ///
    /// [Compat]: since ec5, RectText has been separated from its hosts el.
    /// so `api.style()` will only return the style from `itemStyle` but not handle `label`
    /// any more. But `series.label` config is never published in doc.
    /// We still compat it in `api.style()`. But not encourage to use it and will still not
    /// to pulish it to doc.
    ///
    /// @param dataIndexInside by default `currDataIndexInside`.
    fn style(&self, args: &[Value]) -> Value {
        let userProps = args.first().and_then(Value::as_object);
        let dataIndexInside = self.indexOf(args, 1);

        let style = self.data.getItemVisual(dataIndexInside, "style");
        let visualColor = style.get("fill");
        let opacity = style.get("opacity");

        let mut itemStyle = self.getSubModel(dataIndexInside, NORMAL, "itemStyle").getItemStyle(&[], None);
        if !visualColor.is_nullish() {
            itemStyle.set("fill", visualColor.clone());
        }
        if !opacity.is_nullish() {
            itemStyle.set("opacity", opacity.clone());
        }

        let inheritColor =
            if visualColor.as_str().is_some() { visualColor.clone() } else { tokens::color::neutral99.into() };
        let opt = TextCommonParams { inheritColor, ..Default::default() };
        let labelModel = self.getSubModel(dataIndexInside, NORMAL, "label");
        // Now that the feature of "auto adjust text fill/stroke" has been migrated to zrender
        // since ec5, we should set `isAttached` as `false` here and make compat in
        // `convertToEC4StyleForCustomSerise`.
        let mut textStyle = createTextStyle(&labelModel, None, &opt, false, true);
        textStyle.set("text", self.getLabelText(&labelModel, dataIndexInside, &[NORMAL]));
        let textConfig = createTextConfig(&labelModel, &opt, false);

        finishStyle(itemStyle, userProps, &textStyle, &textConfig)
    }

    /// @deprecated The reason see `api.style()`
    ///
    /// @param dataIndexInside by default `currDataIndexInside`.
    fn styleEmphasis(&self, args: &[Value]) -> Value {
        let userProps = args.first().and_then(Value::as_object);
        let dataIndexInside = self.indexOf(args, 1);

        let itemStyle = self.getSubModel(dataIndexInside, EMPHASIS, "itemStyle").getItemStyle(&[], None);
        let labelModel = self.getSubModel(dataIndexInside, EMPHASIS, "label");
        let opt = TextCommonParams::default();
        let mut textStyle = createTextStyle(&labelModel, None, &opt, true, true);
        textStyle.set("text", self.getLabelText(&labelModel, dataIndexInside, &[EMPHASIS, NORMAL]));
        let textConfig = createTextConfig(&labelModel, &opt, true);

        finishStyle(itemStyle, userProps, &textStyle, &textConfig)
    }

    /// The label that has been formatted for the first of the states that has one, or the default one
    fn getLabelText(&self, labelModel: &Model, dataIndexInside: usize, states: &[&str]) -> Value {
        if !labelModel.getShallow("show").truthy() {
            return Value::Null;
        }
        let formatted = |state: &&str| {
            let label = self.customSeries.getFormattedLabel(dataIndexInside, state, DataParamsOpt::default());
            (!label.is_nullish()).then_some(label)
        };
        states.iter().find_map(formatted).unwrap_or_else(|| getDefaultLabel(&self.data, dataIndexInside))
    }

    /// @param dataIndexInside by default `currDataIndexInside`.
    fn visual(&self, args: &[Value]) -> Value {
        let visualType = args.first().and_then(Value::as_str).unwrap_or_default();
        let dataIndexInside = self.indexOf(args, 1);

        if let Some((_, styleProp)) = STYLE_VISUAL_TYPE.iter().find(|(name, _)| *name == visualType) {
            let style = self.data.getItemVisual(dataIndexInside, "style");
            return if style.truthy() { style.get(styleProp).clone() } else { Value::Null };
        }
        // Only support these visuals. Other visual might be inner tricky
        // for performance (like `style`), do not expose to users.
        if NON_STYLE_VISUAL_PROPS.contains(&visualType) {
            return self.data.getItemVisual(dataIndexInside, visualType);
        }
        Value::Undefined
    }

    /// @return If not support, return undefined.
    fn barLayout(&self, args: &[Value]) -> Value {
        let coordSys = self.customSeries.coordinateSystem().filter(|coordSys| coordSys.type_() == "cartesian2d");
        let Some(baseAxis) = coordSys.and_then(|coordSys| coordSys.getBaseAxis()) else { return Value::Undefined };
        let options = args.first().cloned().unwrap_or_default();
        let layouts = computeBarLayoutForCustomSeries(BarGridLayoutOption { axis: &baseAxis, options: &options });
        let toValue = |layouts: Vec<_>| {
            layouts
                .iter()
                .map(|item: &crate::layout::barGrid::BarGridLayoutResultItem| {
                    obj! {
                        bandWidth: item.bandWidth,
                        offset: item.offset,
                        offsetCenter: item.offsetCenter(),
                        width: item.width,
                    }
                    .into()
                })
                .collect::<Vec<Value>>()
        };
        layouts.map(toValue).into()
    }

    fn currentSeriesIndices(&self) -> Value {
        self.ecModel.getCurrentSeriesIndices().into_iter().map(Value::from).collect::<Vec<_>>().into()
    }

    /// @return font string
    fn font(&self, args: &[Value]) -> Value {
        let opt = args.first().and_then(Value::as_object).cloned().unwrap_or_default();
        getFont(&opt, Some(&self.ecModel)).into()
    }
}

/// The argument `dim`, by default 0.
fn dimOf(args: &[Value]) -> DimensionLoose {
    match args.first().filter(|dim| dim.truthy()) {
        Some(dim) => dim.into(),
        None => 0.into(),
    }
}

/// The end of `style` and `styleEmphasis`
fn finishStyle(mut itemStyle: Object, userProps: Option<&Object>, textStyle: &Object, textConfig: &Object) -> Value {
    // upstream: `preFetchFromExtra`
    // A trick to retrieve those props firstly, which are used to
    // apply auto inside fill/stroke in `convertToEC4StyleForCustomSerise`.
    // (It's not reasonable but only for a degree of compat)
    for key in ["textFill", "textPosition"] {
        if let Some(value) = userProps.map(|extra| extra.at(key)).filter(|value| value.truthy()) {
            itemStyle.set(key, value.clone());
        }
    }
    let mut itemStyle = convertToEC4StyleForCustomSerise(itemStyle, textStyle, textConfig);

    // upstream: `applyUserPropsAfter`
    if let Some(userProps) = userProps {
        itemStyle.extend(userProps);
    }
    itemStyle.set("legacy", true);

    itemStyle.into()
}

/// @return A function that calls `renderItem` of the option for an item
fn makeRenderItem(
    customSeries: &Rc<SeriesModel>, data: &Rc<SeriesData>, ecModel: &Rc<GlobalModel>, api: &Api,
) -> impl Fn(usize, &Value) -> Value {
    let mut renderItem = customSeries.get("renderItem");
    if let Some(name) = renderItem.as_str() {
        // Find renderItem in registered custom series
        // (Upstream warns if there is none.)
        renderItem = getCustomSeries(name).unwrap_or_default();
    }
    let coordSys = customSeries.coordinateSystem();
    let prepareResult = coordSys.as_ref().and_then(prepareCustoms);
    let (coordSysInfo, coordSysApi) = prepareResult.unzip();

    let scope = Rc::new(RenderItemScope {
        customSeries: customSeries.clone(),
        data: data.clone(),
        ecModel: ecModel.clone(),
        currDataIndexInside: Cell::new(0),
        currItemModel: RefCell::default(),
    });

    let method = |call: fn(&RenderItemScope, &[Value]) -> Value| {
        let scope = scope.clone();
        Value::func(move |args| call(&scope, args))
    };
    let ofApi = |call: fn(&Api) -> Value| {
        let api = api.clone();
        Value::func(move |_| call(&api))
    };
    let mut userAPI = obj! {
        getWidth: ofApi(|api| api.getWidth().into()),
        getHeight: ofApi(|api| api.getHeight().into()),
        // The value is a native `ZRender`.
        getZr: ofApi(|api| Value::Native(api.getZr())),
        getDevicePixelRatio: ofApi(|api| api.getDevicePixelRatio().into()),
        value: method(RenderItemScope::value),
        style: method(RenderItemScope::style),
        ordinalRawValue: method(RenderItemScope::ordinalRawValue),
        styleEmphasis: method(RenderItemScope::styleEmphasis),
        visual: method(RenderItemScope::visual),
        barLayout: method(RenderItemScope::barLayout),
        currentSeriesIndices: method(|scope, _| scope.currentSeriesIndices()),
        font: method(RenderItemScope::font),
    };
    userAPI.defaults(&coordSysApi.unwrap_or_default());
    let userAPI = Value::from(userAPI);

    let userParams = obj! {
        // The life cycle of context: current round of rendering.
        // The global life cycle is probably not necessary, because
        // user can store global status by themselves.
        // (It is a native `RefCell<Object>`, because the objects of `jsvalue` are not shared.)
        context: Value::Native(Rc::<RefCell<Object>>::default()),
        seriesId: customSeries.id.clone(),
        seriesName: customSeries.name(),
        seriesIndex: customSeries.seriesIndex(),
        coordSys: coordSysInfo,
        dataInsideLength: data.count(),
        encode: wrapEncodeDef(data),
        itemPayload: customSeries.get("itemPayload").or_falsy(Object::new()),
    };

    move |dataIndexInside, payload| {
        scope.currDataIndexInside.set(dataIndexInside);
        scope.currItemModel.take();

        let Some(renderItem) = renderItem.as_func() else { return Value::Undefined };
        let mut params = obj! {
            dataIndexInside: dataIndexInside,
            dataIndex: scope.data.getRawIndex(dataIndexInside),
            // Can be used for optimization when zoom or roam.
            actionType: if payload.truthy() { payload.get("type").clone() } else { Value::Null },
        };
        params.defaults(&userParams);
        (renderItem.0)(&[params.into(), userAPI.clone()])
    }
}

/// @return The indices of the dimensions of each `coordDim`
fn wrapEncodeDef(data: &SeriesData) -> Object {
    let mut encodeDef = Object::new();
    for dimName in data.dimensions.iter() {
        let Some(dimInfo) = data.getDimensionInfo(dimName) else { continue };
        if !dimInfo.isExtraCoord {
            let coordDim = dimInfo.coordDim.clone().unwrap_or_default();
            if !encodeDef.contains_key(&coordDim) {
                encodeDef.set(coordDim.clone(), Vec::<Value>::new());
            }
            let Some(dataDims) = encodeDef.get_mut(&coordDim).and_then(Value::array_mut) else { continue };
            if dataDims.len() <= dimInfo.coordDimIndex {
                dataDims.resize(dimInfo.coordDimIndex + 1, Value::Undefined);
            }
            dataDims[dimInfo.coordDimIndex] = data.getDimensionIndex(dimName).into();
        }
    }
    encodeDef
}

fn createOrUpdateItem(
    context: &RenderContext, existsEl: Option<El>, dataIndex: usize, elOption: &Value, group: &El, data: &Rc<SeriesData>,
) -> Option<El> {
    // [Rule]
    // If `renderItem` returns `null`/`undefined`/`false`, remove the previous el if existing.
    //     (It seems that violate the "merge" principle, but most of users probably intuitively
    //     regard "return;" as "show nothing element whatever", so make a exception to meet the
    //     most cases.)
    // The rule or "merge" see [STRATEGY_MERGE].

    // If `elOption` is `null`/`undefined`/`false` (when `renderItem` returns nothing).
    let Some(elOption) = elOption.as_object() else {
        if let Some(existsEl) = existsEl {
            group.remove(&existsEl);
        }
        return None;
    };
    let el = doCreateOrUpdateEl(context, existsEl, dataIndex, elOption, group);
    if let Some(el) = &el {
        data.setItemGraphicEl(dataIndex, Some(el));

        toggleHoverEmphasis(
            el,
            elOption.at("focus"),
            elOption.at("blurScope"),
            elOption.at("emphasisDisabled").truthy(),
        );
    }
    el
}

fn doCreateOrUpdateEl(
    context: &RenderContext, existsEl: Option<El>, dataIndex: usize, elOption: &Object, group: &El,
) -> Option<El> {
    let RenderContext { seriesModel, .. } = context;

    let mut toBeReplacedIdx = None;
    let oldEl = existsEl;
    let existsEl = oldEl.clone().filter(|existsEl| {
        let needsRecreate = doesElNeedRecreate(existsEl, elOption, seriesModel);
        if needsRecreate {
            // Should keep at the original index, otherwise "merge by index" will be incorrect.
            toBeReplacedIdx = group.children().iter().position(|child| child.is(existsEl));
        }
        !needsRecreate
    });

    let isInit = existsEl.is_none();
    let el = match existsEl {
        Some(el) => {
            // FIMXE:NEXT unified clearState?
            // If in some case the performance issue arised, consider
            // do not clearState but update cached normal state directly.
            el.clearStates(false);
            el
        }
        None => {
            let el = createEl(elOption)?;
            if let Some(oldEl) = &oldEl {
                copyElement(oldEl, &el);
            }
            el
        }
    };

    let ecEl = getECElement(&el);
    // Need to set morph: false explictly to disable automatically morphing.
    ecEl.disableMorphing.set(elOption.at("morph").as_bool() == Some(false));
    if elOption.at("tooltipDisabled").truthy() {
        ecEl.tooltipDisabled.set(true);
    }

    let mut attachedTxInfo = AttachedTxInfo::default();
    // (Upstream converts the styles of ec4 in the object of the user.)
    let mut elOption = elOption.clone();

    doCreateOrUpdateAttachedTx(&el, dataIndex, &mut elOption, seriesModel, isInit, &mut attachedTxInfo);

    doCreateOrUpdateClipPath(&el, dataIndex, &elOption, seriesModel, isInit);

    updateElNormal(context.api, &el, dataIndex, &elOption, &attachedTxInfo.normal.cfg, seriesModel, isInit);

    // `elOption.info` enables user to mount some info on
    // elements and use them in event handlers.
    // Update them only when user specified, otherwise, remain.
    if let Some(info) = elOption.get("info") {
        customInnerStore(&el).info.replace(info.clone());
    }

    for stateName in OTHER_STATES {
        let otherStateOpt = elOption.at(stateName);
        let otherStyleOpt = retrieveStyleOptionOnState(&elOption, otherStateOpt, stateName);
        updateElOnState(stateName, &el, otherStyleOpt, attachedTxInfo.cfg(stateName));
    }

    updateZ(context, &el, &elOption);

    if elOption.at("type").is("group") {
        mergeChildren(context, &el, dataIndex, &elOption);
    }

    match toBeReplacedIdx {
        Some(toBeReplacedIdx) => group.replaceAt(&el, toBeReplacedIdx),
        None => group.add(&el),
    };

    Some(el)
}

fn doesElNeedRecreate(el: &El, elOption: &Object, seriesModel: &SeriesModel) -> bool {
    let elInner = customInnerStore(el);
    let elOptionType = elOption.at("type");
    let elOptionShape = elOption.at("shape");
    let elOptionStyle = elOption.at("style");
    // Always create new if universal transition is enabled.
    // Because we do transition after render. It needs to know what old element is. Replacement will loose it.
    seriesModel.isUniversalTransitionEnabled()
        // If `elOptionType` is `null`, follow the merge principle.
        || (!elOptionType.is_nullish() && !elOptionType.strict_eq(&elInner.customGraphicType.borrow()))
        || (elOptionType.is("path")
            && hasOwnPathData(elOptionShape)
            && !getPathData(elOptionShape).strict_eq(&elInner.customPathData.borrow()))
        || (elOptionType.is("image")
            && elOptionStyle
                .as_object()
                .and_then(|style| style.get("image"))
                .is_some_and(|image| !image.strict_eq(&elInner.customImagePath.borrow())))
}

fn doCreateOrUpdateClipPath(
    el: &El, dataIndex: usize, elOption: &Object, seriesModel: &Rc<SeriesModel>, isInit: bool,
) {
    // Based on the "merge" principle, if no clipPath provided,
    // do nothing. The exists clip will be totally removed only if
    // `el.clipPath` is `false`. Otherwise it will be merged/replaced.
    let clipPathOpt = elOption.at("clipPath");
    if clipPathOpt.as_bool() == Some(false) {
        if el.getClipPath().is_some() {
            el.removeClipPath();
        }
    } else if let Some(clipPathOpt) = clipPathOpt.as_object() {
        let clipPath = el.getClipPath().filter(|clipPath| !doesElNeedRecreate(clipPath, clipPathOpt, seriesModel));
        let clipPath = clipPath.or_else(|| {
            // (Only any type of `path` can be used in `clipPath`. Upstream throws in development.)
            let clipPath = createEl(clipPathOpt).filter(|clipPath| clipPath.asPath().is_some())?;
            el.setClipPath(&clipPath);
            Some(clipPath)
        });
        if let Some(clipPath) = clipPath {
            updateElNormal(None, &clipPath, dataIndex, clipPathOpt, &Value::Null, seriesModel, isInit);
        }
    }
    // If not define `clipPath` in option, do nothing unnecessary.
}

fn doCreateOrUpdateAttachedTx(
    el: &El, dataIndex: usize, elOption: &mut Object, seriesModel: &Rc<SeriesModel>, isInit: bool,
    attachedTxInfo: &mut AttachedTxInfo,
) {
    // Group does not support textContent temporarily until necessary.
    // (The type of a compound path is "compound", so that upstream does not leave it out.)
    if el.isGroup() || &*el.type_ == "compoundPath" {
        return;
    }

    // Normal must be called before emphasis, for `isLegacy` detection.
    processTxInfo(elOption, false, attachedTxInfo);
    processTxInfo(elOption, true, attachedTxInfo);

    // If `elOption.textConfig` or `elOption.textContent` is null/undefined, it does not make sense.
    // So for simplicity, if "elOption hasOwnProperty of them but be null/undefined", we do not
    // trade them as set to null to el.
    // Especially:
    // `elOption.textContent: false` means remove textContent.
    // `elOption.textContent.emphasis.style: false` means remove the style from emphasis state.
    if attachedTxInfo.normal.conOpt.is_nullish() && attachedTxInfo.emphasis.conOpt.is_nullish() {
        // (Upstream comes here with `textContent: false`, too, because `processTxInfo` makes null of it.)
        return;
    }

    let txConOptNormal = attachedTxInfo.normal.conOpt.as_object().cloned().unwrap_or_else(|| obj! { type: "text" });
    let textContent = match el.getTextContent() {
        Some(textContent) => {
            // If in some case the performance issue arised, consider
            // do not clearState but update cached normal state directly.
            textContent.clearStates(false);
            textContent
        }
        None => {
            let Some(textContent) = createEl(&txConOptNormal) else { return };
            el.setTextContent(&textContent);
            textContent
        }
    };

    updateElNormal(None, &textContent, dataIndex, &txConOptNormal, &Value::Null, seriesModel, isInit);
    for stateName in OTHER_STATES {
        let txConOptOtherState = attachedTxInfo.conOpt(stateName);
        let styleOpt = retrieveStyleOptionOnState(&txConOptNormal, txConOptOtherState, stateName);
        updateElOnState(stateName, &textContent, styleOpt, &Value::Null);
    }

    if txConOptNormal.at("style").truthy() {
        textContent.dirty();
    } else {
        textContent.markRedraw();
    }
}

/// @param isEmphasis Otherwise it is the normal state.
fn processTxInfo(elOption: &mut Object, isEmphasis: bool, attachedTxInfo: &mut AttachedTxInfo) {
    let elType = elOption.at("type").clone();
    let stateOpt = if isEmphasis { elOption.at(EMPHASIS).as_object() } else { Some(&*elOption) };
    let mut txCfg = stateOpt.map_or(Value::Null, |stateOpt| stateOpt.at("textConfig").clone());
    let txConOptNormal = elOption.at("textContent");
    let mut txConOpt = match txConOptNormal {
        opt if !opt.truthy() => Value::Null,
        opt if isEmphasis => opt.get(EMPHASIS).clone(),
        opt => opt.clone(),
    };

    // The style of the state, to change it
    let styleOpt = if isEmphasis {
        if elOption.at(EMPHASIS).get("style").is_nullish() {
            elOption.get_mut("styleEmphasis")
        } else {
            elOption.get_mut(EMPHASIS).and_then(Value::object_mut).and_then(|stateOpt| stateOpt.get_mut("style"))
        }
    } else {
        elOption.get_mut("style")
    };
    if let Some(styleOpt) = styleOpt.and_then(Value::object_mut) {
        // Because emphasis style has little info to detect legacy,
        // if normal is legacy, emphasis is trade as legacy.
        if attachedTxInfo.isLegacy || isEC4CompatibleStyle(styleOpt, &elType, txCfg.truthy(), txConOpt.truthy()) {
            attachedTxInfo.isLegacy = true;
            let convertResult = convertFromEC4CompatibleStyle(styleOpt, &elType, !isEmphasis);
            // Explicitly specified `textConfig` and `textContent` has higher priority than
            // the ones generated by legacy style. Otherwise if users use them and `api.style`
            // at the same time, they not both work and hardly to known why.
            if !txCfg.truthy() && convertResult.textConfig.is_some() {
                txCfg = convertResult.textConfig.into();
            }
            if !txConOpt.truthy() && convertResult.textContent.is_some() {
                txConOpt = convertResult.textContent.into();
            }
        }
    }

    if !isEmphasis {
        if let Some(txConOptNormal) = txConOpt.object_mut() {
            // `textContent: {type: 'text'}`, the "type" is easy to be missing. So we tolerate it.
            // (Upstream throws in development if it is another one.)
            if !txConOptNormal.at("type").truthy() {
                txConOptNormal.set("type", "text");
            }
        }
    }

    let info = if isEmphasis { &mut attachedTxInfo.emphasis } else { &mut attachedTxInfo.normal };
    info.cfg = txCfg;
    info.conOpt = txConOpt;
}

fn retrieveStyleOptionOnState<'a>(stateOptionNormal: &'a Object, stateOption: &'a Value, state: &str) -> &'a Value {
    let style = stateOption.get("style");
    if style.is_nullish() && state == EMPHASIS { stateOptionNormal.at("styleEmphasis") } else { style }
}

/// Usage:
/// (1) By default, `elOption.$mergeChildren` is `'byIndex'`, which indicates
///     that the existing children will not be removed, and enables the feature
///     that update some of the props of some of the children simply by construct
///     the returned children of `renderItem` like:
///     `var children = group.children = []; children[3] = {opacity: 0.5};`
/// (2) If `elOption.$mergeChildren` is `'byName'`, add/update/remove children
///     by child.name. But that might be lower performance.
/// (3) If `elOption.$mergeChildren` is `false`, the existing children will be
///     replaced totally.
/// (4) If `!elOption.children`, following the "merge" principle, nothing will
///     happen.
/// (5) If `elOption.$mergeChildren` is not `false` neither `'byName'` and the
///     `el` is a group, and if any of the new child is null, it means to remove
///     the element at the same index, if exists. On the other hand, if the new
///     child is and empty object `{}`, it means to keep the element not changed.
///
/// For implementation simpleness, do not provide a direct way to remove single
/// child (otherwise the total indices of the children array have to be modified).
/// User can remove a single child by setting its `ignore` to `true`.
fn mergeChildren(context: &RenderContext, el: &El, dataIndex: usize, elOption: &Object) {
    let newChildren = elOption.at("children").as_array().unwrap_or_default();
    let newLen = newChildren.len();
    let mergeChildren = elOption.at("$mergeChildren");
    // `diffChildrenByName` has been deprecated.
    let byName = mergeChildren.is("byName") || elOption.at("diffChildrenByName").truthy();
    let notMerge = mergeChildren.as_bool() == Some(false);

    // For better performance on roam update, only enter if necessary.
    if newLen == 0 && !byName && !notMerge {
        return;
    }

    if byName {
        diffGroupChildren(context, newChildren, dataIndex, el);
        return;
    }

    if notMerge {
        el.removeAll();
    }

    // Mapping children of a group simply by index, which
    // might be better performance.
    for (index, newChild) in newChildren.iter().enumerate() {
        let oldChild = el.childAt(index);
        if let Some(newChild) = newChild.as_object() {
            let mut newChild = newChild.clone();
            if newChild.at("ignore").is_nullish() {
                // The old child is set to be ignored if null (see comments
                // below). So we need to set ignore to be false back.
                newChild.set("ignore", false);
            }
            doCreateOrUpdateEl(context, oldChild, dataIndex, &newChild, el);
        } else if let Some(oldChild) = oldChild {
            // (renderItem should not return a group containing elements as null/undefined/{}
            // if they do not exist before. Upstream throws.)

            // If the new element option is null, it means to remove the old
            // element. But we cannot really remove the element from the group
            // directly, because the element order may not be stable when this
            // element is added back. So we set the element to be ignored.
            oldChild.ignore.set(true);
        }
    }
    for i in (newLen..el.childCount()).rev() {
        // Do not support leave elements that are not mentioned in the latest
        // `renderItem` return. Otherwise users may not have a clear and simple
        // concept that how to control all of the elements.
        if let Some(child) = el.childAt(i) {
            applyLeaveTransition(&child, None, context.seriesModel, None);
        }
    }
}

fn diffGroupChildren(context: &RenderContext, newChildren: &[Value], dataIndex: usize, group: &El) {
    let oldChildren = group.children();
    let getKey = |name: Option<String>, idx: usize| {
        Str::new(&name.unwrap_or_else(|| format!("{GROUP_DIFF_PREFIX}{idx}")))
    };
    let oldKeys = oldChildren.iter().enumerate().map(|(idx, child)| {
        let name = child.name.borrow();
        getKey(Some(name.to_string()).filter(|name| !name.is_empty()), idx)
    });
    let newKeys = newChildren.iter().enumerate().map(|(idx, child)| {
        let name = child.get("name");
        getKey((!name.is_nullish()).then(|| name.to_js_string()), idx)
    });
    let processAddUpdate = |newIndex: usize, oldIndex: Option<usize>| {
        let child = oldIndex.map(|oldIndex| oldChildren[oldIndex].clone());
        // (Upstream throws without an option.)
        if let Some(childOption) = newChildren[newIndex].as_object() {
            doCreateOrUpdateEl(context, child, dataIndex, childOption, group);
        }
    };
    let ops = DataDiffer::new(oldKeys.collect(), newKeys.collect(), DataDiffMode::OneToOne).execute();
    for op in ops {
        match op {
            DiffOp::Add(newIndex) => processAddUpdate(newIndex, None),
            DiffOp::Update(newIndex, oldIndex) => processAddUpdate(newIndex, Some(oldIndex)),
            DiffOp::Remove(oldIndex) => applyLeaveTransition(&oldChildren[oldIndex], None, context.seriesModel, None),
            _ => {}
        }
    }
}

/// @return SVG Path data.
fn getPathData(shape: &Value) -> &Value {
    // "d" follows the SVG convention.
    shape.get("pathData").or_falsy_ref(shape.get("d"))
}

fn hasOwnPathData(shape: &Value) -> bool {
    shape.as_object().is_some_and(|shape| shape.contains_key("pathData") || shape.contains_key("d"))
}

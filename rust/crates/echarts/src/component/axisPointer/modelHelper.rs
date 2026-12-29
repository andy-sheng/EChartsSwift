// Ported from echarts/src/component/axisPointer/modelHelper.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::{Object, Str, Value};

use crate::coord::{Axis, CoordinateSystemMaster};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel, Model, SeriesModel};

/// upstream: `LinkGroup`. It names its axes by their keys in `CollectionResult::axesInfo`, instead of
/// sharing the `AxisInfo` objects, which would be a cycle.
#[derive(Default)]
pub struct LinkGroup {
    pub mapper: RefCell<Value>,
    /// `[axisKey]`
    pub axesInfo: RefCell<Vec<Str>>,
}

pub struct AxisInfo {
    pub axis: Rc<Axis>,
    pub key: Str,
    pub coordSys: Rc<dyn CoordinateSystemMaster>,
    pub axisPointerModel: Model,
    pub triggerTooltip: bool,
    pub triggerEmphasis: bool,
    pub involveSeries: bool,
    pub snap: bool,
    pub useHandle: bool,
    pub seriesModels: RefCell<Vec<Rc<SeriesModel>>>,

    /// The index in `CollectionResult::linkGroups`
    pub linkGroup: Cell<Option<usize>>,
    pub seriesDataCount: Cell<Option<f64>>,
}

/// The maps keep their insertion order, like the objects of upstream.
#[derive(Default)]
pub struct CollectionResult {
    /// `[coordSysKey]: [axisKey]: AxisInfo`
    pub coordSysAxesInfo: Vec<(Str, Vec<(Str, Rc<AxisInfo>)>)>,

    /// `[axisKey]: AxisInfo`
    pub axesInfo: Vec<(Str, Rc<AxisInfo>)>,

    /// `[coordSysKey]: CoordinateSystemMaster`
    pub coordSysMap: Vec<(Str, Rc<dyn CoordinateSystemMaster>)>,

    pub seriesInvolved: bool,

    /// See `LinkGroup`
    pub linkGroups: Vec<Rc<LinkGroup>>,
}

impl CollectionResult {
    pub fn axisInfo(&self, key: &str) -> Option<&Rc<AxisInfo>> {
        self.axesInfo.iter().find(|(known, _)| **known == *key).map(|(_, info)| info)
    }
}

/// upstream: the injected property `coordSysAxesInfo` of `AxisPointerModel`, kept with `inner::<T>()`
#[derive(Default)]
pub struct CoordSysAxesInfoStore {
    // Will be injected and read in modelHelper and axisTrigger
    // No need to care about it.
    pub coordSysAxesInfo: RefCell<Option<Rc<CollectionResult>>>,
}

// Build axisPointerModel, mergin tooltip.axisPointer model for each axis.
// allAxesInfo should be updated when setOption performed.
pub fn collect(ecModel: &Rc<GlobalModel>, api: &Api) -> Rc<CollectionResult> {
    let mut result = CollectionResult::default();

    collectAxesInfo(&mut result, ecModel, api);

    // Check seriesInvolved for performance, in case too many series in some chart.
    if result.seriesInvolved {
        collectSeriesInfo(&result, ecModel);
    }

    Rc::new(result)
}

fn collectAxesInfo(result: &mut CollectionResult, ecModel: &Rc<GlobalModel>, api: &Api) {
    let globalTooltipModel = ecModel.getComponent("tooltip", None);
    let globalAxisPointerModel = ecModel.getComponent("axisPointer", None).expect("the preprocessor made one");
    // links can only be set on global.
    let linksOption = globalAxisPointerModel.getIgnoreParent("link");

    // Collect axes info.
    for coordSys in api.getCoordinateSystems() {
        // Some coordinate system do not support axes, like geo.
        if !coordSys.axisPointerEnabled() {
            continue;
        }

        let Some(coordSysModel) = coordSys.model() else { continue };
        let coordSysKey = makeKey(&coordSysModel);
        result.coordSysAxesInfo.push((coordSysKey.clone(), Vec::new()));
        result.coordSysMap.push((coordSysKey.clone(), coordSys.clone()));

        // Set tooltip (like 'cross') is a convenient way to show axisPointer
        // for user. So we enable setting tooltip on coordSys model.
        let baseTooltipModel =
            coordSysModel.getModelWithParent("tooltip", globalTooltipModel.as_deref().map(|model| &model.model));

        // fromTooltip: true | false | 'cross'
        // triggerTooltip: true | false | null
        let mut saveTooltipAxisInfo = |fromTooltip: &Value, triggerTooltip: Option<bool>, axis: &Rc<Axis>| {
            let axisModel = axis.model();
            let mut axisPointerModel = axisModel.getModelWithParent("axisPointer", Some(&globalAxisPointerModel.model));

            let axisPointerShow = axisPointerModel.get("show");
            if !axisPointerShow.truthy()
                || (axisPointerShow.is("auto") && !fromTooltip.truthy() && !isHandleTrigger(&axisPointerModel))
            {
                return;
            }

            let triggerTooltip =
                triggerTooltip.unwrap_or_else(|| axisPointerModel.get("triggerTooltip").truthy());

            if fromTooltip.truthy() {
                axisPointerModel = makeAxisPointerModel(
                    axis,
                    &baseTooltipModel,
                    &globalAxisPointerModel,
                    ecModel,
                    fromTooltip,
                    triggerTooltip,
                );
            }

            let snap = axisPointerModel.get("snap").truthy();
            let triggerEmphasis = axisPointerModel.get("triggerEmphasis").truthy();
            let axisKey = makeKey(&axisModel);
            let involveSeries = triggerTooltip || snap || axis.type_ == "category";

            let axisInfo = Rc::new(AxisInfo {
                key: axisKey.clone(),
                axis: axis.clone(),
                coordSys: coordSys.clone(),
                useHandle: isHandleTrigger(&axisPointerModel),
                axisPointerModel,
                triggerTooltip,
                triggerEmphasis,
                involveSeries,
                snap,
                seriesModels: RefCell::default(),
                linkGroup: Cell::new(None),
                seriesDataCount: Cell::new(None),
            });
            // If result.axesInfo[key] exist, override it (tooltip has higher priority).
            upsert(&mut result.axesInfo, &axisKey, axisInfo.clone());
            let axesInfoInCoordSys = &mut result.coordSysAxesInfo.last_mut().expect("pushed above").1;
            upsert(axesInfoInCoordSys, &axisKey, axisInfo.clone());
            result.seriesInvolved = result.seriesInvolved || involveSeries;

            let groupIndex = getLinkGroupIndex(&linksOption, axis);
            if let Some(groupIndex) = groupIndex {
                while result.linkGroups.len() <= groupIndex {
                    result.linkGroups.push(Rc::new(LinkGroup::default()));
                }
                let linkGroup = &result.linkGroups[groupIndex];
                let mut axesInfo = linkGroup.axesInfo.borrow_mut();
                if !axesInfo.contains(&axisKey) {
                    axesInfo.push(axisKey.clone());
                }
                linkGroup.mapper.replace(linksOption.at(groupIndex).get("mapper").clone());
                axisInfo.linkGroup.set(Some(groupIndex));
            }
        };

        for axis in coordSys.getAxes() {
            saveTooltipAxisInfo(&Value::Bool(false), None, &axis);
        }

        // If axis tooltip used, choose tooltip axis for each coordSys.
        // Notice this case: coordSys is `grid` but not `cartesian2D` here.
        if globalTooltipModel.is_some()
            // If tooltip.showContent is set as false, tooltip will not
            // show but axisPointer will show as normal.
            && baseTooltipModel.get("show").truthy()
        {
            // Compatible with previous logic. But series.tooltip.trigger: 'axis'
            // or series.data[n].tooltip.trigger: 'axis' are not support any more.
            let triggerAxis = baseTooltipModel.get("trigger").is("axis");
            let cross = baseTooltipModel.get(["axisPointer", "type"]).is("cross");
            let axisPointerAxis = baseTooltipModel.get(["axisPointer", "axis"]);
            let [baseAxes, otherAxes] = coordSys.getTooltipAxes(axisPointerAxis.as_str().unwrap_or("auto"));
            if triggerAxis || cross {
                let fromTooltip = if cross { Value::from("cross") } else { Value::Bool(true) };
                for axis in &baseAxes {
                    saveTooltipAxisInfo(&fromTooltip, Some(triggerAxis), axis);
                }
            }
            if cross {
                for axis in &otherAxes {
                    saveTooltipAxisInfo(&"cross".into(), Some(false), axis);
                }
            }
        }
    }
}

fn upsert(map: &mut Vec<(Str, Rc<AxisInfo>)>, key: &Str, value: Rc<AxisInfo>) {
    match map.iter_mut().find(|(known, _)| known == key) {
        Some((_, known)) => *known = value,
        None => map.push((key.clone(), value)),
    }
}

fn makeAxisPointerModel(
    axis: &Rc<Axis>,
    baseTooltipModel: &Model,
    globalAxisPointerModel: &ComponentModel,
    _ecModel: &Rc<GlobalModel>,
    fromTooltip: &Value,
    triggerTooltip: bool,
) -> Model {
    let tooltipAxisPointerModel = baseTooltipModel.getModel("axisPointer");
    let fields = [
        "type", "snap", "lineStyle", "shadowStyle", "label",
        "animation", "animationDurationUpdate", "animationEasingUpdate", "z",
    ];
    let mut volatileOption = Object::new();

    for field in fields {
        volatileOption.set(Str::new(field), tooltipAxisPointerModel.get(field).clone());
    }

    // category axis do not auto snap, otherwise some tick that do not
    // has value can not be hovered. value/time/log axis default snap if
    // triggered from tooltip and trigger tooltip.
    volatileOption.set("snap", axis.type_ != "category" && triggerTooltip);

    // Compatible with previous behavior, tooltip axis does not show label by default.
    // Only these properties can be overridden from tooltip to axisPointer.
    if tooltipAxisPointerModel.get("type").is("cross") {
        volatileOption.set("type", "line");
    }
    let mut labelOption = volatileOption.at("label").as_object().cloned().unwrap_or_default();
    // Follow the convention, do not show label when triggered by tooltip by default.
    if labelOption.at("show").is_nullish() {
        labelOption.set("show", false);
    }

    if fromTooltip.is("cross") {
        // When 'cross', both axes show labels.
        let tooltipAxisPointerLabelShow = tooltipAxisPointerModel.get(["label", "show"]);
        labelOption.set("show", if tooltipAxisPointerLabelShow.is_nullish() { true.into() } else { tooltipAxisPointerLabelShow });
        // If triggerTooltip, this is a base axis, which should better not use cross style
        // (cross style is dashed by default)
        if !triggerTooltip {
            let crossStyle = tooltipAxisPointerModel.get("crossStyle");
            volatileOption.set("lineStyle", crossStyle.clone());
            if crossStyle.truthy() {
                labelOption.defaults(crossStyle.get("textStyle").as_object().unwrap_or(&Object::new()));
            }
        }
    }
    volatileOption.set("label", labelOption);

    let volatileModel = Model::new(volatileOption.into(), Some(globalAxisPointerModel.model.clone()), {
        // The same ecModel reference that every model keeps.
        globalAxisPointerModel.model.ecModel().map(|ecModel| Rc::downgrade(&ecModel)).unwrap_or_default()
    });
    axis.model().getModelWithParent("axisPointer", Some(&volatileModel))
}

fn collectSeriesInfo(result: &CollectionResult, ecModel: &Rc<GlobalModel>) {
    // Prepare data for axis trigger
    ecModel.eachSeries(|seriesModel, _| {
        // Notice this case: this coordSys is `cartesian2D` but not `grid`.
        let coordSys = seriesModel.coordinateSystem();
        let seriesTooltipTrigger = seriesModel.getIgnoreParent(["tooltip", "trigger"]);
        let seriesTooltipShow = seriesModel.getIgnoreParent(["tooltip", "show"]);
        let Some(coordSys) = coordSys else { return };
        let Some(coordSysModel) = coordSys.model() else { return }; // PENDING: radar do not have a model.
        if seriesTooltipTrigger.is("none")
            || seriesTooltipTrigger.as_bool() == Some(false)
            || seriesTooltipTrigger.is("item")
            || seriesTooltipShow.as_bool() == Some(false)
            || seriesModel.getIgnoreParent(["axisPointer", "show"]).as_bool() == Some(false)
        {
            return;
        }

        let coordSysKey = makeKey(&coordSysModel);
        let axesInfo = result.coordSysAxesInfo.iter().find(|(key, _)| *key == coordSysKey);
        for (_, axisInfo) in axesInfo.map(|(_, axesInfo)| axesInfo.as_slice()).unwrap_or(&[]) {
            let axis = &axisInfo.axis;
            if coordSys.getAxis(&axis.dim).is_some_and(|known| Rc::ptr_eq(&known, axis)) {
                axisInfo.seriesModels.borrow_mut().push(seriesModel.clone());
                let count = axisInfo.seriesDataCount.get().unwrap_or(0.0);
                axisInfo.seriesDataCount.set(Some(count + seriesModel.getData().count() as f64));
            }
        }
    });
}

/// For example:
/// ```text
/// {
///     axisPointer: {
///         links: [{
///             xAxisIndex: [2, 4],
///             yAxisIndex: 'all'
///         }, {
///             xAxisId: ['a5', 'a7'],
///             xAxisName: 'xxx'
///         }]
///     }
/// }
/// ```
fn getLinkGroupIndex(linksOption: &Value, axis: &Axis) -> Option<usize> {
    let axisModel = axis.model();
    let dim = &axis.dim;
    for i in 0..linksOption.as_array().map_or(0, <[Value]>::len) {
        let linkOption = linksOption.at(i);
        if checkPropInLink(linkOption.get(&format!("{dim}AxisId")), &Value::from(axisModel.id.clone()))
            || checkPropInLink(
                linkOption.get(&format!("{dim}AxisIndex")),
                &Value::from(axisModel.componentIndex),
            )
            || checkPropInLink(linkOption.get(&format!("{dim}AxisName")), &Value::from(axisModel.name()))
        {
            return Some(i);
        }
    }
    None
}

fn checkPropInLink(linkPropValue: &Value, axisPropValue: &Value) -> bool {
    linkPropValue.is("all")
        || linkPropValue.as_array().is_some_and(|list| list.contains(axisPropValue))
        || linkPropValue == axisPropValue
}

pub fn fixValue(axisModel: &Rc<ComponentModel>) {
    let Some(axisInfo) = getAxisInfo(axisModel) else {
        return;
    };

    let axisPointerModel = &axisInfo.axisPointerModel;
    let scale = &axisInfo.axis.scale;
    let status = axisPointerModel.get("status");
    let mut value = axisPointerModel.get("value");

    // Parse init value for category and time axis.
    if !value.is_nullish() {
        value = scale.parse(&value).into();
    }

    let useHandle = isHandleTrigger(axisPointerModel);
    // If `handle` used, `axisPointer` will always be displayed, so value
    // and status should be initialized.
    let mut newStatus = None;
    if status.is_nullish() {
        newStatus = Some(Value::from(if useHandle { "show" } else { "hide" }));
    }

    let extent = scale.getExtent();

    if
    // Pick a value on axis when initializing.
    value.is_nullish()
        // If both `handle` and `dataZoom` are used, value may be out of axis extent,
        // where we should re-pick a value to keep `handle` displaying normally.
        || value.to_number() > extent[1]
    {
        // Make handle displayed on the end of the axis when init, which looks better.
        value = extent[1].into();
    }
    if value.to_number() < extent[0] {
        value = extent[0].into();
    }

    if useHandle {
        newStatus = Some(if axisInfo.axis.scale.isBlank() { "hide".into() } else { "show".into() });
    }

    setAxisPointerOption(&axisInfo, |option| {
        option.set("value", value);
        if let Some(status) = newStatus {
            option.set("status", status);
        }
    });
}

pub fn getAxisInfo(axisModel: &ComponentModel) -> Option<Rc<AxisInfo>> {
    let axisPointerModel = axisModel.ecModel().getComponent("axisPointer", None)?;
    let store = axisPointerModel.inner::<CoordSysAxesInfoStore>();
    let coordSysAxesInfo = store.coordSysAxesInfo.borrow().clone()?;
    coordSysAxesInfo.axisInfo(&makeKey(axisModel)).cloned()
}

pub fn getAxisPointerModel(axisModel: &ComponentModel) -> Option<Model> {
    getAxisInfo(axisModel).map(|axisInfo| axisInfo.axisPointerModel.clone())
}

fn isHandleTrigger(axisPointerModel: &Model) -> bool {
    axisPointerModel.get(["handle", "show"]).truthy()
}

/// @return unique key
pub fn makeKey(model: &ComponentModel) -> Str {
    format!("{}||{}", model.type_(), model.id).into()
}

/// Changes `status`, `value` and `seriesDataIndices` of an axis pointer.
///
/// Upstream mutates `axisPointerModel.option`, which is the same object as `axisModel.option.axisPointer`,
/// so they survive a merging `setOption` and the pointer stays where it is. Here the option is a value,
/// hence it is written to both.
pub fn setAxisPointerOption(axisInfo: &AxisInfo, change: impl FnOnce(&mut Object)) {
    axisInfo.axisPointerModel.updateOption(change);
    let own = axisInfo.axisPointerModel.option().clone();
    axisInfo.axis.model().updateOption(|option| option.set("axisPointer", own));
}

// Ported from echarts/src/component/axis/AxisBuilder.ts — keep in sync with upstream
//!
//! (The checks of the order of the calls, which upstream only does in development, are left out.)

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::{Rc, Weak};

use jsvalue::{num_to_string, obj, undefined, Object, Str, Value};
use zrender::core::jsMath::{compare, max as mathMax, min as mathMin};
use zrender::core::matrix::{self as matrixUtil, MatrixArray};
use zrender::core::vector::applyTransform as v2ApplyTransform;
use zrender::core::{BoundingRect, BoundingRectIntersectOpt, Point, Transformable};
use zrender::graphic::helper::subPixelOptimize::subPixelOptimizeLine;
use zrender::graphic::shape::LineShape;
use zrender::graphic::{Group, Path, ZRText};
use zrender::{El, Element};

use super::axisBreakHelper::getAxisBreakHelper;
use super::axisBreakHelperImpl::expandPayload;
use crate::coord::axisHelper::{getTickValueOutermost, isNameLocationCenter, shouldShowAllLabels};
use crate::coord::axisTickLabelBuilder::{
    AxisLabelInfoDetermined, AxisLabelsComputingContext, AxisTickLabelComputingKind,
};
use crate::coord::AxisTickCoord;
use crate::core::Api;
use crate::label::labelLayoutHelper::{
    computeLabelGeometry2, ensureLabelLayoutWithGeometry, hideOverlap, labelIntersect, labelLayoutApplyTranslation,
    newLabelLayoutWithGeometry, setLabelLayoutDirty, LabelDefaultAttr, LabelGeometry, LabelLayoutBase, LabelLayoutData,
};
use crate::label::labelStyle::{createTextStyle, TextCommonParams};
use crate::model::{ComponentModel, Model};
use crate::scale::break_::{getScaleBreakHelper, hasBreaks, VisualAxisBreak};
use crate::scale::helper::{isOrdinalScale, isTimeScale};
use crate::util::graphic::setTooltipConfig;
use crate::util::innerStore::getECData;
use crate::util::number::{isRadianAroundZero, remRadian};
use crate::util::symbol::{createSymbol, normalizeSymbolOffset};

// This tune is also for backward compat, since nameMoveOverlap is set as default,
// in compact layout (multiple charts in one canvas), name should be more close to the axis line and labels.
const DEFAULT_CENTER_NAME_MARGIN_LEVELS: [[f64; 4]; 3] = [[1.0, 2.0, 1.0, 2.0], [5.0, 3.0, 5.0, 3.0], [8.0, 3.0, 8.0, 3.0]];
const DEFAULT_ENDS_NAME_MARGIN_LEVELS: [[f64; 4]; 3] = [[0.0, 1.0, 0.0, 1.0], [0.0, 3.0, 0.0, 3.0], [0.0, 3.0, 0.0, 3.0]];

struct LabelInner {
    labelInfo: AxisLabelInfoDetermined,
    layoutRotation: f64,
}

/// What an axis label shows
///
/// upstream: `getLabelInner(label).labelInfo`
pub fn getLabelInfo(label: &Element) -> Option<AxisLabelInfoDetermined> {
    label.tryInner::<LabelInner>().map(|inner| inner.labelInfo.clone())
}

/// upstream: `getTickInner`
struct TickInner {
    onBand: bool,
    tickValue: f64,
}

/// @see {AxisBuilder}
#[derive(Clone, Default)]
pub struct AxisBuilderCfg {
    /// @mandatory
    /// The origin of the axis, in the global pixel coords.
    pub position: [f64; 2],
    /// @mandatory
    /// The rotation of the axis from the "standard axis" ([0, 0]-->[abs(axisExtent\[1]-axisExtent\[0]), 0]).
    /// In radian.
    /// Like always, a positive rotation represents rotating anticlockwisely from
    /// the "standard axis" , and a negative rotation represents clockwise.
    /// e.g.,
    /// rotation 0 means an axis towards screen-right.
    /// rotation Math.PI/4 means an axis towards screen-top-right.
    pub rotation: f64,
    /// `nameDirection` or `tickDirection` or `labelDirection` are used when
    /// `nameLocation` is 'middle' or 'center'.
    /// values:
    ///  - `1` means ticks or labels are below the "standard axis" ([0, 0]-->[abs(axisExtent\[1]-axisExtent\[0]), 0]).
    ///  - `-1` means they are above the "standard axis".
    pub nameDirection: Option<f64>,
    pub tickDirection: Option<f64>,
    pub labelDirection: Option<f64>,
    /// `labelOffset` means the offset between labels and the axis line, which is
    /// useful when 'onZero: true', where the axis line is in the grid rect and
    /// labels are outside the grid rect.
    pub labelOffset: Option<f64>,
    /// If not specified, get from axisModel.
    pub axisLabelShow: Option<bool>,
    /// Works on axisLine.show: 'auto'. true by default.
    pub axisLineAutoShow: Option<bool>,
    /// Works on axisTick.show: 'auto'. true by default.
    pub axisTickAutoShow: Option<bool>,

    /// default get from axisModel.
    pub axisName: Value,

    pub axisNameAvailableWidth: Option<f64>,
    /// by degree, default get from axisModel.
    pub labelRotate: Value,

    pub strokeContainThreshold: Option<f64>,

    pub nameTruncateMaxWidth: Option<f64>,

    pub silent: Option<bool>,

    pub defaultNameMoveOverlap: Option<bool>,
}

/// Use it prior to `AxisBuilderCfg`. If settings in `AxisBuilderCfg` need to be preprocessed
/// and shared by different methods, put them here.
#[derive(Clone)]
pub struct AxisBuilderCfgDetermined {
    pub raw: AxisBuilderCfg,

    pub rotation: f64,

    nameDirection: f64,
    tickDirection: f64,
    labelDirection: f64,

    labelOffset: f64,

    axisName: Value,
    pub nameLocation: Value,
    shouldNameMoveOverlap: bool,
    showMinorTicks: bool,
    optionHideOverlap: Value,
}

/// The context of this axisBuilder instance, never shared between axisBuilder instances.
/// @see AxisBuilderSharedContext
#[derive(Default)]
struct AxisBuilderLocalContext {
    /// `None` until `layOutAxisTickLabel` has been called.
    label: Option<AxisLabelBuildResult>,
    nameEl: Option<El>,
}

struct AxisLabelBuildResult {
    labelLayoutList: Vec<LabelLayoutData>,
    labelGroup: El,
    axisLabelsCreationContext: AxisLabelsComputingContext,
}

#[derive(Default)]
pub struct AxisBuilderSharedContextRecord {
    // Represents axis rotation. The magnitude is 1.
    pub dirVec: Point,
    transGroup: Option<El>,
    // - Used for overlap detection for both self and other axes.
    // - Sorted in ascending order of the distance to transformGroup.x/y.
    //  This sorting is for OBB intersection checking.
    // - Ignored items has been removed.
    pub labelInfoList: Option<Vec<LabelLayoutData>>,
    // `stOccupiedRect` is based on the "standard axis".
    // If no label, be `None`.
    // - When `nameLocation` is 'center', `stOccupiedRect` is the union of labels, and is used for the case
    //   below, where even if the `name` does not intersect with `1,000,000`, it is still pulled left to avoid
    //   the overlap with `stOccupiedRect`.
    //        1,000,000 -
    //      n           |
    //      a     1,000 -
    //      m           |
    //      e         0 -----------
    // - When `nameLocaiton` is 'start'/'end', `stOccupiedRect` is not used, because they are not likely to overlap.
    //   Additionally, these cases need to be considered:
    //      If axis labels rotating, axis names should not be pulled by the union rect of labels.
    //          ----|-----|   axis name with
    //              1     5   big height
    //                0     0
    //                  0     0
    //      Axis line and axis labels should not be unioned to one rect for overlap detection, because of
    //      the most common case below (The axis name is inserted into the indentation to save space):
    //          ----|------------|  A axis name
    //          1,000,000   300,000,000
    stOccupiedRect: Option<BoundingRect>,
    pub nameLayout: Option<LabelLayoutData>,
    pub nameLocation: Value,
}

/// Overlap resolution strategy. May vary for different coordinate systems.
pub type ResolveAxisNameOverlap = fn(
    cfg: &AxisBuilderCfgDetermined,
    ctx: &AxisBuilderSharedContext,
    axisModel: &ComponentModel,
    nameLayoutInfo: &mut LabelLayoutData,
    nameMoveDirVec: Point,
    thisRecord: &AxisBuilderSharedContextRecord,
);

/// The records of the axes, by their dimension and index
type RecordMap = Vec<((Str, usize), Rc<RefCell<AxisBuilderSharedContextRecord>>)>;

/// A context shared by difference axisBuilder instances.
/// For cross-axes overlap resolving.
///
/// Lifecycle constraint: should not over a pass of ec main process.
///  If model is changed, the context must be disposed.
///
/// @see AxisBuilderLocalContext
pub struct AxisBuilderSharedContext {
    recordMap: RefCell<RecordMap>,
    resolveAxisNameOverlap: ResolveAxisNameOverlap,
}

impl AxisBuilderSharedContext {
    pub fn new(resolveAxisNameOverlap: ResolveAxisNameOverlap) -> Rc<AxisBuilderSharedContext> {
        Rc::new(AxisBuilderSharedContext { recordMap: RefCell::default(), resolveAxisNameOverlap })
    }

    pub fn ensureRecord(&self, axisModel: &ComponentModel) -> Rc<RefCell<AxisBuilderSharedContextRecord>> {
        let dim = axisModel.axis().map(|axis| axis.dim.clone()).unwrap_or_default();
        let key = (dim, axisModel.componentIndex);
        let mut recordMap = self.recordMap.borrow_mut();
        if let Some((_, record)) = recordMap.iter().find(|(known, _)| *known == key) {
            return record.clone();
        }
        let record = Rc::<RefCell<AxisBuilderSharedContextRecord>>::default();
        recordMap.push((key, record.clone()));
        record
    }

    /// `ctx.recordMap[dim]`, in the order of the axes
    pub fn recordsOfDim(&self, dim: &str) -> Vec<Rc<RefCell<AxisBuilderSharedContextRecord>>> {
        let recordMap = self.recordMap.borrow();
        recordMap.iter().filter(|((known, _), _)| *known == *dim).map(|(_, record)| record.clone()).collect()
    }
}

/// \[CAUTION]
///  1. The call of this function must be after axisLabel overlap handlings
///     (such as `hideOverlap`, `fixMinMaxLabelShow`) and after transform calculating.
///  2. Can be called multiple times and should be idempotent.
fn resetOverlapRecordToShared(
    cfg: &AxisBuilderCfgDetermined,
    shared: &AxisBuilderSharedContext,
    axisModel: &ComponentModel,
    labelLayoutList: &mut [LabelLayoutData],
) {
    let record = shared.ensureRecord(axisModel);
    let mut record = record.borrow_mut();
    let mut labelInfoList: Vec<LabelLayoutData> = Vec::new();
    let mut stOccupiedRect: Option<BoundingRect> = None;
    let useStOccupiedRect = hasAxisName(&cfg.axisName) && isNameLocationCenter(&cfg.nameLocation);

    let transGroup = record.transGroup.clone();
    let transform = transGroup.as_ref().and_then(|group| group.transform());

    for layout in labelLayoutList {
        ensureLabelLayoutWithGeometry(layout);
        if layout.base.label.ignore.get() {
            continue;
        }
        labelInfoList.push(layout.clone());

        if useStOccupiedRect {
            // Transform to "standard axis" for creating stOccupiedRect (the label rects union).
            let mut stTrans =
                transform.and_then(|transform| matrixUtil::invert(&transform)).unwrap_or_else(matrixUtil::create);
            if let Some(transform) = &layout.geometry.transform {
                stTrans = matrixUtil::mul(&stTrans, transform);
            }
            let mut stLabelRect = layout.geometry.localRect;
            stLabelRect.applyTransform(Some(&stTrans));
            match &mut stOccupiedRect {
                Some(stOccupiedRect) => stOccupiedRect.union(&stLabelRect),
                None => stOccupiedRect = Some(stLabelRect),
            }
        }
    }

    let sortByX = record.dirVec.x.abs() > 0.1;
    let position = |el: &El| if sortByX { el.tf().x } else { el.tf().y };
    let sortByValue = transGroup.as_ref().map_or(0.0, position);
    let distance = |info: &LabelLayoutData| (position(&info.base.label) - sortByValue).abs();
    labelInfoList.sort_by(|info1, info2| compare(distance(info1), distance(info2)));

    if let (true, Some(stOccupiedRect), Some(axis)) = (useStOccupiedRect, &mut stOccupiedRect, axisModel.axis()) {
        let extent = axis.getExtent();
        let axisLineX = mathMin(extent[0], extent[1]);
        let axisLineWidth = mathMax(extent[0], extent[1]) - axisLineX;
        // If `nameLocation` is 'middle', enlarge axis labels boundingRect to axisLine to avoid bad
        //  case like that axis name is placed in the gap between axis labels and axis line.
        // If only one label exists, the entire band should be occupied for
        // visual consistency, so extent it to [0, canvas width].
        stOccupiedRect.union(&BoundingRect::new(axisLineX, 0.0, axisLineWidth, 1.0));
    }

    record.stOccupiedRect = stOccupiedRect;
    record.labelInfoList = Some(labelInfoList);
}

/// The default resolver does not involve other axes within the same coordinate system.
pub fn resolveAxisNameOverlapDefault(
    cfg: &AxisBuilderCfgDetermined,
    _ctx: &AxisBuilderSharedContext,
    _axisModel: &ComponentModel,
    nameLayoutInfo: &mut LabelLayoutData,
    nameMoveDirVec: Point,
    thisRecord: &AxisBuilderSharedContextRecord,
) {
    if isNameLocationCenter(&cfg.nameLocation) {
        if let Some(stOccupiedRect) = &thisRecord.stOccupiedRect {
            let transform = thisRecord.transGroup.as_ref().and_then(|group| group.transform());
            let based = computeLabelGeometry2(stOccupiedRect, transform.as_ref());
            moveIfOverlap(&based, nameLayoutInfo, nameMoveDirVec);
        }
    } else {
        moveIfOverlapByLinearLabels(
            thisRecord.labelInfoList.as_deref().unwrap_or(&[]),
            thisRecord.dirVec,
            nameLayoutInfo,
            nameMoveDirVec,
        );
    }
}

// [NOTICE] not consider ignore.
fn moveIfOverlap(basedLayoutInfo: &LabelGeometry, movableLayoutInfo: &mut LabelLayoutData, moveDirVec: Point) {
    let mut mtv = Point::default();
    let opt = BoundingRectIntersectOpt {
        direction: Some(moveDirVec.y.atan2(moveDirVec.x)),
        bidirectional: Some(false),
        touchThreshold: Some(0.05),
        ..Default::default()
    };
    if labelIntersect(basedLayoutInfo, &movableLayoutInfo.geometry, Some(&mut mtv), &opt) {
        labelLayoutApplyTranslation(movableLayoutInfo, mtv);
    }
}

pub fn moveIfOverlapByLinearLabels(
    baseLayoutInfoList: &[LabelLayoutData],
    baseDirVec: Point,
    movableLayoutInfo: &mut LabelLayoutData,
    moveDirVec: Point,
) {
    // Detect and move from far to close.
    let sameDir = moveDirVec.dot(baseDirVec) >= 0.0;
    let len = baseLayoutInfoList.len();
    for idx in 0..len {
        let labelInfo = &baseLayoutInfoList[if sameDir { idx } else { len - 1 - idx }];
        if !labelInfo.base.label.ignore.get() {
            moveIfOverlap(&labelInfo.geometry, movableLayoutInfo, moveDirVec);
        }
    }
}

/// `axisPartNameMap` of `build`
#[derive(Clone, Copy, Default)]
pub struct AxisBuilderAxisPartMap {
    pub axisLine: bool,
    pub axisTickLabelEstimate: bool,
    pub axisTickLabelDetermine: bool,
    pub axisName: bool,
}

impl AxisBuilderAxisPartMap {
    /// What `build` uses in upstream if it does not get a map
    pub const ALL: AxisBuilderAxisPartMap = AxisBuilderAxisPartMap {
        axisLine: true,
        axisTickLabelEstimate: false,
        axisTickLabelDetermine: true,
        axisName: true,
    };
}

#[derive(Clone, Copy, Default)]
pub struct AxisBuilderBuildExtraParams {
    pub noPxChange: bool,
    /// 0, 1 or 2
    pub nameMarginLevel: usize,
}

pub struct TextLayout {
    pub rotation: f64,
    pub textAlign: &'static str,
    pub textVerticalAlign: &'static str,
}

/// @caution
/// - Ensure it is called after the data processing stage finished.
/// - It might be called before `CahrtView#render`, sush as called at `CoordinateSystem#update`,
///  thus ensure the result the same whenever it is called.
///
/// A builder for a straight-line axis.
///
/// A final axis is translated and rotated from a "standard axis".
/// So opt.position and opt.rotation is required.
///
/// A "standard axis" is the axis [0,0]-->[abs(axisExtent\[1]-axisExtent\[0]),0]
/// for example: [0,0]-->[50,0]
pub struct AxisBuilder {
    _axisModel: Weak<ComponentModel>,
    _api: Api,

    _cfg: RefCell<AxisBuilderCfgDetermined>,
    _local: RefCell<AxisBuilderLocalContext>,
    _shared: Rc<AxisBuilderSharedContext>,

    pub group: El,

    /// `_transformGroup.transform` is ready to visit. (but be `None` if no transform.)
    _transformGroup: RefCell<El>,
}

impl AxisBuilder {
    /// \[CAUTION]: axisModel.axis.extent/scale must be ready to use.
    pub fn new(
        axisModel: &Rc<ComponentModel>,
        api: &Api,
        opt: AxisBuilderCfg,
        shared: Option<&Rc<AxisBuilderSharedContext>>,
    ) -> AxisBuilder {
        let shared = shared.cloned().unwrap_or_else(|| AxisBuilderSharedContext::new(resolveAxisNameOverlapDefault));
        let (cfg, transformGroup) = resetCfgDetermined(axisModel, &shared, opt);
        AxisBuilder {
            _axisModel: Rc::downgrade(axisModel),
            _api: api.clone(),
            _cfg: RefCell::new(cfg),
            _local: RefCell::default(),
            _shared: shared,
            group: Group::new(),
            _transformGroup: RefCell::new(transformGroup),
        }
    }

    /// Regarding axis label related configurations, only the change of label.x/y is supported; other
    /// changes are not necessary and not performant. To be specific, only `axis.position`
    /// (and consequently `labelOffset`) and `axis.extent` can be changed, and assume everything in
    /// `axisModel` are not changed.
    /// Axis line related configurations can be changed since this method can only be called
    /// before they are created.
    pub fn updateCfg(&self, position: [f64; 2], labelOffset: Option<f64>) {
        let Some(axisModel) = self._axisModel.upgrade() else { return };
        let raw = AxisBuilderCfg { position, labelOffset, ..self._cfg.borrow().raw.clone() };
        let (cfg, transformGroup) = resetCfgDetermined(&axisModel, &self._shared, raw);
        self._cfg.replace(cfg);
        self._transformGroup.replace(transformGroup);
    }

    pub fn build(&self, axisPartNameMap: AxisBuilderAxisPartMap, extraParams: AxisBuilderBuildExtraParams) -> &Self {
        let Some(axisModel) = self._axisModel.upgrade() else { return self };
        let cfg = &*self._cfg.borrow();
        let transformGroup = &*self._transformGroup.borrow();
        let builders = Builders {
            cfg,
            local: &mut self._local.borrow_mut(),
            shared: &self._shared,
            axisModel: &axisModel,
            api: &self._api,
            group: &self.group,
            transformGroup,
            extraParams,
        };
        builders.build(axisPartNameMap);
        self
    }

    /// Currently only get text align/verticalAlign by rotation.
    /// NO `position` is involved, otherwise it have to be performed for each `updateAxisLabelChangableProps`.
    pub fn innerTextLayout(axisRotation: f64, textRotation: f64, direction: f64) -> TextLayout {
        let rotationDiff = remRadian(textRotation - axisRotation);
        let textAlign;
        let textVerticalAlign;

        if isRadianAroundZero(rotationDiff) {
            // Label is parallel with axis line.
            textVerticalAlign = if direction > 0.0 { "top" } else { "bottom" };
            textAlign = "center";
        } else if isRadianAroundZero(rotationDiff - PI) {
            // Label is inverse parallel with axis line.
            textVerticalAlign = if direction > 0.0 { "bottom" } else { "top" };
            textAlign = "center";
        } else {
            textVerticalAlign = "middle";

            textAlign = if rotationDiff > 0.0 && rotationDiff < PI {
                if direction > 0.0 { "right" } else { "left" }
            } else if direction > 0.0 {
                "left"
            } else {
                "right"
            };
        }

        TextLayout { rotation: rotationDiff, textAlign, textVerticalAlign }
    }

    pub fn makeAxisEventDataBase(axisModel: &ComponentModel) -> Object {
        let mut eventData =
            obj! { componentType: axisModel.mainType.clone(), componentIndex: axisModel.componentIndex };
        eventData.set(format!("{}Index", axisModel.mainType), axisModel.componentIndex);
        eventData
    }

    pub fn isLabelSilent(axisModel: &ComponentModel) -> bool {
        axisModel.get("silent").truthy()
            // Consider mouse cursor, add these restrictions.
            || !(axisModel.get("triggerEvent").truthy() || axisModel.get("tooltip").get("show").truthy())
    }
}

fn resetCfgDetermined(
    axisModel: &ComponentModel,
    shared: &AxisBuilderSharedContext,
    raw: AxisBuilderCfg,
) -> (AxisBuilderCfgDetermined, El) {
    // Default value
    let axisName = raw.axisName.clone().or(axisModel.get("name"));

    let mut nameMoveOverlapOption = axisModel.get("nameMoveOverlap");
    if nameMoveOverlapOption.is_nullish() || nameMoveOverlapOption.is("auto") {
        nameMoveOverlapOption = raw.defaultNameMoveOverlap.unwrap_or(true).into();
    }

    let cfg = AxisBuilderCfgDetermined {
        rotation: raw.rotation,

        nameDirection: raw.nameDirection.unwrap_or(1.0),
        tickDirection: raw.tickDirection.unwrap_or(1.0),
        labelDirection: raw.labelDirection.unwrap_or(1.0),

        labelOffset: raw.labelOffset.unwrap_or(0.0),

        shouldNameMoveOverlap: hasAxisName(&axisName) && nameMoveOverlapOption.truthy(),
        axisName,
        nameLocation: axisModel.get("nameLocation").or("end"),
        optionHideOverlap: axisModel.get(["axisLabel", "hideOverlap"]),
        showMinorTicks: axisModel.get(["minorTick", "show"]).truthy(),
        raw,
    };

    // FIXME Not use a separate text group?
    let transformGroup = Group::new();
    {
        let mut transform = transformGroup.tfMut();
        [transform.x, transform.y] = cfg.raw.position;
        transform.rotation = cfg.rotation;
    }
    transformGroup.updateTransform();

    let record = shared.ensureRecord(axisModel);
    let mut record = record.borrow_mut();
    record.transGroup = Some(transformGroup.clone());
    record.dirVec = Point::new((-cfg.rotation).cos(), (-cfg.rotation).sin());
    (cfg, transformGroup)
}

/// The parameters of an `AxisElementsBuilder`
struct Builders<'a> {
    cfg: &'a AxisBuilderCfgDetermined,
    local: &'a mut AxisBuilderLocalContext,
    shared: &'a AxisBuilderSharedContext,
    axisModel: &'a Rc<ComponentModel>,
    api: &'a Api,
    group: &'a El,
    transformGroup: &'a El,
    extraParams: AxisBuilderBuildExtraParams,
}

impl Builders<'_> {
    /// Sorted by dependency order.
    fn build(mut self, axisPartNameMap: AxisBuilderAxisPartMap) {
        if axisPartNameMap.axisLine {
            self.axisLine();
        }
        if axisPartNameMap.axisTickLabelEstimate {
            self.axisTickLabelEstimate();
        }
        if axisPartNameMap.axisTickLabelDetermine {
            self.axisTickLabelDetermine();
        }
        if axisPartNameMap.axisName {
            self.axisName();
        }
    }

    fn axisLine(&mut self) {
        let Builders { cfg, axisModel, group, transformGroup, .. } = *self;

        let shown = axisModel.get(["axisLine", "show"]);
        let shown = if shown.is("auto") { cfg.raw.axisLineAutoShow.unwrap_or(true) } else { shown.truthy() };
        let Some(axis) = axisModel.axis().filter(|_| shown) else { return };

        let extent = axis.getExtent();

        let matrix = transformGroup.transform();
        let mut pt1 = [extent[0], 0.0];
        let mut pt2 = [extent[1], 0.0];
        let inverse = pt1[0] > pt2[0];
        if let Some(matrix) = &matrix {
            pt1 = v2ApplyTransform(pt1, matrix);
            pt2 = v2ApplyTransform(pt2, matrix);
        }

        let mut lineStyle = obj! { lineCap: "round" };
        lineStyle.extend(&axisModel.getModel(["axisLine", "lineStyle"]).getLineStyle(&[]));

        // upstream: `pathBaseProp`
        let withBaseProp = |line: El| {
            if let Some(path) = line.asPath() {
                path.strokeContainThreshold.set(cfg.raw.strokeContainThreshold.filter(|n| *n != 0.0).unwrap_or(5.0));
            }
            line.z2.set(1.0);
            line
        };

        let hasBreakLine = axisModel.get(["axisLine", "breakLine"]).truthy() && hasBreaks(&axis.scale);
        if let Some(axisBreakHelper) = getAxisBreakHelper().filter(|_| hasBreakLine) {
            let createSegment = |[x1, y1, x2, y2]: [f64; 4]| {
                let line = Path::new(LineShape { x1, y1, x2, y2, ..Default::default() });
                line.setStyle(&lineStyle);
                line.silent.set(true);
                withBaseProp(line)
            };
            let lineWidth = lineStyle.at("lineWidth").to_number();
            (axisBreakHelper.buildAxisBreakLine)(axisModel, group, transformGroup, lineWidth, &createSegment);
        } else {
            let line = withBaseProp(createLine(pt1, pt2, lineStyle.clone()));
            line.anid.replace(Some("line".into()));
            group.add(&line);
        }

        let arrows = axisModel.get(["axisLine", "symbol"]);

        if !arrows.is_nullish() {
            let arrowSize = axisModel.get(["axisLine", "symbolSize"]);

            // Use the same arrow for start and end point
            let arrows = if arrows.is_array() { [arrows.at(0).clone(), arrows.at(1).clone()] } else { [arrows.clone(), arrows] };
            // Use the same size for width and height
            let arrowSize = if arrowSize.is_array() { [arrowSize.at(0), arrowSize.at(1)] } else { [&arrowSize; 2] };
            let arrowSize = arrowSize.map(Value::to_number);

            let arrowOffset = normalizeSymbolOffset(&axisModel.get(["axisLine", "symbolOffset"]).or_falsy(0.0), arrowSize)
                .unwrap_or_default();

            let [symbolWidth, symbolHeight] = arrowSize;

            let length =
                ((pt1[0] - pt2[0]) * (pt1[0] - pt2[0]) + (pt1[1] - pt2[1]) * (pt1[1] - pt2[1])).sqrt();
            let points = [
                (cfg.rotation + PI / 2.0, arrowOffset[0], 0.0),
                (cfg.rotation - PI / 2.0, arrowOffset[1], length),
            ];
            for ((rotate, offset, pointR), arrow) in points.into_iter().zip(&arrows) {
                let Some(arrow) = arrow.as_str().filter(|arrow| *arrow != "none") else { continue };
                let symbol = createSymbol(
                    arrow,
                    -symbolWidth / 2.0,
                    -symbolHeight / 2.0,
                    symbolWidth,
                    symbolHeight,
                    lineStyle.at("stroke"),
                    true,
                );

                // Calculate arrow position with offset
                let r = pointR + offset;

                let pt = if inverse { pt2 } else { pt1 };
                {
                    let mut transform = symbol.tfMut();
                    transform.rotation = rotate;
                    transform.x = pt[0] + r * cfg.rotation.cos();
                    transform.y = pt[1] - r * cfg.rotation.sin();
                }
                symbol.silent.set(true);
                symbol.z2.set(11.0);
                group.add(&symbol);
            }
        }
    }

    /// \[CAUTION] This method can be called multiple times, following the change due to `resetCfg` called
    ///  in size measurement. Thus this method should be idempotent, and should be performant.
    fn axisTickLabelEstimate(&mut self) {
        let needCallLayout = self.dealLastTickLabelResultReusable();
        if needCallLayout {
            self.layOutAxisTickLabel(AxisTickLabelComputingKind::Estimate);
        }
    }

    /// Finish axis tick label build.
    /// Can be only called once.
    fn axisTickLabelDetermine(&mut self) {
        let needCallLayout = self.dealLastTickLabelResultReusable();
        if needCallLayout {
            self.layOutAxisTickLabel(AxisTickLabelComputingKind::Determine);
        }
        let ticksEls = self.buildAxisMajorTicks();
        let labelLayoutList = self.local.label.as_ref().map_or(&[][..], |label| &label.labelLayoutList);
        syncLabelIgnoreToMajorTicks(self.cfg, labelLayoutList, &ticksEls);

        self.buildAxisMinorTicks();
    }

    /// \[CAUTION] This method can be called multiple times, following the change due to `resetCfg` called
    ///  in size measurement. Thus this method should be idempotent, and should be performant.
    fn axisName(&mut self) {
        let Builders { cfg, axisModel, group, transformGroup, shared, extraParams, .. } = *self;
        let sharedRecord = shared.ensureRecord(axisModel);

        // Remove the existing name result created in estimation phase.
        if let Some(nameEl) = self.local.nameEl.take() {
            group.remove(&nameEl);
            let mut sharedRecord = sharedRecord.borrow_mut();
            sharedRecord.nameLayout = None;
            sharedRecord.nameLocation = Value::Null;
        }

        let name = &cfg.axisName;
        let Some(axis) = axisModel.axis().filter(|_| hasAxisName(name)) else { return };

        let nameLocation = &cfg.nameLocation;
        let nameDirection = cfg.nameDirection;
        let textStyleModel = axisModel.getModel("nameTextStyle");
        let gap = axisModel.get("nameGap").or_falsy(0.0).to_number();

        let extent = axis.getExtent();
        let gapStartEndSignal = if axis.inverse.get() { -1.0 } else { 1.0 };
        let mut pos = Point::default();
        let mut nameMoveDirVec = Point::default();
        if nameLocation.is("start") {
            pos.x = extent[0] - gapStartEndSignal * gap;
            nameMoveDirVec.x = -gapStartEndSignal;
        } else if nameLocation.is("end") {
            pos.x = extent[1] + gapStartEndSignal * gap;
            nameMoveDirVec.x = gapStartEndSignal;
        } else {
            // 'middle' or 'center'
            pos.x = (extent[0] + extent[1]) / 2.0;
            pos.y = cfg.labelOffset + nameDirection * gap;
            nameMoveDirVec.y = nameDirection;
        }
        let mt = matrixUtil::rotate(&matrixUtil::create(), cfg.rotation, [0.0, 0.0]);
        let nameMoveDirVec = nameMoveDirVec.transform(&mt);

        // To radian.
        let nameRotation =
            Some(axisModel.get("nameRotate")).filter(|r| !r.is_nullish()).map(|r| r.to_number() * PI / 180.0);

        let labelLayout;
        let mut axisNameAvailableWidth = None;

        if isNameLocationCenter(nameLocation) {
            labelLayout = AxisBuilder::innerTextLayout(
                cfg.rotation,
                nameRotation.unwrap_or(cfg.rotation), // Adapt to axis.
                nameDirection,
            );
        } else {
            labelLayout = endTextLayout(cfg.rotation, nameLocation, nameRotation.unwrap_or(0.0), extent);

            axisNameAvailableWidth = cfg
                .raw
                .axisNameAvailableWidth
                .map(|width| (width / labelLayout.rotation.sin()).abs())
                .filter(|width| width.is_finite());
        }

        let textFont = textStyleModel.getFont();

        let truncateOpt = axisModel.getIgnoreParent("nameTruncate");
        let ellipsis = truncateOpt.get("ellipsis");
        let maxWidth = Value::from(cfg.raw.nameTruncateMaxWidth)
            .or(truncateOpt.get("maxWidth").clone())
            .or(Value::from(axisNameAvailableWidth));

        let textStyle = obj! {
            text: name.clone(),
            font: textFont,
            overflow: "truncate",
            width: maxWidth,
            ellipsis: ellipsis.clone(),
            fill: textStyleModel.getTextColor(false).or_falsy(axisModel.get(["axisLine", "lineStyle", "color"])),
            align: textStyleModel.get("align").or_falsy(labelLayout.textAlign),
            verticalAlign: textStyleModel.get("verticalAlign").or_falsy(labelLayout.textVerticalAlign)
        };
        let textEl =
            ZRText::new(createTextStyle(&textStyleModel, Some(&textStyle), &TextCommonParams::default(), false, false));
        {
            let mut transform = textEl.tfMut();
            transform.x = pos.x;
            transform.y = pos.y;
            transform.rotation = labelLayout.rotation;
        }
        textEl.silent.set(AxisBuilder::isLabelSilent(axisModel));
        textEl.z2.set(1.0);

        setTooltipConfig(&textEl, axisModel, &name.to_js_string().into(), undefined(), None);

        // Id for animation
        textEl.anid.replace(Some("name".into()));

        if axisModel.get("triggerEvent").truthy() {
            let mut eventData = AxisBuilder::makeAxisEventDataBase(axisModel);
            eventData.set("targetType", "axisName");
            eventData.set("name", name.clone());
            getECData(&textEl).borrow_mut().eventData = Some(eventData);
        }

        transformGroup.add(&textEl);
        textEl.updateTransform();

        self.local.nameEl = Some(textEl.clone());
        let marginLevels = if isNameLocationCenter(nameLocation) {
            // Make axis name visually far from axis labels.
            // (but not too aggressive, consider multiple small charts)
            DEFAULT_CENTER_NAME_MARGIN_LEVELS
        } else {
            // top/button margin is set to `0` to inserted the xAxis name into the indention
            // above the axis labels to save space. (see example below.)
            DEFAULT_ENDS_NAME_MARGIN_LEVELS
        };
        let mut nameLayout = LabelLayoutData::new(LabelLayoutBase {
            priority: textEl.z2.get(),
            defaultAttr: LabelDefaultAttr { ignore: textEl.ignore.get(), labelGuideIgnore: false },
            marginDefault: Some(marginLevels[extraParams.nameMarginLevel]),
            ..LabelLayoutBase::new(&textEl)
        });
        ensureLabelLayoutWithGeometry(&mut nameLayout);
        group.add(&textEl);

        textEl.decomposeTransform();

        if cfg.shouldNameMoveOverlap {
            let record = sharedRecord.borrow();
            (shared.resolveAxisNameOverlap)(cfg, shared, axisModel, &mut nameLayout, nameMoveDirVec, &record);
        }
        let mut sharedRecord = sharedRecord.borrow_mut();
        sharedRecord.nameLayout = Some(nameLayout);
        sharedRecord.nameLocation = nameLocation.clone();
    }

    fn layOutAxisTickLabel(&mut self, kind: AxisTickLabelComputingKind) {
        if self.local.label.is_none() {
            self.local.label = Some(self.buildAxisLabel(kind));
        }
        let Builders { cfg, axisModel, transformGroup, shared, .. } = *self;
        let Some(AxisLabelBuildResult { labelLayoutList, .. }) = &mut self.local.label else { return };

        updateAxisLabelChangableProps(cfg, axisModel, labelLayoutList, transformGroup);

        adjustBreakLabels(axisModel, cfg.rotation, labelLayoutList);

        fixMinMaxLabelShow(axisModel, labelLayoutList, &cfg.optionHideOverlap);

        if cfg.optionHideOverlap.truthy() {
            // This bit fixes the label overlap issue for the time chart.
            // See https://github.com/apache/echarts/issues/14266 for more.
            //
            // Filter the already ignored labels by the previous overlap resolving methods.
            let mut shown: Vec<LabelLayoutData> =
                labelLayoutList.iter().filter(|layout| !layout.base.label.ignore.get()).cloned().collect();
            hideOverlap(&mut shown);
        }

        // Always call it even this axis has no name, since it serves in overlapping detection
        // and grid outerBounds on other axis.
        resetOverlapRecordToShared(cfg, shared, axisModel, labelLayoutList);
    }

    fn buildAxisMajorTicks(&self) -> Vec<El> {
        let Builders { cfg, axisModel, group, transformGroup, .. } = *self;

        let tickModel = axisModel.getModel("axisTick");

        let shown = tickModel.get("show");
        let shown = if shown.is("auto") { cfg.raw.axisTickAutoShow.unwrap_or(true) } else { shown.truthy() };
        let Some(axis) = axisModel.axis().filter(|axis| shown && !axis.scale.isBlank()) else {
            return Vec::new();
        };

        let lineStyleModel = tickModel.getModel("lineStyle");
        let tickEndCoord = cfg.tickDirection * tickModel.get("length").to_number();

        let ticksCoords = axis.getTicksCoords(None);

        let mut lineStyle = lineStyleModel.getLineStyle(&[]);
        lineStyle.defaults(&obj! { stroke: axisModel.get(["axisLine", "lineStyle", "color"]) });
        let ticksEls = createTicks(&ticksCoords, transformGroup.transform().as_ref(), tickEndCoord, &lineStyle, "ticks");

        for tickEl in &ticksEls {
            group.add(tickEl);
        }

        ticksEls
    }

    fn buildAxisMinorTicks(&self) {
        let Builders { cfg, axisModel, group, transformGroup, .. } = *self;

        let minorTickModel = axisModel.getModel("minorTick");

        let Some(axis) = axisModel.axis().filter(|axis| cfg.showMinorTicks && !axis.scale.isBlank()) else { return };

        let minorTicksCoords = axis.getMinorTicksCoords();
        if minorTicksCoords.is_empty() {
            return;
        }

        let lineStyleModel = minorTickModel.getModel("lineStyle");
        let tickEndCoord = cfg.tickDirection * minorTickModel.get("length").to_number();

        let mut minorTickLineStyle = lineStyleModel.getLineStyle(&[]);
        minorTickLineStyle.defaults(&axisModel.getModel("axisTick").getLineStyle(&[]));
        minorTickLineStyle.defaults(&obj! { stroke: axisModel.get(["axisLine", "lineStyle", "color"]) });

        for (i, minorTicksCoords) in minorTicksCoords.iter().enumerate() {
            let transform = transformGroup.transform();
            let anidPrefix = format!("minorticks_{i}");
            for el in createTicks(minorTicksCoords, transform.as_ref(), tickEndCoord, &minorTickLineStyle, &anidPrefix) {
                group.add(&el);
            }
        }
    }

    /// Return whether need to call `layOutAxisTickLabel` again.
    fn dealLastTickLabelResultReusable(&mut self) -> bool {
        if let Some(label) = &self.local.label {
            let noPxChangeTryDetermine = label.axisLabelsCreationContext.noPxChangeTryDetermine.borrow();
            if self.extraParams.noPxChange {
                let canDetermine = noPxChangeTryDetermine.iter().all(|determine| determine());
                if canDetermine {
                    return false;
                }
            }
            if !noPxChangeTryDetermine.is_empty() {
                drop(noPxChangeTryDetermine);
                // Remove the result of `buildAxisLabel`
                self.group.remove(&label.labelGroup);
                self.local.label = None;
            }
        }
        true
    }

    fn buildAxisLabel(&self, kind: AxisTickLabelComputingKind) -> AxisLabelBuildResult {
        let Builders { cfg, axisModel, api, group, .. } = *self;
        let show = cfg.raw.axisLabelShow.unwrap_or_else(|| axisModel.get(["axisLabel", "show"]).truthy());
        let labelGroup = Group::new();
        group.add(&labelGroup);
        let axisLabelsCreationContext = AxisLabelsComputingContext::new(kind);

        let Some(axis) = axisModel.axis().filter(|axis| show && !axis.scale.isBlank()) else {
            return AxisLabelBuildResult { labelLayoutList: Vec::new(), labelGroup, axisLabelsCreationContext };
        };

        let labelModel = axisModel.getModel("axisLabel");
        let labels = axis.getViewLabels(Some(&axisLabelsCreationContext));

        // Special label rotate.
        let labelRotation =
            cfg.raw.labelRotate.clone().or(labelModel.get("rotate")).or_falsy(0.0).to_number() * PI / 180.0;

        let labelLayout = AxisBuilder::innerTextLayout(cfg.rotation, labelRotation, cfg.labelDirection);
        // `axisModel.getCategories(true)`
        let rawCategoryData =
            if axisModel.option().get("type").is("category") { axisModel.option().get("data").clone() } else { Value::Null };

        let mut labelLayoutList: Vec<LabelLayoutData> = Vec::with_capacity(labels.len());
        let triggerEvent = axisModel.get("triggerEvent").truthy();
        let silent = AxisBuilder::isLabelSilent(axisModel);
        let axisLineColor = axisModel.get(["axisLine", "lineStyle", "color"]);

        for (index, labelItem) in labels.iter().enumerate() {
            let labelItemTick = &labelItem.tick;
            let formattedLabel = &labelItem.formattedLabel;
            let rawLabel = &labelItem.rawLabel;

            let mut itemLabelModel = labelModel.clone();
            let tickValue = getTickValueOutermost(&axis.scale, labelItemTick);
            if rawCategoryData.is_array() && tickValue >= 0.0 {
                let textStyle = rawCategoryData.at(tickValue as usize).get("textStyle");
                if textStyle.truthy() {
                    itemLabelModel =
                        Model::new(textStyle.clone(), Some(labelModel.clone()), Rc::downgrade(&axisModel.ecModel()));
                }
            }

            let textColor = itemLabelModel.getTextColor(false).or_falsy(axisLineColor.clone());

            let ownValue = |key: &str| itemLabelModel.getShallowIgnoreParent(key, true);
            // The first and the last label can have their own alignment.
            let ofIndex = |value: Value, minKey: &str, maxKey: &str| match index {
                0 => ownValue(minKey).or(value),
                _ if index == labels.len() - 1 => ownValue(maxKey).or(value),
                _ => value,
            };

            let align = ownValue("align").or_falsy(labelLayout.textAlign);
            let align = ofIndex(align, "alignMinLabel", "alignMaxLabel");

            let verticalAlign =
                ownValue("verticalAlign").or_falsy(ownValue("baseline")).or_falsy(labelLayout.textVerticalAlign);
            let verticalAlign = ofIndex(verticalAlign, "verticalAlignMinLabel", "verticalAlignMaxLabel");
            let z2 = 10.0 + labelItemTick.time.as_ref().map_or(0.0, |time| time.level as f64);

            let fill = match &textColor {
                Value::Func(textColor) => {
                    // (1) In category axis with data zoom, tick is not the original
                    // index of axis.data. So tick should not be exposed to user
                    // in category axis.
                    // (2) Compatible with previous version, which always use formatted label as
                    // input. But in interval scale the formatted label is like '223,445', which
                    // maked user replace ','. So we modify it to return original val but remain
                    // it as 'string' to avoid error in replacing.
                    let value = match axis.type_ {
                        "category" => rawLabel.clone().into(),
                        "value" => num_to_string(tickValue).into(),
                        _ => Value::from(tickValue),
                    };
                    (textColor.0)(&[value, index.into()])
                }
                _ => textColor,
            };
            let textStyle =
                obj! { text: formattedLabel.clone(), align: align, verticalAlign: verticalAlign, fill: fill };

            // --- transform props start ---
            // All of the transform props MUST not be set here, but should be set in
            // `updateAxisLabelChangableProps`, because they may change in estimation,
            // and need to calculate based on global coord sys by `decomposeTransform`.
            // --- transform props end ---
            let textEl =
                ZRText::new(createTextStyle(&itemLabelModel, Some(&textStyle), &TextCommonParams::default(), false, false));
            textEl.silent.set(silent);
            textEl.z2.set(z2);

            textEl.anid.replace(Some(format!("label_{}", num_to_string(tickValue)).into()));

            textEl.setInner(Rc::new(LabelInner { labelInfo: labelItem.clone(), layoutRotation: labelLayout.rotation }));

            let isTruncated = {
                let textEl = Rc::downgrade(&textEl);
                Value::func(move |_| {
                    let textEl = textEl.upgrade();
                    textEl.as_ref().and_then(|el| el.asText()).is_some_and(|text| text.isTruncated.get()).into()
                })
            };
            let formatterParamsExtra = obj! { isTruncated: isTruncated, value: rawLabel.clone(), tickIndex: index };
            setTooltipConfig(&textEl, axisModel, formattedLabel, undefined(), Some(&formatterParamsExtra));

            // Pack data for mouse event
            if triggerEvent {
                let mut eventData = AxisBuilder::makeAxisEventDataBase(axisModel);
                eventData.set("targetType", "axisLabel");
                eventData.set("value", rawLabel.clone());
                eventData.set("tickIndex", index);
                if let Some(vBreak) = &labelItemTick.break_ {
                    let brk = obj! { start: vBreak.parsedBreak.vmin, end: vBreak.parsedBreak.vmax };
                    eventData.set("break", brk);
                }
                if axis.type_ == "category" {
                    eventData.set("dataIndex", tickValue);
                }

                getECData(&textEl).borrow_mut().eventData = Some(eventData);

                if let Some(vBreak) = &labelItemTick.break_ {
                    addBreakEventHandler(axisModel, api, &textEl, vBreak);
                }
            }

            labelGroup.add(&textEl);
            labelLayoutList.push(LabelLayoutData::new(LabelLayoutBase {
                priority: z2,
                defaultAttr: LabelDefaultAttr { ignore: textEl.ignore.get(), labelGuideIgnore: false },
                ..LabelLayoutBase::new(&textEl)
            }));
        }

        // Make break labels be highest priority.
        let z2s = || labelLayoutList.iter().map(|layout| layout.base.priority);
        let z2Range = z2s().fold(f64::NEG_INFINITY, f64::max) - z2s().fold(f64::INFINITY, f64::min);
        for (labelItem, layout) in labels.iter().zip(&mut labelLayoutList) {
            if labelItem.tick.break_.is_some() {
                layout.base.priority += z2Range + 1.0;
            }
        }

        AxisLabelBuildResult { labelLayoutList, labelGroup, axisLabelsCreationContext }
    }
}

fn endTextLayout(rotation: f64, textPosition: &Value, textRotate: f64, extent: [f64; 2]) -> TextLayout {
    let rotationDiff = remRadian(textRotate - rotation);
    let textAlign;
    let textVerticalAlign;
    let inverse = extent[0] > extent[1];
    let onLeft = textPosition.is("start") != inverse;

    if isRadianAroundZero(rotationDiff - PI / 2.0) {
        textVerticalAlign = if onLeft { "bottom" } else { "top" };
        textAlign = "center";
    } else if isRadianAroundZero(rotationDiff - PI * 1.5) {
        textVerticalAlign = if onLeft { "top" } else { "bottom" };
        textAlign = "center";
    } else {
        textVerticalAlign = "middle";
        textAlign = if (rotationDiff < PI * 1.5 && rotationDiff > PI / 2.0) == onLeft { "left" } else { "right" };
    }

    TextLayout { rotation: rotationDiff, textAlign, textVerticalAlign }
}

/// Assume `labelLayoutList` has no `label.ignore: true`.
/// Assume `labelLayoutList` have been sorted by value ascending order.
fn fixMinMaxLabelShow(axisModel: &ComponentModel, labelLayoutList: &mut [LabelLayoutData], optionHideOverlap: &Value) {
    let Some(axis) = axisModel.axis() else { return };
    let customValuesOption = axisModel.get(["axisLabel", "customValues"]);

    if shouldShowAllLabels(&axis) {
        return;
    }

    // FIXME
    // Have not consider onBand yet, where tick els is more than label els.
    // Assert no ignore in labels.

    let labelsLen = labelLayoutList.len();
    let mut deal = |showMinMaxLabelOption: Value, outmostLabelIdx: usize, innerLabelIdx: usize| {
        ensureLabelLayoutWithGeometry(&mut labelLayoutList[outmostLabelIdx]);
        ensureLabelLayoutWithGeometry(&mut labelLayoutList[innerLabelIdx]);
        let outmostLabelLayout = &labelLayoutList[outmostLabelIdx];
        let innerLabelLayout = &labelLayoutList[innerLabelIdx];
        let scale = &axis.scale;
        if showMinMaxLabelOption.is_nullish() {
            if !optionHideOverlap.truthy() && customValuesOption.truthy() {
                // In this case, users are unlikely to expect labels to be hidden.
                return;
            }
            let inner = outmostLabelLayout.base.label.tryInner::<LabelInner>();
            if inner.is_some_and(|inner| {
                let tick = &inner.labelInfo.tick;
                // TimeScale does not expand extent to "nice", so eliminate labels that are not nice.
                (isTimeScale(scale) && tick.notNice)
                    // Category axis does not expect tick that out of axisLabel.internal to be displayed
                    // unless required.
                    || (isOrdinalScale(scale) && tick.offInterval)
            }) {
                ignoreEl(&outmostLabelLayout.base.label);
                return;
            }
        }

        if showMinMaxLabelOption.as_bool() == Some(false) || outmostLabelLayout.base.suggestIgnore {
            ignoreEl(&outmostLabelLayout.base.label);
            return;
        }
        if innerLabelLayout.base.suggestIgnore {
            ignoreEl(&innerLabelLayout.base.label);
            return;
        }
        // PENDING: Originally we thought `optionHideOverlap === false` means do not hide anything,
        //  since currently the bounding rect of text might not accurate enough and might slightly bigger,
        //  which causes false positive. But `optionHideOverlap: null/undfined` is falsy and likely
        //  be treated as false.

        // In most fonts the glyph does not reach the boundary of the bounding rect.
        // This is needed to avoid too aggressive to hide two elements that meet at the edge
        // due to compact layout by the same bounding rect or OBB.
        let opt = BoundingRectIntersectOpt { touchThreshold: Some(0.1), ..Default::default() };
        // This treatment is for backward compatibility. And `!optionHideOverlap` implies that
        // the user accepts the visual touch between adjacent labels, thus "hide min/max label"
        // should be conservative, since the space might be sufficient in this case.
        let intersects = if !optionHideOverlap.truthy() {
            // Make a copy to apply `ignoreMargin`.
            let withoutMargin = |layout: &LabelLayoutData| {
                newLabelLayoutWithGeometry(LabelLayoutBase { marginForce: Some([Some(0.0); 4]), ..layout.base.clone() })
            };
            let [outmost, inner] = [outmostLabelLayout, innerLabelLayout].map(withoutMargin);
            labelIntersect(&outmost.geometry, &inner.geometry, None, &opt)
        } else {
            labelIntersect(&outmostLabelLayout.geometry, &innerLabelLayout.geometry, None, &opt)
        };
        if intersects {
            if showMinMaxLabelOption.truthy() {
                ignoreEl(&innerLabelLayout.base.label);
            } else {
                ignoreEl(&outmostLabelLayout.base.label);
            }
        }
    };

    // If min or max are user set, we need to check
    // If the tick on min(max) are overlap on their neighbour tick
    // If they are overlapped, we need to hide the min(max) tick label
    if labelsLen >= 2 {
        deal(axisModel.get(["axisLabel", "showMinLabel"]), 0, 1);
        deal(axisModel.get(["axisLabel", "showMaxLabel"]), labelsLen - 1, labelsLen - 2);
    }
}

// Under default settings, it is visually odd to display a tick without its label,
// since ticks extend from axis line towards labels and serve as visual guide.
// PENDING: Is there opposite cases?
fn syncLabelIgnoreToMajorTicks(cfg: &AxisBuilderCfgDetermined, labelLayoutList: &[LabelLayoutData], tickEls: &[El]) {
    if cfg.showMinorTicks {
        // It probably unreasonable to hide major ticks when show minor ticks.
        return;
    }
    for labelLayout in labelLayoutList.iter().filter(|layout| layout.base.label.ignore.get()) {
        let Some(labelInner) = labelLayout.base.label.tryInner::<LabelInner>() else { continue };
        // Assume small array, linear search is fine for performance.
        // PENDING: measure?
        let tickEl = tickEls.iter().find(|tickEl| {
            tickEl
                .tryInner::<TickInner>()
                .is_some_and(|tickInner| !tickInner.onBand && tickInner.tickValue == labelInner.labelInfo.tick.value)
        });
        if let Some(tickEl) = tickEl {
            ignoreEl(tickEl);
        }
    }
}

fn ignoreEl(el: &El) {
    el.ignore.set(true);
}

/// A silent line that is not blurred by the pixel grid
///
/// upstream: `new graphic.Line`, `graphic.subPixelOptimizeLine`
pub(super) fn createLine(pt1: [f64; 2], pt2: [f64; 2], style: Object) -> El {
    // (The default line width counts if the style has none.)
    let lineWidth = style.at("lineWidth").clone().or(1.0).to_number();
    let [x1, y1, x2, y2] = subPixelOptimizeLine([pt1[0], pt1[1], pt2[0], pt2[1]], lineWidth);
    let line = Path::new(LineShape { x1, y1, x2, y2, ..Default::default() });
    line.setStyle(&style);
    line.silent.set(true);
    line
}

fn createTicks(
    ticksCoords: &[AxisTickCoord],
    tickTransform: Option<&MatrixArray>,
    tickEndCoord: f64,
    tickLineStyle: &Object,
    anidPrefix: &str,
) -> Vec<El> {
    ticksCoords
        .iter()
        .map(|tick| {
            let mut pt1 = [tick.coord, 0.0];
            let mut pt2 = [tick.coord, tickEndCoord];

            if let Some(tickTransform) = tickTransform {
                pt1 = v2ApplyTransform(pt1, tickTransform);
                pt2 = v2ApplyTransform(pt2, tickTransform);
            }
            // Tick line, Not use group transform to have better line draw
            let tickEl = createLine(pt1, pt2, tickLineStyle.clone());
            tickEl.z2.set(2.0);
            if let Some(path) = tickEl.asPath() {
                path.autoBatch.set(true);
            }
            tickEl.anid.replace(Some(format!("{anidPrefix}_{}", num_to_string(tick.tickValue)).into()));
            tickEl.setInner(Rc::new(TickInner { onBand: tick.onBand, tickValue: tick.tickValue }));
            tickEl
        })
        .collect()
}

fn updateAxisLabelChangableProps(
    cfg: &AxisBuilderCfgDetermined,
    axisModel: &ComponentModel,
    labelLayoutList: &mut [LabelLayoutData],
    transformGroup: &El,
) {
    let Some(axis) = axisModel.axis() else { return };
    let labelMargin = axisModel.get(["axisLabel", "margin"]).to_number();
    let transform = transformGroup.transform();
    for layout in labelLayoutList {
        ensureLabelLayoutWithGeometry(layout);
        let labelEl = layout.base.label.clone();
        let Some(inner) = labelEl.tryInner::<LabelInner>() else { continue };

        // See the comment in `suggestIgnore`.
        layout.base.suggestIgnore = labelEl.ignore.get();
        // Currently no `ignore:true` is set in `buildAxisLabel`
        // But `ignore:true` may be set subsequently for overlap handling, thus reset it here.
        labelEl.ignore.set(false);

        let mut tmpLayoutEl = Transformable {
            x: axis.dataToCoord(getTickValueOutermost(&axis.scale, &inner.labelInfo.tick), false),
            y: cfg.labelOffset + cfg.labelDirection * labelMargin,
            rotation: inner.layoutRotation,
            ..Default::default()
        };
        tmpLayoutEl.updateTransform(transform.as_ref());
        tmpLayoutEl.decomposeTransform(None);

        labelEl.tfMut().copyTransform(&tmpLayoutEl);
        labelEl.markRedraw();

        setLabelLayoutDirty(layout);
        ensureLabelLayoutWithGeometry(layout);
    }
}

fn addBreakEventHandler(axisModel: &ComponentModel, api: &Api, textEl: &El, visualBreak: &VisualAxisBreak) {
    let Some(axis) = axisModel.axis() else { return };
    let payload = expandPayload(&axis.dim, axisModel.componentIndex, &visualBreak.parsedBreak);
    let api = api.clone();
    textEl.events.on("click", move |_| api.dispatchAction(payload.clone()));
}

fn adjustBreakLabels(axisModel: &ComponentModel, axisRotation: f64, labelLayoutList: &mut [LabelLayoutData]) {
    let (Some(scaleBreakHelper), Some(axisBreakHelper)) = (getScaleBreakHelper(), getAxisBreakHelper()) else { return };
    let breaks: Vec<_> = labelLayoutList
        .iter()
        .map(|layoutInfo| layoutInfo.base.label.tryInner::<LabelInner>()?.labelInfo.tick.break_.clone())
        .collect();
    let breakLabelIndexPairs = (scaleBreakHelper.retrieveAxisBreakPairs)(&breaks);
    let moveOverlap = axisModel.getIgnoreParent(["breakLabelLayout", "moveOverlap"]);
    if moveOverlap.as_bool() == Some(true) || moveOverlap.is("auto") {
        let inverse = axisModel.axis().is_some_and(|axis| axis.inverse.get());
        for idxPair in breakLabelIndexPairs {
            (axisBreakHelper.adjustBreakLabelPair)(inverse, axisRotation, labelLayoutList, idxPair);
        }
    }
}

fn hasAxisName(axisName: &Value) -> bool {
    axisName.truthy()
}

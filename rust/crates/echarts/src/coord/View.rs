// Ported from echarts/src/coord/View.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::{Object, Str, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::core::matrix::{self, MatrixArray};
use zrender::core::vector::applyTransform as vectorApplyTransform;
use zrender::core::{BoundingRect, Transformable, TRANSFORMABLE_PROPS};
use zrender::El;

use super::{CoordinateSystem, CoordinateSystemMaster};
use crate::animation::basicTransition::{updateProps, AnimatableModel};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::graphic::{decomposeTransform, payloadDisableAnimation};
use crate::util::model::ParsedModelFinder;
use crate::util::number::{isPositionSizeOptionPercent, parsePercent};

/// @tutorial [VIEW_COORD_SYS_ANIMATION]
///
///  Some VIEW_COORD_SYS may need to support roaming animation, which may be required when the original
///  inputs (such as `center/zoom/left/top/right/bottomwidth/height/etc.`) are changed via `setOption`.
///  Roaming animation requires strict visual alignment between VIEW_COORD_SYS itself (consider "geo map")
///  and its content (e.g., scatter series).
///  A logically correct implementation is probably applying animation to VIEW_COORD_SYS's inputs and
///  calculate VIEW_COORD_SYS's transformation and lay out its dependent series per frame via
///  `dispatchAction`-ish pattern. But this approach require more mechanism to be introduced and careful
///  refactoring.
///  Instead, we currently still follow the conventional implementation - create animation separately on
///  each element (typically via `graphic.updateProps`) . See VIEW_COORD_SYS_ANIMATION_PROPS_CONSTRAINT.
///
///  [VIEW_COORD_SYS_ANIMATION_PROPS_CONSTRAINT]:
///    The animation should only interpolate `x/y/scaleX/scaleY`, thereby ensuring visual alignment, even
///    though `MapDraw` applies animations only on a "VIEW_COORD_SYS_TRANS_ROAM" but scatter series applies
///    animation on a "VIEW_COORD_SYS_TRANS_OVERALL".
///    But this constraint must always be respected by all relevant components and series.
///
///  [VIEW_COORD_SYS_ANIMATION_INTERRUPTION]:
///    The animation should be able to be interrupted, such as when users roam it by mouse or touch.
///    When interrupted, `center` and `zoom` must be synchronized back to the VIEW_COORD_SYS and host models
///    (e.g., geo components or map series). Otherwise, a next `setOption` can cause unexpected result due to
///    the outdated `center` and `zoom`.
///    But see FIXME_VIEW_COORD_SYS_SYNC_BACK for some existing bugs.
///
///  [VIEW_COORD_SYS_UPDATE_FLOW]:
///    To avoid bidirectional flow, we consider the original inputs (center/zoom/dataRect/viewRect/etc.) as
///    the single source of truth, and always calculate transformations based on that.
///    - Roaming interactions ('pan'/'zoom') can trigger an update to the original inputs via
///      `dispatchAction({type: 'xxxRoam', ...})`.
///    - Roaming animation can synchronize back to the original inputs when interrupted.
///      See `syncBackEl`: It is zrender elements that are assigned with VIEW_COORD_SYS_TRANSFORMATION,
///      and may be modified outside, typically by animation.
///
/// @tutorial [VIEW_COORD_SYS_TRANSFORMATION]
///
///  @tutorial [VIEW_COORD_SYS_TRANS_RAW]
///    It is the transformation from `ViewInner['dataRect']` to `ViewInner['viewRect']`.
///    - ViewInner['dataRect']:
///      A rect in a source space (or say, data space).
///      The unit is defined by the source. For example,
///        - for geo source, the unit defined as lat/lng,
///        - for SVG source, the unit is the same as the width/height defined in SVG.
///        - for series.graph/series.tree/series.sankey, the unit defined as px directly.
///    - ViewInner['viewRect']:
///      A rect in the canvas pixel space.
///      For example, it can be ec option left/right/top/bottom/width/height of a component or series.
///    NOTICE:
///      - ViewInner['dataRect'] and ViewInner['viewRect'] affect the behavior when centerOption contains
///        absolute values. See VIEW_COORD_SYS_CENTER_ZOOM_DEFINITION .
///
///  @tutorial [VIEW_COORD_SYS_TRANS_ROAM]
///    It is built with respect to `RoamOptionMixin['center']` and `RoamOptionMixin['zoom']`.
///    [VIEW_COORD_SYS_CENTER_ZOOM_DEFINITION]:
///      {pxSpace} <-roamTrans- {viewRectSpace} <-rawTrans- {dataRectSpace} <-- ...
///                     |                                         |
///                 zoomOption                                centerOption
///      `RoamOptionMixin['center']` is a user specified point on the space of `ViewInner['dataRect']`,
///      which will be located to the center of `ViewInner['viewRect']`.
///      It can also be a percent value (e.g. '50%'), based on ViewInner['dataRect'].width/height` (since v6).
///      Under this definition, users can use '0%' to map the top-left of `ViewInner['dataRect']`
///      to the center of `ViewInner['viewRect']`.
///      NOTICE:
///        - `RoamOptionMixin['center']` is in a linear space regardless of `GeoCommonOptionMixin['projection']`
///        - Absolute values in centerOption may hardly have a rigorous meaningful definition if the layout
///          is auto-calculated, since users are unlikely to known the exact value of the bounding rect.
///          And it is affected by the settings of ViewInner['dataRect'] and ViewInner['viewRect'].
///          Therefore, percent centerOption is preferred.
///      Use cases:
///        geo and map series (`MapDraw`) use this transformation for roamming, since the source
///        has been converted with respect to VIEW_COORD_SYS_TRANS_RAW.
///
///  @tutorial [VIEW_COORD_SYS_TRANS_OVERALL]
///    This is the result of
///      `matrix_left_multiply(VIEW_COORD_SYS_TRANS_ROAM, VIEW_COORD_SYS_TRANS_RAW)`.
///    Use case:
///      sankey/tree/graph series use this transformation for roamming.
///
///  @tutorial [VIEW_COORD_SYS_TRANSFORMATION_FORMULA]
///    [Basic]:
///      {pxSpace} <-roamTrans- {viewRectSpace} <-rawTrans- {dataRectSpace} <-- ...
///      pxPoint = roamTrans * rawTrans * dataPoint
///      overallTrans = roamTrans * rawTrans
///    [e.g., geo case]:
///             pxPoint = roamTrans * (rawTrans * (projection * dataPoint))
///      Hence: pxPoint = group_syncBackType_ROAM * (rawTrans * (projection * dataPoint))
///      Hence: pxPoint = group_syncBackType_ROAM * rawTrans_projection_precalculated_point
///    [e.g., graph series case]:
///             pxPoint = (roamTrans * rawTrans) * upper_els
///      Hence: pxPoint = group_syncBackType_OVERALL * upper_els
///      (NOTE: upper_els can have their own transformations)
///
/// @see viewCoordSysCopyTrans for fetching transformations.
pub const VIEW_COORD_SYS_TRANS_RAW: usize = 0;
pub const VIEW_COORD_SYS_TRANS_ROAM: usize = 1;
pub const VIEW_COORD_SYS_TRANS_OVERALL: usize = 2;

pub const VIEW_COORD_SYS_TYPE: &str = "view";

pub const VIEW_COORD_SYS_DIMENSIONS: [&str; 2] = ["x", "y"];

/// [VIEW_COORD_SYS]
///
/// @final [NOTICE] Inheritance of this class is not recommended. Use composition instead.
///
/// upstream: `class View extends Transformable`; the private props of `ViewInner` are the private fields.
pub struct View {
    /// VIEW_COORD_SYS_TRANS_OVERALL has long been the View instance itself, see `legacyCopyOverallTrans`.
    transformable: RefCell<Transformable>,

    /// @see useLegacyViewCoordSysCenterBase. `[w, h]`
    lgCt: Cell<Option<[f64; 2]>>,
    // (`lgGeo`: a `Geo` is no `Transformable` here, so nobody can have read the overall transform from it.)
    invertY: bool,

    /// @see VIEW_COORD_SYS_CENTER_ZOOM_DEFINITION
    centerOption: RefCell<Value>,
    zoom: Cell<f64>,
    zoomLimit: RefCell<Value>,

    /// The index is `VIEW_COORD_SYS_TRANS_RAW`/`VIEW_COORD_SYS_TRANS_ROAM`/`VIEW_COORD_SYS_TRANS_OVERALL`.
    ///
    /// TRANSFORMABLE_PROPS on the returned transformable is ready to use.
    trans: [RefCell<Transformable>; 3],

    /// This is `transformableGetLocalTransform(viewInner.trans[VIEW_COORD_SYS_TRANS_RAW])`.
    /// It should follow each update of `viewInner.trans[VIEW_COORD_SYS_TRANS_RAW]`.
    mtRaw: Cell<MatrixArray>,
    /// This is the inverse matrix of `mtRaw`.
    mtRawInv: Cell<MatrixArray>,
    /// This is `transformableGetLocalTransform(viewInner.trans[VIEW_COORD_SYS_TRANS_OVERALL])`
    /// It should follow each update of `viewInner.trans[VIEW_COORD_SYS_TRANS_OVERALL]`.
    mtOverall: Cell<MatrixArray>,
    /// This is the inverse matrix of `mtOverall`.
    mtOverallInv: Cell<MatrixArray>,

    /// @see VIEW_COORD_SYS_TRANS_RAW
    dataRect: Cell<Option<BoundingRect>>,
    /// @see VIEW_COORD_SYS_TRANS_RAW
    viewRect: Cell<Option<BoundingRect>>,

    /// @see VIEW_COORD_SYS_ANIMATION
    syncBackEl: RefCell<Option<El>>,
    /// `VIEW_COORD_SYS_TRANS_ROAM` or `VIEW_COORD_SYS_TRANS_OVERALL`
    syncBackType: Cell<usize>,
}

impl View {
    pub fn new(invertY: bool, legacyCenterBase: Option<[f64; 2]>) -> Rc<View> {
        Rc::new(View {
            transformable: RefCell::default(),
            invertY,
            lgCt: Cell::new(legacyCenterBase),
            centerOption: RefCell::default(),
            zoom: Cell::new(1.0),
            zoomLimit: RefCell::default(),
            trans: <_>::default(),
            mtRaw: Cell::new(matrix::create()),
            mtRawInv: Cell::new(matrix::create()),
            mtOverall: Cell::new(matrix::create()),
            mtOverallInv: Cell::new(matrix::create()),
            dataRect: Cell::new(None),
            viewRect: Cell::new(None),
            syncBackEl: RefCell::default(),
            syncBackType: Cell::new(VIEW_COORD_SYS_TRANS_ROAM),
        })
    }

    /// The Transformable that the View is in upstream (VIEW_COORD_SYS_TRANS_OVERALL),
    /// see `legacyCopyOverallTrans`.
    pub fn tf(&self) -> std::cell::Ref<'_, Transformable> {
        self.transformable.borrow()
    }

    /// `View['transform']`
    pub fn transform(&self) -> MatrixArray {
        self.mtOverall.get()
    }

    /// @implements CoordinateSystem['getBoundingRect']
    /// @see VIEW_COORD_SYS_TRANS_RAW
    ///
    /// This is a rect in data space.
    /// For historicall reason, the name is `getBoundingRect` - preserve it for backward compatibility.
    pub fn getBoundingRect(&self) -> BoundingRect {
        viewCoordSysCopyBoundingRect(self)
    }

    /// @implements CoordinateSystem['getViewRect']
    /// @see VIEW_COORD_SYS_TRANS_RAW
    pub fn getViewRect(&self) -> BoundingRect {
        viewCoordSysCopyViewRect(self)
    }

    /// @implements CoordinateSystem['getRoamTransform']
    pub fn getRoamTransform(&self) -> MatrixArray {
        self.trans[VIEW_COORD_SYS_TRANS_ROAM].borrow().getLocalTransform()
    }

    pub fn dataToPoint(&self, data: [f64; 2], noRoam: bool) -> [f64; 2] {
        let transform = if noRoam { self.mtRaw.get() } else { self.mtOverall.get() };
        vectorApplyTransform(data, &transform)
    }

    pub fn pointToData(&self, point: [f64; 2]) -> [f64; 2] {
        vectorApplyTransform(point, &self.mtOverallInv.get())
    }

    fn viewContainPoint(&self, point: [f64; 2]) -> bool {
        let Some(mut rect) = self.dataRect.get() else { return false };
        rect.applyTransform(Some(&self.mtOverall.get()));
        rect.contain(point[0], point[1])
    }

    // getScalarScale() {
    //     // Use determinant square root of transform to multiply scalar
    //     let m = this.transform;
    //     let det = Math.sqrt(Math.abs(m[0] * m[3] - m[2] * m[1]));
    //     return det;
    // }
}

impl CoordinateSystemMaster for View {
    fn dimensions(&self) -> Vec<Str> {
        VIEW_COORD_SYS_DIMENSIONS.map(Str::from).to_vec()
    }

    fn convertToPixel(&self, _: &GlobalModel, finder: &ParsedModelFinder, value: &Value, _opt: &Value) -> Option<Value> {
        let coordSys = getCoordSys(finder)?;
        let value = value.as_array()?;
        let point = |index: usize| value.get(index).map_or(f64::NAN, Value::to_number);
        isSameView(&*coordSys, self)
            .then(|| self.dataToPoint([point(0), point(1)], false).into_iter().map(Value::from).collect::<Vec<_>>().into())
    }

    fn convertFromPixel(&self, _: &GlobalModel, finder: &ParsedModelFinder, pixel: &Value, _opt: &Value) -> Option<Value> {
        let coordSys = getCoordSys(finder)?;
        let pixel = pixel.as_array()?;
        let point = |index: usize| pixel.get(index).map_or(f64::NAN, Value::to_number);
        isSameView(&*coordSys, self)
            .then(|| self.pointToData([point(0), point(1)]).into_iter().map(Value::from).collect::<Vec<_>>().into())
    }

    fn containPoint(&self, point: [f64; 2]) -> bool {
        self.viewContainPoint(point)
    }
}

impl CoordinateSystem for View {
    fn type_(&self) -> &'static str {
        VIEW_COORD_SYS_TYPE
    }

    fn dimensions(&self) -> Vec<Str> {
        VIEW_COORD_SYS_DIMENSIONS.map(Str::from).to_vec()
    }

    fn dataToPoint(&self, data: &[Value], _clamp: bool) -> [f64; 2] {
        let point = |index: usize| data.get(index).map_or(f64::NAN, Value::to_number);
        self.dataToPoint([point(0), point(1)], false)
    }

    fn pointToData(&self, point: [f64; 2], _clamp: bool) -> Vec<f64> {
        self.pointToData(point).to_vec()
    }

    fn containPoint(&self, point: [f64; 2]) -> bool {
        self.viewContainPoint(point)
    }
}

/// Whether the coordinate system of the finder is this view
fn isSameView(coordSys: &dyn CoordinateSystem, view: &View) -> bool {
    (coordSys as *const dyn CoordinateSystem).cast::<()>() == (view as *const View).cast::<()>()
}

pub fn viewCoordSysCopyOverallMatrix(viewCoordSys: &View) -> MatrixArray {
    viewCoordSys.mtOverall.get()
}

pub fn viewCoordSysGetZoomOption(viewCoordSys: &View) -> f64 {
    viewCoordSys.zoom.get()
}

pub fn viewCoordSysCopyBoundingRect(viewCoordSys: &View) -> BoundingRect {
    viewCoordSys.dataRect.get().unwrap_or_default()
}

pub fn viewCoordSysCopyViewRect(viewCoordSys: &View) -> BoundingRect {
    viewCoordSys.viewRect.get().unwrap_or_default()
}

/// Copy from `ViewInner['trans']`.
///
/// `transKind`: `VIEW_COORD_SYS_TRANS_RAW`/`VIEW_COORD_SYS_TRANS_ROAM`/`VIEW_COORD_SYS_TRANS_OVERALL`
pub fn viewCoordSysCopyTrans(viewCoordSys: &View, transKind: usize) -> Transformable {
    let mut out = Transformable::default();
    out.copyTransform(&viewCoordSys.trans[transKind].borrow());
    out
}

fn viewCoordSysIsInputReady(viewInner: &View) -> bool {
    viewInner.dataRect.get().is_some() && viewInner.viewRect.get().is_some()
    // NOTE: Other parameters has default values. Only parameters
    // above are required to be input.
}

fn calcOverallTransFromSyncBackEl(viewInner: &View, syncBackEl: &Transformable, syncBackType: usize) -> Transformable {
    if syncBackType == VIEW_COORD_SYS_TRANS_ROAM {
        calcOverallTrans(&viewInner.trans[VIEW_COORD_SYS_TRANS_RAW].borrow(), syncBackEl)
    } else {
        let mut out = Transformable::default();
        out.copyTransform(syncBackEl);
        out
    }
}

fn calcRoamTransFromOverallTrans(viewInner: &View, overallTrans: &Transformable) -> Transformable {
    // Convert overallTrans to roamTrans. If update animation is applied to overallTrans,
    // we assume that rawTrans is changed instantly, and roamTrans takes that animation.
    // Formula:
    //  overallTrans = roamTrans * rawTrans
    //  overallTrans * invert(rawTrans) = roamTrans
    let tmpMtRTO = overallTrans.getLocalTransform();
    let tmpMtRTO = matrix::mul(&tmpMtRTO, &viewInner.mtRawInv.get());
    decomposeTransform(Some(&tmpMtRTO))
}

/// [NOTICE]
///  The definition of this center has always been irrelevant to some other series center like
///  'series-pie.center' - this center is a point in the space of `ViewInner['dataRect'].x/y`,
///  rather than canvas viewport, and the unit is not necessarily pixel (e.g., in geo case).
pub fn viewCoordSysSetRoamOptionFromModel(viewCoordSys: &View, hostModel: &ComponentModel) {
    let viewInner = viewCoordSys;
    viewInner.centerOption.replace(hostModel.getShallow("center"));
    let zoomLimit = hostModel.getShallow("scaleLimit");
    viewInner.zoomLimit.replace(zoomLimit.clone());
    let zoomOption = hostModel.getShallow("zoom");

    let zoom = clampByZoomLimit(zoomOption.or_falsy(1.0).to_number(), &zoomLimit);
    viewInner.zoom.set(if zoom != 0.0 && !zoom.is_nan() { zoom } else { 1.0 });

    if viewCoordSysIsInputReady(viewInner) {
        viewCoordSysUpdateTransform(viewInner);
    }
}

/// @see ViewInner['dataRect']
pub fn viewCoordSysSetBoundingRect(viewCoordSys: &View, x: f64, y: f64, width: f64, height: f64) {
    let viewInner = viewCoordSys;
    viewInner.dataRect.set(Some(BoundingRect::new(x, y, width, height)));
    if viewCoordSysIsInputReady(viewInner) {
        viewCoordSysUpdateTransform(viewInner);
    }
}

/// @see ViewInner['viewRect']
pub fn viewCoordSysSetViewRect(viewCoordSys: &View, x: f64, y: f64, width: f64, height: f64) {
    let viewInner = viewCoordSys;
    viewInner.viewRect.set(Some(BoundingRect::new(x, y, width, height)));
    if viewCoordSysIsInputReady(viewInner) {
        viewCoordSysUpdateTransform(viewInner);
    }
}

fn viewCoordSysUpdateTransform(viewInner: &View) {
    // The order matters.
    viewCoordSysUpdateRawTrans(viewInner);
    viewCoordSysUpdateRoamTrans(viewInner);
    viewCoordSysUpdateOverallTrans(viewInner);
}

fn viewCoordSysUpdateRawTrans(viewInner: &View) {
    let mut dataRect = viewInner.dataRect.get().expect("the input is ready");
    let viewRect = viewInner.viewRect.get().expect("the input is ready");

    let invertY = viewInner.invertY;

    if invertY {
        dataRect.y = -dataRect.y - dataRect.height;
    }

    let tmpMtURT = dataRect.calculateTransform(&viewRect);
    let mut rawTrans = decomposeTransform(Some(&tmpMtURT));

    if invertY {
        rawTrans.scaleY = -rawTrans.scaleY;
    }

    let mtRaw = rawTrans.getLocalTransform();
    viewInner.mtRaw.set(mtRaw);
    // The old one stays if there is no inverse, like `Transformable::updateTransform`.
    viewInner.mtRawInv.set(matrix::invert(&mtRaw).unwrap_or(viewInner.mtRawInv.get()));
    *viewInner.trans[VIEW_COORD_SYS_TRANS_RAW].borrow_mut() = rawTrans;
}

/// NOTICE: It depends on `viewCoordSysUpdateRawTrans`.
fn viewCoordSysUpdateRoamTrans(viewInner: &View) {
    let viewRectCenter = viewCoordSysGetViewRectCenter(viewInner);
    let roamViewCenter = match parseCenterOption(viewInner, &viewInner.centerOption.borrow()) {
        Some(center) => vectorApplyTransform(center, &viewInner.mtRaw.get()),
        None => viewRectCenter,
    };

    let zoom = viewInner.zoom.get();
    let mut roamTrans = viewInner.trans[VIEW_COORD_SYS_TRANS_ROAM].borrow_mut();
    roamTrans.x = viewRectCenter[0] - zoom * roamViewCenter[0];
    roamTrans.y = viewRectCenter[1] - zoom * roamViewCenter[1];
    roamTrans.scaleX = zoom;
    roamTrans.scaleY = zoom;
    // [VIEW_COORD_SYS_APPLY_ROAM_CENTER_AND_ZOOM]
    // Ordinarily, the definition is:
    //  roamTrans.originX = roamViewCenter[0];
    //  roamTrans.originY = roamViewCenter[1];
    //  roamTrans.x = viewRectCenter[0] - roamViewCenter[0];
    //  roamTrans.y = viewRectCenter[1] - roamViewCenter[1];
    //  roamTrans.scaleX = roamTrans.scaleY = zoom;
    // But `el.originX`/`originY` should not be set.
    // (see VIEW_COORD_SYS_ANIMATION_PROPS_CONSTRAINT for the reason),
    // so we use the above formula instead.
}

/// NOTICE: It depends on `viewCoordSysUpdateRoamTrans` and `viewCoordSysUpdateRawTrans`
fn viewCoordSysUpdateOverallTrans(viewInner: &View) {
    let trans = &viewInner.trans;
    let overallTrans = calcOverallTrans(&trans[VIEW_COORD_SYS_TRANS_RAW].borrow(), &trans[VIEW_COORD_SYS_TRANS_ROAM].borrow());

    let mtOverall = overallTrans.getLocalTransform();
    viewInner.mtOverall.set(mtOverall);
    let mtOverallInv = matrix::invert(&mtOverall).unwrap_or(viewInner.mtOverallInv.get());
    viewInner.mtOverallInv.set(mtOverallInv);

    legacyCopyOverallTrans(&viewInner.transformable, &overallTrans, mtOverall, mtOverallInv);

    *trans[VIEW_COORD_SYS_TRANS_OVERALL].borrow_mut() = overallTrans;
}

/// [VIEW_COORD_SYS_TRANS_OVERALL_BACKWARD_COMPATIBILITY]
///   VIEW_COORD_SYS_TRANS_OVERALL transformable has long been View or Geo instance itself.
///   We keep backward compatibility, since some users may have visited it directly (e.g.
///   for drawing a computed bounding rect).
fn legacyCopyOverallTrans(
    target: &RefCell<Transformable>,
    overallTrans: &Transformable,
    mtOverall: MatrixArray,
    mtOverallInv: MatrixArray,
) {
    let mut target = target.borrow_mut();
    target.copyTransform(overallTrans);
    target.transform = Some(mtOverall);
    target.invTransform = Some(mtOverallInv);
}

fn calcOverallTrans(rawTrans: &Transformable, roamTrans: &Transformable) -> Transformable {
    let tmpMtCOT1 = rawTrans.getLocalTransform();
    let tmpMtCOT2 = roamTrans.getLocalTransform();
    let tmpMtCOT2 = matrix::mul(&tmpMtCOT2, &tmpMtCOT1);
    decomposeTransform(Some(&tmpMtCOT2))
}

fn getCoordSys(finder: &ParsedModelFinder) -> Option<Rc<dyn CoordinateSystem>> {
    let seriesModel = finder.model("series")?;
    seriesModel.coordinateSystem() // e.g., graph.
}

fn viewCoordSysGetViewRectCenter(viewInner: &View) -> [f64; 2] {
    let viewRect = viewInner.viewRect.get().expect("the input is ready");
    [viewRect.x + viewRect.width / 2.0, viewRect.y + viewRect.height / 2.0]
}

pub fn isViewCoordSys(coordSys: Option<&Rc<dyn CoordinateSystem>>) -> bool {
    coordSys.is_some_and(|coordSys| coordSys.type_() == "view")
}

/// NOTICE:
///  - `syncBackEl` should be in the pixel space without any other transformation
///    in its accesters, otherwise the roaming may incorrect.
///  - `syncBackEl` can be a `Group`, having its own descendants and transformation.
///    But in this case, `dataToPoint` can only reach the space of `syncBackEl` itself.
///
/// `animatableModel`: If `None`, no animation.
/// Typically, there should be no animation in the first render and in `__updateOnOwnRoam`.
pub fn applyViewCoordSysTransToElement(
    syncBackEl: &El,
    syncBackType: usize,
    viewCoordSys: &View,
    animatableModel: Option<&dyn AnimatableModel>,
) {
    let viewInner = viewCoordSys;
    viewInner.syncBackEl.replace(Some(syncBackEl.clone()));
    viewInner.syncBackType.set(syncBackType);

    let trans = viewCoordSysCopyTrans(viewCoordSys, syncBackType);
    match animatableModel {
        None => {
            syncBackEl.tfMut().copyTransform(&trans);
            syncBackEl.dirty();
        }
        Some(animatableModel) => {
            let props = Object::from_iter(
                TRANSFORMABLE_PROPS
                    .iter()
                    .map(|key| (Str::from(*key), Value::from(trans.prop(key).expect("a transform prop")))),
            );
            updateProps(syncBackEl, &props, animatableModel, None);
        }
    }
}

/// FIXME: [FIXME_VIEW_COORD_SYS_SYNC_BACK]
///  Currently the "sync back" is only performed on roam action. But these cases are not
///  covered:
///  1. Consider both center change and series data adding is requested via `setOption`
///    and animation is not finished, the new added series symbols should lay out based
///    on the "intermediate state" rather than the "final state" of the VIEW_COORD_SYS,
///    otherwise, visual artifacts can arise.
///  2. See the case of FIXME_SYMBOL_CLIP_CONSIDERING_COORD_SYS_ALIGNMENT_DURING_ANIMATION .
fn viewCoordSysSyncBack(
    viewCoordSys: &View,
    hostModel: &ComponentModel,
    otherModelsToSync: &[Rc<ComponentModel>],
    payload: &Value,
) {
    let viewInner = viewCoordSys;
    let syncBackEl = viewInner.syncBackEl.borrow().clone();
    let mut tmpTransSB1;
    if let Some(syncBackEl) = syncBackEl {
        // @see VIEW_COORD_SYS_ANIMATION_INTERRUPTION
        syncBackEl.stopAnimation(None, false);
        // syncBackEl may have been changed regardless of animation,
        // therefore, need to sync back.
        tmpTransSB1 = calcOverallTransFromSyncBackEl(viewInner, &syncBackEl.tf(), viewInner.syncBackType.get());
    } else {
        tmpTransSB1 = Transformable::default();
        tmpTransSB1.copyTransform(&viewInner.trans[VIEW_COORD_SYS_TRANS_OVERALL].borrow());
    }

    // Sync back to model.
    let tmpTransSB2 = calcRoamTransFromOverallTrans(viewInner, &tmpTransSB1);
    if !payload.is_nullish() {
        applyRoamPayloadToOverallTrans(&mut tmpTransSB1, &tmpTransSB2, viewInner, payload);
    } else {
        tmpTransSB1.copyTransform(&tmpTransSB2);
    }
    let tmpTransSB1 = calcRoamTransFromOverallTrans(viewInner, &tmpTransSB1);
    syncBackToRoamOptionFromRoamTrans(viewInner, hostModel, otherModelsToSync, &tmpTransSB1);
}

/// Invert to `center` and `zoom` of VIEW_COORD_SYS and host models based on
///  - `syncBackEl` or VIEW_COORD_SYS_TRANS_OVERALL
///  - Delta in `payload`.
///
/// Should be only called in action handlers.
///
/// `otherModelsToSync` is only used for MAP_SERIES_GROUP, where the change need to sync to all series,
/// otherwise when legend filter some series and the other series take the responsibility
/// to draw map, or roam then legend restored, the result will be incorrect.
///
/// @see RoamHostView['__updateOnOwnRoam']
pub fn ownRoamModelCoordSysUpdateInAction(
    payload: &Value,
    hostModel: &Rc<ComponentModel>,
    otherModelsToSync: &[Rc<ComponentModel>],
) {
    // NOTE: VIEW_COORD_SYS instances are depended on by this action handler.
    // Under the current design, actions should not be triggered before `setOption`
    // being called, therefore coord sys instances always exist.
    if let Some(viewCoordSys) = getOwnRoamViewCoordSys(hostModel) {
        // Sync back to model.
        viewCoordSysSyncBack(&viewCoordSys, hostModel, otherModelsToSync, payload);
        // Recalculate from model.
        viewCoordSysSetRoamOptionFromModel(&viewCoordSys, hostModel);
    }
}

pub fn getOwnRoamViewCoordSys(hostModel: &Rc<ComponentModel>) -> Option<Rc<View>> {
    hostModel.hooks.__ownRoamView(hostModel)
}

pub fn ownRoamViewUpdateDirectlyInAction(
    payload: &Value,
    componentOrSeries: &Rc<ComponentModel>,
    ecModel: &Rc<GlobalModel>,
    api: &Api,
) {
    // Tricky: disable animation in `updateProps` of `graphic.ts`.
    let mut disabled = payload.as_object().cloned().unwrap_or_default();
    payloadDisableAnimation(&mut disabled);
    ecModel.setUpdatePayload(disabled.clone().into());
    ecModel.changedPayload.replace(Some(disabled.into()));

    if let Some(componentOrSeriesView) = api.getViewOfModel(componentOrSeries) {
        componentOrSeriesView.hooks.__updateOnOwnRoam(&componentOrSeriesView, payload, componentOrSeries, api);
    }
}

fn applyRoamPayloadToOverallTrans(
    targetOverallTrans: &mut Transformable,
    roamTrans: &Transformable,
    viewInner: &View,
    payload: &Value,
) {
    // NOTE: payload.dx/dy should always applied to pixel space, i.e., "overallTrans".
    let (dx, dy) = (payload.get("dx"), payload.get("dy"));
    if !dx.is_nullish() && !dy.is_nullish() {
        targetOverallTrans.x += dx.to_number();
        targetOverallTrans.y += dy.to_number();
    }
    let deltaZoom = payload.get("zoom");
    if !deltaZoom.is_nullish() {
        // Although `zoomOption` is defined on roamTrans
        let oldZoom = getZoomFromRoamTrans(roamTrans);
        let newZoom = clampByZoomLimit(oldZoom * deltaZoom.to_number(), &viewInner.zoomLimit.borrow());
        let deltaZoom2 = newZoom / oldZoom;

        // Keep the mouse center when scaling.
        targetOverallTrans.x -= (payload.get("originX").to_number() - targetOverallTrans.x) * (deltaZoom2 - 1.0);
        targetOverallTrans.y -= (payload.get("originY").to_number() - targetOverallTrans.y) * (deltaZoom2 - 1.0);
        // Although `zoomOption` is defined on roamTrans,
        // deltaZoom can be applied to overallTrans directly.
        targetOverallTrans.scaleX *= deltaZoom2;
        targetOverallTrans.scaleY *= deltaZoom2;
    }
}

fn getZoomFromRoamTrans(trans: &Transformable) -> f64 {
    // scaleX and scaleY should be the same even during animation.
    // See VIEW_COORD_SYS_APPLY_ROAM_CENTER_AND_ZOOM .
    // (Both are NaN if the zoom of an action is no number.)
    debug_assert!((trans.scaleX - trans.scaleY).abs() < 1e-5 || trans.scaleX.is_nan() && trans.scaleY.is_nan());
    trans.scaleX
}

/// `Some(center)` in `dataRect` space if a valid center is obtained.
fn parseCenterOption(viewInner: &View, centerOption: &Value) -> Option<[f64; 2]> {
    debug_assert!(viewCoordSysIsInputReady(viewInner));
    let dataRect = viewInner.dataRect.get();
    if !centerOption.truthy() {
        return None;
    }
    // #16904 introduced percentage string here, such as '33%'. But it was based on canvas
    // width/height, which is not reasonable - the unit may incorrect, and it is unpredictable if
    // the `ViewInner['dataRect']` is not calculated based on the current canvas rect. Therefore the percentage
    // value is changed to based on `ViewInner['dataRect'].width/height` since v6. Under this definition, users
    // can use '0%' to map the top-left of `ViewInner['dataRect']` to the center of `ViewInner['viewRect']`.
    if let Some([w, h]) = viewInner.lgCt.get() {
        Some([parsePercent(centerOption.at(0), w, 0.0), parsePercent(centerOption.at(1), h, 0.0)])
    } else if let Some(dataRect) = dataRect {
        Some([
            parsePercent(centerOption.at(0), dataRect.width, dataRect.x),
            parsePercent(centerOption.at(1), dataRect.height, dataRect.y),
        ])
    } else {
        Some([f64::NAN, f64::NAN])
    }
}

/// An inverse operation to `parseCenterOption`.
/// Mainly for percentage center option.
fn invertBackToCenterOption(viewInner: &View, center: [f64; 2]) -> Value {
    let lastCenterOption = viewInner.centerOption.borrow();
    let dataRect = viewInner.dataRect.get();
    debug_assert!(dataRect.is_some());
    if !lastCenterOption.truthy() || viewInner.lgCt.get().is_some() {
        center.into_iter().map(Value::from).collect::<Vec<_>>().into()
    } else {
        vec![
            invertToPercentPerCenterDim(0, center, &lastCenterOption, dataRect),
            invertToPercentPerCenterDim(1, center, &lastCenterOption, dataRect),
        ]
        .into()
    }
}

fn invertToPercentPerCenterDim(
    dimIdx: usize,
    center: [f64; 2],
    lastCenterOption: &Value,
    dataRect: Option<BoundingRect>,
) -> Value {
    let wh = |rect: &BoundingRect| if dimIdx == 0 { rect.width } else { rect.height };
    let xy = |rect: &BoundingRect| if dimIdx == 0 { rect.x } else { rect.y };
    match dataRect {
        Some(dataRect)
            if lastCenterOption.truthy()
                && wh(&dataRect) != 0.0
                && !wh(&dataRect).is_nan()
                && isPositionSizeOptionPercent(lastCenterOption.at(dimIdx)) =>
        {
            format!("{}%", jsvalue::num_to_string((center[dimIdx] - xy(&dataRect)) / wh(&dataRect) * 100.0)).into()
        }
        _ => center[dimIdx].into(),
    }
}

pub fn useLegacyViewCoordSysCenterBase(ecModel: &GlobalModel, api: &Api) -> Option<[f64; 2]> {
    ecModel
        .getShallow("legacyViewCoordSysCenterBase")
        .truthy()
        .then(|| [api.getWidth(), api.getHeight()])
}

/// @see VIEW_COORD_SYS_ANIMATION_INTERRUPTION
fn syncBackToRoamOptionFromRoamTrans(
    viewInner: &View,
    hostModel: &ComponentModel,
    otherModelsToSync: &[Rc<ComponentModel>],
    roamTrans: &Transformable,
) {
    // This is the inverse operation of `viewCoordSysSetRoamOptionFromModel`.
    let viewRectCenter = viewCoordSysGetViewRectCenter(viewInner);
    let zoom = getZoomFromRoamTrans(roamTrans);
    let notZoomNearZero = zoom.abs() > 1e-6;
    let mut tmpCenterITR = [0.0; 2];
    tmpCenterITR[0] = if notZoomNearZero {
        (viewRectCenter[0] - roamTrans.x) / zoom
    } else {
        viewRectCenter[0] // Unlikely to occur.
    };
    tmpCenterITR[1] = if notZoomNearZero {
        (viewRectCenter[1] - roamTrans.y) / zoom
    } else {
        viewRectCenter[1] // Unlikely to occur.
    };

    let tmpCenterITR = vectorApplyTransform(tmpCenterITR, &viewInner.mtRawInv.get());

    let centerOption = invertBackToCenterOption(viewInner, tmpCenterITR);
    syncBackRoamOptionToRoamHostModel(hostModel, centerOption.clone(), zoom);
    for otherModel in otherModelsToSync {
        if !std::ptr::eq(&**otherModel, hostModel) {
            syncBackRoamOptionToRoamHostModel(otherModel, centerOption.clone(), zoom);
        }
    }
}

/// Models should be updated, otherwise consequent `setOption()` can cause outdated `center`
/// and `zoom` to be used.
fn syncBackRoamOptionToRoamHostModel(hostModel: &ComponentModel, center: Value, zoom: f64) {
    hostModel.updateOption(|option| {
        option.set("center", center);
        option.set("zoom", zoom);
    });
}

pub fn clampByZoomLimit(zoom: f64, zoomLimit: &Value) -> f64 {
    if zoomLimit.truthy() {
        let zoomMin = zoomLimit.get("min").clone().or_falsy(0.0).to_number();
        let zoomMax = zoomLimit.get("max").clone().or_falsy(f64::INFINITY).to_number();
        return mathMax(mathMin(zoomMax, zoom), zoomMin);
    }
    zoom
}

pub fn calcCompensationScaleToPreserveNodeSize(viewCoordSys: &View, model: &ComponentModel) -> f64 {
    let nodeScaleRatio = model.getShallowIgnoreParent("nodeScaleRatio", true).or_falsy(1.0).to_number();
    let viewInner = viewCoordSys;
    // Scale node when zoom changes
    let overallScaleX = viewInner.trans[VIEW_COORD_SYS_TRANS_OVERALL].borrow().scaleX;
    ((viewInner.zoom.get() - 1.0) * nodeScaleRatio + 1.0) / (if overallScaleX != 0.0 && !overallScaleX.is_nan() { overallScaleX } else { 1.0 })
}

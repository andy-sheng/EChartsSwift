// Ported from echarts/src/component/helper/BrushController.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Str, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::core::matrix::MatrixArray;
use zrender::core::{Eventful, HandlerId};
use zrender::element::Draggable;
use zrender::graphic::shape::{PolygonShape, PolylineShape, RectShape};
use zrender::graphic::{Group, Path};
use zrender::{El, ElementEvent, ZRender};

use super::interactionMutex;
use crate::data::{DataDiffMode, DataDiffer, DiffOp};
use crate::util::graphic;
use crate::visual::tokens;

// BrushController is not only used in "brush component",
// but is also used in "tooltip DataZoom", and other possible
// further brush behavior related scenarios.
// So `BrushController` should not depend on "brush component model".

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrushType {
    Polygon,
    Rect,
    LineX,
    LineY,
}

impl BrushType {
    pub fn parse(brushType: &Value) -> Option<BrushType> {
        Some(match brushType.as_str()? {
            "polygon" => BrushType::Polygon,
            "rect" => BrushType::Rect,
            "lineX" => BrushType::LineX,
            "lineY" => BrushType::LineY,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            BrushType::Polygon => "polygon",
            BrushType::Rect => "rect",
            BrushType::LineX => "lineX",
            BrushType::LineY => "lineY",
        }
    }
}

// MinMax: Range of linear brush.
// MinMax[]: Range of multi-dimension like rect/polygon, which is a MinMax
//     list for each dimension of the coord sys. For example:
//     cartesian: [[xMin, xMax], [yMin, yMax]]
//     geo: [[lngMin, lngMin], [latMin, latMax]]
pub type BrushDimensionMinMax = [f64; 2];

/// upstream: `BrushDimensionMinMax | BrushDimensionMinMax[]`
#[derive(Debug, Clone, PartialEq)]
pub enum BrushAreaRange {
    MinMax(BrushDimensionMinMax),
    List(Vec<BrushDimensionMinMax>),
}

impl BrushAreaRange {
    pub fn parse(range: &Value) -> BrushAreaRange {
        let minMax = |value: &Value| [value.at(0).to_number(), value.at(1).to_number()];
        match range.as_array() {
            Some(items) if items.first().is_some_and(|item| !item.is_array()) => BrushAreaRange::MinMax(minMax(range)),
            items => BrushAreaRange::List(items.unwrap_or(&[]).iter().map(minMax).collect()),
        }
    }

    /// The range of a linear brush
    pub fn minMax(&self) -> BrushDimensionMinMax {
        match self {
            BrushAreaRange::MinMax(minMax) => *minMax,
            BrushAreaRange::List(_) => [f64::NAN; 2],
        }
    }

    /// The ranges of the dimensions of a rect, or the points of a polygon
    pub fn list(&self) -> &[BrushDimensionMinMax] {
        match self {
            BrushAreaRange::MinMax(_) => &[],
            BrushAreaRange::List(list) => list,
        }
    }

    /// The ranges of x and y of a rect
    pub fn rect(&self) -> [BrushDimensionMinMax; 2] {
        [0, 1].map(|index| self.list().get(index).copied().unwrap_or([f64::NAN; 2]))
    }
}

impl From<BrushAreaRange> for Value {
    fn from(range: BrushAreaRange) -> Value {
        match range {
            BrushAreaRange::MinMax(minMax) => minMax.to_vec().into(),
            BrushAreaRange::List(list) => list.iter().map(|item| Value::from(item.to_vec())).collect::<Vec<_>>().into(),
        }
    }
}

/// ```text
/// {
///     // Mandatory. determine how to convert to/from coord('rect' or 'polygon' or 'lineX/Y')
///     brushType: BrushType;
///     // Can be specified by user to map covers in `updateCovers`
///     // in `dispatchAction({type: 'brush', areas: [{id: ...}, ...]})`
///     id?: string;
///     // Range in global coordinate (pixel).
///     range?: BrushAreaRange;
///     // When create a new area by `updateCovers`, panelId should be specified.
///     // If not null/undefined, means global panel.
///     // Also see `BrushAreaParam['panelId']`.
///     panelId?: string;
///
///     brushMode?: BrushMode;
///     // `brushStyle`, `transformable` is not mandatory. When the controller is enabled,
///     // `updateCovers` inherits from the current brush option first, and then falls back
///     // to `DEFAULT_BRUSH_OPT`.
///     brushStyle?: Pick<PathStyleProps, BrushStyleKey>;
///     transformable?: boolean;
///     removeOnClick?: boolean;
///     z?: number;
/// }
/// ```
pub type BrushCoverConfig = Object;

/// `BrushAreaCreatorOption` input to brushModel via `setBrushOption`,
/// merge and convert to `BrushCoverCreatorConfig`.
///
/// Its `brushType` is only for drawing (after enabledBrush).
/// 'line', 'rect', 'polygon' or false
/// If passing false/null/undefined, disable brush.
/// If passing 'auto', determined by panel.defaultBrushType
pub type BrushCoverCreatorConfig = Object;

type ClipPath = Rc<dyn Fn(&[Point], &MatrixArray) -> Vec<Point>>;
type IsTargetByCursor = Rc<dyn Fn(&ElementEvent, Point, &MatrixArray) -> bool>;
type GetLinearBrushOtherExtent = Rc<dyn Fn(usize) -> [f64; 2]>;

#[derive(Clone)]
pub struct BrushPanelConfig {
    // mandatory.
    pub panelId: Str,
    // mandatory.
    pub clipPath: ClipPath,
    // mandatory.
    pub isTargetByCursor: IsTargetByCursor,
    // optional, only used when brushType is 'auto'.
    pub defaultBrushType: Option<BrushType>,
    // optional.
    pub getLinearBrushOtherExtent: Option<GetLinearBrushOtherExtent>,
}

/// upstream: `BrushPanelConfig | typeof BRUSH_PANEL_GLOBAL`
#[derive(Clone)]
enum BrushPanelConfigOrGlobal {
    Panel(Rc<BrushPanelConfig>),
    /// `true` represents global panel;
    Global,
}

/// upstream: `BrushCover['__brushOption']`, on the group of a cover
#[derive(Default)]
struct BrushCover {
    __brushOption: RefCell<BrushCoverConfig>,
}

fn brushOptionOf(cover: &El) -> BrushCoverConfig {
    cover.inner::<BrushCover>().__brushOption.borrow().clone()
}

fn setBrushOption(cover: &El, brushOption: BrushCoverConfig) {
    cover.inner::<BrushCover>().__brushOption.replace(brushOption);
}

fn brushTypeOf(brushOption: &Object) -> Option<BrushType> {
    BrushType::parse(brushOption.at("brushType"))
}

type Point = [f64; 2];

const COVER_Z: f64 = 10000.0;
const UNSELECT_THRESHOLD: f64 = 6.0;
const MIN_RESIZE_LINE_WIDTH: f64 = 6.0;
const MUTEX_RESOURCE_KEY: &str = "globalPan";

/// 'w' | 'e' | 'n' | 's'
type DirectionNameSequence = &'static [&'static str];

const ALL_DIRECTIONS: [DirectionNameSequence; 8] =
    [&["w"], &["e"], &["n"], &["s"], &["s", "e"], &["s", "w"], &["n", "e"], &["n", "w"]];

/// upstream: `DIRECTION_MAP`
fn directionMap(direction: &str) -> [usize; 2] {
    match direction {
        "w" => [0, 0],
        "e" => [0, 1],
        "n" => [1, 0],
        _ => [1, 1],
    }
}

/// upstream: `CURSOR_MAP`
fn cursorMap(direction: &str) -> &'static str {
    match direction {
        "w" | "e" => "ew",
        "n" | "s" => "ns",
        "ne" | "sw" => "nesw",
        _ => "nwse",
    }
}

/// upstream: `DEFAULT_BRUSH_OPT`
fn defaultBrushOpt() -> Object {
    obj! {
        brushStyle: obj! {
            lineWidth: 2,
            stroke: tokens::color::backgroundTint,
            fill: tokens::color::borderTint
        },
        transformable: true,
        brushMode: "single",
        removeOnClick: false
    }
}

thread_local!(static baseUID: Cell<u32> = const { Cell::new(0) });

/// upstream: `BrushControllerEvents['brush']`
#[derive(Clone, Default)]
pub struct BrushControllerEvent {
    /// `{brushType, panelId, range}`
    pub areas: Vec<Object>,
    pub isEnd: bool,
    pub removeOnClick: bool,
}

/// upstream: the parameter of `mount`
#[derive(Clone)]
pub struct BrushMountOpt {
    pub enableGlobalPan: bool,
    pub x: f64,
    pub y: f64,
    pub rotation: f64,
    pub scaleX: f64,
    pub scaleY: f64,
}

impl Default for BrushMountOpt {
    fn default() -> Self {
        BrushMountOpt { enableGlobalPan: false, x: 0.0, y: 0.0, rotation: 0.0, scaleX: 1.0, scaleY: 1.0 }
    }
}

/// params:
///     areas: Array.<Array>, coord relates to container group,
///                             If no container specified, to global.
///     opt {
///         isEnd: boolean,
///         removeOnClick: boolean
///     }
pub struct BrushController {
    /// The controller knows itself for its listeners.
    this: Weak<BrushController>,

    /// upstream: `extends Eventful`. The only event is 'brush'.
    pub events: Eventful<BrushControllerEvent>,

    pub group: El,

    _zr: Weak<ZRender>,

    _brushType: RefCell<Value>,

    /// Only for drawing (after enabledBrush).
    _brushOption: RefCell<Option<BrushCoverCreatorConfig>>,

    /// Key: panelId
    _panels: RefCell<Option<Vec<Rc<BrushPanelConfig>>>>,

    _track: RefCell<Vec<Point>>,

    _dragging: Cell<bool>,

    _covers: RefCell<Vec<El>>,

    _creatingCover: RefCell<Option<El>>,

    _creatingPanel: RefCell<Option<BrushPanelConfigOrGlobal>>,

    _enableGlobalPan: Cell<bool>,

    _mounted: Cell<bool>,

    _transform: Cell<MatrixArray>,

    _uid: Str,

    /// The listeners on zr, while they are on it
    _handlers: Cell<Option<[HandlerId; 3]>>,
}

const HANDLER_NAMES: [&str; 3] = ["mousedown", "mousemove", "mouseup"];

impl BrushController {
    pub fn new(zr: &Rc<ZRender>) -> Rc<BrushController> {
        let uid = baseUID.replace(baseUID.get() + 1);
        Rc::new_cyclic(|this| BrushController {
            this: this.clone(),
            events: Eventful::default(),
            group: Group::new(),
            _zr: Rc::downgrade(zr),
            _brushType: RefCell::default(),
            _brushOption: RefCell::default(),
            _panels: RefCell::default(),
            _track: RefCell::default(),
            _dragging: Cell::new(false),
            _covers: RefCell::default(),
            _creatingCover: RefCell::default(),
            _creatingPanel: RefCell::default(),
            _enableGlobalPan: Cell::new(false),
            _mounted: Cell::new(false),
            _transform: Cell::new(zrender::core::matrix::create()),
            _uid: format!("brushController_{uid}").into(),
            _handlers: Cell::new(None),
        })
    }

    /// If set to `None` (`false` in upstream), select disabled.
    pub fn enableBrush(&self, brushOption: Option<&BrushCoverCreatorConfig>) -> &Self {
        debug_assert!(self._mounted.get());

        if self._brushType.borrow().truthy() {
            self._doDisableBrush();
        }
        if let Some(brushOption) = brushOption.filter(|brushOption| brushOption.at("brushType").truthy()) {
            self._doEnableBrush(brushOption);
        }

        self
    }

    fn _doEnableBrush(&self, brushOption: &BrushCoverCreatorConfig) {
        let Some(zr) = self._zr.upgrade() else { return };

        // Consider roam, which takes globalPan too.
        if !self._enableGlobalPan.get() {
            interactionMutex::take(&zr, MUTEX_RESOURCE_KEY, &self._uid);
        }

        let on = |eventName: &'static str, handler: fn(&BrushController, &ElementEvent)| {
            let this = self.this.clone();
            zr.handler.events.on(eventName, move |e: &ElementEvent| {
                if let Some(this) = this.upgrade() {
                    handler(&this, e);
                }
            })
        };
        self._handlers.set(Some([
            on(HANDLER_NAMES[0], mousedown),
            on(HANDLER_NAMES[1], mousemove),
            on(HANDLER_NAMES[2], mouseup),
        ]));

        self._brushType.replace(brushOption.at("brushType").clone());
        let mut merged = defaultBrushOpt();
        merged.merge(brushOption, true);
        self._brushOption.replace(Some(merged));
    }

    fn _doDisableBrush(&self) {
        if let Some(zr) = self._zr.upgrade() {
            interactionMutex::release(&zr, MUTEX_RESOURCE_KEY, &self._uid);

            for (eventName, handler) in HANDLER_NAMES.iter().zip(self._handlers.take().into_iter().flatten()) {
                zr.handler.events.off(Some(eventName), Some(handler));
            }
        }

        self._brushType.replace(Value::Null);
        self._brushOption.replace(None);
    }

    /// `panelOpts`: If it is empty, it is global brush.
    pub fn setPanels(&self, panelOpts: Vec<BrushPanelConfig>) -> &Self {
        let panels = panelOpts.into_iter().map(Rc::new).collect::<Vec<_>>();
        self._panels.replace(if panels.is_empty() { None } else { Some(panels) });
        self
    }

    pub fn mount(&self, opt: &BrushMountOpt) -> &Self {
        self._mounted.set(true); // should be at first.

        self._enableGlobalPan.set(opt.enableGlobalPan);

        let thisGroup = &self.group;
        if let Some(zr) = self._zr.upgrade() {
            zr.add(thisGroup);
        }

        thisGroup.attr(&obj! {
            x: opt.x,
            y: opt.y,
            rotation: opt.rotation,
            scaleX: opt.scaleX,
            scaleY: opt.scaleY
        });
        self._transform.set(thisGroup.getLocalTransform());

        self
    }

    // eachCover(cb, context): void {
    //     each(this._covers, cb, context);
    // }

    /// Update covers.
    /// @param coverConfigList
    ///        If coverConfigList is empty, all covers removed.
    pub fn updateCovers(&self, coverConfigList: &[BrushCoverConfig]) -> &Self {
        debug_assert!(self._mounted.get());

        let baseBrushOption = self._brushOption.borrow().clone().unwrap_or_else(defaultBrushOpt);
        // (An unknown type has no renderer, upstream throws.)
        let coverConfigList: Vec<BrushCoverConfig> = coverConfigList
            .iter()
            .map(|coverConfig| {
                let mut merged = baseBrushOption.clone();
                merged.merge(coverConfig, true);
                merged
            })
            .filter(|coverConfig| brushTypeOf(coverConfig).is_some())
            .collect();

        let tmpIdPrefix = "\0-brush-index-";
        let oldCovers = self._covers.take();
        let creatingCover = self._creatingCover.borrow().clone();
        let isCreatingCover = |cover: &El| creatingCover.as_ref().is_some_and(|creatingCover| creatingCover.is(cover));

        let getKey = |brushOption: &BrushCoverConfig, index: usize| -> Str {
            let id = brushOption.at("id");
            let id = if id.is_nullish() { format!("{tmpIdPrefix}{index}") } else { id.to_js_string() };
            format!("{id}-{}", brushOption.at("brushType").to_js_string()).into()
        };
        let oldKeys = oldCovers.iter().enumerate().map(|(index, cover)| getKey(&brushOptionOf(cover), index)).collect();
        let newKeys = coverConfigList.iter().enumerate().map(|(index, config)| getKey(config, index)).collect();

        let mut newCovers: Vec<Option<El>> = vec![None; coverConfigList.len()];
        let mut addOrUpdate = |newIndex: usize, oldIndex: Option<usize>| {
            let newBrushInternal = &coverConfigList[newIndex];
            let oldCover = oldIndex.map(|oldIndex| &oldCovers[oldIndex]);
            // Consider setOption in event listener of brushSelect,
            // where updating cover when creating should be forbidden.
            if let Some(oldCover) = oldCover.filter(|oldCover| isCreatingCover(oldCover)) {
                newCovers[newIndex] = Some(oldCover.clone());
            } else {
                let cover = match oldCover {
                    Some(oldCover) => {
                        setBrushOption(oldCover, newBrushInternal.clone());
                        oldCover.clone()
                    }
                    None => endCreating(self, createCover(self, newBrushInternal.clone())),
                };
                newCovers[newIndex] = Some(cover.clone());
                updateCoverAfterCreation(self, &cover);
            }
        };
        for op in DataDiffer::new(oldKeys, newKeys, DataDiffMode::OneToOne).execute() {
            match op {
                DiffOp::Add(newIndex) => addOrUpdate(newIndex, None),
                DiffOp::Update(newIndex, oldIndex) => addOrUpdate(newIndex, Some(oldIndex)),
                DiffOp::Remove(oldIndex) if !isCreatingCover(&oldCovers[oldIndex]) => {
                    self.group.remove(&oldCovers[oldIndex]);
                }
                _ => {}
            }
        }
        self._covers.replace(newCovers.into_iter().flatten().collect());

        self
    }

    pub fn unmount(&self) -> &Self {
        if !self._mounted.get() {
            return self;
        }

        self.enableBrush(None);

        // container may 'removeAll' outside.
        clearCovers(self);
        if let Some(zr) = self._zr.upgrade() {
            zr.remove(&self.group);
        }

        self._mounted.set(false); // should be at last.

        self
    }

    pub fn dispose(&self) {
        self.unmount();
        self.events.off(None, None);
    }
}

fn createCover(controller: &BrushController, brushOption: BrushCoverConfig) -> El {
    let cover = match brushTypeOf(&brushOption) {
        Some(BrushType::Polygon) => {
            let cover = Group::new();

            // Do not use graphic.Polygon because graphic.Polyline do not close the
            // border of the shape when drawing, which is a better experience for user.
            let main = Path::new(PolylineShape::default());
            main.name.replace("main".into());
            main.setStyle(&makeStyle(&brushOption));
            main.silent.set(true);
            cover.add(&main);

            cover
        }
        Some(BrushType::LineX) => createBaseRectCover(RectRangeConverter::Line(0), controller, &brushOption, &[&["w"], &["e"]]),
        Some(BrushType::LineY) => createBaseRectCover(RectRangeConverter::Line(1), controller, &brushOption, &[&["n"], &["s"]]),
        _ => createBaseRectCover(RectRangeConverter::ReturnInput, controller, &brushOption, &ALL_DIRECTIONS),
    };
    setBrushOption(&cover, brushOption.clone());
    updateZ(&cover, &brushOption);
    controller.group.add(&cover);
    cover
}

fn endCreating(controller: &BrushController, creatingCover: El) -> El {
    let brushOption = brushOptionOf(&creatingCover);
    if brushTypeOf(&brushOption) == Some(BrushType::Polygon) {
        if let Some(main) = creatingCover.childAt(0) {
            creatingCover.remove(&main);
        }
        // Use graphic.Polygon close the shape.
        let main = Path::new(PolygonShape::default());
        main.name.replace("main".into());
        main.draggable.set(Draggable::Yes);
        setDrift(controller, &main, &creatingCover, driftPolygon);
        creatingCover.add(&main);
        updateZ(&creatingCover, &brushOption);
    }
    creatingCover
}

fn updateCoverShape(controller: &BrushController, cover: &El) {
    let brushOption = brushOptionOf(cover);
    let localRange = BrushAreaRange::parse(brushOption.at("range"));
    match brushTypeOf(&brushOption) {
        Some(BrushType::LineX) => updateLineCoverShape(0, controller, cover, localRange.minMax(), &brushOption),
        Some(BrushType::LineY) => updateLineCoverShape(1, controller, cover, localRange.minMax(), &brushOption),
        Some(BrushType::Rect) => updateBaseRect(controller, cover, localRange.rect(), &brushOption),
        Some(BrushType::Polygon) => {
            if let Some(main) = cover.childAt(0) {
                main.setShapeValue("points", BrushAreaRange::List(clipByPanel(controller, cover, localRange.list())));
            }
        }
        None => {}
    }
}

fn updateZ(cover: &El, brushOption: &BrushCoverConfig) {
    let z = brushOption.at("z").clone().or(COVER_Z).to_number();
    cover.traverse(&mut |el| {
        el.z.set(z);
        el.z2.set(z); // Consider in given container.
        false
    });
}

fn updateCoverAfterCreation(controller: &BrushController, cover: &El) {
    updateCommon(controller, cover);
    updateCoverShape(controller, cover);
}

// return target panel or `Global` (means global panel)
fn getPanelByPoint(
    controller: &BrushController, e: &ElementEvent, localCursorPoint: Point,
) -> Option<BrushPanelConfigOrGlobal> {
    let panels = controller._panels.borrow().clone();
    let Some(panels) = panels else {
        return Some(BrushPanelConfigOrGlobal::Global); // Global panel
    };
    let transform = controller._transform.get();
    let panel = panels.into_iter().rfind(|pn| (pn.isTargetByCursor)(e, localCursorPoint, &transform));
    panel.map(BrushPanelConfigOrGlobal::Panel)
}

// Return a panel or `Global`
fn getPanelByCover(controller: &BrushController, cover: &El) -> Option<BrushPanelConfigOrGlobal> {
    let panels = controller._panels.borrow();
    let Some(panels) = &*panels else {
        return Some(BrushPanelConfigOrGlobal::Global); // Global panel
    };
    let brushOption = brushOptionOf(cover);
    let panelId = brushOption.at("panelId");
    // User may give cover without coord sys info,
    // which is then treated as global panel.
    if panelId.is_nullish() {
        return Some(BrushPanelConfigOrGlobal::Global);
    }
    panels.iter().find(|panel| panelId.is(&panel.panelId)).cloned().map(BrushPanelConfigOrGlobal::Panel)
}

fn clearCovers(controller: &BrushController) -> bool {
    let covers = controller._covers.take();
    for cover in &covers {
        controller.group.remove(cover);
    }

    !covers.is_empty()
}

fn trigger(controller: &BrushController, isEnd: bool, removeOnClick: bool) {
    let covers = controller._covers.borrow().clone();
    let area = |cover: &El| {
        let brushOption = brushOptionOf(cover);
        obj! {
            brushType: brushOption.at("brushType").clone(),
            panelId: brushOption.at("panelId").clone(),
            range: brushOption.at("range").clone()
        }
    };
    let areas = covers.iter().map(area).collect();

    controller.events.trigger("brush", &BrushControllerEvent { areas, isEnd, removeOnClick });
}

fn shouldShowCover(controller: &BrushController) -> bool {
    let track = controller._track.borrow();

    let (Some(p1), Some(p2)) = (track.first(), track.last()) else { return false };
    let dx = p2[0] - p1[0];
    let dy = p2[1] - p1[1];
    let dist = (dx * dx + dy * dy).powf(0.5);

    dist > UNSELECT_THRESHOLD
}

fn getTrackEnds(track: &[Point]) -> [Point; 2] {
    let end = |point: Option<&Point>| point.copied().unwrap_or([f64::NAN; 2]);
    [end(track.first()), end(track.last())]
}

/// upstream: an object with the functions `toRectRange` and `fromRectRange`
#[derive(Clone, Copy)]
enum RectRangeConverter {
    ReturnInput,
    /// `xyIndex`
    Line(usize),
}

impl RectRangeConverter {
    fn toRectRange(self, range: &BrushAreaRange) -> [BrushDimensionMinMax; 2] {
        match self {
            RectRangeConverter::ReturnInput => range.rect(),
            RectRangeConverter::Line(xyIndex) => {
                let mut rectRange = [range.minMax(), [0.0, 100.0]];
                if xyIndex != 0 {
                    rectRange.reverse();
                }
                rectRange
            }
        }
    }

    fn fromRectRange(self, areaRange: [BrushDimensionMinMax; 2]) -> BrushAreaRange {
        match self {
            RectRangeConverter::ReturnInput => BrushAreaRange::List(areaRange.to_vec()),
            RectRangeConverter::Line(xyIndex) => BrushAreaRange::MinMax(areaRange[xyIndex]),
        }
    }
}

/// upstream: `drift: curry(…), ondragend: curry(trigger, controller, {isEnd: true})`
fn setDrift(controller: &BrushController, el: &El, cover: &El, drift: impl Fn(&BrushController, &El, f64, f64) + 'static) {
    let (this, cover) = (controller.this.clone(), Rc::downgrade(cover));
    el.onDrift.replace(Some(Rc::new(move |_el, dx, dy| {
        if let (Some(controller), Some(cover)) = (this.upgrade(), cover.upgrade()) {
            drift(&controller, &cover, dx, dy);
        }
    })));
    let this = controller.this.clone();
    el.events.on("dragend", move |_| {
        if let Some(controller) = this.upgrade() {
            trigger(&controller, true, false);
        }
    });
}

fn createBaseRectCover(
    rectRangeConverter: RectRangeConverter, controller: &BrushController, brushOption: &BrushCoverConfig,
    edgeNameSequences: &[DirectionNameSequence],
) -> El {
    let cover = Group::new();

    let main = Path::new(RectShape::default());
    main.name.replace("main".into());
    main.setStyle(&makeStyle(brushOption));
    main.silent.set(true);
    main.draggable.set(Draggable::Yes);
    main.cursor.replace("move".into());
    setDrift(controller, &main, &cover, move |controller, cover, dx, dy| {
        driftRect(rectRangeConverter, controller, cover, &["n", "s", "w", "e"], dx, dy);
    });
    cover.add(&main);

    for nameSequence in edgeNameSequences.iter().copied() {
        let edge = Path::new(RectShape::default());
        edge.name.replace(nameSequence.concat().into());
        edge.setStyle(&obj! { opacity: 0 });
        edge.draggable.set(Draggable::Yes);
        edge.silent.set(true);
        edge.invisible.set(true);
        setDrift(controller, &edge, &cover, move |controller, cover, dx, dy| {
            driftRect(rectRangeConverter, controller, cover, nameSequence, dx, dy);
        });
        cover.add(&edge);
    }

    cover
}

fn updateBaseRect(
    controller: &BrushController, cover: &El, localRange: [BrushDimensionMinMax; 2], brushOption: &BrushCoverConfig,
) {
    let lineWidth = brushOption.at("brushStyle").get("lineWidth").clone().or_falsy(0.0).to_number();
    let handleSize = mathMax(lineWidth, MIN_RESIZE_LINE_WIDTH);
    let x = localRange[0][0];
    let y = localRange[1][0];
    let xa = x - lineWidth / 2.0;
    let ya = y - lineWidth / 2.0;
    let x2 = localRange[0][1];
    let y2 = localRange[1][1];
    let x2a = x2 - handleSize + lineWidth / 2.0;
    let y2a = y2 - handleSize + lineWidth / 2.0;
    let width = x2 - x;
    let height = y2 - y;
    let widtha = width + lineWidth;
    let heighta = height + lineWidth;

    let updateRectShape = |name: &str, x: f64, y: f64, w: f64, h: f64| {
        if let Some(el) = cover.childOfName(name) {
            el.setShape(&pointsToRect(&clipByPanel(controller, cover, &[[x, y], [x + w, y + h]])));
        }
    };

    updateRectShape("main", x, y, width, height);

    if brushOption.at("transformable").truthy() {
        updateRectShape("w", xa, ya, handleSize, heighta);
        updateRectShape("e", x2a, ya, handleSize, heighta);
        updateRectShape("n", xa, ya, widtha, handleSize);
        updateRectShape("s", xa, y2a, widtha, handleSize);

        updateRectShape("nw", xa, ya, handleSize, handleSize);
        updateRectShape("ne", x2a, ya, handleSize, handleSize);
        updateRectShape("sw", xa, y2a, handleSize, handleSize);
        updateRectShape("se", x2a, y2a, handleSize, handleSize);
    }
}

fn updateCommon(controller: &BrushController, cover: &El) {
    let brushOption = brushOptionOf(cover);
    let transformable = brushOption.at("transformable").truthy();

    if let Some(mainEl) = cover.childAt(0) {
        mainEl.useStyle(makeStyle(&brushOption));
        mainEl.silent.set(!transformable);
        mainEl.cursor.replace(if transformable { "move" } else { "default" }.into());
        mainEl.markRedraw();
    }

    for nameSequence in ALL_DIRECTIONS {
        let Some(el) = cover.childOfName(&nameSequence.concat()) else { continue };
        let globalDir = if nameSequence.len() == 1 {
            getGlobalDirection1(controller, nameSequence[0]).to_string()
        } else {
            getGlobalDirection2(controller, nameSequence)
        };

        el.silent.set(!transformable);
        el.invisible.set(!transformable);
        // (`null` in upstream if it is not transformable, which is the default cursor)
        el.cursor.replace(
            if transformable { format!("{}-resize", cursorMap(&globalDir)).into() } else { "default".into() },
        );
        el.markRedraw();
    }
}

fn makeStyle(brushOption: &BrushCoverConfig) -> Object {
    let mut style = obj! { strokeNoScale: true };
    if let Some(brushStyle) = brushOption.at("brushStyle").as_object() {
        style.defaults(brushStyle);
    }
    style
}

fn formatRectRange(x: f64, y: f64, x2: f64, y2: f64) -> [BrushDimensionMinMax; 2] {
    let min = [mathMin(x, x2), mathMin(y, y2)];
    let max = [mathMax(x, x2), mathMax(y, y2)];

    [
        [min[0], max[0]], // x range
        [min[1], max[1]], // y range
    ]
}

fn getTransform(controller: &BrushController) -> MatrixArray {
    graphic::getTransform(&controller.group, None)
}

fn getGlobalDirection1(controller: &BrushController, localDirName: &str) -> &'static str {
    let localDir = match localDirName {
        "w" => "left",
        "e" => "right",
        "n" => "top",
        _ => "bottom",
    };
    match graphic::transformDirection(localDir, &getTransform(controller), false) {
        "left" => "w",
        "right" => "e",
        "top" => "n",
        _ => "s",
    }
}

fn getGlobalDirection2(controller: &BrushController, localDirNameSeq: DirectionNameSequence) -> String {
    let mut globalDir =
        [getGlobalDirection1(controller, localDirNameSeq[0]), getGlobalDirection1(controller, localDirNameSeq[1])];
    if globalDir[0] == "e" || globalDir[0] == "w" {
        globalDir.reverse();
    }
    globalDir.concat()
}

fn driftRect(
    rectRangeConverter: RectRangeConverter, controller: &BrushController, cover: &El,
    dirNameSequence: DirectionNameSequence, dx: f64, dy: f64,
) {
    let mut brushOption = brushOptionOf(cover);
    let mut rectRange = rectRangeConverter.toRectRange(&BrushAreaRange::parse(brushOption.at("range")));
    let localDelta = toLocalDelta(controller, dx, dy);

    for dirName in dirNameSequence {
        let ind = directionMap(dirName);
        rectRange[ind[0]][ind[1]] += localDelta[ind[0]];
    }

    brushOption.set(
        "range",
        rectRangeConverter
            .fromRectRange(formatRectRange(rectRange[0][0], rectRange[1][0], rectRange[0][1], rectRange[1][1])),
    );
    setBrushOption(cover, brushOption);

    updateCoverAfterCreation(controller, cover);
    trigger(controller, false, false);
}

fn driftPolygon(controller: &BrushController, cover: &El, dx: f64, dy: f64) {
    let mut brushOption = brushOptionOf(cover);
    let range = BrushAreaRange::parse(brushOption.at("range"));
    let localDelta = toLocalDelta(controller, dx, dy);

    let moved = range.list().iter().map(|point| [point[0] + localDelta[0], point[1] + localDelta[1]]).collect();
    brushOption.set("range", BrushAreaRange::List(moved));
    setBrushOption(cover, brushOption);

    updateCoverAfterCreation(controller, cover);
    trigger(controller, false, false);
}

fn toLocalDelta(controller: &BrushController, dx: f64, dy: f64) -> BrushDimensionMinMax {
    let thisGroup = controller.group.tf();
    let localD = thisGroup.transformCoordToLocal(dx, dy);
    let localZero = thisGroup.transformCoordToLocal(0.0, 0.0);

    [localD[0] - localZero[0], localD[1] - localZero[1]]
}

fn clipByPanel(controller: &BrushController, cover: &El, data: &[Point]) -> Vec<Point> {
    match getPanelByCover(controller, cover) {
        Some(BrushPanelConfigOrGlobal::Panel(panel)) => (panel.clipPath)(data, &controller._transform.get()),
        _ => data.to_vec(),
    }
}

fn pointsToRect(points: &[Point]) -> Object {
    let xmin = mathMin(points[0][0], points[1][0]);
    let ymin = mathMin(points[0][1], points[1][1]);
    let xmax = mathMax(points[0][0], points[1][0]);
    let ymax = mathMax(points[0][1], points[1][1]);

    obj! {
        x: xmin,
        y: ymin,
        width: xmax - xmin,
        height: ymax - ymin
    }
}

fn resetCursor(controller: &BrushController, e: &ElementEvent, localCursorPoint: Point) {
    let Some(zr) = controller._zr.upgrade() else { return };
    if
    // Check active
    !controller._brushType.borrow().truthy()
        // resetCursor should be always called when mouse is in zr area,
        // but not called when mouse is out of zr area to avoid bad influence
        // if `mousemove`, `mouseup` are triggered from `document` event.
        || isOutsideZrArea(&zr, e.offsetX, e.offsetY)
    {
        return;
    }

    let Some(currPanel) = getPanelByPoint(controller, e, localCursorPoint) else { return };

    // Check whether in covers.
    if !controller._dragging.get() {
        for cover in controller._covers.borrow().iter() {
            let brushOption = brushOptionOf(cover);
            let inPanel = match &currPanel {
                BrushPanelConfigOrGlobal::Global => true,
                BrushPanelConfigOrGlobal::Panel(currPanel) => brushOption.at("panelId").is(&currPanel.panelId),
            };
            if inPanel && mainShapeContain(cover, localCursorPoint[0], localCursorPoint[1]) {
                // Use cursor style set on cover.
                return;
            }
        }
    }

    zr.setCursorStyle("crosshair");
}

fn preventDefault(e: &ElementEvent) {
    e.stop();
}

fn mainShapeContain(cover: &El, x: f64, y: f64) -> bool {
    cover.childOfName("main").is_some_and(|main| main.contain(x, y))
}

/// upstream: `{isEnd, removeOnClick}`
type EventParams = Option<(bool, bool)>;

fn updateCoverByMouse(controller: &BrushController, e: &ElementEvent, localCursorPoint: Point, isEnd: bool) -> EventParams {
    let mut creatingCover = controller._creatingCover.borrow().clone();
    let panel = controller._creatingPanel.borrow().clone();
    let thisBrushOption = controller._brushOption.borrow().clone().unwrap_or_default();
    let isSingle = thisBrushOption.at("brushMode").is("single");
    let mut eventParams = None;

    controller._track.borrow_mut().push(localCursorPoint);

    if shouldShowCover(controller) || creatingCover.is_some() {
        if let (Some(panel), None) = (&panel, &creatingCover) {
            if isSingle {
                clearCovers(controller);
            }
            let mut brushOption = thisBrushOption;
            let brushType = determineBrushType(brushOption.at("brushType"), Some(panel));
            brushOption.set("brushType", brushType.map(BrushType::as_str));
            brushOption.set(
                "panelId",
                match panel {
                    BrushPanelConfigOrGlobal::Global => Value::Null,
                    BrushPanelConfigOrGlobal::Panel(panel) => panel.panelId.clone().into(),
                },
            );
            let cover = createCover(controller, brushOption);
            controller._creatingCover.replace(Some(cover.clone()));
            controller._covers.borrow_mut().push(cover.clone());
            creatingCover = Some(cover);
        }

        if let Some(creatingCover) = creatingCover {
            let brushType = determineBrushType(&controller._brushType.borrow(), panel.as_ref());

            let localTrack = clipByPanel(controller, &creatingCover, &controller._track.borrow());
            let mut coverBrushOption = brushOptionOf(&creatingCover);
            coverBrushOption.set("range", getCreatingRange(brushType, localTrack));
            setBrushOption(&creatingCover, coverBrushOption);

            if isEnd {
                endCreating(controller, creatingCover.clone());
                updateCommon(controller, &creatingCover);
            }

            updateCoverShape(controller, &creatingCover);

            eventParams = Some((isEnd, false));
        }
    } else if isEnd
        && isSingle
        && thisBrushOption.at("removeOnClick").truthy()
        // Help user to remove covers easily, only by a tiny drag, in 'single' mode.
        // But a single click do not clear covers, because user may have casual
        // clicks (for example, click on other component and do not expect covers
        // disappear).
        // Only some cover removed, trigger action, but not every click trigger action.
        && getPanelByPoint(controller, e, localCursorPoint).is_some()
        && clearCovers(controller)
    {
        eventParams = Some((isEnd, true));
    }

    eventParams
}

fn determineBrushType(brushType: &Value, panel: Option<&BrushPanelConfigOrGlobal>) -> Option<BrushType> {
    if brushType.is("auto") {
        let defaultBrushType = match panel {
            Some(BrushPanelConfigOrGlobal::Panel(panel)) => panel.defaultBrushType,
            _ => None,
        };
        debug_assert!(defaultBrushType.is_some(), "MUST have defaultBrushType when brushType is \"atuo\"");
        return defaultBrushType;
    }
    BrushType::parse(brushType)
}

// ------------------------------------------------------------------ upstream: `pointerHandlers`

fn mousedown(this: &BrushController, e: &ElementEvent) {
    if this._dragging.get() {
        // In case some browser do not support globalOut,
        // and release mouse out side the browser.
        handleDragEnd(this, e);
    } else if e.target.as_ref().is_none_or(|target| target.draggable.get() == Draggable::No) {
        preventDefault(e);

        let localCursorPoint = this.group.tf().transformCoordToLocal(e.offsetX, e.offsetY);

        this._creatingCover.replace(None);
        let panel = getPanelByPoint(this, e, localCursorPoint);
        this._creatingPanel.replace(panel.clone());

        if panel.is_some() {
            this._dragging.set(true);
            this._track.replace(vec![localCursorPoint]);
        }
    }
}

fn mousemove(this: &BrushController, e: &ElementEvent) {
    let x = e.offsetX;
    let y = e.offsetY;

    let localCursorPoint = this.group.tf().transformCoordToLocal(x, y);

    resetCursor(this, e, localCursorPoint);

    if this._dragging.get() {
        preventDefault(e);
        if let Some((isEnd, removeOnClick)) = updateCoverByMouse(this, e, localCursorPoint, false) {
            trigger(this, isEnd, removeOnClick);
        }
    }
}

fn mouseup(this: &BrushController, e: &ElementEvent) {
    handleDragEnd(this, e);
}

fn handleDragEnd(controller: &BrushController, e: &ElementEvent) {
    if controller._dragging.get() {
        preventDefault(e);

        let x = e.offsetX;
        let y = e.offsetY;

        let localCursorPoint = controller.group.tf().transformCoordToLocal(x, y);
        let eventParams = updateCoverByMouse(controller, e, localCursorPoint, true);

        controller._dragging.set(false);
        controller._track.take();
        controller._creatingCover.replace(None);

        // trigger event should be at final, after procedure will be nested.
        if let Some((isEnd, removeOnClick)) = eventParams {
            trigger(controller, isEnd, removeOnClick);
        }
    }
}

fn isOutsideZrArea(zr: &ZRender, x: f64, y: f64) -> bool {
    x < 0.0 || x > zr.getWidth() || y < 0.0 || y > zr.getHeight()
}

// ------------------------------------------------------------------ upstream: the members of `coverRenderers`
// (`createCover`, `endCreating` and `updateCoverShape` are above. `updateCommon` and `contain` are the same for all.)

fn getCreatingRange(brushType: Option<BrushType>, localTrack: Vec<Point>) -> BrushAreaRange {
    let ends = getTrackEnds(&localTrack);
    let line = |xyIndex: usize| {
        let min = mathMin(ends[0][xyIndex], ends[1][xyIndex]);
        let max = mathMax(ends[0][xyIndex], ends[1][xyIndex]);

        BrushAreaRange::MinMax([min, max])
    };
    match brushType {
        Some(BrushType::LineX) => line(0),
        Some(BrushType::LineY) => line(1),
        Some(BrushType::Polygon) => BrushAreaRange::List(localTrack),
        _ => BrushAreaRange::List(formatRectRange(ends[1][0], ends[1][1], ends[0][0], ends[0][1]).to_vec()),
    }
}

/// upstream: `getLineRenderer(xyIndex).updateCoverShape`
fn updateLineCoverShape(
    xyIndex: usize, controller: &BrushController, cover: &El, localRange: BrushDimensionMinMax,
    brushOption: &BrushCoverConfig,
) {
    // If brushWidth not specified, fit the panel.
    let getLinearBrushOtherExtent = match getPanelByCover(controller, cover) {
        Some(BrushPanelConfigOrGlobal::Panel(panel)) => panel.getLinearBrushOtherExtent.clone(),
        _ => None,
    };
    let otherExtent = match (getLinearBrushOtherExtent, controller._zr.upgrade()) {
        (Some(getLinearBrushOtherExtent), _) => getLinearBrushOtherExtent(xyIndex),
        (None, Some(zr)) => [0.0, [zr.getWidth(), zr.getHeight()][1 - xyIndex]],
        (None, None) => return,
    };
    let mut rectRange = [localRange, otherExtent];
    if xyIndex != 0 {
        rectRange.reverse();
    }

    updateBaseRect(controller, cover, rectRange, brushOption);
}

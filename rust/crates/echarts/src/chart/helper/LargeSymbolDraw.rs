// Ported from echarts/src/chart/helper/LargeSymbolDraw.ts — keep in sync with upstream

// TODO Batch by color

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::Value;
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::core::{BoundingRect, PathProxy};
use zrender::graphic::constants::SHAPE_CHANGED_BIT;
use zrender::graphic::shape::{BuildOptions, FlatPoints, Shape, ShapeField};
use zrender::graphic::{Group, Path};
use zrender::{El, ElementHooks};

use super::{ISymbolDraw, SymbolDrawUpdateOpt};
use crate::coord::CoordinateSystemClipArea;
use crate::core::TaskProgressParams;
use crate::data::SeriesData;
use crate::util::innerStore::getECData;
use crate::util::model::validateUpstreamOutputRange;
use crate::util::symbol::{createSymbol, symbolPathSetColor};

const BOOST_SIZE_THRESHOLD: f64 = 4.0;

/// How much of a shape its incremental layer already has. `buildPath` starts there. It is no member that `setShape` knows.
///
/// upstream: `_off` of `LargeSymbolPath` and `LargeLinesPath`
#[derive(Debug, Clone, Default)]
pub struct DrawCursor(Cell<usize>);

impl DrawCursor {
    pub fn get(&self) -> usize {
        self.0.get()
    }

    /// upstream: the end of `buildPath`
    pub fn moveTo(&self, off: usize, options: &BuildOptions) {
        if options.incremental {
            self.0.set(off);
        }
    }

    /// upstream: `reset`
    ///
    /// Upstream draws only the last part again if the shape has not changed since.
    pub fn reset(&self, el: &El) {
        el.notClear.set(false);
        if self.0.replace(0) > 0 {
            el.__dirty.set(el.__dirty.get() | SHAPE_CHANGED_BIT);
        }
    }
}

impl ShapeField for DrawCursor {
    fn to_value(&self) -> Value {
        Value::Undefined
    }
    fn from_value(_: &Value) -> Option<DrawCursor> {
        None
    }
}

/// upstream: `LargeSymbolPathShape`, with the members of `LargeSymbolPath` that `buildPath` reads
#[derive(Clone)]
pub struct LargeSymbolPathShape {
    pub points: FlatPoints,
    pub size: [f64; 2],

    pub symbolProxy: Option<El>,
    pub softClipShape: Option<CoordinateSystemClipArea>,

    _off: DrawCursor,
}

impl Default for LargeSymbolPathShape {
    fn default() -> LargeSymbolPathShape {
        LargeSymbolPathShape {
            points: FlatPoints::default(),
            size: [0.0; 2],
            symbolProxy: None,
            softClipShape: None,
            _off: DrawCursor::default(),
        }
    }
}

impl LargeSymbolPathShape {
    /// The points that are drawn, from the draw cursor on, which moves to the end
    fn _drawPoints(&self, options: &BuildOptions, mut draw: impl FnMut(f64, f64)) {
        let points = &self.points;
        let softClipShape = self.softClipShape;

        let off = self._off.get();
        // (With an odd number of coordinates, the last point has no `y`, and nothing is drawn.)
        for point in points[off.min(points.len())..].chunks_exact(2) {
            let [x, y] = [point[0], point[1]];

            if x.is_nan() || y.is_nan() {
                continue;
            }
            if softClipShape.is_some_and(|softClipShape| !softClipShape.contain(x, y)) {
                continue;
            }

            draw(x, y);
        }
        self._off.moveTo(points.len(), options);
    }
}

impl Shape for LargeSymbolPathShape {
    fn type_name(&self) -> &'static str {
        "largeSymbol"
    }

    fn buildPath(&self, path: &mut PathProxy, options: &BuildOptions) {
        let size = &self.size;

        let Some(symbolProxy) = &self.symbolProxy else { return };

        self._drawPoints(options, |x, y| {
            symbolProxy.setShapeValue("x", x - size[0] / 2.0);
            symbolProxy.setShapeValue("y", y - size[1] / 2.0);
            symbolProxy.setShapeValue("width", size[0]);
            symbolProxy.setShapeValue("height", size[1]);

            symbolProxy.buildPath(path);
        });
    }

    fn get(&self, key: &str) -> Option<Value> {
        match key {
            "points" => Some(self.points.to_value()),
            "size" => Some(self.size.iter().copied().map(Value::from).collect::<Vec<_>>().into()),
            _ => None,
        }
    }

    fn set(&mut self, key: &str, value: &Value) -> bool {
        match key {
            "points" => FlatPoints::from_value(value).map(|points| self.points = points).is_some(),
            "size" => {
                self.size = [0, 1].map(|i| value.at(i).to_number());
                true
            }
            _ => false,
        }
    }

    fn keys(&self) -> &'static [&'static str] {
        &["points", "size"]
    }

    fn clone_shape(&self) -> Box<dyn Shape> {
        Box::new(self.clone())
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// upstream: these members of `LargeSymbolPath`
struct LargeSymbolState {
    startIndex: Cell<Option<usize>>,
    endIndex: Cell<usize>,

    hoverDataIdx: Cell<i64>,
}

impl Default for LargeSymbolState {
    fn default() -> LargeSymbolState {
        LargeSymbolState { startIndex: Cell::new(None), endIndex: Cell::new(0), hoverDataIdx: Cell::new(-1) }
    }
}

fn findDataIndex(el: &El, x: f64, y: f64) -> i64 {
    // TODO ???
    // Consider transform

    let Some(shape) = el.shape::<LargeSymbolPathShape>() else { return -1 };
    let points = &shape.points;
    let size = &shape.size;

    let w = mathMax(size[0], 4.0);
    let h = mathMax(size[1], 4.0);

    // Not consider transform
    // Treat each element as a rect
    // top down traverse
    for idx in (0..points.len() / 2).rev() {
        let i = idx * 2;
        let x0 = points[i] - w / 2.0;
        let y0 = points[i + 1] - h / 2.0;
        if x >= x0 && y >= y0 && x <= x0 + w && y <= y0 + h {
            return idx as i64;
        }
    }

    -1
}

/// Reset draw cursor.
fn reset(el: &El) {
    if let Some(shape) = el.shape::<LargeSymbolPathShape>() {
        shape._off.reset(el);
    }
}

/// The methods that `LargeSymbolPath` overrides
struct LargeSymbolPathHooks;

impl ElementHooks for LargeSymbolPathHooks {
    fn beforeBrush(&self, el: &El, contentRetained: bool) {
        if !contentRetained {
            reset(el);
        }
    }

    fn afterBrush(&self, el: &El) {
        // upstream: at the end of `buildPath`
        el.notClear.set(el.incremental.get() != 0);
    }

    /// upstream: `afterBrush`, which draws symbols smaller than `BOOST_SIZE_THRESHOLD` with `fillRect`
    fn largeSymbolBoostRects(&self, el: &El) -> Option<Vec<f64>> {
        let shape = el.shape::<LargeSymbolPathShape>()?;
        let size = shape.size;
        if size[0].is_nan() || size[0] >= BOOST_SIZE_THRESHOLD {
            return None;
        }

        // PENDING If style or other canvas status changed?
        let mut rects = Vec::with_capacity(shape.points.len() * 2);
        let options = BuildOptions { incremental: el.incremental.get() != 0, ..Default::default() };
        shape._drawPoints(&options, |x, y| {
            // fillRect is faster than building a rect path and draw.
            // And it support light globalCompositeOperation.
            rects.extend([x - size[0] / 2.0, y - size[1] / 2.0, size[0], size[1]]);
        });
        Some(rects)
    }

    fn largeSymbolSubpaths(&self, el: &El) -> u32 {
        let Some(symbolProxy) = el.shape::<LargeSymbolPathShape>().and_then(|shape| shape.symbolProxy.clone()) else {
            return 0;
        };
        let mut path = PathProxy::new();
        symbolProxy.buildPath(&mut path);
        path.countSubpaths()
    }

    fn contain(&self, el: &El, x: f64, y: f64) -> Option<bool> {
        let [x, y] = el.tf().transformCoordToLocal(x, y);
        let rect = el.getBoundingRect();

        if rect.contain(x, y) {
            // Cache found data index.
            let dataIdx = findDataIndex(el, x, y);
            el.inner::<LargeSymbolState>().hoverDataIdx.set(dataIdx);
            return Some(dataIdx >= 0);
        }
        el.inner::<LargeSymbolState>().hoverDataIdx.set(-1);
        Some(false)
    }

    fn getBoundingRect(&self, el: &El) -> Option<BoundingRect> {
        // Ignore stroke for large symbol draw.
        let shape = el.shape::<LargeSymbolPathShape>()?;
        let points = &shape.points;
        let size = &shape.size;
        let w = size[0];
        let h = size[1];
        let mut minX = f64::INFINITY;
        let mut minY = f64::INFINITY;
        let mut maxX = f64::NEG_INFINITY;
        let mut maxY = f64::NEG_INFINITY;
        for point in points.chunks(2) {
            let x = point[0];
            let y = point.get(1).copied().unwrap_or(f64::NAN);
            minX = mathMin(x, minX);
            maxX = mathMax(x, maxX);
            minY = mathMin(y, minY);
            maxY = mathMax(y, maxY);
        }

        Some(BoundingRect::new(minX - w / 2.0, minY - h / 2.0, maxX - minX + w, maxY - minY + h))
    }
}

pub struct LargeSymbolDraw {
    pub group: El,

    // New add element in this frame of progressive render.
    _newAdded: RefCell<Vec<El>>,
    _data: RefCell<Option<Rc<SeriesData>>>,
}

impl Default for LargeSymbolDraw {
    fn default() -> LargeSymbolDraw {
        LargeSymbolDraw { group: Group::new(), _newAdded: RefCell::default(), _data: RefCell::default() }
    }
}

impl LargeSymbolDraw {
    /// Update symbols draw by new data
    pub fn updateData(&self, data: &Rc<SeriesData>, opt: &SymbolDrawUpdateOpt) {
        self._clear();
        *self._data.borrow_mut() = Some(data.clone());

        let symbolEl = self._create();
        symbolEl.setShapeValue("points", data.getLayout("points"));
        self._setCommon(&symbolEl, data, opt);
    }

    pub fn updateLayout(&self, _opt: &SymbolDrawUpdateOpt) {
        let data = self._data.borrow().clone();
        let Some(data) = data else { return };
        let allPoints: FlatPoints = data.getLayout("points").native().unwrap_or_default();
        self.group.eachChild(|child, _| {
            let state = child.inner::<LargeSymbolState>();
            let points = match state.startIndex.get() {
                Some(startIndex) => {
                    let [start, end] = [startIndex, state.endIndex.get()].map(|index| (index * 2).min(allPoints.len()));
                    Rc::new(allPoints[start..end].to_vec())
                }
                None => allPoints.clone(),
            };
            child.setShapeValue("points", points.to_value());
            // Reset draw cursor.
            reset(child);
            child.stopAnimation(None, false);
        });
    }

    pub fn incrementalPrepareUpdate(&self, _data: &Rc<SeriesData>) {
        self._clear();
    }

    pub fn incrementalUpdate(
        &self, taskParams: &TaskProgressParams, data: &Rc<SeriesData>, incrementalId: u32, opt: &SymbolDrawUpdateOpt,
    ) {
        let lastAdded = self._newAdded.borrow().first().cloned();
        let points: FlatPoints = data.getLayout("points").native().unwrap_or_default();
        let oldPoints = lastAdded.as_ref().and_then(|lastAdded| Some(lastAdded.shape::<LargeSymbolPathShape>()?.points.clone()));

        validateUpstreamOutputRange(&data.getLayout("pointsRange"), taskParams);

        // Merging the exists. Each element has 1e4 points.
        // Consider the performance balance between too much elements and too much points in one shape(may affect hover optimization)
        match (lastAdded, oldPoints) {
            (Some(lastAdded), Some(oldPoints)) if (oldPoints.len() as f64) < 2e4 => {
                // Concat two array
                let newPoints = Rc::new([&oldPoints[..], &points[..]].concat());
                // Update endIndex
                lastAdded.inner::<LargeSymbolState>().endIndex.set(taskParams.end);
                lastAdded.setShapeValue("points", newPoints.to_value());
            }
            _ => {
                self._newAdded.borrow_mut().clear();

                let symbolEl = self._create();
                let state = symbolEl.inner::<LargeSymbolState>();
                state.startIndex.set(Some(taskParams.start));
                state.endIndex.set(taskParams.end);
                symbolEl.incremental.set(incrementalId);
                symbolEl.setShapeValue("points", points.to_value());
                self._setCommon(&symbolEl, data, opt);
            }
        }
    }

    pub fn eachRendered(&self, cb: &mut dyn FnMut(&El) -> bool) {
        let newAdded = self._newAdded.borrow().first().cloned();
        if let Some(newAdded) = newAdded {
            cb(&newAdded);
        }
    }

    fn _create(&self) -> El {
        let symbolEl = Path::new(LargeSymbolPathShape::default());
        symbolEl.attrKey("cursor", "default".into());
        symbolEl.setHooks(LargeSymbolPathHooks);
        symbolEl.ignoreCoarsePointer.set(true);
        self.group.add(&symbolEl);
        self._newAdded.borrow_mut().push(symbolEl.clone());
        symbolEl
    }

    fn _setCommon(&self, symbolEl: &El, data: &Rc<SeriesData>, opt: &SymbolDrawUpdateOpt) {
        let Some(hostModel) = data.hostModel.upgrade() else { return };

        let size = data.getVisual("symbolSize");
        let size = if size.is_array() { [0, 1].map(|i| size.at(i).to_number()) } else { [size.to_number(); 2] };

        let extrudeShadow;
        {
            let mut shape = symbolEl.shapeMut::<LargeSymbolPathShape>().unwrap();
            shape.size = size;
            shape.softClipShape = opt.clipShape;
            // Create symbolProxy to build path for each data
            shape.symbolProxy = Some(createSymbol(
                &data.getVisual("symbol").to_js_string(), 0.0, 0.0, 0.0, 0.0, &Value::Undefined, false,
            ));
            extrudeShadow = shape.size[0] < BOOST_SIZE_THRESHOLD;
        }

        let excludes: &[&str] = if extrudeShadow { &["color", "shadowBlur", "shadowColor"] } else { &["color"] };
        // Draw shadow when doing fillRect is extremely slow.
        symbolEl.useStyle(hostModel.getModel("itemStyle").getItemStyle(excludes, None));

        let globalStyle = data.getVisual("style");
        let visualColor = globalStyle.get("fill");
        if visualColor.truthy() {
            // Use symbolProxy setColor method: on this element it always sets the fill, see `symbolPathSetColor`.
            symbolPathSetColor(symbolEl, visualColor, &Value::Undefined);
        }

        let ecData = getECData(symbolEl);
        // Enable tooltip
        // PENDING May have performance issue when path is extremely large
        ecData.borrow_mut().seriesIndex = Some(hostModel.seriesIndex());
        let weakEl = Rc::downgrade(symbolEl);
        symbolEl.events.on("mousemove", move |_| {
            if let Some(symbolEl) = weakEl.upgrade() {
                let ecData = getECData(&symbolEl);
                ecData.borrow_mut().dataIndex = None;
                let dataIndex = symbolEl.inner::<LargeSymbolState>().hoverDataIdx.get();
                if dataIndex >= 0 {
                    // Provide dataIndex for tooltip
                    let startIndex = symbolEl.inner::<LargeSymbolState>().startIndex.get().unwrap_or(0);
                    ecData.borrow_mut().dataIndex = Some(dataIndex as usize + startIndex);
                }
            }
        });
    }

    pub fn remove(&self) {
        self._clear();
    }

    fn _clear(&self) {
        self._newAdded.borrow_mut().clear();
        self.group.removeAll();
    }
}

impl ISymbolDraw for LargeSymbolDraw {
    fn group(&self) -> &El {
        &self.group
    }
    fn updateData(&self, data: &Rc<SeriesData>, opt: SymbolDrawUpdateOpt) {
        LargeSymbolDraw::updateData(self, data, &opt);
    }
    fn incrementalPrepareUpdate(&self, data: &Rc<SeriesData>) {
        LargeSymbolDraw::incrementalPrepareUpdate(self, data);
    }
    fn incrementalUpdate(
        &self, taskParams: &TaskProgressParams, data: &Rc<SeriesData>, incrementalId: u32, opt: &SymbolDrawUpdateOpt,
    ) {
        LargeSymbolDraw::incrementalUpdate(self, taskParams, data, incrementalId, opt);
    }
    fn eachRendered(&self, cb: &mut dyn FnMut(&El) -> bool) {
        LargeSymbolDraw::eachRendered(self, cb);
    }
    fn updateLayout(&self, opt: &SymbolDrawUpdateOpt) {
        LargeSymbolDraw::updateLayout(self, opt);
    }
    fn remove(&self, _enableAnimation: bool) {
        LargeSymbolDraw::remove(self);
    }
}

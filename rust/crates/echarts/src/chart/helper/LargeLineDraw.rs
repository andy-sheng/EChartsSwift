// Ported from echarts/src/chart/helper/LargeLineDraw.ts — keep in sync with upstream

// TODO Batch by color

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::Value;
use zrender::contain::{line as lineContain, quadratic as quadraticContain};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::core::{BoundingRect, PathProxy};
use zrender::graphic::shape::{shape, BuildOptions, FlatPoints, ShapeField};
use zrender::graphic::{Group, Path};
use zrender::{El, ElementHooks};

use super::{DrawCursor, ILineDraw};
use crate::core::TaskProgressParams;
use crate::data::SeriesData;
use crate::util::innerStore::getECData;

shape! {
    LargeLinesPathShape, "largeLines" {
        polyline: bool = false,
        curveness: f64 = 0.0,
        segs: FlatPoints = FlatPoints::default(),
        _off: DrawCursor = DrawCursor::default(),
    }
    {
        // upstream: `getDefaultStyle`, `tokens.color.neutral99` is the black of all stroked shapes
        fn strokedByDefault(&self) -> bool {
            true
        }

        fn buildPath(&self, ctx: &mut PathProxy, options: &BuildOptions) {
            let curveness = self.curveness;
            let mut segs = self.segs.iter().copied().skip(self._off.get());
            // A missing number is `undefined` in upstream.
            let mut next = move || segs.next();

            if self.polyline {
                while let Some(count) = next() {
                    let mut point = || (next().unwrap_or(f64::NAN), next().unwrap_or(f64::NAN));
                    if count > 0.0 {
                        let (x, y) = point();
                        ctx.moveTo(x, y);
                        for _ in 1..count as usize {
                            let (x, y) = point();
                            ctx.lineTo(x, y);
                        }
                    }
                }
            } else {
                while let Some(x0) = next() {
                    let [y0, x1, y1] = [(); 3].map(|_| next().unwrap_or(f64::NAN));
                    ctx.moveTo(x0, y0);
                    if curveness > 0.0 {
                        let [x2, y2] = controlPoint(x0, y0, x1, y1, curveness);
                        ctx.quadraticCurveTo(x2, y2, x1, y1);
                    } else {
                        ctx.lineTo(x1, y1);
                    }
                }
            }
            self._off.moveTo(self.segs.len(), options);
        }
    }
}

fn controlPoint(x0: f64, y0: f64, x1: f64, y1: f64, curveness: f64) -> [f64; 2] {
    [(x0 + x1) / 2.0 - (y0 - y1) * curveness, (y0 + y1) / 2.0 - (x1 - x0) * curveness]
}

fn findDataIndex(el: &El, x: f64, y: f64) -> Option<usize> {
    let lineWidth = el.styleNumber("lineWidth");
    let shape = el.shape::<LargeLinesPathShape>()?;
    let curveness = shape.curveness;
    let mut segs = shape.segs.iter().copied();
    let mut next = move || segs.next();

    let mut dataIndex = 0;
    if shape.polyline {
        while let Some(count) = next() {
            let mut point = || (next().unwrap_or(f64::NAN), next().unwrap_or(f64::NAN));
            if count > 0.0 {
                // Upstream keeps the first point as the start of all segments.
                let (x0, y0) = point();
                for _ in 1..count as usize {
                    let (x1, y1) = point();
                    if lineContain::containStroke(x0, y0, x1, y1, lineWidth, x, y) {
                        return Some(dataIndex);
                    }
                }
            }

            dataIndex += 1;
        }
    } else {
        while let Some(x0) = next() {
            let [y0, x1, y1] = [(); 3].map(|_| next().unwrap_or(f64::NAN));
            let contains = if curveness > 0.0 {
                let [x2, y2] = controlPoint(x0, y0, x1, y1, curveness);
                quadraticContain::containStroke(x0, y0, x2, y2, x1, y1, lineWidth, x, y)
            } else {
                lineContain::containStroke(x0, y0, x1, y1, lineWidth, x, y)
            };
            if contains {
                return Some(dataIndex);
            }

            dataIndex += 1;
        }
    }

    None
}

/// upstream: these members of `LargeLinesPath`
#[derive(Default)]
struct LargeLinesState {
    __startIndex: Cell<Option<usize>>,
    hoverDataIdx: Cell<Option<usize>>,
}

/// The methods that `LargeLinesPath` overrides
struct LargeLinesPathHooks;

impl ElementHooks for LargeLinesPathHooks {
    fn beforeBrush(&self, el: &El, contentRetained: bool) {
        if !contentRetained {
            if let Some(shape) = el.shape::<LargeLinesPathShape>() {
                shape._off.reset(el);
            }
        }
    }

    fn afterBrush(&self, el: &El) {
        // upstream: at the end of `buildPath`
        el.notClear.set(el.incremental.get() != 0);
    }

    fn contain(&self, el: &El, x: f64, y: f64) -> Option<bool> {
        let [x, y] = el.tf().transformCoordToLocal(x, y);
        let rect = el.getBoundingRect();

        // Cache found data index.
        let dataIdx = if rect.contain(x, y) { findDataIndex(el, x, y) } else { None };
        el.inner::<LargeLinesState>().hoverDataIdx.set(dataIdx);
        Some(dataIdx.is_some())
    }

    fn getBoundingRect(&self, el: &El) -> Option<BoundingRect> {
        // Ignore stroke for large symbol draw.
        let shape = el.shape::<LargeLinesPathShape>()?;
        let mut minX = f64::INFINITY;
        let mut minY = f64::INFINITY;
        let mut maxX = f64::NEG_INFINITY;
        let mut maxY = f64::NEG_INFINITY;
        // Like upstream, this also takes the counts of polylines for coordinates.
        for point in shape.segs.chunks(2) {
            let x = point[0];
            let y = point.get(1).copied().unwrap_or(f64::NAN);
            minX = mathMin(x, minX);
            maxX = mathMax(x, maxX);
            minY = mathMin(y, minY);
            maxY = mathMax(y, maxY);
        }

        // Upstream passes the maximum as the size.
        Some(BoundingRect::new(minX, minY, maxX, maxY))
    }
}

pub struct LargeLineDraw {
    pub group: El,
    _newAdded: RefCell<Vec<El>>,
}

impl Default for LargeLineDraw {
    fn default() -> LargeLineDraw {
        LargeLineDraw { group: Group::new(), _newAdded: RefCell::default() }
    }
}

impl LargeLineDraw {
    fn _create(&self) -> El {
        let lineEl = Path::new(LargeLinesPathShape::default());
        *lineEl.cursor.borrow_mut() = "default".into();
        lineEl.ignoreCoarsePointer.set(true);
        lineEl.setHooks(LargeLinesPathHooks);
        self._newAdded.borrow_mut().push(lineEl.clone());
        self.group.add(&lineEl);
        lineEl
    }

    fn _setCommon(&self, lineEl: &El, data: &Rc<SeriesData>) {
        let Some(hostModel) = data.hostModel.upgrade() else { return };

        lineEl.setShapeValue("polyline", hostModel.get("polyline").truthy());
        // A missing one is not greater than 0 in upstream.
        lineEl.setShapeValue("curveness", hostModel.get(["lineStyle", "curveness"]).to_number());

        lineEl.useStyle(hostModel.getModel("lineStyle").getLineStyle(&[]));
        lineEl.setStyleValue("strokeNoScale", true);

        let style = data.getVisual("style");
        if style.get("stroke").truthy() {
            lineEl.setStyleValue("stroke", style.get("stroke").clone());
        }
        lineEl.setStyleValue("fill", Value::Null);

        // Enable tooltip
        // PENDING May have performance issue when path is extremely large
        getECData(lineEl).borrow_mut().seriesIndex = Some(hostModel.seriesIndex());
        let weakEl = Rc::downgrade(lineEl);
        lineEl.events.on("mousemove", move |_| {
            let Some(lineEl) = weakEl.upgrade() else { return };
            let state = lineEl.inner::<LargeLinesState>();
            let dataIndex = state.hoverDataIdx.get().filter(|dataIndex| *dataIndex > 0);
            // Provide dataIndex for tooltip
            // (Without a start index it is NaN in upstream, which has no data.)
            let dataIndex = dataIndex.and_then(|dataIndex| Some(dataIndex + state.__startIndex.get()?));
            getECData(&lineEl).borrow_mut().dataIndex = dataIndex;
        });
    }

    fn _clear(&self) {
        self._newAdded.borrow_mut().clear();
        self.group.removeAll();
    }
}

impl ILineDraw for LargeLineDraw {
    fn group(&self) -> &El {
        &self.group
    }

    /// Update symbols draw by new data
    fn updateData(&self, data: &Rc<SeriesData>) {
        self._clear();

        let lineEl = self._create();
        lineEl.setShapeValue("segs", data.getLayout("linesPoints"));

        self._setCommon(&lineEl, data);
    }

    fn incrementalPrepareUpdate(&self, _data: &Rc<SeriesData>) {
        self.group.removeAll();
        self._clear();
    }

    fn incrementalUpdate(&self, taskParams: &TaskProgressParams, data: &Rc<SeriesData>, incrementalId: u32) {
        let lastAdded = self._newAdded.borrow().first().cloned();
        let linePoints: FlatPoints = data.getLayout("linesPoints").native().unwrap_or_default();

        let oldSegs = lastAdded.as_ref().and_then(|lastAdded| Some(lastAdded.shape::<LargeLinesPathShape>()?.segs.clone()));

        // Merging the exists. Each element has 1e4 points.
        // Consider the performance balance between too much elements and too much points in one shape(may affect hover optimization)
        match (lastAdded, oldSegs) {
            (Some(lastAdded), Some(oldSegs)) if (oldSegs.len() as f64) < 2e4 => {
                // Concat two array
                let newSegs = Rc::new([&oldSegs[..], &linePoints[..]].concat());
                lastAdded.setShapeValue("segs", newSegs.to_value());
            }
            _ => {
                // Clear
                self._newAdded.borrow_mut().clear();

                let lineEl = self._create();
                lineEl.incremental.set(incrementalId);
                lineEl.setShapeValue("segs", linePoints.to_value());
                self._setCommon(&lineEl, data);
                lineEl.inner::<LargeLinesState>().__startIndex.set(Some(taskParams.start));
            }
        }
    }

    fn eachRendered(&self, cb: &mut dyn FnMut(&El) -> bool) {
        let newAdded = self._newAdded.borrow().first().cloned();
        if let Some(newAdded) = newAdded {
            cb(&newAdded);
        }
    }

    fn remove(&self) {
        self._clear();
    }
}

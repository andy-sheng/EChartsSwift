// Ported from echarts/src/chart/helper/LargeLineDraw.ts — keep in sync with upstream
//!
//! TODO: progressive rendering (`incrementalPrepareUpdate`, `incrementalUpdate`, `eachRendered`), and with it
//! `_newAdded`, `__startIndex`, `incremental`, the draw cursor `_off`, `notClear` and `reset`/`beforeBrush`. Only then a
//! line that is hovered has data for its tooltip: the handler of `mousemove` sets `hoverDataIdx + __startIndex` as the
//! `dataIndex` (if `hoverDataIdx > 0`). Without a start index that is NaN, which has no data.

// TODO Batch by color

use std::rc::Rc;

use jsvalue::Value;
use zrender::contain::{line as lineContain, quadratic as quadraticContain};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::core::{BoundingRect, PathProxy};
use zrender::graphic::shape::{shape, BuildOptions, FlatPoints};
use zrender::graphic::{Group, Path};
use zrender::{El, ElementHooks};

use super::ILineDraw;
use crate::data::SeriesData;
use crate::util::innerStore::getECData;

shape! {
    LargeLinesPathShape, "largeLines" {
        polyline: bool = false,
        curveness: f64 = 0.0,
        segs: FlatPoints = FlatPoints::default(),
    }
    {
        // upstream: `getDefaultStyle`, `tokens.color.neutral99` is the black of all stroked shapes
        fn strokedByDefault(&self) -> bool {
            true
        }

        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let curveness = self.curveness;
            let mut segs = self.segs.iter().copied();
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

/// The methods that `LargeLinesPath` overrides
struct LargeLinesPathHooks;

impl ElementHooks for LargeLinesPathHooks {
    fn contain(&self, el: &El, x: f64, y: f64) -> Option<bool> {
        let [x, y] = el.tf().transformCoordToLocal(x, y);
        let rect = el.getBoundingRect();

        Some(rect.contain(x, y) && findDataIndex(el, x, y).is_some())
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
}

impl Default for LargeLineDraw {
    fn default() -> LargeLineDraw {
        LargeLineDraw { group: Group::new() }
    }
}

impl LargeLineDraw {
    fn _create(&self) -> El {
        let lineEl = Path::new(LargeLinesPathShape::default());
        *lineEl.cursor.borrow_mut() = "default".into();
        lineEl.ignoreCoarsePointer.set(true);
        lineEl.setHooks(LargeLinesPathHooks);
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
    }

    fn _clear(&self) {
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

    fn remove(&self) {
        self._clear();
    }
}

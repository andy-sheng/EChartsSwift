// Ported from zrender/src/tool/morphPath.ts — keep in sync with upstream

use super::convertPath::pathToBezierCurves;
use super::dividePath::split;
use super::path::clonePath;
use crate::core::curve::cubicSubdivide;
use crate::core::jsMath::{max as mathMax, min as mathMin, round as mathRound, sort};
use crate::core::matrix::MatrixArray;
use crate::core::vector::{lerp, VectorArray};
use crate::core::{platform, PathProxy, Transformable};
use crate::zrender::ZRender;
use crate::{El, Element, ElementAnimateConfig};
use jsvalue::obj;
use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

pub use super::dividePath::split as defaultDividePath;

fn alignSubpath(subpath1: Vec<f64>, subpath2: Vec<f64>) -> (Vec<f64>, Vec<f64>) {
    let len1 = subpath1.len();
    let len2 = subpath2.len();
    if len1 == len2 {
        return (subpath1, subpath2);
    }

    let shorterPath = if len1 < len2 { &subpath1 } else { &subpath2 };
    let shorterLen = shorterPath.len();
    // Should divide excatly
    let diff = len2.abs_diff(len1) / 6;
    let shorterBezierCount = (shorterLen - 2) / 6;
    // Add `diff` number of beziers
    let eachCurveSubDivCount = diff.div_ceil(shorterBezierCount) + 1;

    let mut newSubpath = vec![shorterPath[0], shorterPath[1]];
    let mut remained = diff;

    let mut i = 2;
    while i < shorterLen {
        let mut x0 = shorterPath[i - 2];
        let mut y0 = shorterPath[i - 1];
        let [mut x1, mut y1, mut x2, mut y2, x3, y3] = std::array::from_fn(|k| shorterPath[i + k]);
        i += 6;

        if remained == 0 {
            newSubpath.extend([x1, y1, x2, y2, x3, y3]);
            continue;
        }

        let actualSubDivCount = remained.min(eachCurveSubDivCount - 1) + 1;
        for k in 1..=actualSubDivCount {
            let p = k as f64 / actualSubDivCount as f64;

            let tmpSegX = cubicSubdivide(x0, x1, x2, x3, p);
            let tmpSegY = cubicSubdivide(y0, y1, y2, y3, p);

            // tmpSegX[3] === tmpSegX[4]
            x0 = tmpSegX[3];
            y0 = tmpSegY[3];

            newSubpath.extend([tmpSegX[1], tmpSegY[1], tmpSegX[2], tmpSegY[2], x0, y0]);
            x1 = tmpSegX[5];
            y1 = tmpSegY[5];
            x2 = tmpSegX[6];
            y2 = tmpSegY[6];
            // The last point (x3, y3) is still the same.
        }
        remained -= actualSubDivCount - 1;
    }

    if len1 < len2 { (newSubpath, subpath2) } else { (subpath1, newSubpath) }
}

fn createSubpath(lastSubpathSubpath: &[f64], otherSubpath: &[f64]) -> Vec<f64> {
    let len = lastSubpathSubpath.len();
    let last = &lastSubpathSubpath[len - 2..];

    last.repeat(otherSubpath.len() / 2)
}

/// Make two bezier arrays aligns on structure. To have better animation.
///
/// It will:
/// Make two bezier arrays have same number of subpaths.
/// Make each subpath has equal number of bezier curves.
///
/// array is the convert result of pathToBezierCurves.
pub fn alignBezierCurves(array1: Vec<Vec<f64>>, array2: Vec<Vec<f64>>) -> (Vec<Vec<f64>>, Vec<Vec<f64>>) {
    // The index of the last subpaths that both have
    let mut lastSubpath: Option<usize> = None;

    let mut newArray1: Vec<Vec<f64>> = Vec::new();
    let mut newArray2: Vec<Vec<f64>> = Vec::new();

    let (mut array1, mut array2) = (array1.into_iter(), array2.into_iter());
    loop {
        let (newSubpath1, newSubpath2) = match (array1.next(), array2.next()) {
            (None, None) => break,
            (None, Some(subpath2)) => {
                (createSubpath(lastSubpath.map_or(&subpath2, |last| &newArray1[last]), &subpath2), subpath2)
            }
            (Some(subpath1), None) => {
                let newSubpath2 = createSubpath(lastSubpath.map_or(&subpath1, |last| &newArray2[last]), &subpath1);
                (subpath1, newSubpath2)
            }
            (Some(subpath1), Some(subpath2)) => {
                lastSubpath = Some(newArray1.len());
                alignSubpath(subpath1, subpath2)
            }
        };

        newArray1.push(newSubpath1);
        newArray2.push(newSubpath2);
    }

    (newArray1, newArray2)
}

/// upstream: the members and the replaced methods of a `MorphingPath` and a `CombineMorphingPath`
pub(crate) struct MorphingPath {
    /// NaN if the path has never been morphed. The clone of a path that is being morphed reads it in its `buildPath`.
    __morphT: Rc<Cell<f64>>,
    buildPath: RefCell<Option<Rc<MorphBuildPath>>>,
    /// upstream: `__mOriginal_buildPath`. None if `buildPath` is not modified.
    __mOriginal_buildPath: RefCell<Option<Option<Rc<MorphBuildPath>>>>,
    /// Whether `updateTransform` is replaced by `updateIdentityTransform`
    identityTransform: Cell<bool>,
    /// upstream: `childrenRef`, `__isCombineMorphing`, and the modified `addSelfToZr` and `removeSelfFromZr`
    childrenRef: RefCell<Option<Rc<Vec<El>>>>,
}

impl Default for MorphingPath {
    fn default() -> MorphingPath {
        MorphingPath {
            __morphT: Rc::new(Cell::new(f64::NAN)),
            buildPath: RefCell::default(),
            __mOriginal_buildPath: RefCell::default(),
            identityTransform: Cell::default(),
            childrenRef: RefCell::default(),
        }
    }
}

/// upstream: the method `buildPath` from `prepareMorphPath`
struct MorphBuildPath {
    morphingData: Vec<MorphingData>,
    __morphT: Rc<Cell<f64>>,
}

/// What `Path`, `Element` and `Storage` call where upstream finds a modified method
impl Element {
    fn morphing(&self) -> Option<&MorphingPath> {
        self.asPath()?.morphing.get().map(|morphing| &**morphing)
    }

    /// upstream: `__morphT`
    pub(crate) fn getMorphT(&self) -> Option<f64> {
        Some(self.morphing()?.__morphT.get()).filter(|t| !t.is_nan())
    }

    pub(crate) fn setMorphT(&self, t: f64) {
        if let Some(path) = self.asPath() {
            path.morphing.get_or_init(Box::default).__morphT.set(t);
        }
    }

    /// False if the method is not replaced.
    pub(crate) fn _morphBuildPath(&self, path: &mut PathProxy) -> bool {
        let buildPath = self.morphing().and_then(|morphing| morphing.buildPath.borrow().clone());
        if let Some(buildPath) = &buildPath {
            buildPath.buildPath(path);
        }
        buildPath.is_some()
    }

    /// upstream: `path.buildPath = sourcePath.buildPath`
    pub(crate) fn _copyMorphBuildPath(&self, sourcePath: &Element) {
        let buildPath = sourcePath.morphing().and_then(|morphing| morphing.buildPath.borrow().clone());
        if let Some(path) = self.asPath().filter(|path| buildPath.is_some() || path.morphing.get().is_some()) {
            path.morphing.get_or_init(Box::default).buildPath.replace(buildPath);
        }
    }

    /// Whether `updateTransform` is replaced
    pub(crate) fn _hasIdentityTransform(&self) -> bool {
        self.morphing().is_some_and(|morphing| morphing.identityTransform.get())
    }

    /// upstream: `childrenRef` of a `CombineMorphingPath`
    pub(crate) fn _combineMorphingChildren(&self) -> Option<Rc<Vec<El>>> {
        self.morphing()?.childrenRef.borrow().clone()
    }
}

/// None as the area if there is none
pub fn centroid(array: &[f64]) -> (VectorArray, Option<f64>) {
    // https://en.wikipedia.org/wiki/Centroid#Of_a_polygon
    let mut signedArea = 0.0;
    let mut cx = 0.0;
    let mut cy = 0.0;
    let len = array.len();
    // Polygon should been closed.
    let mut j = len.saturating_sub(2);
    for i in (0..len).step_by(2) {
        let x0 = array[j];
        let y0 = array[j + 1];
        let x1 = array[i];
        let y1 = array[i + 1];
        let a = x0 * y1 - x1 * y0;
        signedArea += a;
        cx += (x0 + x1) * a;
        cy += (y0 + y1) * a;
        j = i;
    }

    if signedArea == 0.0 {
        let at = |i: usize| array.get(i).copied().filter(|value| !value.is_nan()).unwrap_or(0.0);
        return ([at(0), at(1)], None);
    }

    ([cx / signedArea / 3.0, cy / signedArea / 3.0], Some(signedArea))
}

/// Offset the points to find the nearest morphing distance.
/// Return beziers count needs to be offset.
fn findBestRingOffset(
    fromSubBeziers: &[f64], toSubBeziers: &[f64], fromCp: VectorArray, toCp: VectorArray,
) -> usize {
    let bezierCount = (fromSubBeziers.len() - 2) / 6;
    let mut bestScore = f64::INFINITY;
    let mut bestOffset = 0;

    let len = fromSubBeziers.len();
    let len2 = len - 2;
    for offset in 0..bezierCount {
        let cursorOffset = offset * 6;
        let mut score = 0.0;

        for k in (0..len).step_by(2) {
            let idx = if k == 0 { cursorOffset } else { (cursorOffset + k - 2) % len2 + 2 };

            let x0 = fromSubBeziers[idx] - fromCp[0];
            let y0 = fromSubBeziers[idx + 1] - fromCp[1];
            let x1 = toSubBeziers[k] - toCp[0];
            let y1 = toSubBeziers[k + 1] - toCp[1];

            let dx = x1 - x0;
            let dy = y1 - y0;
            score += dx * dx + dy * dy;
        }
        if score < bestScore {
            bestScore = score;
            bestOffset = offset;
        }
    }

    bestOffset
}

fn reverse(array: &[f64]) -> Vec<f64> {
    array.rchunks_exact(2).flatten().copied().collect()
}

struct MorphingData {
    from: Vec<f64>,
    to: Vec<f64>,
    fromCp: VectorArray,
    toCp: VectorArray,
    rotation: f64,
}

/// If we interpolating between two bezier curve arrays.
/// It will have many broken effects during the transition.
/// So we try to apply an extra rotation which can make each bezier curve morph as small as possible.
fn findBestMorphingRotation(
    fromArr: &[Vec<f64>], toArr: &[Vec<f64>], searchAngleIteration: f64, searchAngleRange: f64,
) -> Vec<MorphingData> {
    let mut result = Vec::with_capacity(fromArr.len());

    let mut fromNeedsReverse = None;

    for (fromSubpathBezier, toSubpathBezier) in fromArr.iter().zip(toArr) {
        let (fromCp, fromArea) = centroid(fromSubpathBezier);
        let (toCp, toArea) = centroid(toSubpathBezier);

        // Reverse from array if two have different directions.
        // Determine the clockwise based on the first subpath.
        // Reverse all subpaths or not. Avoid winding rule changed.
        let isNegative = |area: Option<f64>| area.is_some_and(|area| area < 0.0);
        let fromNeedsReverse = *fromNeedsReverse.get_or_insert(isNegative(fromArea) != isNegative(toArea));

        let len = fromSubpathBezier.len();
        let mut newFromSubpathBezier = vec![0.0; len];
        let mut newToSubpathBezier = vec![f64::NAN; len];
        let mut bestAngle = 0.0;
        let mut bestScore = f64::INFINITY;
        let mut tmpArr = vec![0.0; len];

        let reversed;
        let fromSubpathBezier = if fromNeedsReverse {
            // Make sure clockwise
            reversed = reverse(fromSubpathBezier);
            &reversed
        } else {
            fromSubpathBezier
        };
        let offset = findBestRingOffset(fromSubpathBezier, toSubpathBezier, fromCp, toCp) * 6;

        let len2 = len - 2;
        for k in (0..len2).step_by(2) {
            // Not include the start point.
            let idx = (offset + k) % len2 + 2;
            newFromSubpathBezier[k + 2] = fromSubpathBezier[idx] - fromCp[0];
            newFromSubpathBezier[k + 3] = fromSubpathBezier[idx + 1] - fromCp[1];
        }
        newFromSubpathBezier[0] = fromSubpathBezier[offset] - fromCp[0];
        newFromSubpathBezier[1] = fromSubpathBezier[offset + 1] - fromCp[1];

        if searchAngleIteration > 0.0 {
            let step = searchAngleRange / searchAngleIteration;
            let mut angle = -searchAngleRange / 2.0;
            while angle <= searchAngleRange / 2.0 {
                let sa = angle.sin();
                let ca = angle.cos();
                let mut score = 0.0;

                for k in (0..len).step_by(2) {
                    let x0 = newFromSubpathBezier[k];
                    let y0 = newFromSubpathBezier[k + 1];
                    let x1 = toSubpathBezier[k] - toCp[0];
                    let y1 = toSubpathBezier[k + 1] - toCp[1];

                    // Apply rotation on the target point.
                    let newX1 = x1 * ca - y1 * sa;
                    let newY1 = x1 * sa + y1 * ca;

                    tmpArr[k] = newX1;
                    tmpArr[k + 1] = newY1;

                    let dx = newX1 - x0;
                    let dy = newY1 - y0;

                    // Use dot product to have min direction change.
                    // const d = Math.sqrt(x0 * x0 + y0 * y0);
                    // score += x0 * dx / d + y0 * dy / d;
                    score += dx * dx + dy * dy;
                }

                if score < bestScore {
                    bestScore = score;
                    bestAngle = angle;
                    // Copy.
                    newToSubpathBezier.copy_from_slice(&tmpArr);
                }
                angle += step;
            }
        } else {
            for i in (0..len).step_by(2) {
                newToSubpathBezier[i] = toSubpathBezier[i] - toCp[0];
                newToSubpathBezier[i + 1] = toSubpathBezier[i + 1] - toCp[1];
            }
        }

        result.push(MorphingData {
            from: newFromSubpathBezier,
            to: newToSubpathBezier,
            fromCp,
            toCp,
            rotation: -bestAngle,
        });
    }
    result
}

pub fn isCombineMorphing(path: &Element) -> bool {
    path._combineMorphingChildren().is_some()
}

pub fn isMorphing(el: &Element) -> bool {
    el.getMorphT().is_some_and(|t| t >= 0.0)
}

fn restoreBuildPath(path: &MorphingPath) {
    if let Some(original) = path.__mOriginal_buildPath.take() {
        path.buildPath.replace(original);
    }
}

fn restoreUpdateTransform(el: &Element) {
    if let Some(path) = el.morphing() {
        path.identityTransform.set(false);
    }
}

fn applyTransformOnBeziers(bezierCurves: &mut [Vec<f64>], mm: &MatrixArray) {
    for point in bezierCurves.iter_mut().flat_map(|subBeziers| subBeziers.chunks_exact_mut(2)) {
        let [x, y] = [point[0], point[1]];

        point[0] = mm[0] * x + mm[2] * y + mm[4];
        point[1] = mm[1] * x + mm[3] * y + mm[5];
    }
}

fn prepareMorphPath(fromPath: &El, toPath: &El) {
    let Some(toPathData) = toPath.asPath() else { return };
    let fromPathProxy = fromPath.getUpdatedPathProxy();
    let toPathProxy = toPath.getUpdatedPathProxy();

    let (mut fromBezierCurves, mut toBezierCurves) =
        alignBezierCurves(pathToBezierCurves(&fromPathProxy), pathToBezierCurves(&toPathProxy));

    let fromPathTransform = fromPath.getComputedTransform();
    let toPathTransform = toPath.getComputedTransform();
    if let Some(fromPathTransform) = &fromPathTransform {
        applyTransformOnBeziers(&mut fromBezierCurves, fromPathTransform);
    }
    if let Some(toPathTransform) = &toPathTransform {
        applyTransformOnBeziers(&mut toBezierCurves, toPathTransform);
    }
    let morphing = toPathData.morphing.get_or_init(Box::default);
    // Just ignore transform
    morphing.identityTransform.set(true);
    toPath.tfMut().transform = None;

    let morphingData = findBestMorphingRotation(&fromBezierCurves, &toBezierCurves, 10.0, PI);

    let buildPath = MorphBuildPath { morphingData, __morphT: morphing.__morphT.clone() };
    let original = morphing.buildPath.replace(Some(Rc::new(buildPath)));
    morphing.__mOriginal_buildPath.borrow_mut().get_or_insert(original);
}

impl MorphBuildPath {
    fn buildPath(&self, path: &mut PathProxy) {
        let t = self.__morphT.get();
        let onet = 1.0 - t;

        let mut tmpArr: Vec<f64> = Vec::new();

        for item in &self.morphingData {
            let MorphingData { from, to, fromCp, toCp, rotation } = item;
            let angle = rotation * t;
            let sa = angle.sin();
            let ca = angle.cos();

            let newCp = lerp(*fromCp, *toCp, t);

            tmpArr.clear();
            for (from, to) in from.chunks_exact(2).zip(to.chunks_exact(2)) {
                let x = from[0] * onet + to[0] * t;
                let y = from[1] * onet + to[1] * t;

                tmpArr.push((x * ca - y * sa) + newCp[0]);
                tmpArr.push((x * sa + y * ca) + newCp[1]);
            }

            let mut x0 = tmpArr[0];
            let mut y0 = tmpArr[1];

            path.moveTo(x0, y0);

            for curve in tmpArr[2..].chunks_exact(6) {
                let &[x1, y1, x2, y2, x3, y3] = curve else { break };

                // Is a line.
                if x0 == x1 && y0 == y1 && x2 == x3 && y2 == y3 {
                    path.lineTo(x3, y3);
                } else {
                    path.bezierCurveTo(x1, y1, x2, y2, x3, y3);
                }
                x0 = x3;
                y0 = y3;
            }
        }
    }
}

/// Morphing from old path to new path.
pub fn morphPath(fromPath: &El, toPath: &El, animationOpts: &ElementAnimateConfig) {
    let oldDone = animationOpts.done.clone();
    // const oldAborted = animationOpts.aborted;
    let oldDuring = animationOpts.during.clone();

    prepareMorphPath(fromPath, toPath);

    toPath.setMorphT(0.0);

    // The animation belongs to the path, so it must not own it.
    let [duringPath, donePath] = [Rc::downgrade(toPath), Rc::downgrade(toPath)];

    let restoreToPath = move || {
        let Some(toPath) = donePath.upgrade() else { return };
        let (Some(path), Some(morphing)) = (toPath.asPath(), toPath.morphing()) else { return };
        restoreBuildPath(morphing);
        restoreUpdateTransform(&toPath);
        // Mark as not in morphing
        toPath.setMorphT(-1.0);
        // Cleanup.
        path.createPathProxy();
        toPath.dirtyShape();
    };

    let cfg = ElementAnimateConfig {
        during: Some(Rc::new(move |p| {
            if let Some(toPath) = duringPath.upgrade() {
                toPath.dirtyShape();
            }
            if let Some(oldDuring) = &oldDuring {
                oldDuring(p);
            }
        })),
        done: Some(Rc::new(move || {
            restoreToPath();
            if let Some(oldDone) = &oldDone {
                oldDone();
            }
        })),
        // NOTE: Don't do restore if aborted.
        // Because all status was just set when animation started.
        // aborted() {
        //     oldAborted && oldAborted();
        // }
        ..animationOpts.clone()
    };
    toPath.animateTo(&obj! { __morphT: 1.0 }, &cfg, None);
}

// https://github.com/mapbox/earcut/blob/master/src/earcut.js#L437
// https://jsfiddle.net/pissang/2jk7x145/
// function zOrder(x: number, y: number, minX: number, minY: number, maxX: number, maxY: number) {
//     // Normalize coords to 0 - 1
//     // The transformed into non-negative 15-bit integer range
//     x = (maxX === minX) ? 0 : Math.round(32767 * (x - minX) / (maxX - minX));
//     y = (maxY === minY) ? 0 : Math.round(32767 * (y - minY) / (maxY - minY));

//     x = (x | (x << 8)) & 0x00FF00FF;
//     x = (x | (x << 4)) & 0x0F0F0F0F;
//     x = (x | (x << 2)) & 0x33333333;
//     x = (x | (x << 1)) & 0x55555555;

//     y = (y | (y << 8)) & 0x00FF00FF;
//     y = (y | (y << 4)) & 0x0F0F0F0F;
//     y = (y | (y << 2)) & 0x33333333;
//     y = (y | (y << 1)) & 0x55555555;

//     return x | (y << 1);
// }

// https://github.com/w8r/hilbert/blob/master/hilbert.js#L30
// https://jsfiddle.net/pissang/xdnbzg6v/
fn hilbert(x: f64, y: f64, minX: f64, minY: f64, maxX: f64, maxY: f64) -> f64 {
    let bits = 16;
    let mut x = if maxX == minX { 0.0 } else { mathRound(32767.0 * (x - minX) / (maxX - minX)) };
    let mut y = if maxY == minY { 0.0 } else { mathRound(32767.0 * (y - minY) / (maxY - minY)) };

    let mut d = 0.0;
    // (upstream goes on with fractions, which change nothing any more.)
    let mut s = (1i32 << bits) / 2;
    while s > 0 {
        let rx = i32::from((x as i32 & s) > 0);
        let ry = i32::from((y as i32 & s) > 0);

        let side = f64::from(s);
        d += side * side * f64::from((3 * rx) ^ ry);

        if ry == 0 {
            if rx == 1 {
                x = side - 1.0 - x;
                y = side - 1.0 - y;
            }
            std::mem::swap(&mut x, &mut y);
        }
        s /= 2;
    }
    d
}

// Sort paths on hilbert. Not using z-order because it may still have large cross.
// So the left most source can animate to the left most target, not right most target.
// Hope in this way. We can make sure each element is animated to the proper target. Not the farthest.
fn sortPaths(pathList: Vec<El>) -> Vec<El> {
    let mut xMin = f64::INFINITY;
    let mut yMin = f64::INFINITY;
    let mut xMax = f64::NEG_INFINITY;
    let mut yMax = f64::NEG_INFINITY;
    let mut centerOf = |path: &El| {
        let rect = path.getBoundingRect();
        let m = path.getComputedTransform();
        let x = rect.x + rect.width / 2.0 + m.map_or(0.0, |m| m[4]);
        let y = rect.y + rect.height / 2.0 + m.map_or(0.0, |m| m[5]);
        xMin = mathMin(x, xMin);
        yMin = mathMin(y, yMin);
        xMax = mathMax(x, xMax);
        yMax = mathMax(y, yMax);
        [x, y]
    };
    let cps: Vec<VectorArray> = pathList.iter().map(&mut centerOf).collect();

    let zOf = |cp: VectorArray| hilbert(cp[0], cp[1], xMin, yMin, xMax, yMax);
    let mut items: Vec<(f64, El)> = cps.into_iter().map(zOf).zip(pathList).collect();

    sort(&mut items, |a, b| a.0 - b.0);
    items.into_iter().map(|item| item.1).collect()
}

pub struct DividePathParams<'a> {
    pub path: &'a El,
    pub count: usize,
}

pub type DividePath = Rc<dyn Fn(&DividePathParams) -> Vec<El>>;

/// It gets the index, the count, the path that is left and the one that is reached.
pub type IndividualDelay = Rc<dyn Fn(usize, usize, &El, &El) -> f64>;

#[derive(Clone, Default)]
pub struct CombineConfig {
    pub animation: ElementAnimateConfig,
    /// Transform of returned will be ignored.
    pub dividePath: Option<DividePath>,
    /// delay of each individual.
    /// Because individual are sorted on z-order. The index is also sorted top-left / right-down.
    pub individualDelay: Option<IndividualDelay>,
    // If sort splitted paths so the movement between them can be more natural
    // sort?: boolean
}

impl CombineConfig {
    fn divide(&self, params: DividePathParams) -> Vec<El> {
        match &self.dividePath {
            Some(dividePath) => dividePath(&params),
            None => split(params.path, params.count),
        }
    }

    /// The animation of one of the paths
    fn individual(&self, idx: usize, count: usize, from: &El, to: &El) -> ElementAnimateConfig {
        let mut animationOpts = self.animation.clone();
        if let Some(individualDelay) = &self.individualDelay {
            let delay = animationOpts.delay.filter(|delay| !delay.is_nan()).unwrap_or(0.0);
            animationOpts.delay = Some(delay + individualDelay(idx, count, from, to));
        }
        animationOpts
    }
}

/// What `combineMorph` and `separateMorph` return
#[derive(Default)]
pub struct MorphIndividuals {
    pub fromIndividuals: Vec<El>,
    pub toIndividuals: Vec<El>,
    pub count: usize,
}

fn createEmptyReturn() -> MorphIndividuals {
    MorphIndividuals::default()
}

fn addFromPath(fromPathList: &mut Vec<El>, fromList: &[El]) {
    for from in fromList {
        if let Some(children) = from._combineMorphingChildren() {
            addFromPath(fromPathList, &children);
        } else if from.asPath().is_some() {
            fromPathList.push(from.clone());
        }
    }
}

/// Make combine morphing from many paths to one.
/// Will return a group to replace the original path.
pub fn combineMorph(fromList: &[El], toPath: &El, animationOpts: &CombineConfig) -> MorphIndividuals {
    let mut fromPathList = Vec::new();
    addFromPath(&mut fromPathList, fromList);

    let separateCount = fromPathList.len();

    // fromPathList.length is 0.
    if separateCount == 0 {
        return createEmptyReturn();
    }
    let Some(toPathData) = toPath.asPath() else { return createEmptyReturn() };

    let toSubPathList = animationOpts.divide(DividePathParams { path: toPath, count: separateCount });
    if toSubPathList.len() != separateCount {
        platform::log("Invalid morphing: unmatched splitted path");
        return createEmptyReturn();
    }

    let fromPathList = sortPaths(fromPathList);
    let toSubPathList = Rc::new(sortPaths(toSubPathList));

    let oldDone = animationOpts.animation.done.clone();
    // const oldAborted = animationOpts.aborted;
    let oldDuring = animationOpts.animation.during.clone();
    let individualDelay = &animationOpts.individualDelay;

    let identityTransform = Transformable::default();

    for (from, to) in fromPathList.iter().zip(&*toSubPathList) {
        *to.parent.borrow_mut() = Rc::downgrade(toPath);

        // Ignore transform in each subpath.
        to.tfMut().copyTransform(&identityTransform);

        // Will do morphPath for each individual if individualDelay is set.
        if individualDelay.is_none() {
            prepareMorphPath(from, to);
        }
    }

    // `addSelfToZr` and `removeSelfFromZr` do the same with these children afterwards.
    toPathData.morphing.get_or_init(Box::default).childrenRef.replace(Some(toSubPathList.clone()));

    // The animations belong to the path and to its children, so they must not own the path.
    let doneToPath = Rc::downgrade(toPath);
    let restoreToPath = move || {
        let Some(toPath) = doneToPath.upgrade() else { return };
        // Mark as not in morphing
        toPath.setMorphT(-1.0);
        if let Some(morphing) = toPath.morphing() {
            morphing.childrenRef.take();
        }
    };

    let toLen = toSubPathList.len();

    if individualDelay.is_some() {
        let animating = Cell::new(toLen);
        let eachDone: Rc<dyn Fn()> = Rc::new(move || {
            animating.set(animating.get() - 1);
            if animating.get() == 0 {
                restoreToPath();
                if let Some(oldDone) = &oldDone {
                    oldDone();
                }
            }
        });
        // Animate each element individually.
        for (i, (from, to)) in fromPathList.iter().zip(&*toSubPathList).enumerate() {
            // TODO only call during once?
            let mut indivdualAnimationOpts = animationOpts.individual(i, toLen, from, to);
            indivdualAnimationOpts.done = Some(eachDone.clone());
            morphPath(from, to, &indivdualAnimationOpts);
        }
    } else {
        toPath.setMorphT(0.0);
        let duringToPath = Rc::downgrade(toPath);
        let children = toSubPathList.clone();
        let fromList: Vec<_> = fromList.iter().map(Rc::downgrade).collect();
        let cfg = ElementAnimateConfig {
            during: Some(Rc::new(move |p| {
                let t = duringToPath.upgrade().and_then(|toPath| toPath.getMorphT());
                for child in children.iter() {
                    child.setMorphT(t.unwrap_or(f64::NAN));
                    child.dirtyShape();
                }
                if let Some(oldDuring) = &oldDuring {
                    oldDuring(p);
                }
            })),
            done: Some(Rc::new(move || {
                restoreToPath();
                for from in fromList.iter().filter_map(|from| from.upgrade()) {
                    restoreUpdateTransform(&from);
                }
                if let Some(oldDone) = &oldDone {
                    oldDone();
                }
            })),
            ..animationOpts.animation.clone()
        };
        toPath.animateTo(&obj! { __morphT: 1.0 }, &cfg, None);
    }

    if let Some(zr) = toPath.zr() {
        addToSubPathListToZr(&toSubPathList, &zr);
    }

    MorphIndividuals { fromIndividuals: fromPathList, toIndividuals: toSubPathList.to_vec(), count: toLen }
}

pub(crate) fn addToSubPathListToZr(toSubPathList: &[El], zr: &Rc<ZRender>) {
    for toSubPath in toSubPathList {
        toSubPath.addSelfToZr(zr);
    }
}

pub type SeparateConfig = CombineConfig;
// // If the from path of separate animation is doing combine animation.
// // And the paths number is not same with toPathList. We need to do enter/leave animation
// // on the missing/spare paths.
// enter?: (el: Path) => void
// leave?: (el: Path) => void

/// Make separate morphing from one path to many paths.
/// Make the MorphingKind of `toPath` become `'ONE_ONE'`.
pub fn separateMorph(fromPath: &El, toPathList: Vec<El>, animationOpts: &SeparateConfig) -> MorphIndividuals {
    let toLen = toPathList.len();
    let mut fromPathList: Vec<El> = Vec::new();

    // This case most happen when a combining path is called to reverse the animation
    // to its original separated state.
    if let Some(children) = fromPath._combineMorphingChildren() {
        addFromPath(&mut fromPathList, &children);

        let fromLen = fromPathList.len();
        if fromLen == 0 {
            return createEmptyReturn();
        }
        for i in fromLen..toLen {
            // Create a clone
            fromPathList.push(clonePath(&fromPathList[(i - fromLen) % fromLen], false));
        }
        // Else simply remove if fromLen > toLen
        fromPathList.truncate(toLen);
    } else {
        fromPathList = animationOpts.divide(DividePathParams { path: fromPath, count: toLen });
        if let Some(fromPathTransform) = fromPath.getComputedTransform() {
            for path in &fromPathList {
                // Force use transform of source path.
                path.tfMut().setLocalTransform(&fromPathTransform);
            }
        }
        if fromPathList.len() != toLen {
            platform::log("Invalid morphing: unmatched splitted path");
            return createEmptyReturn();
        }
    }

    let fromPathList = sortPaths(fromPathList);
    let toPathList = sortPaths(toPathList);

    for (i, (from, to)) in fromPathList.iter().zip(&toPathList).enumerate() {
        morphPath(from, to, &animationOpts.individual(i, toLen, from, to));
    }

    MorphIndividuals { fromIndividuals: fromPathList, toIndividuals: toPathList, count: toLen }
}

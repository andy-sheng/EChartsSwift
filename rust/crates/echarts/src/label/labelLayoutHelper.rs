// Ported from echarts/src/label/labelLayoutHelper.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};

use jsvalue::Value;
use zrender::core::jsMath::{compare, max as mathMax, min as mathMin};
use zrender::core::matrix::MatrixArray;
use zrender::core::{BoundingRect, BoundingRectIntersectOpt, OrientedBoundingRect, Point};
use zrender::{El, Element};

use super::labelStyle::{LABEL_MARGIN_TYPE_MIN_MARGIN, LABEL_MARGIN_TYPE_TEXT_MARGIN};
use crate::util::graphic::{expandOrShrinkRect, isBoundingRectAxisAligned};

/// Format: `[top, right, bottom, left]`
pub type MarginForce = [Option<f64>; 4];

/// @see `SavedLabelAttr` in `LabelManager.ts`
#[derive(Clone, Copy, Default)]
pub struct LabelDefaultAttr {
    pub ignore: bool,
    pub labelGuideIgnore: bool,
}

/// This is the input for label layout and overlap resolving.
#[derive(Clone)]
pub struct LabelLayoutBase {
    pub label: El,
    pub labelLine: Option<El>,
    /// `LabelLayoutOption`
    pub layoutOption: Value,
    pub priority: f64,
    // @see `SavedLabelAttr` in `LabelManager.ts`
    pub defaultAttr: LabelDefaultAttr,
    // To replace user specified `textMargin` or `minMargin`.
    // Format: `[top, right, bottom, left]`
    // e.g., `[0, null, 0, null]` means that the top and bottom margin is replaced as `0`,
    //  and use the original settings of left and right margin.
    pub marginForce: Option<MarginForce>,
    // For backward compatibility for `minMargin`. `minMargin` can only be a number rather than number[],
    // some series only apply `minMargin` on top/bottom but disregard left/right.
    pub minMarginForce: Option<MarginForce>,
    // If no `textMargin` and `minMargin` is specified, use this as default.
    // Format: `[top, right, bottom, left]`
    pub marginDefault: Option<[f64; 4]>,

    // In grid (Cartesian) estimation process (for `grid.containLabel` and related overflow resolving handlings),
    // the `gridRect` is shrunk gradually according to the last union boundingRect of the axis labels and names.
    // But the `ignore` strategy (such as in `hideOverlap` and `fixMinMaxLabelShow`) affects this process
    // significantly - the outermost labels might be determined `ignore:true` in a big `gridRect`, but be determined
    // `ignore:false` in a shrunk `gridRect`. (e.g., if the third label touches the outermost label in a shrunk
    // `gridRect`.) That probably causes the result overflowing unexpectedly.
    // Therefore, `suggestIgnore` is introduced to ensure the `ignore` consistent during that estimation process.
    // It suggests that this label has the lowest priority in ignore-if-overlap strategy.
    pub suggestIgnore: bool,
}

impl LabelLayoutBase {
    pub fn new(label: &El) -> LabelLayoutBase {
        LabelLayoutBase {
            label: label.clone(),
            labelLine: None,
            layoutOption: Value::Undefined,
            priority: 0.0,
            defaultAttr: LabelDefaultAttr::default(),
            marginForce: None,
            minMarginForce: None,
            marginDefault: None,
            suggestIgnore: false,
        }
    }
}

/// These props may be modified directly (rather than recreate) for performance consideration.
#[derive(Clone, Default)]
pub struct LabelGeometry {
    /// If `None`, `ignore` counts instead.
    label: Option<El>,
    // Only ignore is necessary in intersection check.
    pub ignore: bool,
    // Global rect from `localRect`
    pub rect: BoundingRect,
    // Weither the localRect aligns to screen-pixel x or y axis.
    pub axisAligned: bool,
    // Considering performance, obb is not created until it is really needed.
    // Use `ensureOBB(labelLayout)` to create and cache obb before using it,
    // created by `localRect`&`transform`.
    obb: RefCell<Option<OrientedBoundingRect>>,
    // localRect of the label.
    pub localRect: BoundingRect,
    // The transform of `label`. Be `None` if no `transform`, which follows
    // the rule of `Element['transform']`, and bypass some unnecessary calculation.
    pub transform: Option<MatrixArray>,
}

impl LabelGeometry {
    fn isIgnored(&self) -> bool {
        self.label.as_ref().map_or(self.ignore, |label| label.ignore.get())
    }
}

/// A label with its geometry, which may not be computed yet.
///
/// upstream: `LabelLayoutData` and `LabelLayoutWithGeometry`
#[derive(Clone)]
pub struct LabelLayoutData {
    pub base: LabelLayoutBase,
    pub geometry: LabelGeometry,
    dirty: Cell<bool>,
}

impl LabelLayoutData {
    pub fn new(base: LabelLayoutBase) -> LabelLayoutData {
        LabelLayoutData { base, geometry: LabelGeometry::default(), dirty: Cell::new(true) }
    }
}

pub fn setLabelLayoutDirty(labelLayout: &LabelLayoutData) {
    labelLayout.dirty.set(true);
}

/// \[CAUTION]
///  - No auto dirty propagation mechanism yet. If the transform of the raw label or any of its ancestors is
///    changed, must sync the changes to the props of `LabelGeometry` by:
///    either explicitly call:
///      `setLabelLayoutDirty(labelLayout, true); ensureLabelLayoutWithGeometry(labelLayout);`
///    or call (if only translation is performed):
///      `labelLayoutApplyTranslation(labelLayout);`
///  - `label.ignore` is not necessarily falsy, and not considered in computing `LabelGeometry`,
///    since it might be modified by some overlap resolving handling.
///  - To duplicate or make a variation:
///    use `newLabelLayoutWithGeometry`.
pub fn ensureLabelLayoutWithGeometry(labelLayout: &mut LabelLayoutData) {
    if labelLayout.dirty.replace(false) {
        labelLayout.geometry = computeLabelGeometry(&labelLayout.base);
    }
}

pub fn computeLabelGeometry(opt: &LabelLayoutBase) -> LabelGeometry {
    let label = &opt.label;
    let rawTransform = label.getComputedTransform();

    // NOTE: should call `getBoundingRect` after `getComputedTransform`, or may get an inaccurate bounding rect.
    //  The reason is that `getComputedTransform` calls `__host.updateInnerText()` internally, which updates the label
    //  by `textConfig` mounted on the host.
    // PENDING: add a dirty bit for that in zrender?
    let mut localRect = label.getBoundingRect();

    let (margin, marginType) = {
        let style = label.style();
        let margin = style.at("margin").as_array().map(|_| {
            let margin = style.at("margin");
            [0, 1, 2, 3].map(|i| margin.at(i).to_number())
        });
        match style.at("__marginType").as_f64() {
            None if opt.marginDefault.is_some() => (opt.marginDefault, Some(LABEL_MARGIN_TYPE_TEXT_MARGIN)),
            marginType => (margin, marginType),
        }
    };
    let isMinMargin = marginType == Some(LABEL_MARGIN_TYPE_MIN_MARGIN);
    // `textMargin` and `minMargin` can not exist both.
    let labelMargin: [f64; 4] = std::array::from_fn(|i| {
        let minMarginForce = opt.minMarginForce.filter(|_| isMinMargin).and_then(|force| force[i]);
        let marginForce = || opt.marginForce.and_then(|force| force[i]);
        minMarginForce.or_else(marginForce).unwrap_or(margin.map_or(0.0, |margin| margin[i]))
    });
    if marginType == Some(LABEL_MARGIN_TYPE_TEXT_MARGIN) {
        expandOrShrinkRect(&mut localRect, labelMargin, false, false, [0.0; 2]);
    }

    let mut globalRect = localRect;
    if rawTransform.is_some() {
        globalRect.applyTransform(rawTransform.as_ref());
    }

    // Notice: label.style.margin is actually `minMargin / 2`, handled by `setTextStyleCommon`.
    if isMinMargin {
        expandOrShrinkRect(&mut globalRect, labelMargin, false, false, [0.0; 2]);
    }

    LabelGeometry {
        label: Some(label.clone()),
        ignore: false,
        rect: globalRect,
        axisAligned: isBoundingRectAxisAligned(rawTransform.as_ref()),
        obb: RefCell::new(None),
        localRect,
        transform: rawTransform,
    }
}

/// For a rect that is no label
pub fn computeLabelGeometry2(rawLocalRect: &BoundingRect, rawTransform: Option<&MatrixArray>) -> LabelGeometry {
    let mut rect = *rawLocalRect;
    if rawTransform.is_some() {
        rect.applyTransform(rawTransform);
    }
    LabelGeometry {
        label: None,
        ignore: false,
        rect,
        axisAligned: isBoundingRectAxisAligned(rawTransform),
        obb: RefCell::new(None),
        localRect: *rawLocalRect,
        transform: rawTransform.copied(),
    }
}

/// This is a shortcut of
///   ```js
///   labelLayout.label.x = newX;
///   labelLayout.label.y = newY;
///   setLabelLayoutDirty(labelLayout, true);
///   ensureLabelLayoutWithGeometry(labelLayout);
///   ```
/// and provide better performance in this common case.
pub fn labelLayoutApplyTranslation(labelLayout: &mut LabelLayoutData, offset: Point) {
    {
        let mut transform = labelLayout.base.label.tfMut();
        transform.x += offset.x;
        transform.y += offset.y;
    }
    labelLayout.base.label.markRedraw();

    let geometry = &mut labelLayout.geometry;
    if let Some(transform) = &mut geometry.transform {
        transform[4] += offset.x;
        transform[5] += offset.y;
    }

    geometry.rect.x += offset.x;
    geometry.rect.y += offset.y;

    if let Some(obb) = &mut *geometry.obb.borrow_mut() {
        obb.fromBoundingRect(&geometry.localRect, geometry.transform.as_ref());
    }
}

/// To duplicate or make a variation of a label layout.
/// Copy the only relevant properties to avoid the conflict or wrongly reuse of the props of `LabelLayoutWithGeometry`.
pub fn newLabelLayoutWithGeometry(base: LabelLayoutBase) -> LabelLayoutData {
    let mut layout = LabelLayoutData::new(base);
    ensureLabelLayoutWithGeometry(&mut layout);
    layout
}

/// Create obb if no one, can cache it.
fn ensureOBB(labelGeometry: &LabelGeometry) -> std::cell::RefMut<'_, OrientedBoundingRect> {
    std::cell::RefMut::map(labelGeometry.obb.borrow_mut(), |obb| {
        obb.get_or_insert_with(|| OrientedBoundingRect::new(&labelGeometry.localRect, labelGeometry.transform.as_ref()))
    })
}

/// What `shiftLayoutOnXY` moves
pub trait ShiftLayoutItem {
    fn label(&self) -> &El;
    fn rect(&self) -> &BoundingRect;
    fn rectMut(&mut self) -> &mut BoundingRect;
}

impl ShiftLayoutItem for LabelLayoutData {
    fn label(&self) -> &El {
        &self.base.label
    }
    fn rect(&self) -> &BoundingRect {
        &self.geometry.rect
    }
    fn rectMut(&mut self) -> &mut BoundingRect {
        &mut self.geometry.rect
    }
}

impl<T: ShiftLayoutItem> ShiftLayoutItem for &mut T {
    fn label(&self) -> &El {
        (**self).label()
    }
    fn rect(&self) -> &BoundingRect {
        (**self).rect()
    }
    fn rectMut(&mut self) -> &mut BoundingRect {
        (**self).rectMut()
    }
}

/// Adjust labels on x/y direction to avoid overlap.
///
/// PENDING: the current implementation is based on the global bounding rect rather than the local rect,
///  which may be not preferable in some edge cases when the label has rotation, but works for most cases,
///  since rotation is unnecessary when there is sufficient space, while squeezing is applied regardless
///  of overlapping when there is no enough space.
///
/// NOTICE:
///  - The input `list` and its content will be modified (sort, label.x/y, rect).
///  - The caller should sync the modifications to the other parts by
///    `setLabelLayoutDirty` and `ensureLabelLayoutWithGeometry` if needed.
///
/// @param xyDimIdx 0 for x, 1 for y
/// @param minBound for x, leftBound; for y, topBound
/// @param maxBound for x, rightBound; for y, bottomBound
/// @param balanceShift
///    If average the shifts on all labels and add them to 0
///    TODO: Not sure if should enable it.
///    Pros: The angle of lines will distribute more equally
///    Cons: In some layout. It may not what user wanted. like in pie. the label of last sector is usually changed unexpectedly.
///
/// @return adjusted
pub fn shiftLayoutOnXY<T: ShiftLayoutItem>(
    list: &mut [T],
    xyDimIdx: usize,
    minBound: f64,
    maxBound: f64,
    balanceShift: bool,
) -> bool {
    let len = list.len();
    if len < 2 {
        return false;
    }

    let mut shift = Shift { list, xyDimIdx, adjusted: false };
    shift.list.sort_by(|a, b| {
        let position = |item: &T| if xyDimIdx == 0 { item.rect().x } else { item.rect().y };
        compare(position(a), position(b))
    });

    let mut lastPos = 0.0;

    let mut totalShifts = 0.0;
    for i in 0..len {
        let delta = shift.position(i) - lastPos;
        if delta < 0.0 {
            shift.shiftList(-delta, i, i + 1);
        }
        totalShifts += mathMax(-delta, 0.0);

        lastPos = shift.position(i) + shift.size(i);
    }
    if totalShifts > 0.0 && balanceShift {
        // Shift back to make the distribution more equally.
        shift.shiftList(-totalShifts / len as f64, 0, len);
    }

    // TODO bleedMargin?
    // `[minGap, maxGap]`
    let gaps = |shift: &Shift<T>| {
        [shift.position(0) - minBound, maxBound - shift.position(len - 1) - shift.size(len - 1)]
    };

    // If ends exceed two bounds, squeeze at most 80%, then take the gap of two bounds.
    let [minGap, maxGap] = gaps(&shift);
    if minGap < 0.0 {
        shift.squeezeGaps(-minGap, 0.8);
    }
    if maxGap < 0.0 {
        shift.squeezeGaps(maxGap, 0.8);
    }
    let [minGap, maxGap] = gaps(&shift);
    shift.takeBoundsGap(minGap, maxGap, 1.0);
    shift.takeBoundsGap(maxGap, minGap, -1.0);

    // Handle bailout when there is not enough space.
    let [minGap, maxGap] = gaps(&shift);

    if minGap < 0.0 {
        shift.squeezeWhenBailout(-minGap);
    }
    if maxGap < 0.0 {
        shift.squeezeWhenBailout(maxGap);
    }

    shift.adjusted
}

struct Shift<'a, T> {
    list: &'a mut [T],
    xyDimIdx: usize,
    adjusted: bool,
}

impl<T: ShiftLayoutItem> Shift<'_, T> {
    fn position(&self, i: usize) -> f64 {
        let rect = self.list[i].rect();
        if self.xyDimIdx == 0 { rect.x } else { rect.y }
    }

    fn size(&self, i: usize) -> f64 {
        let rect = self.list[i].rect();
        if self.xyDimIdx == 0 { rect.width } else { rect.height }
    }

    fn takeBoundsGap(&mut self, gapThisBound: f64, gapOtherBound: f64, moveDir: f64) {
        if gapThisBound < 0.0 {
            // Move from other gap if can.
            let moveFromMaxGap = mathMin(gapOtherBound, -gapThisBound);
            if moveFromMaxGap > 0.0 {
                self.shiftList(moveFromMaxGap * moveDir, 0, self.list.len());
                let remained = moveFromMaxGap + gapThisBound;
                if remained < 0.0 {
                    self.squeezeGaps(-remained * moveDir, 1.0);
                }
            } else {
                self.squeezeGaps(-gapThisBound * moveDir, 1.0);
            }
        }
    }

    fn shiftList(&mut self, delta: f64, start: usize, end: usize) {
        if delta != 0.0 {
            self.adjusted = true;
        }
        for item in &mut self.list[start..end] {
            let rect = item.rectMut();
            *(if self.xyDimIdx == 0 { &mut rect.x } else { &mut rect.y }) += delta;
            let mut transform = item.label().tfMut();
            *(if self.xyDimIdx == 0 { &mut transform.x } else { &mut transform.y }) += delta;
        }
    }

    // Squeeze gaps if the labels exceed margin.
    fn squeezeGaps(&mut self, delta: f64, maxSqeezePercent: f64) {
        let len = self.list.len();
        let gap = |i: usize| mathMax(self.position(i) - self.position(i - 1) - self.size(i - 1), 0.0);
        let gaps: Vec<f64> = (1..len).map(gap).collect();
        let totalGaps: f64 = gaps.iter().sum();
        if totalGaps == 0.0 || totalGaps.is_nan() {
            return;
        }

        let squeezePercent = mathMin(delta.abs() / totalGaps, maxSqeezePercent);

        if delta > 0.0 {
            for (i, gap) in gaps.iter().enumerate() {
                // Distribute the shift delta to all gaps.
                // Forward
                self.shiftList(gap * squeezePercent, 0, i + 1);
            }
        } else {
            // Backward
            for i in (1..len).rev() {
                // Distribute the shift delta to all gaps.
                self.shiftList(-gaps[i - 1] * squeezePercent, i, len);
            }
        }
    }

    /// Squeeze to allow overlap if there is no more space available.
    /// Let other overlapping strategy like hideOverlap do the job instead of keep exceeding the bounds.
    fn squeezeWhenBailout(&mut self, delta: f64) {
        let len = self.list.len();
        let forward = delta >= 0.0;
        let mut delta = delta.abs();
        let moveForEachLabel = (delta / (len - 1) as f64).ceil();

        for i in 0..len - 1 {
            if forward {
                // Forward
                self.shiftList(moveForEachLabel, 0, i + 1);
            } else {
                // Backward
                self.shiftList(-moveForEachLabel, len - i - 1, len);
            }

            delta -= moveForEachLabel;

            if delta <= 0.0 {
                return;
            }
        }
    }
}

/// @see `SavedLabelAttr` in `LabelManager.ts`
/// @see `hideOverlap`
pub fn restoreIgnore(labelList: &[LabelLayoutData]) {
    for labelItem in labelList {
        let base = &labelItem.base;
        base.label.attrKey("ignore", base.defaultAttr.ignore.into());
        base.label.markRedraw();
        if let Some(labelLine) = &base.labelLine {
            labelLine.attrKey("ignore", base.defaultAttr.labelGuideIgnore.into());
            labelLine.markRedraw();
        }
    }
}

/// \[NOTICE - restore]:
///  'series:layoutlabels' may be triggered during some EC_PARTIAL_UPDATE passes, such as zooming in series.graph/geo
///  (`updateLabelLayout`), where the modified `Element` props should be restorable from `defaultAttr`.
///  @see `SavedLabelAttr` in `LabelManager.ts`
///  `restoreIgnore` can be called to perform the restore, if needed.
///
/// \[NOTICE - state]:
///  Regarding Element's states, this method is only designed for the normal state.
///  PENDING: although currently this method is effectively called in other states in `updateLabelLayout` case,
///      the bad case is not noticeable in the zooming scenario.
pub fn hideOverlap(labelList: &mut [LabelLayoutData]) {
    let mut displayedLabels: Vec<&LabelLayoutData> = Vec::new();

    // TODO, render overflow visible first, put in the displayedLabels.
    labelList.sort_by(|a, b| {
        (b.base.suggestIgnore.cmp(&a.base.suggestIgnore)).then(compare(b.base.priority, a.base.priority))
    });

    fn hideEl(el: &Element) {
        if !el.ignore.get() {
            // Show on emphasis.
            el.ensureState("emphasis", |emphasisState| {
                if emphasisState.at("ignore").is_nullish() {
                    emphasisState.set("ignore", false);
                }
            });
        }

        el.ignore.set(true);
    }

    for labelItem in labelList {
        ensureLabelLayoutWithGeometry(labelItem);
        let labelItem = &*labelItem;

        // The current `el.ignore` is involved, since some previous overlap
        // resolving strategies may have set `el.ignore` to true.
        if labelItem.base.label.ignore.get() {
            continue;
        }

        // NOTICE: even when the with/height of globalRect of a label is 0, the label line should
        // still be displayed, since we should follow the concept of "truncation", meaning that
        // something exists even if it cannot be fully displayed. A visible label line is necessary
        // to allow users to get a tooltip with label info on hover.

        let opt = BoundingRectIntersectOpt { touchThreshold: Some(0.05), ..Default::default() };
        let overlapped =
            displayedLabels.iter().any(|displayed| labelIntersect(&labelItem.geometry, &displayed.geometry, None, &opt));

        // TODO Callback to determine if this overlap should be handled?
        if overlapped {
            hideEl(&labelItem.base.label);
            if let Some(labelLine) = &labelItem.base.labelLine {
                hideEl(labelLine);
            }
        } else {
            displayedLabels.push(labelItem);
        }
    }
}

/// Enable fast check for performance; use obb if inevitable.
/// If `mtv` is used, `targetLayoutInfo` can be moved based on the values filled into `mtv`.
///
/// This method is based only on the current `Element` states (regardless of other states).
/// Typically this method (and the entire layout process) is performed in normal state.
pub fn labelIntersect(
    baseLayoutInfo: &LabelGeometry,
    targetLayoutInfo: &LabelGeometry,
    mut mtv: Option<&mut Point>,
    intersectOpt: &BoundingRectIntersectOpt,
) -> bool {
    if baseLayoutInfo.isIgnored() || targetLayoutInfo.isIgnored() {
        return false;
    }
    // Fast rejection.
    if !BoundingRect::intersect(&baseLayoutInfo.rect, &targetLayoutInfo.rect, mtv.as_deref_mut(), intersectOpt, None) {
        return false;
    }
    if baseLayoutInfo.axisAligned && targetLayoutInfo.axisAligned {
        return true; // obb is the same as the normal bounding rect.
    }
    if std::ptr::eq(baseLayoutInfo, targetLayoutInfo) {
        return true;
    }
    let intersects = ensureOBB(baseLayoutInfo).intersect(&ensureOBB(targetLayoutInfo), mtv, intersectOpt);
    intersects
}

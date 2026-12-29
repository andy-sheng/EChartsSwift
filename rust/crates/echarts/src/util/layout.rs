// Ported from echarts/src/util/layout.ts — keep in sync with upstream
// Layout helpers for each component positioning

use std::ops::Deref;

use jsvalue::{Object, Value};
use zrender::core::BoundingRect;
use zrender::{El, Element};

use super::format::normalizeCssArray;
use super::number::parsePercent;
use crate::core::coordinateSystem::{getCoordForCoordSysUsageKindBox, BoxCoordinateSystemCoordFrom};
use crate::core::Api;
use crate::model::{ComponentModel, LayoutMode, Model, SeriesModel};

/// @see [getLayoutRect]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutRect {
    pub rect: BoundingRect,
    pub margin: [f64; 4],
}

impl Deref for LayoutRect {
    type Target = BoundingRect;
    fn deref(&self) -> &BoundingRect {
        &self.rect
    }
}

/// upstream: `element.newline = true`. Marks an element as a line break, with `el.setInner(Rc::new(Newline))`.
pub struct Newline;

fn isNewline(el: &Element) -> bool {
    el.tryInner::<Newline>().is_some()
}

pub const LOCATION_PARAMS: [&str; 6] = ["left", "right", "top", "bottom", "width", "height"];

pub const HV_NAMES: [[&str; 3]; 2] = [["width", "left", "right"], ["height", "top", "bottom"]];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutOrient {
    Horizontal,
    Vertical,
}

impl LayoutOrient {
    pub fn parse(value: &Value) -> LayoutOrient {
        if value.is("vertical") { LayoutOrient::Vertical } else { LayoutOrient::Horizontal }
    }

    /// 0: horizontal, 1: vertical
    pub fn index(self) -> usize {
        match self {
            LayoutOrient::Horizontal => 0,
            LayoutOrient::Vertical => 1,
        }
    }
}

/// VBox or HBox layouting
///
/// @param maxWidth, maxHeight By default Infinity
#[doc(alias = "box")]
pub fn boxLayout(orient: LayoutOrient, group: &Element, gap: f64, maxWidth: f64, maxHeight: f64) {
    let mut x = 0.0;
    let mut y = 0.0;
    let mut currentLineMaxSize = 0.0_f64;

    group.eachChild(|child, idx| {
        let rect = child.getBoundingRect();
        let nextChildRect = group.childAt(idx + 1).map(|nextChild| nextChild.getBoundingRect());
        let mut nextX = 0.0;
        let mut nextY = 0.0;

        if orient == LayoutOrient::Horizontal {
            let moveX = rect.width + nextChildRect.map_or(0.0, |next| -next.x + rect.x);
            nextX = x + moveX;
            // Wrap when width exceeds maxWidth or meet a `newline` group
            // FIXME compare before adding gap?
            if nextX > maxWidth || isNewline(child) {
                x = 0.0;
                nextX = moveX;
                y += currentLineMaxSize + gap;
                currentLineMaxSize = rect.height;
            } else {
                // FIXME: consider rect.y is not `0`?
                currentLineMaxSize = currentLineMaxSize.max(rect.height);
            }
        } else {
            let moveY = rect.height + nextChildRect.map_or(0.0, |next| -next.y + rect.y);
            nextY = y + moveY;
            // Wrap when width exceeds maxHeight or meet a `newline` group
            if nextY > maxHeight || isNewline(child) {
                x += currentLineMaxSize + gap;
                y = 0.0;
                nextY = moveY;
                currentLineMaxSize = rect.width;
            } else {
                currentLineMaxSize = currentLineMaxSize.max(rect.width);
            }
        }

        if isNewline(child) {
            return;
        }

        child.setPosition(x, y);

        match orient {
            LayoutOrient::Horizontal => x = nextX + gap,
            LayoutOrient::Vertical => y = nextY + gap,
        }
    });
}

pub fn getBoxLayoutParams(boxLayoutModel: &Model, ignoreParent: bool) -> Object {
    let get = |name: &&'static str| (*name, boxLayoutModel.getShallowIgnoreParent(name, ignoreParent));
    LOCATION_PARAMS.iter().map(get).collect()
}

fn getViewRectAndCenterForCircleLayout(seriesModel: &SeriesModel, api: &Api) -> (LayoutRect, [f64; 2]) {
    let boxLayoutParams = seriesModel.getBoxLayoutParams();
    match createBoxLayoutReference(seriesModel, api, true) {
        BoxLayoutReference::Point { refPoint, .. } => {
            // `viewRect` is required in `pie/labelLayout.ts`.
            let viewRect = getLayoutRect(&boxLayoutParams, &viewport(api), &Value::Undefined);
            (viewRect, refPoint)
        }
        BoxLayoutReference::Rect { refContainer, refPoint, boxCoordFrom } => {
            let centerOption = seriesModel.get("center");
            let centerOptionArr = match centerOption.as_array() {
                Some([x, y, ..]) => [x.clone(), y.clone()],
                Some(_) => <_>::default(),
                None => [centerOption.clone(), centerOption],
            };
            let viewRect = getLayoutRect(&boxLayoutParams, &refContainer, &Value::Undefined);
            let center = if boxCoordFrom == Some(BoxCoordinateSystemCoordFrom::PropCoord2) {
                refPoint // option `series.center` has been used as coord.
            } else {
                [
                    parsePercent(&centerOptionArr[0], viewRect.width, 0.0) + viewRect.x,
                    parsePercent(&centerOptionArr[1], viewRect.height, 0.0) + viewRect.y,
                ]
            };
            (viewRect, center)
        }
    }
}

fn viewport(api: &Api) -> BoundingRect {
    BoundingRect::new(0.0, 0.0, api.getWidth(), api.getHeight())
}

#[derive(Debug, Clone, Copy)]
pub struct CircleLayout {
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    pub r0: f64,
    pub viewRect: LayoutRect,
}

pub fn getCircleLayout(seriesModel: &SeriesModel, api: &Api) -> CircleLayout {
    // center can be string or number when coordinateSystem is specified
    let (viewRect, center) = getViewRectAndCenterForCircleLayout(seriesModel, api);

    let radius = seriesModel.get("radius");
    let radius = match radius.as_array() {
        Some([r0, r, ..]) => [r0.clone(), r.clone()],
        Some(_) => <_>::default(),
        None => [0.0.into(), radius],
    };
    let size = viewRect.width.min(viewRect.height);
    let r0 = parsePercent(&radius[0], size / 2.0, 0.0);
    let r = parsePercent(&radius[1], size / 2.0, 0.0);

    CircleLayout { cx: center[0], cy: center[1], r0, r, viewRect }
}

/// Parse position info.
///
/// @param positionInfo `left`, `top`, `right`, `bottom`, `width`, `height` and `aspect`
///
///   PENDING:
///   when width can not be decided but height can be decided and aspect is near Infinity,
///   or when height can not be decided but width can be decided and aspect is near 0,
///   the result width or height is near Inifity. It's logically correct, therefore
///   currently we do not handle it, until bad cases arise.
///
///   aspect is width / height. But this method does not preserve aspect ratio if
///   both width and height can be decided by the given left/top/bottom/right/width/height.
///   To always preserve aspect ratio, uses `applyPreserveAspect` to process the result.
///
/// @param margin number | number[]
///
///   This is the space from the `containerRect` to the returned bounding rect.
///   Commonly used in option `legend.padding`, `timeline.padding`, `title.padding`,
///   `visualMap.padding`, ...
///   \[NOTICE]:
///    It's named `margin`, because it's the space that outside the bounding rect. But from
///    the perspective of the the caller, it's commonly used as the `padding` of a component,
///    because conventionally background color covers this space.
///   \[BEHAVIOR]:
///    - If width/height is specified, `margin` does not effect them.
///    - Otherwise, they are calculated based on the rect that `containerRect` shrinked by `margin`.
///    - left/right/top/bottom are based on the rect that `containerRect` shrinked by `margin`.
pub fn getLayoutRect(positionInfo: &Object, containerRect: &BoundingRect, margin: &Value) -> LayoutRect {
    let margin = parseMargin(margin);

    let containerWidth = containerRect.width;
    let containerHeight = containerRect.height;
    let parse = |name: &str, base: f64| parsePercent(positionInfo.at(name), base, 0.0);

    let mut left = parse("left", containerWidth);
    let mut top = parse("top", containerHeight);
    let right = parse("right", containerWidth);
    let bottom = parse("bottom", containerHeight);
    let mut width = parse("width", containerWidth);
    let mut height = parse("height", containerHeight);

    let verticalMargin = margin[2] + margin[0];
    let horizontalMargin = margin[1] + margin[3];

    // If width is not specified, calculate width from left and right
    if width.is_nan() {
        width = containerWidth - right - horizontalMargin - left;
    }
    if height.is_nan() {
        height = containerHeight - bottom - verticalMargin - top;
    }

    if let Some(aspect) = positionInfo.at("aspect").as_f64() {
        // If width and height are not given
        // 1. Graph should not exceeds the container
        // 2. Aspect must be keeped
        // 3. Graph should take the space as more as possible
        // FIXME
        // Margin is not considered, because there is no case that both
        // using margin and aspect so far.
        if width.is_nan() && height.is_nan() {
            // PENDING: if only `left` or `right` is defined, perhaps it's more preferable to
            // calculate size based on `containerWidth - left` or `containerWidth - left` here,
            // but for backward compatibility we do not change it.
            if aspect > containerWidth / containerHeight {
                width = containerWidth * 0.8;
            } else {
                height = containerHeight * 0.8;
            }
        }

        // Calculate width or height with given aspect
        if width.is_nan() {
            width = aspect * height;
        }
        if height.is_nan() {
            height = width / aspect;
        }
    }

    // If left is not specified, calculate left from right and width
    if left.is_nan() {
        left = containerWidth - right - width - horizontalMargin;
    }
    if top.is_nan() {
        top = containerHeight - bottom - height - verticalMargin;
    }

    // Align left and top
    match positionInfo.at("left").or_falsy_ref(positionInfo.at("right")).as_str() {
        Some("center") => left = containerWidth / 2.0 - width / 2.0 - margin[3],
        Some("right") => left = containerWidth - width - horizontalMargin,
        _ => {}
    }
    match positionInfo.at("top").or_falsy_ref(positionInfo.at("bottom")).as_str() {
        Some("middle" | "center") => top = containerHeight / 2.0 - height / 2.0 - margin[0],
        Some("bottom") => top = containerHeight - height - verticalMargin,
        _ => {}
    }
    // If something is wrong and left, top, width, height are calculated as NaN
    let or0 = |n: f64| if n.is_nan() { 0.0 } else { n };
    left = or0(left);
    top = or0(top);
    if width.is_nan() {
        // Width may be NaN if only one value is given except width
        width = containerWidth - horizontalMargin - left - or0(right);
    }
    if height.is_nan() {
        // Height may be NaN if only one value is given except height
        height = containerHeight - verticalMargin - top - or0(bottom);
    }

    let rect = BoundingRect::new(or0(containerRect.x) + left + margin[3], or0(containerRect.y) + top + margin[0], width, height);
    LayoutRect { rect, margin }
}

/// upstream: `normalizeCssArray(margin || 0)`
pub fn parseMargin(margin: &Value) -> [f64; 4] {
    if !margin.truthy() {
        return [0.0; 4];
    }
    let margin = normalizeCssArray(margin);
    [0, 1, 2, 3].map(|i| margin.at(i).to_number())
}

/// PENDING:
///  when preserveAspect: 'cover' and aspect is near Infinity
///  or when preserveAspect: 'contain' and aspect is near 0,
///  the result width or height is near Inifity. It's logically correct,
///  Therefore currently we do not handle it, until bad cases arise.
///
/// @param aspect That is, `width / height`. Assume `aspect` is positive.
pub fn applyPreserveAspect(component: &ComponentModel, layoutRect: LayoutRect, aspect: f64) -> LayoutRect {
    let preserveAspect = component.getShallowIgnoreParent("preserveAspect", true);
    if !preserveAspect.truthy() {
        return layoutRect;
    }

    let actualAspect = layoutRect.width / layoutRect.height;

    if (aspect.atan() - actualAspect.atan()).abs() < 1e-9 {
        return layoutRect;
    }

    let preserveAspectAlign = component.getShallowIgnoreParent("preserveAspectAlign", true);
    let preserveAspectVerticalAlign = component.getShallowIgnoreParent("preserveAspectVerticalAlign", true);
    let mut layoutOptInner = jsvalue::obj! { width: layoutRect.width, height: layoutRect.height };
    let isCover = preserveAspect.is("cover");

    if (actualAspect > aspect && !isCover) || (actualAspect < aspect && isCover) {
        layoutOptInner.set("width", layoutRect.height * aspect);
        match preserveAspectAlign.as_str() {
            Some("left") => layoutOptInner.set("left", 0.0),
            Some("right") => layoutOptInner.set("right", 0.0),
            _ => layoutOptInner.set("left", "center"),
        }
    } else {
        layoutOptInner.set("height", layoutRect.width / aspect);
        match preserveAspectVerticalAlign.as_str() {
            Some("top") => layoutOptInner.set("top", 0.0),
            Some("bottom") => layoutOptInner.set("bottom", 0.0),
            _ => layoutOptInner.set("top", "middle"),
        }
    }
    getLayoutRect(&layoutOptInner, &layoutRect, &Value::Undefined)
}

pub enum BoxLayoutReference {
    /// This is the default way.
    Rect {
        refContainer: BoundingRect,
        refPoint: [f64; 2], // The center of rect in this case.
        boxCoordFrom: Option<BoxCoordinateSystemCoordFrom>,
    },
    /// This is available only if `enableLayoutOnlyByCenter: true`
    ///  and `layoutRect` is not available.
    Point { refPoint: [f64; 2], boxCoordFrom: Option<BoxCoordinateSystemCoordFrom> },
}

/// Uniformly calculate layout reference (rect or center) based on either:
///  - viewport:
///      - Get `refContainer` as `{x: 0, y: 0, width: api.getWidth(), height: api.getHeight()}`
///  - coordinate system, which can serve in several ways:
///      - Use `dataToPoint` to get the `refPoint`, such as, in cartesian2d coord sys.
///      - Use `dataToLayout` to get the `refContainer`, such as, in matrix coord sys.
///
/// @param enableLayoutOnlyByCenter
///  Use this only if:
///  - Intending to layout based on coord sys that can not get a rect from `dataToLayout`.
///  - Can layout based only on center but a rect is not essential, such as pie, chord.
pub fn createBoxLayoutReference(model: &ComponentModel, api: &Api, enableLayoutOnlyByCenter: bool) -> BoxLayoutReference {
    let mut boxCoordFrom = None;
    let mut refContainer = None;

    if let Some(boxCoordSys) = &*model.boxCoordinateSystem.borrow() {
        let (coord, from) = getCoordForCoordSysUsageKindBox(model);
        // Do not use `clamp` in `dataToLayout` and `dataToPoint`, because:
        //  1. Should support overflow (such as, by dataZoom), where NaN should be in the result.
        //  2. Be consistent with the way used in `series.data`
        if let Some(result) = boxCoordSys.dataToLayout(&coord) {
            boxCoordFrom = Some(from);
            refContainer = Some(result.contentRect.unwrap_or(result.rect));
        } else if enableLayoutOnlyByCenter {
            // (It can also be one value, like the name of a region on a geo.)
            let refPoint = boxCoordSys.dataToPoint(coord.as_array().unwrap_or(std::slice::from_ref(&coord)), false);
            return BoxLayoutReference::Point { refPoint, boxCoordFrom: Some(from) };
        }
        // (Else upstream logs that the layout based on this coordinate system is not supported.)
    }

    let refContainer = refContainer.unwrap_or_else(|| viewport(api));
    let refPoint = [refContainer.x + refContainer.width / 2.0, refContainer.y + refContainer.height / 2.0];
    BoxLayoutReference::Rect { refContainer, refPoint, boxCoordFrom }
}

/// `createBoxLayoutReference(model, api).refContainer`
pub fn getRefContainer(model: &ComponentModel, api: &Api) -> BoundingRect {
    match createBoxLayoutReference(model, api, false) {
        BoxLayoutReference::Rect { refContainer, .. } => refContainer,
        BoxLayoutReference::Point { .. } => viewport(api),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoundingMode {
    /// Position the boundingRect that is transformed and uioned
    /// both itself and its descendants.
    /// This mode simplies confine the elements in the bounding
    /// of their container (e.g., using 'right: 0').
    #[default]
    All,
    /// Position the boundingRect that is not transformed and only itself.
    /// This mode is useful when you want a element can overflow its
    /// container. (Consider a rotated circle needs to be located in a corner.)
    /// In this mode positionInfo.width/height can only be number.
    Raw,
}

#[derive(Debug, Clone, Copy)]
pub struct PositionElementOpt {
    /// Only horizontal or only vertical.
    pub hv: [bool; 2],
    /// Specify how to calculate boundingRect when locating.
    pub boundingMode: BoundingMode,
}

impl Default for PositionElementOpt {
    fn default() -> Self {
        PositionElementOpt { hv: [true; 2], boundingMode: BoundingMode::All }
    }
}

/// Position a zr element in viewport
///  Group position is specified by either
///  {left, top}, {right, bottom}
///  If all properties exists, right and bottom will be igonred.
///
/// Logic:
///     1. Scale (against origin point in parent coord)
///     2. Rotate (against origin point in parent coord)
///     3. Translate (with el.position by this method)
/// So this method only fixes the last step 'Translate', which does not affect
/// scaling and rotating.
///
/// If be called repeatedly with the same input el, the same result will be gotten.
///
/// @param positionInfo.width, positionInfo.height Only for opt.boundingModel: 'raw'
/// @return The new position. (Upstream writes it into `out`, which is the element by default.)
#[must_use]
pub fn positionElement(
    el: &El,
    positionInfo: &Object,
    containerRect: &BoundingRect,
    margin: &Value,
    opt: PositionElementOpt,
) -> [f64; 2] {
    let [h, v] = opt.hv;
    let position = [el.tf().x, el.tf().y];

    if !h && !v {
        return position;
    }

    let isRaw = opt.boundingMode == BoundingMode::Raw;
    let mut rect;
    if isRaw && el.isGroup() {
        let size = |name: &str| Some(positionInfo.at(name).to_number()).filter(|n| !n.is_nan()).unwrap_or(0.0);
        rect = BoundingRect::new(0.0, 0.0, size("width"), size("height"));
    } else {
        rect = el.getBoundingRect();
        if !isRaw {
            rect.applyTransform(Some(&el.getLocalTransform()));
        }
    }

    // The real width and height can not be specified but calculated by the given el.
    let mut sized = positionInfo.clone();
    sized.set("width", rect.width);
    sized.set("height", rect.height);
    let layoutRect = getLayoutRect(&sized, containerRect, margin);

    // Because 'tranlate' is the last step in transform
    // (see zrender/core/Transformable#getLocalTransform),
    // we can just only modify el.position to get final result.
    let dx = if h { layoutRect.x - rect.x } else { 0.0 };
    let dy = if v { layoutRect.y - rect.y } else { 0.0 };

    if isRaw { [dx, dy] } else { [position[0] + dx, position[1] + dy] }
}

/// @param option Contains some of the properties in HV_NAMES.
/// @param hvIdx 0: horizontal; 1: vertical.
pub fn sizeCalculable(option: &Object, hvIdx: usize) -> bool {
    let has = |i: usize| !option.at(HV_NAMES[hvIdx][i]).is_nullish();
    has(0) || (has(1) && has(2))
}

/// Consider Case:
/// When default option has {left: 0, width: 100}, and we set {right: 0}
/// through setOption or media query, using normal zrUtil.merge will cause
/// {right: 0} does not take effect.
///
/// ```js
/// ComponentModel.extend({
///     init: function () {
///         ...
///         let inputPositionParams = layout.getLayoutParams(option);
///         this.mergeOption(inputPositionParams);
///     },
///     mergeOption: function (newOption) {
///         newOption && zrUtil.merge(thisOption, newOption, true);
///         layout.mergeLayoutParam(thisOption, newOption);
///     }
/// });
/// ```
pub fn mergeLayoutParam(targetOption: &mut Object, newOption: &Object, opt: LayoutMode) {
    fn hasValue(obj: &Object, name: &str) -> bool {
        !obj.at(name).is_nullish() && !obj.at(name).is("auto")
    }

    let merge = |names: [&'static str; 3], hvIdx: usize| {
        let mut newParams = Object::new();
        let mut newValueCount = 0;
        let mut merged = Object::new();
        let mut mergedValueCount = 0;
        let enoughParamNumber = 2;

        for name in names {
            merged.set(name, targetOption.at(name).clone());
        }
        for name in names {
            // Consider case: newOption.width is null, which is
            // set by user for removing width setting.
            if let Some(value) = newOption.get(name) {
                newParams.set(name, value.clone());
                merged.set(name, value.clone());
            }
            newValueCount += hasValue(&newParams, name) as i32;
            mergedValueCount += hasValue(&merged, name) as i32;
        }

        if opt.ignoreSize[hvIdx] {
            // Only one of left/right is premitted to exist.
            if hasValue(newOption, names[1]) {
                merged.set(names[2], Value::Null);
            } else if hasValue(newOption, names[2]) {
                merged.set(names[1], Value::Null);
            }
            return merged;
        }

        // Case: newOption: {width: ..., right: ...},
        // or targetOption: {right: ...} and newOption: {width: ...},
        // There is no conflict when merged only has params count
        // little than enoughParamNumber.
        if mergedValueCount == enoughParamNumber || newValueCount == 0 {
            return merged;
        }
        // Case: newOption: {width: ..., right: ...},
        // Than we can make sure user only want those two, and ignore
        // all origin params in targetOption.
        if newValueCount >= enoughParamNumber {
            return newParams;
        }
        // Chose another param from targetOption by priority.
        let other = names.into_iter().find(|name| !newParams.contains_key(name) && targetOption.contains_key(name));
        if let Some(name) = other {
            newParams.set(name, targetOption.at(name).clone());
        }
        newParams
    };

    let results = [merge(HV_NAMES[0], 0), merge(HV_NAMES[1], 1)];
    for (names, result) in HV_NAMES.iter().zip(&results) {
        for name in names {
            targetOption.set(*name, result.at(name).clone());
        }
    }
}

/// Retrieve 'left', 'right', 'top', 'bottom', 'width', 'height' from object.
pub fn getLayoutParams(source: &Value) -> Object {
    let get = |name: &&'static str| Some((*name, source.as_object()?.get(name)?.clone()));
    LOCATION_PARAMS.iter().filter_map(get).collect()
}

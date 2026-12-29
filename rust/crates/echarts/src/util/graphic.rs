// Ported from echarts/src/util/graphic.ts — keep in sync with upstream
//!
//! (`extendShape` and `extendPath` are not needed: implement `zrender::graphic::shape::Shape`, or use `makePath`.)

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::core::matrix::{self, MatrixArray};
use zrender::core::vector::{self, VectorArray};
use zrender::core::{BoundingRect, Transformable};
use zrender::graphic::helper::image::onImageLoad;
use zrender::graphic::helper::subPixelOptimize as subPixelOptimizeUtil;
use zrender::graphic::{shape, Path, ZRImage};
use zrender::tool::path as pathTool;
use zrender::{El, Element};

use super::innerStore::{getECData, TooltipConfig};
use super::types::ECElement;
pub use crate::animation::basicTransition::{
    initProps, removeElement, removeElementWithFadeOut, updateProps, AnimatableModel, AnimateOrSetPropsOption,
};
use crate::model::{ComponentModel, Model};

pub const HOVER_LAYER_NO: f64 = 0.0;
pub const HOVER_LAYER_FROM_THRESHOLD: f64 = 1.0;
pub const HOVER_LAYER_FOR_INCREMENTAL: f64 = 2.0;

/// upstream: the constructor of a shape
pub type ShapeClass = Rc<dyn Fn() -> El>;

thread_local!(static _customShapeMap: RefCell<HashMap<Str, ShapeClass>> = RefCell::default());

/// Register a user defined shape.
/// The shape class can be fetched by `getShapeClass`
/// This method will overwrite the registered shapes, including
/// the registered built-in shapes, if using the same `name`.
/// The shape can be used in `custom series` and
/// `graphic component` by declaring `{type: name}`.
///
/// @param ShapeClass Creates an element, for example with `Path::new`.
pub fn registerShape(name: &str, ShapeClass: impl Fn() -> El + 'static) {
    _customShapeMap.with_borrow_mut(|map| map.insert(Str::new(name), Rc::new(ShapeClass)));
}

/// Find shape class registered by `registerShape`. Usually used in
/// fetching user defined shape.
///
/// [Caution]:
/// (1) This method **MUST NOT be used inside echarts !!!**, unless it is prepared
/// to use user registered shapes.
/// Because the built-in shape (see `getBuiltInShape`) will be registered by
/// `registerShape` by default. That enables users to get both built-in
/// shapes as well as the shapes belonging to themsleves. But users can overwrite
/// the built-in shapes by using names like 'circle', 'rect' via calling
/// `registerShape`. So the echarts inner featrues should not fetch shapes from here
/// in case that it is overwritten by users, except that some features, like
/// `custom series`, `graphic component`, do it deliberately.
///
/// (2) In the features like `custom series`, `graphic component`, the user input
/// `{tpye: 'xxx'}` does not only specify shapes but also specify other graphic
/// elements like `'group'`, `'text'`, `'image'` or event `'path'`. Those names
/// are reserved names, that is, if some user registers a shape named `'image'`,
/// the shape will not be used. If we intending to add some more reserved names
/// in feature, that might bring break changes (disable some existing user shape
/// names). But that case probably rarely happens. So we don't make more mechanism
/// to resolve this issue here.
///
/// @return The shape class. If not found, return nothing.
pub fn getShapeClass(name: &str) -> Option<ShapeClass> {
    _customShapeMap.with_borrow(|map| map.get(name).cloned()).or_else(|| {
        // The shapes that upstream registers itself, with the names of their elements
        let type_ = match name {
            "circle" | "ellipse" | "sector" | "ring" | "polygon" | "polyline" | "rect" | "line" | "arc" => name,
            "bezierCurve" => "bezier-curve",
            _ => return None,
        };
        let type_ = type_.to_string();
        Some(Rc::new(move || Path::fromShape(shape::create(&type_).expect("a shape of ZRender"))))
    })
}

/// 'center' or 'cover' default to be cover
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum GraphicLayout {
    Center,
    #[default]
    Cover,
}

/// Create a path element from path data string
pub fn makePath(pathData: &str, rect: Option<&BoundingRect>, layout: GraphicLayout) -> El {
    let path = pathTool::createFromString(pathData);
    if let Some(rect) = rect {
        if layout == GraphicLayout::Center {
            let boundingRect = path.getBoundingRect();
            resizePath(&path, &centerGraphic(rect, boundingRect.width, boundingRect.height));
        } else {
            resizePath(&path, rect);
        }
    }
    path
}

/// Create a image element from image url
/// @param imageUrl image url
/// @param rect constrain rect
pub fn makeImage(imageUrl: &str, rect: &BoundingRect, layout: GraphicLayout) -> El {
    let mut style = rectToObject(rect);
    let image: Value = Str::new(imageUrl).into();
    style.set("image", image.clone());
    let zrImg = ZRImage::new(style);
    if layout == GraphicLayout::Center {
        let rect = *rect;
        onImageLoad(&image, &zrImg, move |zrImg, [width, height]| {
            zrImg.setStyle(&rectToObject(&centerGraphic(&rect, width, height)));
        });
    }
    zrImg
}

/// Get position of centered element in bounding box.
///
/// @param  rect         element local bounding box
/// @param  boundingRect constraint bounding box
/// @return element position containing x, y, width, and height
fn centerGraphic(rect: &BoundingRect, boundingWidth: f64, boundingHeight: f64) -> BoundingRect {
    // Set rect to center, keep width / height ratio.
    let aspect = boundingWidth / boundingHeight;
    let mut width = rect.height * aspect;
    let height;
    if width <= rect.width {
        height = rect.height;
    } else {
        width = rect.width;
        height = width / aspect;
    }
    let cx = rect.x + rect.width / 2.0;
    let cy = rect.y + rect.height / 2.0;

    BoundingRect { x: cx - width / 2.0, y: cy - height / 2.0, width, height }
}

pub use pathTool::mergePath;

/// Resize a path to fit the rect
pub fn resizePath(path: &Element, rect: &BoundingRect) {
    let pathRect = path.getBoundingRect();

    let m = pathRect.calculateTransform(rect);

    pathTool::applyTransform(path, &m);
}

pub use subPixelOptimizeUtil::{subPixelOptimize, subPixelOptimizeLine, subPixelOptimizeRect};

/// The members `x`, `y`, `width` and `height`
pub fn rectToObject(rect: &BoundingRect) -> Object {
    obj! { x: rect.x, y: rect.y, width: rect.width, height: rect.height }
}

/// The other way round
pub fn rectFrom(rect: &Value) -> Option<BoundingRect> {
    let [x, y, width, height] = ["x", "y", "width", "height"].map(|key| rect.get(key).to_number());
    rect.is_object().then_some(BoundingRect { x, y, width, height })
}

/// Get transform matrix of target (param target),
/// in coordinate of its ancestor (param ancestor)
pub fn getTransform(target: &El, ancestor: Option<&El>) -> MatrixArray {
    let mut mat = matrix::identity();
    let mut target = Some(target.clone());
    while let Some(current) = target.filter(|target| !ancestor.is_some_and(|ancestor| ancestor.is(target))) {
        mat = matrix::mul(&current.getLocalTransform(), &mat);
        target = current.parent();
    }
    mat
}

/// Apply transform to an vertex.
/// @param target [x, y]
/// @param transform Transform matrix: like [1, 0, 0, 1, 0, 0]
/// @param invert Whether use invert matrix.
/// @return [x, y]
pub fn applyTransform(target: VectorArray, transform: &MatrixArray, invert: bool) -> VectorArray {
    if invert {
        return match matrix::invert(transform) {
            Some(transform) => vector::applyTransform(target, &transform),
            None => [f64::NAN; 2],
        };
    }
    vector::applyTransform(target, transform)
}

/// @param direction 'left' 'right' 'top' 'bottom'
/// @param transform Transform matrix: like [1, 0, 0, 1, 0, 0]
/// @param invert Whether use invert matrix.
/// @return Transformed direction. 'left' 'right' 'top' 'bottom'
pub fn transformDirection(direction: &str, transform: &MatrixArray, invert: bool) -> &'static str {
    // Pick a base, ensure that transform result will not be (0, 0).
    let base = |divisor: f64| {
        if transform[4] == 0.0 || transform[5] == 0.0 || divisor == 0.0 {
            1.0
        } else {
            (2.0 * transform[4] / divisor).abs()
        }
    };
    let hBase = base(transform[0]);
    let vBase = base(transform[2]);

    let vertex = match direction {
        "left" => [-hBase, 0.0],
        "right" => [hBase, 0.0],
        "top" => [0.0, -vBase],
        "bottom" => [0.0, vBase],
        _ => [0.0, 0.0],
    };

    let vertex = applyTransform(vertex, transform, invert);

    if vertex[0].abs() > vertex[1].abs() {
        if vertex[0] > 0.0 { "right" } else { "left" }
    } else if vertex[1] > 0.0 {
        "bottom"
    } else {
        "top"
    }
}

/// Apply group transition animation from g1 to g2.
/// If no animatableModel, no animation.
pub fn groupTransition(g1: Option<&El>, g2: Option<&El>, animatableModel: &dyn AnimatableModel) {
    let (Some(g1), Some(g2)) = (g1, g2) else { return };

    let getAnimatableProps = |el: &El| {
        let mut obj = {
            let transform = el.tf();
            obj! { x: transform.x, y: transform.y, rotation: transform.rotation }
        };
        if el.asPath().is_some() {
            obj.set("shape", el.shapeObject());
        }
        obj
    };
    let mut elMap1: HashMap<Str, El> = HashMap::new();
    g1.traverse(&mut |el| {
        if let (false, Some(anid)) = (el.isGroup(), &*el.anid.borrow()) {
            elMap1.insert(anid.clone(), el.clone());
        }
        false
    });

    g2.traverse(&mut |el| {
        let anid = el.anid.borrow().clone().filter(|_| !el.isGroup());
        if let Some(oldEl) = anid.and_then(|anid| elMap1.get(&anid)) {
            let newProp = getAnimatableProps(el);
            el.attr(&getAnimatableProps(oldEl));
            let dataIndex = getECData(el).borrow().dataIndex;
            updateProps(el, &newProp, animatableModel, dataIndex);
        }
        false
    });
}

pub fn clipPointsByRect(points: &[VectorArray], rect: &BoundingRect) -> Vec<VectorArray> {
    // FIXME: This way might be incorrect when graphic clipped by a corner
    // and when element has a border.
    let clip = |point: &VectorArray| {
        let x = mathMin(mathMax(point[0], rect.x), rect.x + rect.width);
        let y = mathMin(mathMax(point[1], rect.y), rect.y + rect.height);
        [x, y]
    };
    points.iter().map(clip).collect()
}

/// Return a new clipped rect. If rect size are negative, return undefined.
pub fn clipRectByRect(targetRect: &BoundingRect, rect: &BoundingRect) -> Option<BoundingRect> {
    let x = mathMax(targetRect.x, rect.x);
    let x2 = mathMin(targetRect.x + targetRect.width, rect.x + rect.width);
    let y = mathMax(targetRect.y, rect.y);
    let y2 = mathMin(targetRect.y + targetRect.height, rect.y + rect.height);

    // If the total rect is cliped, nothing, including the border,
    // should be painted. So return undefined.
    (x2 >= x && y2 >= y).then_some(BoundingRect { x, y, width: x2 - x, height: y2 - y })
}

/// @param iconStr Support 'image://' or 'path://' or direct svg path.
/// @param opt Properties of the element. Not `style`.
pub fn createIcon(iconStr: &str, opt: &Object, rect: Option<BoundingRect>) -> Option<El> {
    if iconStr.is_empty() {
        return None;
    }
    let rect = rect.unwrap_or(BoundingRect { x: -1.0, y: -1.0, width: 2.0, height: 2.0 });

    let icon = if let Some(image) = iconStr.strip_prefix("image://") {
        let mut style = rectToObject(&rect);
        style.set("image", Str::new(image));
        ZRImage::new(style)
    } else {
        makePath(&iconStr.replacen("path://", "", 1), Some(&rect), GraphicLayout::Center)
    };
    icon.setStyleValue("strokeNoScale", true);
    icon.rectHover.set(true);
    icon.attr(opt);
    Some(icon)
}

/// Return `true` if the given line (line `a`) and the given polygon
/// are intersect.
/// Note that we do not count colinear as intersect here because no
/// requirement for that. We could do that if required in future.
pub fn linePolygonIntersect(a1: VectorArray, a2: VectorArray, points: &[VectorArray]) -> bool {
    // As in upstream, the points are the only ones that `p2` starts with.
    let previous = points.last().into_iter().chain(points);
    points.iter().zip(previous).any(|(p, p2)| lineLineIntersect(a1, a2, *p, *p2))
}

/// Return `true` if the given two lines (line `a` and line `b`)
/// are intersect.
/// Note that we do not count colinear as intersect here because no
/// requirement for that. We could do that if required in future.
pub fn lineLineIntersect(a1: VectorArray, a2: VectorArray, b1: VectorArray, b2: VectorArray) -> bool {
    // let `vec_m` to be `vec_a2 - vec_a1` and `vec_n` to be `vec_b2 - vec_b1`.
    let m = vector::sub(a2, a1);
    let n = vector::sub(b2, b1);

    // `vec_m` and `vec_n` are parallel iff
    //     existing `k` such that `vec_m = k · vec_n`, equivalent to `vec_m X vec_n = 0`.
    let nmCrossProduct = crossProduct2d(n, m);
    if nearZero(nmCrossProduct) {
        return false;
    }

    // `vec_m` and `vec_n` are intersect iff
    //     existing `p` and `q` in [0, 1] such that `vec_a1 + p * vec_m = vec_b1 + q * vec_n`,
    //     such that `q = ((vec_a1 - vec_b1) X vec_m) / (vec_n X vec_m)`
    //           and `p = ((vec_a1 - vec_b1) X vec_n) / (vec_n X vec_m)`.
    let b1a1 = vector::sub(a1, b1);
    let q = crossProduct2d(b1a1, m) / nmCrossProduct;
    if !(0.0..=1.0).contains(&q) {
        return false;
    }
    let p = crossProduct2d(b1a1, n) / nmCrossProduct;
    (0.0..=1.0).contains(&p)
}

/// Cross product of 2-dimension vector.
fn crossProduct2d(v1: VectorArray, v2: VectorArray) -> f64 {
    v1[0] * v2[1] - v2[0] * v1[1]
}

fn nearZero(val: f64) -> bool {
    (-1e-6..=1e-6).contains(&val)
}

/// NOTE:
///  A negative-width/height rect (due to negative margins) is not supported;
///  it will be clampped to zero width/height.
///  Although negative-width/height rects can be defined reasonably following the
///  similar sense in CSS, but they are rarely used, hard to understand and complicated.
///
/// @param rect Assume its width/height >= 0 if existing.
///  x/y/width/height is allowed to be NaN,
///  for the case that only x/width or y/height is intended to be computed.
/// @param delta `[top, right, bottom, left]`,
///      which can be used in padding or margin case.
///      @see `normalizeCssArray` in `util/format.ts`
///  With four times the same number it can be used in lineWidth (borderWith) case,
///      [NOTICE]: commonly pass lineWidth / 2, following the convention that border is
///      half inside half outside of the rect.
/// @param shrinkOrExpand
///  `true` - shrink if `delta[i]` is positive, commmonly used in `padding` case.
///  `false` - expand if `delta[i]` is positive, commmonly used in `margin` case. (default)
/// @param noNegative
///  `true` - negative `delta[i]` will be clampped to 0.
///  `false` - No clamp to `delta`. (default).
/// @param minSize by default [0, 0].
pub fn expandOrShrinkRect(rect: &mut BoundingRect, delta: [f64; 4], shrinkOrExpand: bool, noNegative: bool, minSize: [f64; 2]) {
    let mut delta = delta;
    if noNegative {
        delta = delta.map(|delta| mathMax(0.0, delta));
    }
    if shrinkOrExpand {
        delta = delta.map(|delta| -delta);
    }
    expandRectOnOneDimension(&mut rect.x, &mut rect.width, delta[3], delta[1], minSize[0]);
    expandRectOnOneDimension(&mut rect.y, &mut rect.height, delta[0], delta[2], minSize[1]);
}

fn expandRectOnOneDimension(xy: &mut f64, wh: &mut f64, ltDelta: f64, rbDelta: f64, minSize: f64) {
    let deltaSum = rbDelta + ltDelta;
    let oldSize = *wh;
    *wh += deltaSum;
    let minSize = mathMax(0.0, mathMin(minSize, oldSize));
    if *wh < minSize {
        *wh = minSize;
        // Try to make the position of the zero rect reasonable in most visual cases.
        *xy += if ltDelta >= 0.0 {
            -ltDelta
        } else if rbDelta >= 0.0 {
            oldSize + rbDelta
        } else if deltaSum.abs() > 1e-8 {
            (oldSize - minSize) * ltDelta / deltaSum
        } else {
            0.0
        };
    } else {
        *xy -= ltDelta;
    }
}

/// @param itemTooltipOption a formatter or a tooltip option
pub fn setTooltipConfig(
    el: &El,
    componentModel: &ComponentModel,
    itemName: &Str,
    itemTooltipOption: &Value,
    formatterParamsExtra: Option<&Object>,
) {
    let mainType = &componentModel.mainType;
    let componentIndex = componentModel.componentIndex;

    let mut formatterParams = obj! { componentType: mainType.clone(), name: itemName.clone() };
    let mut vars = vec![Value::from("name")];
    formatterParams.set(format!("{mainType}Index"), componentIndex);
    for (key, value) in formatterParamsExtra.into_iter().flat_map(Object::iter) {
        if !formatterParams.contains_key(key) {
            formatterParams.set(key.clone(), value.clone());
            vars.push(key.clone().into());
        }
    }
    formatterParams.set("$vars", vars);

    let mut option =
        obj! { content: itemName.clone(), encodeHTMLContent: true, formatterParams: formatterParams };
    match itemTooltipOption {
        Value::Object(itemTooltipOption) => {
            for (key, value) in itemTooltipOption.iter() {
                if option.at(key).is_nullish() {
                    option.set(key.clone(), value.clone());
                }
            }
        }
        Value::Str(_) => option.set("formatter", itemTooltipOption.clone()),
        _ => {}
    }

    let ecData = getECData(el);
    let mut ecData = ecData.borrow_mut();
    ecData.componentMainType = Some(mainType.clone());
    ecData.componentIndex = Some(componentIndex);
    ecData.tooltipConfig = Some(TooltipConfig { name: itemName.clone(), option });
}

/// Also visits the element itself if it is a group.
pub fn traverseElements(el: &El, cb: &mut dyn FnMut(&El) -> bool) {
    // TODO
    // Polyfill for fixing zrender group traverse don't visit it's root issue.
    let stopped = el.isGroup() && cb(el);
    if !stopped {
        el.traverse(cb);
    }
}

/// What has been rendered in this frame of a progressive rendering, or everything.
///
/// upstream: `traverseElements(this._progressiveEls || this.group, cb)`
pub fn traverseRenderedElements(progressiveEls: &RefCell<Option<Vec<El>>>, group: &El, cb: &mut dyn FnMut(&El) -> bool) {
    let progressiveEls = progressiveEls.borrow().clone();
    match progressiveEls {
        Some(els) => els.iter().for_each(|el| traverseElements(el, cb)),
        None => traverseElements(group, cb),
    }
}

/// upstream: `updateIncrementalAndHover` and the like, which the views have on their own
pub fn setIncrementalAndHoverLayer(el: &El, incrementalId: u32) {
    el.incremental.set(incrementalId);
    el.ensureState("emphasis", |state| state.set("hoverLayer", HOVER_LAYER_FOR_INCREMENTAL));
}

/// After a boundingRect applying a `transform`, whether to be still parallel screen X and Y.
pub fn isBoundingRectAxisAligned(transform: Option<&MatrixArray>) -> bool {
    let zero = |value: f64| value.abs() < AXIS_ALIGN_EPSILON;
    transform.is_none_or(|transform| zero(transform[1]) && zero(transform[2]) || zero(transform[0]) && zero(transform[3]))
}
const AXIS_ALIGN_EPSILON: f64 = 1e-5;

/// `[z, zlevel]`
pub fn retrieveZInfo(model: &Model) -> [f64; 2] {
    ["z", "zlevel"].map(|key| model.get(key).or_falsy(0.0).to_number())
}

/// Assume all of the elements has the same `z` and `zlevel`.
///
/// Returns `[min, max]`
pub fn calcZ2Range(el: &El) -> [f64; 2] {
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut visitEl = |el: &El| {
        if el.isGroup() {
            return;
        }
        let states = el.states.borrow();
        let ofStates = el.currentStates.borrow().iter().filter_map(|name| states.at(name).get("z2").as_f64()).collect::<Vec<_>>();
        // Consider z2 may be NullUndefined
        for z2 in ofStates.into_iter().chain([el.z2.get()]) {
            if z2 > max {
                max = z2;
            }
            if z2 < min {
                min = z2;
            }
        }
    };
    traverseElements(el, &mut |el| {
        for el in [Some(el.clone()), el.getTextContent(), el.getTextGuideLine()].iter().flatten() {
            visitEl(el);
        }
        false
    });
    if min > max { [0.0, 0.0] } else { [min, max] }
}

pub fn traverseUpdateZ(el: &El, z: f64, zlevel: f64) {
    doUpdateZ(el, z, zlevel, f64::NEG_INFINITY);
}

fn doUpdateZ(
    el: &El,
    z: f64,
    zlevel: f64,
    // FIXME: Ideally all the labels should be above all the glyphs by default,
    //  e.g. in graph, edge labels should be above node elements.
    //  Currently impl does not guarantee that.
    mut maxZ2: f64,
) -> f64 {
    // `ignoreModelZ` is used to intentionally lift elements to cover other elements,
    // where maxZ2 (for label.z2) should also not be counted for its parents.
    if el.tryInner::<ECElement>().is_some_and(|el| el.ignoreModelZ.get()) {
        return maxZ2;
    }

    // Group may also have textContent
    if el.isGroup() {
        // set z & zlevel of children elements of Group
        for child in el.children() {
            maxZ2 = mathMax(doUpdateZ(&child, z, zlevel, maxZ2), maxZ2);
        }
    } else {
        // not Group
        el.z.set(z);
        el.zlevel.set(zlevel);

        maxZ2 = mathMax(el.z2.get(), maxZ2);
    }

    // NOTICE: Do not call any method that can set REDRAW_BIT,
    // otherwise progressive rendering is broken.

    // always set z and zlevel if label/labelLine exists
    if let Some(label) = el.getTextContent() {
        label.z.set(z);
        label.zlevel.set(zlevel);
        // lift z2 of text content
        // TODO if el.emphasis.z2 is spcefied, what about textContent.
        if maxZ2.is_finite() {
            label.z2.set(maxZ2 + 2.0);
        }
    }
    if let Some(labelLine) = el.getTextGuideLine() {
        labelLine.z.set(z);
        labelLine.zlevel.set(zlevel);
        if maxZ2.is_finite() {
            let showAbove =
                el.textGuideLineConfig.borrow().as_ref().is_some_and(|config| config.at("showAbove").truthy());
            labelLine.z2.set(maxZ2 + if showAbove { 1.0 } else { -1.0 });
        }
    }
    maxZ2
}

pub fn payloadDisableAnimation(payload: &mut Object) {
    // Disable animation in `updateProps` of `graphic.ts`.
    payload.set("animation", obj! { duration: 0.0 });
}

/// Decompose an affine matrix to
/// x/y/scaleX/scaleY/rotation/skewX/skewY
pub fn decomposeTransform(mt: Option<&MatrixArray>) -> Transformable {
    let mut tmpDTR = Transformable { transform: Some(mt.copied().unwrap_or_else(matrix::create)), ..Default::default() };
    // Use a tmp transformable to avoid effects from parent.
    tmpDTR.decomposeTransform(None);
    tmpDTR
}

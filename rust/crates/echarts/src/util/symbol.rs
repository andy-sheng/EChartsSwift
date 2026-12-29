// Ported from echarts/src/util/symbol.ts — keep in sync with upstream
//! Symbol factory

use std::cell::Cell;
use std::f64::consts::PI;

use jsvalue::{Object, Str, Value};
use zrender::contain::text::{calculateTextPosition, TextPositionCalculationResult};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::core::{BoundingRect, PathProxy};
use zrender::graphic::shape::{BuildOptions, CircleShape, LineShape, RectShape, Shape};
use zrender::graphic::Path;
use zrender::{El, ElementHooks};

use super::graphic::{makeImage, makePath, GraphicLayout};
use super::number::parsePercent;
use crate::visual::tokens;

/// upstream: members of `ECSymbol`
#[derive(Default)]
struct ECSymbol {
    __isEmptyBrush: Cell<bool>,
}

/// Triangle shape
fn buildTriangle(path: &mut PathProxy, cx: f64, cy: f64, width: f64, height: f64) {
    let width = width / 2.0;
    let height = height / 2.0;
    path.moveTo(cx, cy - height);
    path.lineTo(cx + width, cy + height);
    path.lineTo(cx - width, cy + height);
    path.closePath();
}

/// Diamond shape
fn buildDiamond(path: &mut PathProxy, cx: f64, cy: f64, width: f64, height: f64) {
    let width = width / 2.0;
    let height = height / 2.0;
    path.moveTo(cx, cy - height);
    path.lineTo(cx + width, cy);
    path.lineTo(cx, cy + height);
    path.lineTo(cx - width, cy);
    path.closePath();
}

/// Pin shape. x, y on the cusp
fn buildPin(path: &mut PathProxy, x: f64, y: f64, width: f64, height: f64) {
    let w = width / 5.0 * 3.0;
    // Height must be larger than width
    let h = mathMax(w, height);
    let r = w / 2.0;

    // Dist on y with tangent point and circle center
    let dy = r * r / (h - r);
    let cy = y - h + r + dy;
    let angle = (dy / r).asin();
    // Dist on x with tangent point and circle center
    let dx = angle.cos() * r;

    let tanX = angle.sin();
    let tanY = angle.cos();

    let cpLen = r * 0.6;
    let cpLen2 = r * 0.7;

    path.moveTo(x - dx, cy + dy);

    path.arc(x, cy, r, PI - angle, PI * 2.0 + angle, false);
    path.bezierCurveTo(x + dx - tanX * cpLen, cy + dy + tanY * cpLen, x, y - cpLen2, x, y);
    path.bezierCurveTo(x, y - cpLen2, x - dx + tanX * cpLen, cy + dy + tanY * cpLen, x - dx, cy + dy);
    path.closePath();
}

/// Arrow shape
fn buildArrow(ctx: &mut PathProxy, x: f64, y: f64, width: f64, height: f64) {
    let dx = width / 3.0 * 2.0;
    ctx.moveTo(x, y);
    ctx.lineTo(x + dx, y + height);
    ctx.lineTo(x, y + height / 4.0 * 3.0);
    ctx.lineTo(x - dx, y + height);
    ctx.lineTo(x, y);
    ctx.closePath();
}

/// The path of a symbol
///
/// upstream: `symbolShapeMakers` and `symbolBuildProxies`
pub fn buildSymbol(ctx: &mut PathProxy, symbolType: &str, x: f64, y: f64, w: f64, h: f64) {
    let options = BuildOptions { subPixelOptimize: false, lineWidth: 1.0 };
    let [cx, cy] = [x + w / 2.0, y + h / 2.0];
    match symbolType {
        "none" => {}
        "line" => LineShape { x1: x, y1: cy, x2: x + w, y2: cy, ..Default::default() }.buildPath(ctx, &options),
        "roundRect" => {
            let r = Value::from(mathMin(w, h) / 4.0);
            RectShape { x, y, width: w, height: h, r }.buildPath(ctx, &options);
        }
        "square" => {
            let size = mathMin(w, h);
            RectShape { x, y, width: size, height: size, ..Default::default() }.buildPath(ctx, &options);
        }
        // Put circle in the center of square
        "circle" => CircleShape { cx, cy, r: mathMin(w, h) / 2.0 }.buildPath(ctx, &options),
        "diamond" => buildDiamond(ctx, cx, cy, w, h),
        "pin" => buildPin(ctx, cx, cy, w, h),
        "arrow" => buildArrow(ctx, cx, cy, w, h),
        "triangle" => buildTriangle(ctx, cx, cy, w, h),
        // Default rect
        _ => RectShape { x, y, width: w, height: h, ..Default::default() }.buildPath(ctx, &options),
    }
}

/// Whether there is a symbol of this name.
///
/// upstream: `!!symbolBuildProxies[symbolType]`
pub fn isSymbolBuildProxy(symbolType: &str) -> bool {
    matches!(
        symbolType,
        "line" | "rect" | "roundRect" | "square" | "circle" | "diamond" | "pin" | "arrow" | "triangle"
    )
}

zrender::shape! {
    /// upstream: `SymbolClz`
    SymbolShape, "symbol" {
        symbolType: Str = "".into(),
        x: f64 = 0.0,
        y: f64 = 0.0,
        width: f64 = 0.0,
        height: f64 = 0.0,
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            buildSymbol(ctx, &self.symbolType, self.x, self.y, self.width, self.height);
        }
    }
}

struct PinHooks;
impl ElementHooks for PinHooks {
    fn calculateTextPosition(
        &self, _: &El, config: &Object, rect: &BoundingRect,
    ) -> Option<TextPositionCalculationResult> {
        let position = config.at("position");
        let mut res = calculateTextPosition(position, config.at("distance").as_f64(), rect);
        if position.is("inside") {
            res.y = rect.y + rect.height * 0.4;
        }
        Some(res)
    }
}

/// Provide setColor helper method to avoid determine if set the fill or stroke outside
///
/// upstream: `symbolPath.setColor(color, innerColor)`
pub fn symbolPathSetColor(el: &El, color: &Value, innerColor: &Value) {
    if el.asPath().is_none() {
        return;
    }
    let mut symbolStyle = Object::new();
    if el.tryInner::<ECSymbol>().is_some_and(|symbol| symbol.__isEmptyBrush.get()) {
        symbolStyle.set("stroke", color.clone());
        symbolStyle.set("fill", innerColor.clone().or_falsy(tokens::color::neutral00));
        // TODO Same width with lineStyle in LineView
        symbolStyle.set("lineWidth", 2.0);
    } else if el.shape::<SymbolShape>().is_some_and(|shape| shape.symbolType == "line") {
        symbolStyle.set("stroke", color.clone());
    } else {
        symbolStyle.set("fill", color.clone());
    }
    el.setStyle(&symbolStyle);
}

/// Whether the symbol only has an outline. upstream: `symbolPath.__isEmptyBrush`
pub fn isEmptyBrush(el: &El) -> bool {
    el.tryInner::<ECSymbol>().is_some_and(|symbol| symbol.__isEmptyBrush.get())
}

/// Create a symbol element with given symbol configuration: shape, x, y, width, height, color
///
/// @param keepAspect whether to keep the ratio of w/h,
pub fn createSymbol(symbolType: &str, x: f64, y: f64, w: f64, h: f64, color: &Value, keepAspect: bool) -> El {
    // TODO Support image object, DynamicImage.

    let withoutEmpty = symbolType.strip_prefix("empty").map(|name| {
        let mut chars = name.chars();
        chars.next().map_or(String::new(), |first| first.to_lowercase().collect::<String>() + chars.as_str())
    });
    let isEmpty = withoutEmpty.is_some();
    let symbolType = withoutEmpty.as_deref().unwrap_or(symbolType);
    let layout = if keepAspect { GraphicLayout::Center } else { GraphicLayout::Cover };
    let rect = BoundingRect::new(x, y, w, h);

    let symbolPath = if let Some(image) = symbolType.strip_prefix("image://") {
        makeImage(image, &rect, layout)
    } else if let Some(path) = symbolType.strip_prefix("path://") {
        makePath(path, Some(&rect), layout)
    } else {
        let el = Path::new(SymbolShape { symbolType: Str::new(symbolType), x, y, width: w, height: h });
        if symbolType == "pin" {
            el.setHooks(PinHooks);
        }
        el
    };

    if isEmpty {
        symbolPath.inner::<ECSymbol>().__isEmptyBrush.set(true);
    }

    // TODO Should deprecate setColor
    if color.truthy() {
        symbolPathSetColor(&symbolPath, color, &Value::Undefined);
    }

    symbolPath
}

pub fn normalizeSymbolSize(symbolSize: &Value) -> [f64; 2] {
    let size = |value: &Value| value.to_number();
    let size = if symbolSize.is_array() { [size(symbolSize.at(0)), size(symbolSize.at(1))] } else { [size(symbolSize); 2] };
    size.map(|size| if size.is_nan() { 0.0 } else { size })
}

pub fn normalizeSymbolOffset(symbolOffset: &Value, symbolSize: [f64; 2]) -> Option<[f64; 2]> {
    if symbolOffset.is_nullish() {
        return None;
    }
    let [x, y] = if symbolOffset.is_array() { [symbolOffset.at(0), symbolOffset.at(1)] } else { [symbolOffset; 2] };
    let y = if y.is_nullish() { x } else { y };
    let offset = |value: &Value, size: f64| {
        let offset = parsePercent(value, size, 0.0);
        if offset.is_nan() { 0.0 } else { offset }
    };
    Some([offset(x, symbolSize[0]), offset(y, symbolSize[1])])
}

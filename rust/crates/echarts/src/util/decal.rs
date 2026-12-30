// Ported from echarts/src/util/decal.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::{jsMath, LRU};
use zrender::graphic::shape::RectShape;
use zrender::graphic::{Group, Path, SceneImage};

use super::number::getLeastCommonMultiple;
use super::symbol::createSymbol;
use crate::core::Api;

thread_local! {
    static decalCache: RefCell<LRU<Value>> = RefCell::new(LRU::new(100));
}

const decalKeys: [&str; 9] = [
    "symbol", "symbolSize", "symbolKeepAspect", "color", "backgroundColor", "dashArrayX", "dashArrayY", "maxTileWidth",
    "maxTileHeight",
];

/// Create or update pattern image from decal options
///
/// (upstream also remembers the pattern of a decal object. The image in `decalCache` is enough here. And it writes the
/// defaults and its mark `dirty` into the object of the user, so there `getOption` shows them. Here it does not.)
///
/// @param decalObject decal options, 'none' if no decal
/// @return pattern with generated image, null if no decal
pub fn createOrUpdatePatternFromDecal(decalObject: &Value, api: &Api) -> Value {
    let Some(decalObject) = decalObject.as_object() else { return Value::Null };

    let dpr = api.getDevicePixelRatio();

    let mut decalOpt = decalObject.clone();
    decalOpt.defaults(&obj! {
        symbol: "rect",
        symbolSize: 1,
        symbolKeepAspect: true,
        color: "rgba(0, 0, 0, 0.2)",
        backgroundColor: Value::Null,
        dashArrayX: 5,
        dashArrayY: 5,
        rotation: 0,
        maxTileWidth: 512,
        maxTileHeight: 512,
    });
    if decalOpt.at("backgroundColor").is("none") {
        decalOpt.set("backgroundColor", Value::Null);
    }

    obj! {
        repeat: "repeat",
        image: getPatternSource(&decalOpt, dpr),
        rotation: decalOpt.at("rotation").clone(),
        scaleX: 1.0 / dpr,
        scaleY: 1.0 / dpr,
    }
    .into()
}

fn getPatternSource(decalOpt: &Object, dpr: f64) -> Value {
    let mut cacheKey = Some(dpr.to_string());
    for key in decalKeys {
        let value = decalOpt.at(key);
        // (A color can be a gradient.)
        cacheKey = cacheKey.filter(|_| !value.is_object()).map(|keys| format!("{keys},{}", value.to_json()));
    }

    if let Some(cache) = cacheKey.as_ref().and_then(|key| decalCache.with_borrow_mut(|cache| cache.get(key))) {
        return cache;
    }

    let dashArrayX = normalizeDashArrayX(decalOpt.at("dashArrayX"));
    let dashArrayY = normalizeDashArrayY(decalOpt.at("dashArrayY"));
    let symbolArray = normalizeSymbolArray(decalOpt.at("symbol"));
    let lineBlockLengthsX = getLineBlockLengthX(&dashArrayX);
    let lineBlockLengthY = getLineBlockLengthY(&dashArrayY);

    // Get minimum length that can make a repeatable pattern.
    let [width, height] = {
        // For example, if dash is [[3, 2], [2, 1]] for X, it looks like
        // |---  ---  ---  ---  --- ...
        // |-- -- -- -- -- -- -- -- ...
        // |---  ---  ---  ---  --- ...
        // |-- -- -- -- -- -- -- -- ...
        // So the minimum length of X is 15,
        // which is the least common multiple of `3 + 2` and `2 + 1`
        // |---  ---  ---  |---  --- ...
        // |-- -- -- -- -- |-- -- -- ...
        let common = |values: &mut dyn Iterator<Item = f64>| {
            values.fold(1.0, |common, value| getLeastCommonMultiple(Some(common), Some(value)).unwrap_or(f64::NAN))
        };
        let mut width = common(&mut lineBlockLengthsX.iter().copied());
        width *= common(&mut symbolArray.iter().map(|line| line.len() as f64));

        let height = lineBlockLengthY * lineBlockLengthsX.len() as f64 * symbolArray.len() as f64;

        let limit = |size, key| jsMath::max(1.0, jsMath::min(size, decalOpt.at(key).to_number()));
        [limit(width, "maxTileWidth"), limit(height, "maxTileHeight")]
    };

    let scene = Group::new();
    let backgroundColor = decalOpt.at("backgroundColor");
    if backgroundColor.truthy() {
        let background = Path::new(RectShape { width, height, ..Default::default() });
        background.setStyleValue("fill", backgroundColor.clone());
        scene.add(&background);
    }

    // upstream: `brushDecal`. If dashArrayY is 0, draw nothing
    if dashArrayY.iter().sum::<f64>() > 0.0 {
        let symbolSize = decalOpt.at("symbolSize").to_number();
        let symbolKeepAspect = decalOpt.at("symbolKeepAspect").truthy();

        let mut y = -lineBlockLengthY;
        let mut yId = 0;
        let mut yIdTotal = 0;
        let mut xId0 = 0;
        while y < height {
            if yId % 2 == 0 {
                let symbols = &symbolArray[(yIdTotal / 2) % symbolArray.len()];
                let dashes = &dashArrayX[xId0];
                let mut x = 0.0;
                let mut xId1 = 0;
                let mut xId1Total = 0;
                // Skip empty line
                while x < width * 2.0 && dashes.iter().sum::<f64>() > 0.0 {
                    // E.g., [15, 5, 20, 5] draws only for 15 and 20
                    if xId1 % 2 == 0 {
                        let size = (1.0 - symbolSize) * 0.5;
                        scene.add(&createSymbol(
                            &symbols[(xId1Total / 2) % symbols.len()],
                            x + dashes[xId1] * size,
                            y + dashArrayY[yId] * size,
                            dashes[xId1] * symbolSize,
                            dashArrayY[yId] * symbolSize,
                            decalOpt.at("color"),
                            symbolKeepAspect,
                        ));
                    }

                    x += dashes[xId1];
                    xId1Total += 1;
                    xId1 = (xId1 + 1) % dashes.len();
                }

                xId0 = (xId0 + 1) % dashArrayX.len();
            }
            y += dashArrayY[yId];

            yIdTotal += 1;
            yId = (yId + 1) % dashArrayY.len();
        }
    }

    let image = Value::Native(Rc::new(SceneImage { scene, width, height, dpr }));
    if let Some(cacheKey) = cacheKey {
        decalCache.with_borrow_mut(|cache| cache.put(&cacheKey, image.clone()));
    }
    image
}

/// Convert symbol array into normalized array
///
/// @param {string | (string | string[])[]} symbol symbol input
fn normalizeSymbolArray(symbol: &Value) -> Vec<Vec<Str>> {
    let name = |symbol: &Value| Str::from(symbol.to_js_string());
    match symbol.as_array() {
        None if symbol.truthy() => vec![vec![name(symbol)]],
        None | Some([]) => vec![vec!["rect".into()]],
        Some(symbols) if symbols.iter().all(|symbol| symbol.as_str().is_some()) => {
            vec![symbols.iter().map(name).collect()]
        }
        Some(symbols) => {
            let line = |line: &Value| line.as_array().map_or_else(|| vec![name(line)], |line| line.iter().map(name).collect());
            symbols.iter().map(line).collect()
        }
    }
}

fn ceilAll(dash: &[Value]) -> Vec<f64> {
    let mut dashValue: Vec<f64> = dash.iter().map(|n| n.to_number().ceil()).collect();
    if dashValue.len() % 2 == 1 {
        // [4, 2, 1] means |----  -    -- |----  -    -- |
        // so normalize it to be [4, 2, 1, 4, 2, 1]
        dashValue.extend(dashValue.clone());
    }
    dashValue
}

/// Convert dash input into dashArray
///
/// @param dash dash input: a number, a list, or a list with a list for each line
fn normalizeDashArrayX(dash: &Value) -> Vec<Vec<f64>> {
    match dash.as_array() {
        None if dash.truthy() => vec![vec![dash.to_number().ceil(); 2]],
        None | Some([]) => vec![vec![0.0, 0.0]],
        // [20, 5] should be normalized into [[20, 5]],
        // while [20, [5, 10]] should be normalized into [[20, 20], [5, 10]]
        Some(dash) if dash.iter().all(|dash| dash.as_f64().is_some()) => vec![ceilAll(dash)],
        Some(dash) => {
            let line = |line: &Value| line.as_array().map_or_else(|| vec![line.to_number().ceil(); 2], ceilAll);
            dash.iter().map(line).collect()
        }
    }
}

/// Convert dash input into dashArray
fn normalizeDashArrayY(dash: &Value) -> Vec<f64> {
    match dash.as_array() {
        None if dash.truthy() => vec![dash.to_number().ceil(); 2],
        None | Some([]) => vec![0.0, 0.0],
        Some(dash) => ceilAll(dash),
    }
}

/// Get block length of each line. A block is the length of dash line and space.
/// For example, a line with [4, 1] has a dash line of 4 and a space of 1 after
/// that, so the block length of this line is 5.
fn getLineBlockLengthX(dash: &[Vec<f64>]) -> Vec<f64> {
    dash.iter().map(|line| getLineBlockLengthY(line)).collect()
}

/// (The number of lengths is always even here.)
fn getLineBlockLengthY(dash: &[f64]) -> f64 {
    dash.iter().sum()
}

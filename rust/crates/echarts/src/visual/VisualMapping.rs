// Ported from echarts/src/visual/VisualMapping.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{Object, Str, Value};
use zrender::core::jsMath::round as mathRound;
use zrender::core::platform::log;
use zrender::tool::color as zrColor;
use zrender::tool::color::Rgba;

use crate::util::number::linearMap;

pub const CATEGORY_DEFAULT_VISUAL_INDEX: f64 = -1.0;

/// upstream: `VisualMappingPiece` and `VisualMappingInnerPiece`.
///
/// `value` can be a number or a string (a category). `interval` is `None` for category pieces.
/// `close`: whether each end of `interval` is closed (1) or open (0).
#[derive(Clone, Default)]
pub struct VisualMappingPiece {
    pub index: Option<usize>,
    pub value: Value,
    pub interval: Option<[f64; 2]>,
    pub close: [i32; 2],
    pub text: Str,
    /// `VisualOptionPiecewise`: the visuals of only this piece, an `Object` when present
    pub visual: Value,
    /// upstream: `VisualMappingInnerPiece['originIndex']`
    pub originIndex: usize,
}

/// `reformIntervals` reforms pieces in place; `interval` must be present by then, like upstream.
impl crate::util::number::HasInterval for VisualMappingPiece {
    fn interval(&self) -> [f64; 2] {
        self.interval.expect("reformIntervals needs the interval")
    }
    fn close(&self) -> [i32; 2] {
        self.close
    }
    fn setInterval(&mut self, lg: usize, value: f64) {
        self.interval.as_mut().expect("reformIntervals needs the interval")[lg] = value;
    }
    fn setClose(&mut self, lg: usize, close: i32) {
        self.close[lg] = close;
    }
}

/// The input of `VisualMapping::new`
#[derive(Clone, Default)]
pub struct VisualMappingOption {
    /// `BuiltinVisualProperty`: 'color', 'colorHue', 'colorSaturation', 'colorLightness',
    /// 'colorAlpha', 'decal', 'opacity', 'liftZ', 'symbol' or 'symbolSize'
    pub type_: Str,
    /// 'linear', 'piecewise', 'category' or 'fixed'
    pub mappingMethod: Str,
    /// required when `mappingMethod` is 'linear'
    pub dataExtent: [f64; 2],
    /// required when `mappingMethod` is 'piecewise'
    pub pieceList: Vec<VisualMappingPiece>,
    /// required when `mappingMethod` is 'category'.
    /// If no `categories`, categories is set as `[0, 1, 2, ...]`.
    pub categories: Option<Vec<Value>>,
    /// Whether loop mapping when `mappingMethod` is 'category'.
    pub loop_: bool,
    /// when `mappingMethod` is 'category', visual data can be array or object
    /// (like: `{cate1: '#222', none: '#fff'}`) or primary types (which represents
    /// default category visual), otherwise visual can be array or primary
    /// (which will be normalized to array).
    pub visual: Value,
}

/// upstream: `VisualMappingInnerOption`, after the constructor's preprocessing
pub struct VisualMappingInnerOption {
    pub dataExtent: [f64; 2],
    pub pieceList: Vec<VisualMappingPiece>,
    pub categories: Vec<Value>,
    pub loop_: bool,
    /// Have converted primary value or object to array.
    pub visual: Vec<Value>,
    /// upstream: `visualArr[CATEGORY_DEFAULT_VISUAL_INDEX]`, a property on the array at index -1
    pub visualCategoryDefault: Value,
    pub hasSpecialVisual: bool,
    /// Whether `categories` was specified (they may since all have been removed for missing visuals)
    pub specifiedCategories: bool,
    /// Map to get category index, keyed by the category as a string
    pub categoryMap: Object,
    /// Cached parsed rgba array from string to avoid parse every time.
    pub parsedVisual: Vec<Rgba>,
}

pub struct VisualMapping {
    pub option: VisualMappingInnerOption,

    pub type_: Str,

    pub mappingMethod: Str,
}

impl VisualMapping {
    pub fn new(option: VisualMappingOption) -> Rc<VisualMapping> {
        let VisualMappingOption { type_, mappingMethod, dataExtent, mut pieceList, categories, loop_, visual } =
            option;

        let mut thisOption = VisualMappingInnerOption {
            dataExtent,
            pieceList: Vec::new(),
            categories: categories.clone().unwrap_or_default(),
            loop_,
            visual: Vec::new(),
            visualCategoryDefault: Value::Undefined,
            hasSpecialVisual: false,
            specifiedCategories: categories.is_some(),
            categoryMap: Object::new(),
            parsedVisual: Vec::new(),
        };

        if mappingMethod == "piecewise" {
            normalizeVisualRange(&mut thisOption, &type_, &visual, false);
            preprocessForPiecewise(&mut thisOption, &mut pieceList);
        } else if mappingMethod == "category" {
            if categories.is_some() {
                preprocessForSpecifiedCategory(&mut thisOption, &type_, &visual);
            } else {
                // categories is ordinal when thisOption.categories not specified,
                // which need no more preprocess except normalize visual.
                normalizeVisualRange(&mut thisOption, &type_, &visual, true);
            }
        } else {
            // mappingMethod === 'linear' or 'fixed'
            normalizeVisualRange(&mut thisOption, &type_, &visual, false);
        }
        thisOption.pieceList.append(&mut pieceList);

        Rc::new(VisualMapping { option: thisOption, type_, mappingMethod })
    }

    pub fn mapValueToVisual(&self, value: &Value) -> Value {
        let normalized = self._normalizeData(value);
        self._normalizedToVisual(normalized, value)
    }

    pub fn getNormalizer(self: &Rc<Self>) -> Normalizer {
        Normalizer(self.clone())
    }

    /// upstream: `applyVisual` of `VisualMapping.visualHandlers[this.type]`
    pub fn applyVisual(&self, value: &Value, getter: &dyn Fn(&str) -> Value, setter: &mut dyn FnMut(&str, Value)) {
        match self.type_.as_ref() {
            "colorHue" => self.applyPartialColorVisual(value, getter, setter, |color, channel| {
                zrColor::modifyHSL(color, Some(zrColor::HSLValue::Num(channel)), None, None)
            }),
            "colorSaturation" => self.applyPartialColorVisual(value, getter, setter, |color, channel| {
                zrColor::modifyHSL(color, None, Some(zrColor::HSLValue::Num(channel)), None)
            }),
            "colorLightness" => self.applyPartialColorVisual(value, getter, setter, |color, channel| {
                zrColor::modifyHSL(color, None, None, Some(zrColor::HSLValue::Num(channel)))
            }),
            "colorAlpha" => self.applyPartialColorVisual(value, getter, setter, |color, channel| {
                zrColor::modifyAlpha(color, channel)
            }),
            // 'color', 'decal', 'opacity', 'liftZ', 'symbol' and 'symbolSize': `makeApplyVisual`
            type_ => setter(type_, self.mapValueToVisual(value)),
        }
    }

    /// upstream: `makePartialColorVisualHandler`
    fn applyPartialColorVisual(
        &self, value: &Value, getter: &dyn Fn(&str) -> Value, setter: &mut dyn FnMut(&str, Value),
        applyValue: impl Fn(&str, f64) -> Option<String>,
    ) {
        // Only used in HSL
        let colorChannel = self.mapValueToVisual(value);
        // Must not be array value
        let color = getter("color");
        let modified = applyValue(color.as_str().unwrap_or_default(), colorChannel.to_number());
        setter("color", modified.map_or(Value::Undefined, Value::from));
    }

    /// Get color mapping for the outside usage.
    /// Currently only used in `color` visual.
    pub fn getColorMapper(self: &Rc<Self>) -> ColorMapper {
        ColorMapper(self.clone())
    }

    /// upstream: `this._normalizeData = normalizers[mappingMethod]`.
    /// `NaN` plays the `undefined` that the piecewise and fixed normalizers can return.
    fn _normalizeData(&self, value: &Value) -> f64 {
        match self.mappingMethod.as_ref() {
            "linear" => linearMap(value.to_number(), self.option.dataExtent, [0.0, 1.0], true),
            "piecewise" => {
                let pieceList = &self.option.pieceList;
                match findPieceIndex(value, pieceList, true) {
                    Some(pieceIndex) => {
                        linearMap(pieceIndex as f64, [0.0, pieceList.len() as f64 - 1.0], [0.0, 1.0], true)
                    }
                    None => f64::NAN,
                }
            }
            "category" => {
                if self.option.specifiedCategories {
                    let index = self.option.categoryMap.at(&value.to_js_string());
                    index.as_f64().unwrap_or(CATEGORY_DEFAULT_VISUAL_INDEX)
                } else {
                    // ordinal value
                    value.to_number()
                }
            }
            // 'fixed': noop
            _ => f64::NAN,
        }
    }

    /// upstream: `this._normalizedToVisual = visualHandler._normalizedToVisual[mappingMethod]`
    fn _normalizedToVisual(&self, normalized: f64, value: &Value) -> Value {
        let numeric = |sourceExtent: [f64; 2]| -> Value {
            // upstream: `createNormalizedToNumericVisual(sourceExtent)`
            let linear = || -> Value {
                let visual = &self.option.visual;
                let visualExtent =
                    [visual.first().map_or(f64::NAN, Value::to_number), visual.get(1).map_or(f64::NAN, Value::to_number)];
                linearMap(normalized, sourceExtent, visualExtent, true).into()
            };
            match self.mappingMethod.as_ref() {
                "linear" => linear(),
                "category" => self.doMapCategory(normalized),
                "piecewise" => {
                    let result = self.getSpecifiedVisual(value);
                    if result.is_nullish() {
                        linear()
                    } else {
                        result
                    }
                }
                _ => self.doMapFixed(),
            }
        };

        let lerpColor = || -> Value {
            match zrColor::fastLerp(normalized, &self.option.parsedVisual) {
                Some(color) => zrColor::stringify(&color, "rgba").into(),
                None => Value::Undefined,
            }
        };

        match self.type_.as_ref() {
            "color" => match self.mappingMethod.as_ref() {
                "linear" => lerpColor(),
                "category" => self.doMapCategory(normalized),
                "piecewise" => {
                    let result = self.getSpecifiedVisual(value);
                    if result.is_nullish() {
                        lerpColor()
                    } else {
                        result
                    }
                }
                _ => self.doMapFixed(),
            },
            "decal" => match self.mappingMethod.as_ref() {
                "category" => self.doMapCategory(normalized),
                // upstream: linear, piecewise and fixed are `null` for decal
                _ => Value::Undefined,
            },
            "liftZ" => self.doMapFixed(),
            "symbol" => match self.mappingMethod.as_ref() {
                "linear" => self.doMapToArray(normalized),
                "category" => self.doMapCategory(normalized),
                "piecewise" => {
                    let result = self.getSpecifiedVisual(value);
                    if result.is_nullish() {
                        self.doMapToArray(normalized)
                    } else {
                        result
                    }
                }
                _ => self.doMapFixed(),
            },
            // 'colorHue', 'colorSaturation', 'colorLightness', 'colorAlpha', 'opacity' and 'symbolSize'
            _ => numeric([0.0, 1.0]),
        }
    }

    fn doMapCategory(&self, normalized: f64) -> Value {
        let visual = &self.option.visual;
        let index = if self.option.loop_ && normalized != CATEGORY_DEFAULT_VISUAL_INDEX {
            normalized % visual.len() as f64
        } else {
            normalized
        };
        if index == CATEGORY_DEFAULT_VISUAL_INDEX {
            return self.option.visualCategoryDefault.clone();
        }
        match Some(index).filter(|index| *index >= 0.0).map(|index| index as usize) {
            Some(index) => visual.get(index).cloned().unwrap_or_default(),
            None => Value::Undefined,
        }
    }

    fn doMapFixed(&self) -> Value {
        // visual will be convert to array.
        self.option.visual.first().cloned().unwrap_or_default()
    }

    fn doMapToArray(&self, normalized: f64) -> Value {
        let visual = &self.option.visual;
        let index = mathRound(linearMap(normalized, [0.0, 1.0], [0.0, visual.len() as f64 - 1.0], true));
        let result = Some(index).filter(|index| *index >= 0.0).and_then(|index| visual.get(index as usize));
        // TODO {}?
        result.cloned().filter(Value::truthy).unwrap_or_else(|| Object::new().into())
    }

    fn getSpecifiedVisual(&self, value: &Value) -> Value {
        let thisOption = &self.option;
        if thisOption.hasSpecialVisual {
            if let Some(pieceIndex) = findPieceIndex(value, &thisOption.pieceList, false) {
                return thisOption.pieceList[pieceIndex].visual.get(&self.type_).clone();
            }
        }
        Value::Undefined
    }
}

/// The bound `this._normalizeData` for the outside usage, like the heatmap layer.
#[derive(Clone)]
pub struct Normalizer(Rc<VisualMapping>);

impl Normalizer {
    pub fn call(&self, value: &Value) -> f64 {
        self.0._normalizeData(value)
    }
}

/// The bound color mapper of `getColorMapper` for the outside usage, like the heatmap layer.
#[derive(Clone)]
pub struct ColorMapper(Rc<VisualMapping>);

impl ColorMapper {
    /// upstream: `ColorMapper` called without `out`: the color as a string
    pub fn call(&self, value: &Value, isNormalized: bool) -> Value {
        let mapping = &self.0;
        if mapping.mappingMethod == "category" {
            let normalized = if isNormalized { value.to_number() } else { mapping._normalizeData(value) };
            return mapping.doMapCategory(normalized);
        }
        let mut out = Rgba::default();
        self.callRGBA(value, isNormalized, &mut out);
        zrColor::stringify(&out, "rgba").into()
    }

    /// upstream: `ColorMapper` called with `out`: writes the rgba array,
    /// which will be much faster and useful in pixel manipulation
    pub fn callRGBA(&self, value: &Value, isNormalized: bool, out: &mut Rgba) {
        let mapping = &self.0;
        let normalized = if isNormalized { value.to_number() } else { mapping._normalizeData(value) };
        if let Some(color) = zrColor::fastLerp(normalized, &mapping.option.parsedVisual) {
            *out = color;
        }
    }
}

/// List available visual types.
pub fn listVisualTypes() -> &'static [&'static str] {
    &["color", "colorHue", "colorSaturation", "colorLightness", "colorAlpha", "decal", "opacity", "liftZ", "symbol",
        "symbolSize"]
}

pub fn isValidType(visualType: &str) -> bool {
    listVisualTypes().contains(&visualType)
}

/// Convenient method.
/// Visual can be Object or Array or primary type.
pub fn eachVisual(visual: &Value, mut callback: impl FnMut(&Value)) {
    if let Some(object) = visual.as_object() {
        for (_, v) in object.iter() {
            callback(v);
        }
    } else if let Some(items) = visual.as_array() {
        for v in items {
            callback(v);
        }
    } else {
        callback(visual);
    }
}

pub fn mapVisual(visual: &Value, mut callback: impl FnMut(&Value) -> Value) -> Value {
    if let Some(object) = visual.as_object() {
        let mut newVisual = Object::new();
        for (key, v) in object.iter() {
            newVisual.set(key.clone(), callback(v));
        }
        newVisual.into()
    } else if let Some(items) = visual.as_array() {
        items.iter().map(&mut callback).collect::<Vec<_>>().into()
    } else {
        callback(visual)
    }
}

/// Retrieve visual properties from given object.
///
/// @return an `Object` when any visual is present, else `Null`
pub fn retrieveVisuals(obj: &Value) -> Value {
    let mut ret = Object::new();
    let mut hasVisual = false;

    if let Some(obj) = obj.as_object() {
        for visualType in listVisualTypes() {
            // upstream: `obj.hasOwnProperty(visualType)`
            if obj.contains_key(visualType) {
                ret.set(*visualType, obj.at(visualType).clone());
                hasVisual = true;
            }
        }
    }

    if hasVisual {
        ret.into()
    } else {
        Value::Null
    }
}

/// Give order to visual types, considering colorSaturation, colorAlpha depends on color.
pub fn prepareVisualTypes(visualTypes: &mut [Str]) {
    sortLikeV8(visualTypes, |type1, type2| {
        // color should be front of colorSaturation, colorAlpha, ...
        // symbol and symbolSize do not matter.
        *type2 == "color" && *type1 != "color" && type1.starts_with("color")
    });
}

/// The comparator of `prepareVisualTypes` says "less" for nearly every pair, in both directions. So the order of the
/// result comes from the algorithm of the engine, and it can be seen (opacity before or after color in the controller of
/// `visualMap`). This is what V8's `Array.prototype.sort` does with a short array.
///
/// @param greater Whether the comparator returns 1 instead of -1
fn sortLikeV8<T: Clone>(list: &mut [T], greater: impl Fn(&T, &T) -> bool) {
    if list.len() < 2 {
        return;
    }
    // CountAndMakeRun
    let isDescending = !greater(&list[1], &list[0]);
    let mut runLength = 2;
    while runLength < list.len() && greater(&list[runLength], &list[runLength - 1]) != isDescending {
        runLength += 1;
    }
    if isDescending {
        list[..runLength].reverse();
    }
    // BinaryInsertionSort
    for start in runLength..list.len() {
        let pivot = list[start].clone();
        let (mut left, mut right) = (0, start);
        while left < right {
            let mid = left + ((right - left) >> 1);
            if greater(&pivot, &list[mid]) {
                left = mid + 1;
            } else {
                right = mid;
            }
        }
        list[left..=start].rotate_right(1);
    }
}

/// 'color', 'colorSaturation', 'colorAlpha', ... are depends on 'color'.
/// Other visuals are only depends on themself.
pub fn dependsOn(visualType1: &str, visualType2: &str) -> bool {
    if visualType2 == "color" {
        visualType1.starts_with(visualType2)
    } else {
        visualType1 == visualType2
    }
}

/// @param value
/// @param pieceList Always from small to big.
/// @param findClosestWhenOutside Default to be false
pub fn findPieceIndex(
    value: &Value, pieceList: &[VisualMappingPiece], findClosestWhenOutside: bool,
) -> Option<usize> {
    let mut possibleI: Option<usize> = None;
    let mut abs = f64::INFINITY;
    let valueNum = value.to_number();

    let mut updatePossible = |val: f64, index: usize, abs: &mut f64| {
        let newAbs = (val - valueNum).abs();
        if newAbs < *abs {
            *abs = newAbs;
            possibleI = Some(index);
        }
    };

    // value has the higher priority.
    for (i, piece) in pieceList.iter().enumerate() {
        let pieceValue = &piece.value;
        if !pieceValue.is_nullish() {
            if pieceValue == value
                // It is supposed to compare value according to value type of dimension,
                // but currently value type can exactly be string or number.
                // Compromise for numeric-like string (like '12'), especially
                // in the case that visualMap.categories is ['22', '33'].
                || (matches!(pieceValue, Value::Str(_)) && pieceValue.to_js_string() == value.to_js_string())
            {
                return Some(i);
            }
            if findClosestWhenOutside {
                updatePossible(pieceValue.to_number(), i, &mut abs);
            }
        }
    }

    for (i, piece) in pieceList.iter().enumerate() {
        let Some(interval) = piece.interval else { continue };
        let close = piece.close;

        if interval[0] == f64::NEG_INFINITY {
            if littleThan(close[1] != 0, valueNum, interval[1]) {
                return Some(i);
            }
        } else if interval[1] == f64::INFINITY {
            if littleThan(close[0] != 0, interval[0], valueNum) {
                return Some(i);
            }
        } else if littleThan(close[0] != 0, interval[0], valueNum) && littleThan(close[1] != 0, valueNum, interval[1])
        {
            return Some(i);
        }
        if findClosestWhenOutside {
            updatePossible(interval[0], i, &mut abs);
            updatePossible(interval[1], i, &mut abs);
        }
    }

    if findClosestWhenOutside {
        return if valueNum == f64::INFINITY {
            Some(pieceList.len() - 1)
        } else if valueNum == f64::NEG_INFINITY {
            Some(0)
        } else {
            possibleI
        };
    }
    None
}

fn preprocessForPiecewise(thisOption: &mut VisualMappingInnerOption, pieceList: &mut [VisualMappingPiece]) {
    thisOption.hasSpecialVisual = false;

    for (index, piece) in pieceList.iter_mut().enumerate() {
        piece.originIndex = index;
        // piece.visual is "result visual value" but not
        // a visual range, so it does not need to be normalized.
        if !piece.visual.is_nullish() {
            thisOption.hasSpecialVisual = true;
        }
    }
}

fn preprocessForSpecifiedCategory(thisOption: &mut VisualMappingInnerOption, type_: &Str, visual: &Value) {
    // Hash categories.
    let categories = &mut thisOption.categories;
    let categoryMap = &mut thisOption.categoryMap;
    for (index, cate) in categories.iter().enumerate() {
        categoryMap.set(cate.to_js_string(), index as f64);
    }

    // Process visual map input.
    let visualArr: Vec<Value> = match visual.as_array() {
        Some(items) => items.to_vec(),
        None => {
            let mut visualArr = vec![Value::Undefined; categories.len()];
            if let Some(object) = visual.as_object() {
                for (cate, v) in object.iter() {
                    match categoryMap.at(cate).as_f64() {
                        Some(index) => visualArr[index as usize] = v.clone(),
                        None => thisOption.visualCategoryDefault = v.clone(),
                    }
                }
            } else {
                // Is primary type, represents default visual.
                thisOption.visualCategoryDefault = visual.clone();
            }
            visualArr
        }
    };
    setVisualToOption(thisOption, type_, visualArr);

    // Remove categories that has no visual,
    // then we can mapping them to CATEGORY_DEFAULT_VISUAL_INDEX.
    for i in (0..thisOption.categories.len()).rev() {
        if thisOption.visual.get(i).is_none_or(Value::is_nullish) {
            let removed = thisOption.categories.pop().expect("i < len");
            thisOption.categoryMap.remove(&removed.to_js_string());
        } else {
            break;
        }
    }
}

fn normalizeVisualRange(thisOption: &mut VisualMappingInnerOption, type_: &Str, visual: &Value, isCategory: bool) {
    let mut visualArr: Vec<Value> = Vec::new();

    if let Some(object) = visual.as_object() {
        for (_, v) in object.iter() {
            visualArr.push(v.clone());
        }
    } else if let Some(items) = visual.as_array() {
        visualArr.extend(items.iter().cloned());
    } else if !visual.is_nullish() {
        visualArr.push(visual.clone());
    }

    let doNotNeedPair = ["color", "symbol"];

    if !isCategory && visualArr.len() == 1 && !doNotNeedPair.contains(&type_.as_ref()) {
        // Do not care visualArr.length === 0, which is illegal.
        visualArr.push(visualArr[0].clone());
    }

    setVisualToOption(thisOption, type_, visualArr);
}

fn setVisualToOption(thisOption: &mut VisualMappingInnerOption, type_: &Str, visualArr: Vec<Value>) {
    if *type_ == "color" {
        thisOption.parsedVisual = visualArr
            .iter()
            .map(|item| {
                let color = item.as_str().and_then(zrColor::parse);
                if color.is_none() {
                    log(&format!("'{}' is an illegal color, fallback to '#000000'", item.to_js_string()));
                }
                color.unwrap_or([0.0, 0.0, 0.0, 1.0])
            })
            .collect();
    }
    thisOption.visual = visualArr;
}

fn littleThan(close: bool, a: f64, b: f64) -> bool {
    if close {
        a <= b
    } else {
        a < b
    }
}

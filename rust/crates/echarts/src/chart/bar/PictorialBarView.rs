// Ported from echarts/src/chart/bar/PictorialBarView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Str, Value};
use zrender::core::jsMath::{max as mathMax, round as mathRound};
use zrender::core::{BoundingRect, Transformable};
use zrender::graphic::shape::RectShape;
use zrender::graphic::{Group, Path};
use zrender::{El, Element};

use crate::animation::basicTransition::{
    initProps, removeElement, updateProps, AnimatableModel, AnimateOrSetPropsOption,
};
use crate::chart::helper::createClipPathFromCoordSys::createClipPath;
use crate::chart::helper::labelHelper::getDefaultLabel;
use crate::coord::{Axis, CoordinateSystem};
use crate::core::Api;
use crate::data::{DiffOp, SeriesData};
use crate::label::labelStyle::{
    getLabelStatesModels, seriesLabelFetcher, setLabelStyle, DefaultText, SetLabelStyleOpt, TextCommonParams,
};
use crate::model::{ComponentModel, GlobalModel, Model, SeriesModel};
use crate::util::graphic::rectFrom;
use crate::util::innerStore::getECData;
use crate::util::number::{isNumeric, parsePercent};
use crate::util::states::toggleHoverEmphasis;
use crate::util::symbol::{createSymbol, normalizeSymbolOffset};
use crate::util::types::getECElement;
use crate::view::{View, ViewHooks};

/// The index of an attribute is that of its dimension: `valueDim.index` or `categoryDim.index`.
///
/// upstream: `xy` and `wh` of `LAYOUT_ATTRS` are the names of the attributes.
#[derive(Clone, Copy)]
struct RectLayout {
    xy: [f64; 2],
    wh: [f64; 2],
}

impl RectLayout {
    fn toShape(self) -> Object {
        obj! { x: self.xy[0], y: self.xy[1], width: self.wh[0], height: self.wh[1] }
    }
}

const POS_DESC: [[&str; 2]; 2] = [["left", "right"], ["top", "bottom"]];
const WH: [&str; 2] = ["width", "height"];

/// The model of an item, which can have its own animation.
///
/// upstream: `itemModel` with two more methods, and `animationModel`, which is null without an animation
struct ItemModel {
    model: Model,
    seriesModel: Weak<SeriesModel>,
}

impl AnimatableModel for ItemModel {
    fn model(&self) -> &Model {
        &self.model
    }

    fn isAnimationEnabled(&self) -> bool {
        // `animation` prop can be set on itemModel in pictorial bar chart.
        // A series that does not exist any more had an animation.
        self.seriesModel.upgrade().is_none_or(|seriesModel| seriesModel.isAnimationEnabled())
            && self.model.getShallow("animation").truthy()
    }

    fn getAnimationDelayParams(&self, path: &El, _: Option<usize>) -> Value {
        // The order is the same as the z-order, see `symbolRepeatDiretion`.
        let symbol = path.tryInner::<PictorialSymbol>();
        let param = |get: fn(&PictorialSymbol) -> &Cell<Option<f64>>| symbol.as_ref().and_then(|symbol| get(symbol).get());
        obj! {
            index: param(|symbol| &symbol.__pictorialAnimationIndex),
            count: param(|symbol| &symbol.__pictorialRepeatTimes),
        }
        .into()
    }
}

/// upstream: an `animationModel` that is null
struct NoAnimation<'a>(&'a Model);

impl AnimatableModel for NoAnimation<'_> {
    fn model(&self) -> &Model {
        self.0
    }

    fn isAnimationEnabled(&self) -> bool {
        false
    }
}

#[derive(Default)]
struct PictorialSymbol {
    __pictorialAnimationIndex: Cell<Option<f64>>,
    __pictorialRepeatTimes: Cell<Option<f64>>,
}

struct SymbolMeta {
    dataIndex: usize,

    symbolPatternSize: f64,
    symbolType: Str,
    symbolMargin: f64,
    symbolSize: [f64; 2],
    symbolScale: [f64; 2],
    symbolRepeat: bool,
    symbolClip: bool,
    symbolRepeatDirection: Value,

    repeatTimes: f64,

    rotation: f64,

    pathPosition: [f64; 2],
    bundlePosition: [f64; 2],

    pxSign: f64,

    barRectShape: RectLayout,
    clipShape: RectLayout,

    boundingLength: f64,

    valueLineWidth: f64,

    style: Object,
    z2: f64,

    itemModel: ItemModel,

    /// Whether upstream's `animationModel` is `itemModel` and not null
    hasAnimation: bool,
}

impl SymbolMeta {
    fn animationModel(&self) -> Box<dyn AnimatableModel + '_> {
        if self.hasAnimation { Box::new(&self.itemModel) } else { Box::new(NoAnimation(&self.itemModel.model)) }
    }
}

impl<T: AnimatableModel> AnimatableModel for &T {
    fn model(&self) -> &Model {
        (**self).model()
    }
    fn isAnimationEnabled(&self) -> bool {
        (**self).isAnimationEnabled()
    }
    fn getAnimationDelayParams(&self, el: &El, dataIndex: Option<usize>) -> Value {
        (**self).getAnimationDelayParams(el, dataIndex)
    }
}

struct CreateOpts<'a> {
    ecSize: [f64; 2],
    seriesModel: &'a Rc<SeriesModel>,
    baseAxis: Rc<Axis>,
    coordSys: Rc<dyn CoordinateSystem>,
    coordSysExtent: [[f64; 2]; 2],
    isHorizontal: bool,
    /// upstream: `valueDim.index` and `categoryDim.index`
    valueDim: usize,
    categoryDim: usize,
}

/// The members that upstream adds to the group of an item
#[derive(Default)]
struct PictorialBarElement {
    __pictorialBundle: RefCell<Option<El>>,
    __pictorialShapeStr: RefCell<String>,
    __pictorialSymbolMeta: RefCell<Option<Rc<SymbolMeta>>>,

    __pictorialMainPath: RefCell<Option<El>>,

    __pictorialBarRect: RefCell<Option<El>>,

    __pictorialClipPath: RefCell<Option<El>>,
}

impl PictorialBarElement {
    fn bundle(&self) -> El {
        self.__pictorialBundle.borrow().clone().expect("`createBar` sets it")
    }
}

#[derive(Default)]
pub struct PictorialBarView {
    _data: RefCell<Option<Rc<SeriesData>>>,
}

impl ViewHooks for PictorialBarView {
    fn render(&self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, api: &Api, _: &Value) {
        let group = &this.group;
        let data = seriesModel.getData();
        let oldData = self._data.borrow().clone();

        let Some(cartesian) = seriesModel.coordinateSystem() else { return };
        let Some(baseAxis) = cartesian.getBaseAxis() else { return };
        let isHorizontal = baseAxis.isHorizontal();
        let Some(coordSysRect) = cartesian.master().and_then(|master| master.getRect()) else { return };

        let opt = CreateOpts {
            ecSize: [api.getWidth(), api.getHeight()],
            seriesModel,
            baseAxis,
            coordSys: cartesian.clone(),
            coordSysExtent: [
                [coordSysRect.x, coordSysRect.x + coordSysRect.width],
                [coordSysRect.y, coordSysRect.y + coordSysRect.height],
            ],
            isHorizontal,
            valueDim: isHorizontal as usize,
            categoryDim: 1 - isHorizontal as usize,
        };

        let oldBar = |oldIndex: usize| oldData.as_ref().and_then(|oldData| oldData.getItemGraphicEl(oldIndex));
        for op in data.diff(oldData.as_deref()).execute() {
            match op {
                DiffOp::Add(dataIndex) => {
                    if !data.hasValue(dataIndex) {
                        continue;
                    }

                    let Some(symbolMeta) = getSymbolMeta(&data, dataIndex, &opt) else { continue };

                    let bar = createBar(&data, &opt, &symbolMeta, false);

                    data.setItemGraphicEl(dataIndex, Some(&bar));
                    group.add(&bar);

                    updateCommon(&bar, &opt, &symbolMeta);
                }
                DiffOp::Update(newIndex, oldIndex) => {
                    let mut bar = oldBar(oldIndex);

                    if !data.hasValue(newIndex) {
                        if let Some(bar) = &bar {
                            group.remove(bar);
                        }
                        continue;
                    }

                    let Some(symbolMeta) = getSymbolMeta(&data, newIndex, &opt) else { continue };

                    let pictorialShapeStr = getShapeStr(&data, &symbolMeta);
                    bar = bar.filter(|bar| {
                        let isSame = pictorialShapeStr == *bar.inner::<PictorialBarElement>().__pictorialShapeStr.borrow();
                        if !isSame {
                            group.remove(bar);
                            data.setItemGraphicEl(newIndex, None);
                        }
                        isSame
                    });

                    let bar = match bar {
                        Some(bar) => {
                            updateBar(&bar, &opt, &symbolMeta);
                            bar
                        }
                        None => createBar(&data, &opt, &symbolMeta, true),
                    };

                    data.setItemGraphicEl(newIndex, Some(&bar));
                    bar.inner::<PictorialBarElement>().__pictorialSymbolMeta.replace(Some(symbolMeta.clone()));
                    // Add back
                    group.add(&bar);

                    updateCommon(&bar, &opt, &symbolMeta);
                }
                DiffOp::Remove(dataIndex) => {
                    if let (Some(oldData), Some(bar)) = (&oldData, oldBar(dataIndex)) {
                        let symbolMeta = bar.inner::<PictorialBarElement>().__pictorialSymbolMeta.borrow().clone();
                        if let Some(symbolMeta) = symbolMeta {
                            removeBar(oldData, Some(dataIndex), &*symbolMeta.animationModel(), &bar);
                        }
                    }
                }
                _ => {}
            }
        }

        // Do clipping
        let clipPath = if seriesModel.getIgnoreParent("clip").truthy() {
            createClipPath(Some(&cartesian), false, seriesModel, None, None)
        } else {
            None
        };
        if let Some(clipPath) = clipPath {
            group.setClipPath(&clipPath);
        } else {
            group.removeClipPath();
        }

        self._data.replace(Some(data));
    }

    fn remove(&self, this: &Rc<View>, ecModel: &Rc<GlobalModel>, _: &Api) {
        let group = &this.group;
        let data = self._data.borrow().clone();
        if ecModel.get("animation").truthy() {
            if let Some(data) = data {
                let mut bars = Vec::new();
                data.eachItemGraphicEl(|bar, _| bars.push(bar.clone()));
                for bar in bars {
                    let ecModel: &Model = ecModel;
                    removeBar(&data, getECData(&bar).borrow().dataIndex, ecModel, &bar);
                }
            }
        } else {
            group.removeAll();
        }
    }
}

// Set or calculate default value about symbol, and calculate layout info.
fn getSymbolMeta(data: &SeriesData, dataIndex: usize, opt: &CreateOpts) -> Option<Rc<SymbolMeta>> {
    let itemModel = ItemModel { model: data.getItemModel(dataIndex), seriesModel: Rc::downgrade(opt.seriesModel) };
    let model = &itemModel.model;
    let BoundingRect { x, y, width, height } = rectFrom(&data.getItemLayout(dataIndex))?;
    let layout = RectLayout { xy: [x, y], wh: [width, height] };
    let symbolRepeat = model.get("symbolRepeat");
    let symbolClip = model.get("symbolClip").truthy();
    let symbolPosition = model.get("symbolPosition").or_falsy("start");
    let symbolRotate = model.get("symbolRotate");
    let rotation = symbolRotate.or_falsy(0.0).to_number() * std::f64::consts::PI / 180.0;
    let rotation = if rotation.is_nan() { 0.0 } else { rotation };
    let symbolPatternSize = model.get("symbolPatternSize").or_falsy(2.0).to_number();

    let mut symbolMeta = SymbolMeta {
        dataIndex,
        symbolType: data.getItemVisual(dataIndex, "symbol").or_falsy("circle").to_js_string().into(),
        style: data.getItemVisual(dataIndex, "style").as_object().cloned().unwrap_or_default(),
        symbolClip,
        symbolRepeat: symbolRepeat.truthy(),
        symbolRepeatDirection: model.get("symbolRepeatDirection"),
        symbolPatternSize,
        rotation,
        hasAnimation: itemModel.isAnimationEnabled(),
        z2: model.getShallowIgnoreParent("z", true).or_falsy(0.0).to_number(),

        symbolMargin: f64::NAN,
        symbolSize: [f64::NAN; 2],
        symbolScale: [f64::NAN; 2],
        repeatTimes: f64::NAN,
        pathPosition: [f64::NAN; 2],
        bundlePosition: [f64::NAN; 2],
        pxSign: 1.0,
        barRectShape: layout,
        clipShape: layout,
        boundingLength: f64::NAN,
        valueLineWidth: 0.0,
        itemModel,
    };

    prepareBarLength(&symbolRepeat, &layout, opt, &mut symbolMeta);

    prepareSymbolSize(data, dataIndex, &layout, &symbolRepeat, opt, &mut symbolMeta);

    prepareLineWidth(opt, &mut symbolMeta);

    let symbolOffset = normalizeSymbolOffset(&symbolMeta.itemModel.model.get("symbolOffset"), symbolMeta.symbolSize);

    prepareLayoutInfo(&layout, &symbolRepeat, symbolOffset, &symbolPosition, opt, &mut symbolMeta);

    Some(Rc::new(symbolMeta))
}

// bar length can be negative.
fn prepareBarLength(symbolRepeat: &Value, layout: &RectLayout, opt: &CreateOpts, outputSymbolMeta: &mut SymbolMeta) {
    let valueDim = opt.valueDim;
    let symbolBoundingData = outputSymbolMeta.itemModel.model.get("symbolBoundingData");
    let Some(valueAxis) = opt.coordSys.getOtherAxis(&opt.baseAxis) else { return };
    let zeroPx = valueAxis.toGlobalCoord(valueAxis.dataToCoord(0.0, false));
    let pxSignIdx = if layout.wh[valueDim] <= 0.0 { 0 } else { 1 };

    let boundingLength = if symbolBoundingData.is_array() {
        let mut symbolBoundingExtent =
            [0, 1].map(|i| convertToCoordOnAxis(&valueAxis, symbolBoundingData.at(i)) - zeroPx);
        if symbolBoundingExtent[1] < symbolBoundingExtent[0] {
            symbolBoundingExtent.reverse();
        }
        symbolBoundingExtent[pxSignIdx]
    } else if !symbolBoundingData.is_nullish() {
        convertToCoordOnAxis(&valueAxis, &symbolBoundingData) - zeroPx
    } else if symbolRepeat.truthy() {
        opt.coordSysExtent[valueDim][pxSignIdx] - zeroPx
    } else {
        layout.wh[valueDim]
    };

    outputSymbolMeta.boundingLength = boundingLength;

    // if 'pxSign' means sign of pixel,  it can't be zero, or symbolScale will be zero
    // and when borderWidth be settled, the actual linewidth will be NaN
    let isXAxis = valueDim == 0;
    let isInverse = valueAxis.inverse.get();
    let isPositive = if isXAxis != isInverse { boundingLength >= 0.0 } else { boundingLength > 0.0 };
    outputSymbolMeta.pxSign = if isPositive { 1.0 } else { -1.0 };
}

fn convertToCoordOnAxis(axis: &Axis, value: &Value) -> f64 {
    axis.toGlobalCoord(axis.dataToCoord(axis.scale.parse(value), false))
}

// Support ['100%', '100%']
fn prepareSymbolSize(
    data: &SeriesData, dataIndex: usize, layout: &RectLayout, symbolRepeat: &Value, opt: &CreateOpts,
    outputSymbolMeta: &mut SymbolMeta,
) {
    let (valueDim, categoryDim) = (opt.valueDim, opt.categoryDim);
    let categorySize = layout.wh[categoryDim].abs();

    let symbolSize = data.getItemVisual(dataIndex, "symbolSize");
    let sizeOf = |dim: usize| {
        if symbolSize.is_array() { symbolSize.at(dim).clone() } else { symbolSize.clone().or("100%") }
    };

    // Note: percentage symbolSize (like '100%') do not consider lineWidth, because it is
    // to complicated to calculate real percent value if considering scaled lineWidth.
    // So the actual size will bigger than layout size if lineWidth is bigger than zero,
    // which can be tolerated in pictorial chart.

    let mut parsedSymbolSize = [f64::NAN; 2];
    parsedSymbolSize[categoryDim] = parsePercent(&sizeOf(categoryDim), categorySize, 0.0);
    parsedSymbolSize[valueDim] = parsePercent(
        &sizeOf(valueDim),
        if symbolRepeat.truthy() { categorySize } else { outputSymbolMeta.boundingLength.abs() },
        0.0,
    );

    outputSymbolMeta.symbolSize = parsedSymbolSize;

    // If x or y is less than zero, show reversed shape.
    let mut symbolScale = parsedSymbolSize.map(|size| size / outputSymbolMeta.symbolPatternSize);
    // Follow convention, 'right' and 'top' is the normal scale.
    symbolScale[valueDim] *= (if opt.isHorizontal { -1.0 } else { 1.0 }) * outputSymbolMeta.pxSign;
    outputSymbolMeta.symbolScale = symbolScale;
}

fn prepareLineWidth(opt: &CreateOpts, outputSymbolMeta: &mut SymbolMeta) {
    // In symbols are drawn with scale, so do not need to care about the case that width
    // or height are too small. But symbol use strokeNoScale, where acture lineWidth should
    // be calculated.
    let mut valueLineWidth =
        outputSymbolMeta.itemModel.model.get(["itemStyle", "borderWidth"]).or_falsy(0.0).to_number();

    if valueLineWidth != 0.0 {
        let symbolScale = outputSymbolMeta.symbolScale;
        let mut pathForLineWidth = Transformable {
            scaleX: symbolScale[0],
            scaleY: symbolScale[1],
            rotation: outputSymbolMeta.rotation,
            ..Transformable::default()
        };
        pathForLineWidth.updateTransform(None);
        valueLineWidth /= pathForLineWidth.getLineScale();
        valueLineWidth *= symbolScale[opt.valueDim];
    }

    outputSymbolMeta.valueLineWidth = if valueLineWidth.is_nan() { 0.0 } else { valueLineWidth };
}

fn prepareLayoutInfo(
    layout: &RectLayout, symbolRepeat: &Value, symbolOffset: Option<[f64; 2]>, symbolPosition: &Value,
    opt: &CreateOpts, outputSymbolMeta: &mut SymbolMeta,
) {
    let (valueDim, categoryDim) = (opt.valueDim, opt.categoryDim);
    let &mut SymbolMeta { pxSign, boundingLength, valueLineWidth, symbolSize, .. } = outputSymbolMeta;

    let unitLength = mathMax(symbolSize[valueDim] + valueLineWidth, 0.0);
    let mut pathLen = unitLength;

    // Note: rotation will not effect the layout of symbols, because user may
    // want symbols to rotate on its center, which should not be translated
    // when rotating.

    if symbolRepeat.truthy() {
        let absBoundingLength = boundingLength.abs();

        let symbolMargin = outputSymbolMeta.itemModel.model.get("symbolMargin").or("15%").to_js_string();
        // The comparison of upstream is also true for an empty string.
        let hasEndGap = symbolMargin.is_empty() || symbolMargin.ends_with('!');
        let symbolMargin = symbolMargin.strip_suffix('!').unwrap_or(&symbolMargin);
        let mut symbolMarginNumeric = parsePercent(&Value::Str(Str::new(symbolMargin)), symbolSize[valueDim], 0.0);

        let mut uLenWithMargin = mathMax(unitLength + symbolMarginNumeric * 2.0, 0.0);

        // When symbol margin is less than 0, margin at both ends will be subtracted
        // to ensure that all of the symbols will not be overflow the given area.
        let mut endFix = if hasEndGap { 0.0 } else { symbolMarginNumeric * 2.0 };

        // Both final repeatTimes and final symbolMarginNumeric area calculated based on
        // boundingLength.
        let repeatSpecified = isNumeric(symbolRepeat);
        let mut repeatTimes = if repeatSpecified {
            symbolRepeat.to_number()
        } else {
            toIntTimes((absBoundingLength + endFix) / uLenWithMargin)
        };

        // Adjust calculate margin, to ensure each symbol is displayed
        // entirely in the given layout area.
        let mDiff = absBoundingLength - repeatTimes * unitLength;
        symbolMarginNumeric = mDiff / 2.0 / (if hasEndGap { repeatTimes } else { mathMax(repeatTimes - 1.0, 1.0) });
        uLenWithMargin = unitLength + symbolMarginNumeric * 2.0;
        endFix = if hasEndGap { 0.0 } else { symbolMarginNumeric * 2.0 };

        // Update repeatTimes when not all symbol will be shown.
        if !repeatSpecified && !symbolRepeat.is("fixed") {
            let repeatCutLength = layout.wh[valueDim];
            repeatTimes = if repeatCutLength != 0.0 && !repeatCutLength.is_nan() {
                toIntTimes((repeatCutLength.abs() + endFix) / uLenWithMargin)
            } else {
                0.0
            };
        }

        pathLen = repeatTimes * uLenWithMargin - endFix;
        outputSymbolMeta.repeatTimes = repeatTimes;
        outputSymbolMeta.symbolMargin = symbolMarginNumeric;
    }

    let sizeFix = pxSign * (pathLen / 2.0);
    let mut pathPosition = [f64::NAN; 2];
    pathPosition[categoryDim] = layout.wh[categoryDim] / 2.0;
    pathPosition[valueDim] = match symbolPosition.as_str() {
        Some("start") => sizeFix,
        Some("end") => boundingLength - sizeFix,
        _ => boundingLength / 2.0, // 'center'
    };
    if let Some(symbolOffset) = symbolOffset {
        pathPosition[0] += symbolOffset[0];
        pathPosition[1] += symbolOffset[1];
    }
    outputSymbolMeta.pathPosition = pathPosition;

    outputSymbolMeta.bundlePosition = layout.xy;

    let barRectShape = &mut outputSymbolMeta.barRectShape;
    *barRectShape = *layout;
    barRectShape.wh[valueDim] =
        pxSign * mathMax(layout.wh[valueDim].abs(), (pathPosition[valueDim] + sizeFix).abs());

    let clipShape = &mut outputSymbolMeta.clipShape;
    // Consider that symbol may be overflow layout rect.
    clipShape.xy[categoryDim] = -layout.xy[categoryDim];
    clipShape.wh[categoryDim] = opt.ecSize[categoryDim];
    clipShape.xy[valueDim] = 0.0;
    clipShape.wh[valueDim] = layout.wh[valueDim];
}

fn createPath(symbolMeta: &SymbolMeta) -> El {
    let symbolPatternSize = symbolMeta.symbolPatternSize;
    let path = createSymbol(
        // Consider texture img, make a big size.
        &symbolMeta.symbolType,
        -symbolPatternSize / 2.0,
        -symbolPatternSize / 2.0,
        symbolPatternSize,
        symbolPatternSize,
        &Value::Undefined,
        false,
    );
    path.culling.set(true);
    if path.type_ != "image" {
        path.setStyle(&obj! { strokeNoScale: true });
    }

    path
}

fn createOrUpdateRepeatSymbols(bar: &El, opt: &CreateOpts, symbolMeta: &SymbolMeta, isUpdate: bool) {
    let bundle = bar.inner::<PictorialBarElement>().bundle();
    let &SymbolMeta { symbolSize, valueLineWidth, pathPosition, repeatTimes, .. } = symbolMeta;
    let valueDim = opt.valueDim;
    // (Not limited upstream, which never returns if there are infinitely many. More than this cannot be told apart in a bar.)
    let repeatTimes = if repeatTimes.is_finite() { repeatTimes.min(1e4) } else { 0.0 };

    let mut index = 0.0;
    let unit = symbolSize[valueDim] + valueLineWidth + symbolMeta.symbolMargin * 2.0;

    let makeTarget = |index: f64| {
        let mut position = pathPosition;
        // (start && pxSign > 0) || (end && pxSign < 0): i = repeatTimes - index
        // Otherwise: i = index;
        let pxSign = symbolMeta.pxSign;
        let mut i = index;
        if if symbolMeta.symbolRepeatDirection.is("start") { pxSign > 0.0 } else { pxSign < 0.0 } {
            i = repeatTimes - 1.0 - index;
        }
        position[valueDim] = unit * (i - repeatTimes / 2.0 + 0.5) + pathPosition[valueDim];

        obj! {
            x: position[0],
            y: position[1],
            scaleX: symbolMeta.symbolScale[0],
            scaleY: symbolMeta.symbolScale[1],
            rotation: symbolMeta.rotation
        }
    };
    let setParams = |path: &El, index: f64| {
        let symbol = path.inner::<PictorialSymbol>();
        symbol.__pictorialAnimationIndex.set(Some(index));
        symbol.__pictorialRepeatTimes.set(Some(repeatTimes));
    };

    eachPath(bar, |path| {
        setParams(path, index);
        if index < repeatTimes {
            updateAttr(path, None, &makeTarget(index), symbolMeta, isUpdate, None);
        } else {
            let removed = (Rc::downgrade(&bundle), Rc::downgrade(path));
            let remove = move || {
                if let (Some(bundle), Some(path)) = (removed.0.upgrade(), removed.1.upgrade()) {
                    bundle.remove(&path);
                }
            };
            updateAttr(path, None, &obj! { scaleX: 0, scaleY: 0 }, symbolMeta, isUpdate, Some(Rc::new(remove)));
        }

        // updateHoverAnimation(path, symbolMeta);

        index += 1.0;
    });

    while index < repeatTimes {
        let path = createPath(symbolMeta);
        setParams(&path, index);
        bundle.add(&path);

        let target = makeTarget(index);

        updateAttr(
            &path,
            Some(&obj! { x: target.at("x").clone(), y: target.at("y").clone(), scaleX: 0, scaleY: 0 }),
            &obj! {
                scaleX: target.at("scaleX").clone(),
                scaleY: target.at("scaleY").clone(),
                rotation: target.at("rotation").clone()
            },
            symbolMeta,
            isUpdate,
            None,
        );
        index += 1.0;
    }
}

fn createOrUpdateSingleSymbol(bar: &El, symbolMeta: &SymbolMeta, isUpdate: bool) {
    let members = bar.inner::<PictorialBarElement>();
    let bundle = members.bundle();
    let mainPath = members.__pictorialMainPath.borrow().clone();
    let &SymbolMeta { pathPosition, symbolScale, rotation, .. } = symbolMeta;

    if let Some(mainPath) = mainPath {
        updateAttr(
            &mainPath,
            None,
            &obj! {
                x: pathPosition[0],
                y: pathPosition[1],
                scaleX: symbolScale[0],
                scaleY: symbolScale[1],
                rotation: rotation
            },
            symbolMeta,
            isUpdate,
            None,
        );
    } else {
        let mainPath = createPath(symbolMeta);
        members.__pictorialMainPath.replace(Some(mainPath.clone()));
        bundle.add(&mainPath);

        updateAttr(
            &mainPath,
            Some(&obj! { x: pathPosition[0], y: pathPosition[1], scaleX: 0, scaleY: 0, rotation: rotation }),
            &obj! { scaleX: symbolScale[0], scaleY: symbolScale[1] },
            symbolMeta,
            isUpdate,
            None,
        );
    }
}

// bar rect is used for label.
fn createOrUpdateBarRect(bar: &El, symbolMeta: &SymbolMeta, isUpdate: bool) {
    let members = bar.inner::<PictorialBarElement>();
    let barRect = members.__pictorialBarRect.borrow().clone();
    if let Some(barRect) = barRect {
        let rectShape = obj! { shape: symbolMeta.barRectShape.toShape() };
        updateAttr(&barRect, None, &rectShape, symbolMeta, isUpdate, None);
    } else {
        let RectLayout { xy: [x, y], wh: [width, height] } = symbolMeta.barRectShape;
        let barRect = Path::new(RectShape { x, y, width, height, ..RectShape::default() });
        barRect.z2.set(2.0);
        barRect.silent.set(true);
        barRect.useStyle(obj! { stroke: "transparent", fill: "transparent", lineWidth: 0 });
        getECElement(&barRect).disableMorphing.set(true);

        bar.add(&barRect);
        members.__pictorialBarRect.replace(Some(barRect));
    }
}

fn createOrUpdateClip(bar: &El, opt: &CreateOpts, symbolMeta: &SymbolMeta, isUpdate: bool) {
    // If not clip, symbol will be remove and rebuilt.
    if symbolMeta.symbolClip {
        let members = bar.inner::<PictorialBarElement>();
        let clipPath = members.__pictorialClipPath.borrow().clone();
        let valueDim = opt.valueDim;
        let animationModel = &*symbolMeta.animationModel();
        let dataIndex = symbolMeta.dataIndex;

        if let Some(clipPath) = clipPath {
            updateProps(&clipPath, &obj! { shape: symbolMeta.clipShape.toShape() }, animationModel, dataIndex);
        } else {
            let mut clipShape = symbolMeta.clipShape;
            clipShape.wh[valueDim] = 0.0;
            let RectLayout { xy: [x, y], wh: [width, height] } = clipShape;
            let clipPath = Path::new(RectShape { x, y, width, height, ..RectShape::default() });
            members.bundle().setClipPath(&clipPath);
            members.__pictorialClipPath.replace(Some(clipPath.clone()));

            let mut target = Object::new();
            target.set(WH[valueDim], symbolMeta.clipShape.wh[valueDim]);

            (if isUpdate { updateProps } else { initProps })(
                &clipPath,
                &obj! { shape: target },
                animationModel,
                dataIndex,
            );
        }
    }
}

fn createBar(data: &SeriesData, opt: &CreateOpts, symbolMeta: &Rc<SymbolMeta>, isUpdate: bool) -> El {
    // bar is the main element for each data.
    let bar = Group::new();
    let members = bar.inner::<PictorialBarElement>();
    // bundle is used for location and clip.
    let bundle = Group::new();
    bar.add(&bundle);
    members.__pictorialBundle.replace(Some(bundle.clone()));

    bundle.attr(&obj! { x: symbolMeta.bundlePosition[0], y: symbolMeta.bundlePosition[1] });

    if symbolMeta.symbolRepeat {
        createOrUpdateRepeatSymbols(&bar, opt, symbolMeta, false);
    } else {
        createOrUpdateSingleSymbol(&bar, symbolMeta, false);
    }

    createOrUpdateBarRect(&bar, symbolMeta, isUpdate);

    createOrUpdateClip(&bar, opt, symbolMeta, isUpdate);

    members.__pictorialShapeStr.replace(getShapeStr(data, symbolMeta));
    members.__pictorialSymbolMeta.replace(Some(symbolMeta.clone()));
    bar
}

fn updateBar(bar: &El, opt: &CreateOpts, symbolMeta: &SymbolMeta) {
    let animationModel = &*symbolMeta.animationModel();
    let dataIndex = symbolMeta.dataIndex;
    let bundle = bar.inner::<PictorialBarElement>().bundle();

    updateProps(
        &bundle,
        &obj! { x: symbolMeta.bundlePosition[0], y: symbolMeta.bundlePosition[1] },
        animationModel,
        dataIndex,
    );

    if symbolMeta.symbolRepeat {
        createOrUpdateRepeatSymbols(bar, opt, symbolMeta, true);
    } else {
        createOrUpdateSingleSymbol(bar, symbolMeta, true);
    }

    createOrUpdateBarRect(bar, symbolMeta, true);

    createOrUpdateClip(bar, opt, symbolMeta, true);
}

fn removeBar(data: &SeriesData, dataIndex: Option<usize>, animationModel: &dyn AnimatableModel, bar: &El) {
    let members = bar.inner::<PictorialBarElement>();
    // Not show text when animating
    if let Some(labelRect) = &*members.__pictorialBarRect.borrow() {
        labelRect.removeTextContent();
    }

    let mut paths = Vec::new();
    eachPath(bar, |path| paths.push(path.clone()));
    paths.extend(members.__pictorialMainPath.borrow().clone());

    // I do not find proper remove animation for clip yet.
    let noAnimation = NoAnimation(animationModel.model());
    let hasClipPath = members.__pictorialClipPath.borrow().is_some();
    let animationModel = if hasClipPath { &noAnimation } else { animationModel };

    if paths.is_empty() {
        // Upstream only removes the bar when its last symbol has gone. Without any symbol nobody would see it, but it and
        // its data would stay forever.
        if let Some(parent) = bar.parent() {
            parent.remove(bar);
        }
    }

    for path in paths {
        let removed = Rc::downgrade(bar);
        let remove = move || {
            if let Some(bar) = removed.upgrade() {
                if let Some(parent) = bar.parent() {
                    parent.remove(&bar);
                }
            }
        };
        let opt = AnimateOrSetPropsOption { dataIndex, cb: Some(Rc::new(remove)), ..Default::default() };
        removeElement(&path, &obj! { scaleX: 0, scaleY: 0 }, animationModel, opt);
    }

    if let Some(dataIndex) = dataIndex {
        data.setItemGraphicEl(dataIndex, None);
    }
}

fn getShapeStr(data: &SeriesData, symbolMeta: &SymbolMeta) -> String {
    [
        data.getItemVisual(symbolMeta.dataIndex, "symbol").or_falsy("none").to_js_string(),
        symbolMeta.symbolRepeat.to_string(),
        symbolMeta.symbolClip.to_string(),
    ]
    .join(":")
}

fn eachPath(bar: &El, cb: impl FnMut(&El)) {
    // Do not use Group#eachChild, because it do not support remove.
    // `__pictorialBarRect` is not in the bundle.
    bar.inner::<PictorialBarElement>().bundle().children().iter().for_each(cb);
}

fn updateAttr(
    el: &El, immediateAttrs: Option<&Object>, animationAttrs: &Object, symbolMeta: &SymbolMeta, isUpdate: bool,
    cb: Option<Rc<dyn Fn()>>,
) {
    if let Some(immediateAttrs) = immediateAttrs {
        el.attr(immediateAttrs);
    }
    // when symbolCip used, only clip path has init animation, otherwise it would be weird effect.
    if symbolMeta.symbolClip && !isUpdate {
        el.attr(animationAttrs);
    } else {
        (if isUpdate { updateProps } else { initProps })(
            el,
            animationAttrs,
            &*symbolMeta.animationModel(),
            AnimateOrSetPropsOption { dataIndex: Some(symbolMeta.dataIndex), cb, ..Default::default() },
        );
    }
}

fn updateCommon(bar: &El, opt: &CreateOpts, symbolMeta: &SymbolMeta) {
    let dataIndex = symbolMeta.dataIndex;
    let itemModel = &symbolMeta.itemModel.model;
    // Color must be excluded.
    // Because symbol provide setColor individually to set fill and stroke
    let emphasisModel = itemModel.getModel("emphasis");
    let emphasisStyle = emphasisModel.getModel("itemStyle").getItemStyle(&[], None);
    let blurStyle = itemModel.getModel(["blur", "itemStyle"]).getItemStyle(&[], None);
    let selectStyle = itemModel.getModel(["select", "itemStyle"]).getItemStyle(&[], None);
    let cursorStyle = itemModel.getShallow("cursor");

    let focus = emphasisModel.get("focus");
    let blurScope = emphasisModel.get("blurScope");
    let hoverScale = emphasisModel.get("scale").truthy();

    eachPath(bar, |path: &El| {
        if path.type_ == "image" {
            let mut style = Object::new();
            // TODO other properties like dx, dy ?
            for key in ["image", "x", "y", "width", "height"] {
                style.set(key, path.styleValue(key));
            }
            style.extend(&symbolMeta.style);
            path.useStyle(style);
        } else {
            path.useStyle(symbolMeta.style.clone());
        }

        path.ensureState("emphasis", |emphasisState| {
            emphasisState.set("style", emphasisStyle.clone());

            if hoverScale {
                // NOTE: Must after scale is set after updateAttr
                let (scaleX, scaleY) = scaleOf(path);
                emphasisState.set("scaleX", scaleX * 1.1);
                emphasisState.set("scaleY", scaleY * 1.1);
            }
        });

        path.ensureState("blur", |state| state.set("style", blurStyle.clone()));
        path.ensureState("select", |state| state.set("style", selectStyle.clone()));

        if cursorStyle.truthy() {
            path.cursor.replace(cursorStyle.to_js_string().into());
        }
        path.z2.set(symbolMeta.z2);
    });

    let barPositionOutside = POS_DESC[opt.valueDim][(symbolMeta.boundingLength > 0.0) as usize];
    let barRect = bar.inner::<PictorialBarElement>().__pictorialBarRect.borrow().clone();
    if let Some(barRect) = barRect {
        barRect.ignoreClip.set(true);

        setLabelStyle(
            &barRect,
            &getLabelStatesModels(itemModel, "label"),
            &SetLabelStyleOpt {
                labelFetcher: Some(seriesLabelFetcher(opt.seriesModel)),
                labelDataIndex: dataIndex,
                defaultText: DefaultText::Text(getDefaultLabel(&opt.seriesModel.getData(), dataIndex)),
                common: TextCommonParams {
                    inheritColor: symbolMeta.style.at("fill").clone(),
                    defaultOpacity: symbolMeta.style.at("opacity").as_f64(),
                    defaultOutsidePosition: barPositionOutside.into(),
                    ..TextCommonParams::default()
                },
                ..SetLabelStyleOpt::default()
            },
            None,
        );
    }

    toggleHoverEmphasis(bar, &focus, &blurScope, emphasisModel.get("disabled").truthy());
}

fn scaleOf(el: &Element) -> (f64, f64) {
    let transformable = el.tf();
    (transformable.scaleX, transformable.scaleY)
}

fn toIntTimes(times: f64) -> f64 {
    let roundedTimes = mathRound(times);
    // Escapse accurate error
    if (times - roundedTimes).abs() < 1e-4 { roundedTimes } else { times.ceil() }
}

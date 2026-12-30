// Ported from echarts/src/coord/matrix/Matrix.ts — keep in sync with upstream

use std::rc::{Rc, Weak};

use jsvalue::{Str, Value};
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::core::{platform, BoundingRect};

use super::matrixCoordHelper::{
    createNaNRectLike, getWH, getXY, parseCoordRangeOption, setXYWH, xyLocatorRangeToRectOneDim, MatrixCellLayoutInfo,
    MatrixCellLayoutInfoType, MatrixClampOption, NAN_XY_LOCATOR_RANGE,
};
use super::{getBody, getCorner, getDimensionModel, getDims, MatrixBodyCorner, MatrixDimPair};
use crate::coord::{downcast, CoordinateSystem, CoordinateSystemDataLayout, CoordinateSystemMaster};
use crate::core::coordinateSystem::{injectCoordSysByOption, simpleCoordSysInjectionProvider, InjectCoordSysOpt};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::layout::getLayoutRect;
use crate::util::model::ParsedModelFinder;
use crate::util::number::parsePositionSizeOption;
use crate::util::types::DimensionType;

/// @see fetchers in `model/referHelper.ts`,
/// which is used to parse data in ordinal way.
/// In most series only 'x' and 'y' is required,
/// but some series, such as heatmap, can specify value.
pub const MATRIX_DIMENSIONS: [&str; 3] = ["x", "y", "value"];
pub const MATRIX_DIMENSION_TYPES: [(&str, DimensionType); 2] =
    [("x", DimensionType::Ordinal), ("y", DimensionType::Ordinal)];

pub struct Matrix {
    _model: Weak<ComponentModel>,
    _dimModels: [Rc<ComponentModel>; 2],
    _dims: Rc<MatrixDimPair>,

    _rect: BoundingRect,
}

/// The matrix of a matrix component or of a series on it
pub fn matrixOf(model: &ComponentModel) -> Option<Rc<Matrix>> {
    downcast(model.coordinateSystem()?)
}

impl Matrix {
    pub fn create(ecModel: &Rc<GlobalModel>, api: &Api) -> Vec<Rc<dyn CoordinateSystemMaster>> {
        let mut matrixList: Vec<Rc<dyn CoordinateSystemMaster>> = Vec::new();

        ecModel.eachComponent("matrix", |matrixModel, _| {
            let matrix = Rc::new(Matrix::new(matrixModel, api));
            matrixList.push(matrix.clone());
            matrixModel.series.coordinateSystem.replace(Some(matrix));
        });

        // Inject coordinate system
        // PENDING: optimize to not to travel all components?
        //  (collect relevant components in ecModel only when model update?)
        ecModel.eachComponentOfAll(|_, componentModel, _| {
            injectCoordSysByOption(InjectCoordSysOpt {
                targetModel: componentModel,
                coordSysType: "matrix",
                coordSysProvider: &simpleCoordSysInjectionProvider,
                isDefaultDataCoordSys: false,
                allowNotFound: false,
            });
        });

        matrixList
    }

    fn new(matrixModel: &Rc<ComponentModel>, api: &Api) -> Matrix {
        let mut matrix = Matrix {
            _model: Rc::downgrade(matrixModel),
            _dimModels: [0, 1].map(|dimIdx| getDimensionModel(matrixModel, dimIdx)),
            _dims: getDims(matrixModel),
            _rect: createNaNRectLike(),
        };

        matrix._resize(matrixModel, api);
        matrix
    }

    pub fn getRect(&self) -> BoundingRect {
        self._rect
    }

    fn _resize(&mut self, matrixModel: &ComponentModel, api: &Api) {
        let whGlobal = BoundingRect::new(0.0, 0.0, api.getWidth(), api.getHeight());
        self._rect = getLayoutRect(&matrixModel.getBoxLayoutParams(), &whGlobal, &Value::Undefined).rect;

        let dims = &self._dims;
        let dimModels = &self._dimModels;

        layOutUnitsOnDimension(dimModels, dims, &self._rect, 0);
        layOutUnitsOnDimension(dimModels, dims, &self._rect, 1);

        layOutDimCellsRestInfoByUnit(0, dims);
        layOutDimCellsRestInfoByUnit(1, dims);

        layOutBodyCornerCellMerge(&getBody(matrixModel), dims);
        layOutBodyCornerCellMerge(&getCorner(matrixModel), dims);
    }

    /// `dataToPoint`
    ///
    /// - The input is allowed to be `[NaN/null/undefined, xxx]`/`[xxx, NaN/null/undefined]`;
    ///   the return is `[NaN, xxxresult]`/`[xxxresult, NaN]` or clamped boundary value if
    ///   `clamp` passed. This is for the usage that only get coord on single x or y.
    /// - Alwasy return an numeric array, but never be null/undefined.
    ///   If it can not be located or invalid, return `[NaN, NaN]`.
    pub fn valueToPoint(&self, data: &Value, opt: &Value) -> [f64; 2] {
        let rect = self.valueToLayout(data, opt).rect;

        [rect.x + rect.width / 2.0, rect.y + rect.height / 2.0]
    }

    /// `dataToLayout`
    ///
    /// - The input is allowed to be `[NaN/null/undefined, xxx]`/`[xxx, NaN/null/undefined]`;
    ///   the return is `{x: NaN, width: NaN, y: xxxresulty, height: xxxresulth}`/
    ///   `{y: NaN, height: NaN, x: xxxresultx, width: xxxresultw}` or clamped boundary value
    ///   if `clamp` passed. This is for the usage that only get coord on single x or y.
    /// - The returned `out.rect` and `out.matrixXYLocatorRange` is always an object or an 2d-array,
    ///   but never be null/undefined. If it cannot be located or invalid, `NaN` is in their
    ///   corresponding number props.
    /// - Do not provide `out.contentRect`, because it's allowed to input non-leaf dimension x/y or
    ///   a range of x/y, which determines a rect covering multiple cells (even not merged), in which
    ///   case the padding and borderWidth can not be determined to make a contentRect. Therefore only
    ///   return `out.rect` in any case for consistency. The caller is responsible for adding space to
    ///   avoid covering cell borders, if necessary.
    ///
    /// @param opt.clamp
    ///  No clamp by default, considering the possibility of supporting dataZoom (overflow/scroll).
    /// @param opt.ignoreMergeCells
    ///  Expand if cell merging is encountered.
    ///  - `false`: If intersecting with a rect of merged cells, expand the result to cover it.
    ///    This is the default option, becuase `series.data` do not support the format
    ///    `MatrixCoordRangeOption` (e.g., `[[3,5], [5,8]]`), thus merged cells can only
    ///    be located by single cell locators (e.g., `[3, 5]`).
    ///  - `true`: regardless of cell merging, even if the resulting rect spans accorss the merged cells.
    pub fn valueToLayout(&self, data: &Value, opt: &Value) -> CoordinateSystemDataLayout {
        let dims = &self._dims;

        let mut outRect = createNaNRectLike();

        if !data.is_array() {
            platform::log("Input data must be an array in `convertToLayout`, `convertToPixel`");
            let matrixXYLocatorRange = Some(NAN_XY_LOCATOR_RANGE);
            return CoordinateSystemDataLayout { rect: outRect, contentRect: None, matrixXYLocatorRange };
        }

        let clamp = MatrixClampOption::parse(opt);
        let mut outLocRange = parseCoordRangeOption(None, data, dims, clamp);

        if let Some(model) = self._model.upgrade().filter(|_| !opt.get("ignoreMergeCells").truthy()) {
            if clamp != MatrixClampOption::Corner {
                getBody(&model).expandRangeByCellMerge(&mut outLocRange);
            }
            if clamp != MatrixClampOption::Body {
                getCorner(&model).expandRangeByCellMerge(&mut outLocRange);
            }
        }

        xyLocatorRangeToRectOneDim(&mut outRect, &outLocRange, dims, 0);
        xyLocatorRangeToRectOneDim(&mut outRect, &outLocRange, dims, 1);

        CoordinateSystemDataLayout { rect: outRect, contentRect: None, matrixXYLocatorRange: Some(outLocRange) }
    }

    /// `pointToData`
    ///
    /// The returned locator pair can be the input of `dataToPoint` or `dataToLayout`.
    ///
    /// If point\[0] is out of the matrix rect,
    ///  the out\[0] is NaN;
    /// else if it is on the right of top-left corner of body,
    ///  the out\[0] is the oridinal number (>= 0).
    /// else
    ///  out\[0] is the locator for corner or header (<= 0).
    ///
    /// The same rule goes for point\[1] and out\[1].
    ///
    /// But point\[0] and point\[1] are calculated separately, i.e.,
    /// the reuslt can be `[1, NaN]` or `[NaN, 1]` if only one dimension is out of boundary.
    pub fn pointToLocator(&self, point: [f64; 2], opt: &Value) -> [f64; 2] {
        let dims = &*self._dims;
        let clamp = MatrixClampOption::parse(opt);
        let (areaX, pointX) = pointToDataOneDimPrepareCtx(0, dims, point[0], clamp);
        let (areaY, pointY) = pointToDataOneDimPrepareCtx(1, dims, point[1], clamp);
        // If clamp required, this point is clamped after prepared.
        let ctx = CtxPointToData { area: [areaX, areaY], point: [pointX, pointY] };

        let mut out = [f64::NAN; 2];

        if areaY == CtxPointToDataAreaType::InCorner && areaX == CtxPointToDataAreaType::InBody {
            pointToDataOnlyHeaderFillOut(&ctx, &mut out, 0, dims);
        } else if areaX == CtxPointToDataAreaType::InCorner && areaY == CtxPointToDataAreaType::InBody {
            pointToDataOnlyHeaderFillOut(&ctx, &mut out, 1, dims);
        } else {
            pointToDataBodyCornerFillOut(&ctx, &mut out, 0, dims);
            pointToDataBodyCornerFillOut(&ctx, &mut out, 1, dims);
        }

        out
    }

    fn isTarget(&self, finder: &ParsedModelFinder) -> bool {
        getCoordSys(finder).is_some_and(|coordSys| std::ptr::eq(Rc::as_ptr(&coordSys).cast::<()>(), <*const _>::cast(self)))
    }
}

impl CoordinateSystemMaster for Matrix {
    fn dimensions(&self) -> Vec<Str> {
        MATRIX_DIMENSIONS.map(Str::from).to_vec()
    }

    fn model(&self) -> Option<Rc<ComponentModel>> {
        self._model.upgrade()
    }

    fn convertToPixel(&self, _: &GlobalModel, finder: &ParsedModelFinder, value: &Value, opt: &Value) -> Option<Value> {
        self.isTarget(finder).then(|| self.valueToPoint(value, opt).to_vec().into())
    }

    fn convertToLayout(&self, _: &GlobalModel, finder: &ParsedModelFinder, value: &Value, opt: &Value) -> Option<Value> {
        self.isTarget(finder).then(|| self.valueToLayout(value, opt).to_value())
    }

    fn convertFromPixel(&self, _: &GlobalModel, finder: &ParsedModelFinder, pixel: &Value, opt: &Value) -> Option<Value> {
        let point = [pixel.at(0).to_number(), pixel.at(1).to_number()];
        self.isTarget(finder).then(|| self.pointToLocator(point, opt).to_vec().into())
    }

    fn containPoint(&self, point: [f64; 2]) -> bool {
        self._rect.contain(point[0], point[1])
    }

    fn getRect(&self) -> Option<BoundingRect> {
        Some(self._rect)
    }
}

impl CoordinateSystem for Matrix {
    fn type_(&self) -> &'static str {
        "matrix"
    }

    fn dimensions(&self) -> Vec<Str> {
        MATRIX_DIMENSIONS.map(Str::from).to_vec()
    }

    fn model(&self) -> Option<Rc<ComponentModel>> {
        self._model.upgrade()
    }

    fn dataToPoint(&self, data: &[Value], _clamp: bool) -> [f64; 2] {
        self.valueToPoint(&data.to_vec().into(), &Value::Undefined)
    }

    fn dataToLayout(&self, data: &Value) -> Option<CoordinateSystemDataLayout> {
        Some(self.valueToLayout(data, &Value::Undefined))
    }

    fn pointToData(&self, point: [f64; 2], _clamp: bool) -> Vec<f64> {
        self.pointToLocator(point, &Value::Undefined).to_vec()
    }

    fn containPoint(&self, point: [f64; 2]) -> bool {
        self._rect.contain(point[0], point[1])
    }
}

fn layOutUnitsOnDimension(
    dimModels: &[Rc<ComponentModel>; 2], dims: &MatrixDimPair, matrixRect: &BoundingRect, dimIdx: usize,
) {
    let otherDimIdx = 1 - dimIdx;
    let thisDim = &dims[dimIdx];
    let otherDim = &dims[otherDimIdx];
    // Notice: If matrix.x/y.show is false, still lay out, to ensure the
    // consistent return of `dataToLayout`.
    let otherDimShow = otherDim.shouldShow();

    // Reset
    let reset = |info: &mut MatrixCellLayoutInfo| {
        info.wh = f64::NAN;
        info.xy = f64::NAN;
    };
    thisDim.eachCellMut(|cell| reset(&mut cell.info));
    otherDim.eachLayoutInfoMut(dimIdx, reset);

    // Set specified size from option.
    let mut restSize = getWH(matrixRect, dimIdx);
    let mut restCellsCount = thisDim.getLocatorCount(dimIdx) as f64 + otherDim.getLocatorCount(dimIdx) as f64;
    let mut layOutSpecified = |item: &mut MatrixCellLayoutInfo, sizeOption: &Value| {
        let size = parseSizeOption(sizeOption, dimIdx, matrixRect);
        if !size.is_nan() {
            item.wh = confineSize(size, restSize);
            restSize = confineSize(restSize - item.wh, f64::INFINITY);
            restCellsCount -= 1.0;
        }
    };
    let levelSize = dimModels[otherDimIdx].get("levelSize");
    otherDim.eachLevelMut(|level| {
        // Consider `matrix.x.levelSize` and `matrix.x.levels[i].levelSize`.
        let size = if otherDimShow { level.option.get("levelSize").clone().or(levelSize.clone()) } else { 0.0.into() };
        layOutSpecified(&mut level.info, &size);
    });
    thisDim.eachCellMut(|cell| {
        // Only leaf support size specification, to avoid unnecessary complexity.
        if cell.info.type_ == MatrixCellLayoutInfoType::Leaf {
            layOutSpecified(&mut cell.info, cell.option.get("size"));
        }
    });

    // Set all sizes and positions to levels and leaf cells of which size is unspecified.
    // Contents lay out based on matrix, rather than inverse; therefore do not support
    // calculating size based on content, but allocate equally.
    let computedCellWH = if restCellsCount != 0.0 { restSize / restCellsCount } else { 0.0 };
    // If all size specified, but some space remain (may also caused by matrix.x/y.show: false)
    // do not align to the big most edge.
    let notAlignToBigmost = restCellsCount == 0.0 && restSize >= 1.0; // `1` for cumulative precision error.
    let mut currXY = getXY(matrixRect, dimIdx);
    let maxLocator = thisDim.getLocatorCount(dimIdx) as f64 - 1.0;

    let mut layOutUnspecified = |item: &mut MatrixCellLayoutInfo| {
        if item.wh.is_nan() {
            item.wh = computedCellWH;
        }
        item.xy = currXY;
        if item.id[dimIdx] == maxLocator && !notAlignToBigmost {
            // Align to the rightmost border, consider cumulative precision error.
            item.wh = getXY(matrixRect, dimIdx) + getWH(matrixRect, dimIdx) - item.xy;
        }
        currXY += item.wh;
    };
    // Lay out levels of the perpendicular dim.
    otherDim.eachLayoutInfoMut(dimIdx, &mut layOutUnspecified);
    thisDim.eachLayoutInfoMut(dimIdx, &mut layOutUnspecified);
}

fn layOutDimCellsRestInfoByUnit(dimIdx: usize, dims: &MatrixDimPair) {
    // Finally save layout info based on the unit leaves and levels.
    let rects: Vec<BoundingRect> = {
        let layOut = |dimCell: &super::MatrixDimensionCell| {
            let mut rect = dimCell.rect;
            layOutRectOneDimBasedOnUnit(&mut rect, dimIdx, dimCell.info.id, dimCell.span, dims);
            // Consider level varitation on tree leaves, should extend the size to touch matrix body
            // to avoid weird appearance.
            layOutRectOneDimBasedOnUnit(&mut rect, 1 - dimIdx, dimCell.info.id, dimCell.span, dims);
            rect
        };
        dims[dimIdx].getCells().iter().map(layOut).collect()
    };
    let mut rects = rects.into_iter();
    dims[dimIdx].eachCellMut(|dimCell| {
        dimCell.rect = rects.next().unwrap_or(dimCell.rect);

        if dimCell.info.type_ == MatrixCellLayoutInfoType::NonLeaf {
            // `xy` and `wh` need to be saved in non-leaf since it supports locating by non-leaf
            // in `dataToPoint` or `dataToLayout`.
            dimCell.info.xy = getXY(&dimCell.rect, dimIdx);
            dimCell.info.wh = getWH(&dimCell.rect, dimIdx);
        }
    });
}

fn layOutBodyCornerCellMerge(bodyOrCorner: &MatrixBodyCorner, dims: &MatrixDimPair) {
    bodyOrCorner.travelExistingCells(|cell| {
        if let Some(merging) = &mut cell.merging {
            let layoutRect = &mut merging.spanRect;
            layOutRectOneDimBasedOnUnit(layoutRect, 0, cell.id, merging.span, dims);
            layOutRectOneDimBasedOnUnit(layoutRect, 1, cell.id, merging.span, dims);
        }
    });
}

// Save to rect for rendering.
fn layOutRectOneDimBasedOnUnit(
    outRect: &mut BoundingRect, dimIdx: usize, id: [f64; 2], span: [f64; 2], dims: &MatrixDimPair,
) {
    let locator = id[dimIdx];
    let dim = if locator < 0.0 { &dims[1 - dimIdx] } else { &dims[dimIdx] };
    // (It always exists.)
    let Some(layoutUnit) = dim.getUnitLayoutInfo(dimIdx, locator) else { return };
    let mut wh = layoutUnit.wh;

    if span[dimIdx] > 1.0 {
        if let Some(layoutUnit2) = dim.getUnitLayoutInfo(dimIdx, locator + span[dimIdx] - 1.0) {
            // Be careful the cumulative error - cell must be aligned.
            wh = layoutUnit2.xy + layoutUnit2.wh - layoutUnit.xy;
        }
    }
    setXYWH(outRect, dimIdx, layoutUnit.xy, wh);
}

/// Return NaN if not defined or invalid.
fn parseSizeOption(sizeOption: &Value, dimIdx: usize, matrixRect: &BoundingRect) -> f64 {
    let size = getWH(matrixRect, dimIdx);
    let sizeNum = parsePositionSizeOption(sizeOption, size, 0.0);
    confineSize(sizeNum, size)
}

/// @param sizeLimit By default Infinity
fn confineSize(sizeNum: f64, sizeLimit: f64) -> f64 {
    mathMax(mathMin(sizeNum, sizeLimit), 0.0)
}

fn getCoordSys(finder: &ParsedModelFinder) -> Option<Rc<Matrix>> {
    let model = finder.model("matrix").or_else(|| finder.model("series"))?;
    matrixOf(model)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CtxPointToDataAreaType {
    InBody,
    InCorner,
    Outside,
}

struct CtxPointToData {
    area: [CtxPointToDataAreaType; 2],
    point: [f64; 2],
}

/// @return The area and the coord, which is clamped if required
fn pointToDataOneDimPrepareCtx(
    dimIdx: usize, dims: &MatrixDimPair, mut coord: f64, clamp: MatrixClampOption,
) -> (CtxPointToDataAreaType, f64) {
    let thisDim = &dims[dimIdx];
    let otherDim = &dims[1 - dimIdx];

    // Notice: considered cases: `matrix.x/y.show: false`, `matrix.x/y.data` is empty.
    // In this cases the `layout.xy` is on the edge and `layout.wh` is `0`; they still can be
    // use to calculate clampping.

    let bodyMaxUnit = thisDim.getUnitLayoutInfo(dimIdx, thisDim.getLocatorCount(dimIdx) as f64 - 1.0);
    let body0Unit = thisDim.getUnitLayoutInfo(dimIdx, 0.0);
    let cornerMinUnit = otherDim.getUnitLayoutInfo(dimIdx, -(otherDim.getLocatorCount(dimIdx) as f64));
    let cornerMinus1Unit =
        if otherDim.shouldShow() { otherDim.getUnitLayoutInfo(dimIdx, -1.0) } else { None };

    if body0Unit.is_none() && cornerMinus1Unit.is_none() {
        return (CtxPointToDataAreaType::Outside, coord);
    }

    if clamp == MatrixClampOption::Body {
        return match (body0Unit, bodyMaxUnit) {
            (Some(body0Unit), Some(bodyMaxUnit)) => {
                coord = mathMin(bodyMaxUnit.xy + bodyMaxUnit.wh, mathMax(body0Unit.xy, coord));
                (CtxPointToDataAreaType::InBody, coord)
            }
            // If clamp to body, the result must not be in header.
            _ => (CtxPointToDataAreaType::Outside, coord),
        };
    } else if clamp == MatrixClampOption::Corner {
        return match (cornerMinus1Unit, cornerMinUnit) {
            (Some(cornerMinus1Unit), Some(cornerMinUnit)) => {
                coord = mathMin(cornerMinus1Unit.xy + cornerMinus1Unit.wh, mathMax(cornerMinUnit.xy, coord));
                (CtxPointToDataAreaType::InCorner, coord)
            }
            // If clamp to corner, the result must not be in body.
            _ => (CtxPointToDataAreaType::Outside, coord),
        };
    }

    let pxLoc0 = match (body0Unit, cornerMinus1Unit) {
        (Some(body0Unit), _) => body0Unit.xy,
        (_, Some(cornerMinus1Unit)) => cornerMinus1Unit.xy + cornerMinus1Unit.wh,
        _ => f64::NAN,
    };
    let pxMin = cornerMinUnit.map_or(pxLoc0, |cornerMinUnit| cornerMinUnit.xy);
    let pxMax = bodyMaxUnit.map_or(pxLoc0, |bodyMaxUnit| bodyMaxUnit.xy + bodyMaxUnit.wh);

    if coord < pxMin {
        if clamp == MatrixClampOption::None {
            // Quick pass for later calc, since mouse event on any place will enter this method if use `pointToData`.
            return (CtxPointToDataAreaType::Outside, coord);
        }
        coord = pxMin;
    } else if coord > pxMax {
        if clamp == MatrixClampOption::None {
            return (CtxPointToDataAreaType::Outside, coord);
        }
        coord = pxMax;
    }

    let area = if pxLoc0 <= coord && coord <= pxMax {
        CtxPointToDataAreaType::InBody
    } else if pxMin <= coord && coord <= pxLoc0 {
        CtxPointToDataAreaType::InCorner
    } else {
        CtxPointToDataAreaType::Outside
    };
    (area, coord)
}

// Assume partialOut has been set to NaN outside.
// This method may fill out[0] and out[1] in one call.
fn pointToDataOnlyHeaderFillOut(ctx: &CtxPointToData, partialOut: &mut [f64; 2], dimIdx: usize, dims: &MatrixDimPair) {
    let otherDimIdx = 1 - dimIdx;

    if ctx.area[dimIdx] == CtxPointToDataAreaType::Outside {
        return;
    }
    for cell in &*dims[dimIdx].getCells() {
        if isCoordInRect(ctx.point[dimIdx], &cell.rect, dimIdx)
            && isCoordInRect(ctx.point[otherDimIdx], &cell.rect, otherDimIdx)
        {
            // non-leaves are also allowed to be located.
            // If the point is in x or y dimension cell area, should check both x and y coord to
            // determine a cell; in this way a non-leaf cell can be determined.
            partialOut[dimIdx] = cell.ordinal as f64;
            partialOut[otherDimIdx] = cell.info.id[otherDimIdx];
            return;
        }
    }
}

// Assume partialOut has been set to NaN outside.
fn pointToDataBodyCornerFillOut(ctx: &CtxPointToData, partialOut: &mut [f64; 2], dimIdx: usize, dims: &MatrixDimPair) {
    if ctx.area[dimIdx] == CtxPointToDataAreaType::Outside {
        return;
    }
    let dim = if ctx.area[dimIdx] == CtxPointToDataAreaType::InCorner { &dims[1 - dimIdx] } else { &dims[dimIdx] };
    let layoutInfos = dim.getLayoutInfos(dimIdx);
    if let Some(item) = layoutInfos.iter().find(|item| isCoordInLayoutInfo(ctx.point[dimIdx], item)) {
        partialOut[dimIdx] = item.id[dimIdx];
    }
}

fn isCoordInLayoutInfo(coord: f64, cell: &MatrixCellLayoutInfo) -> bool {
    cell.xy <= coord && coord <= cell.xy + cell.wh
}

fn isCoordInRect(coord: f64, rect: &BoundingRect, dimIdx: usize) -> bool {
    getXY(rect, dimIdx) <= coord && coord <= getXY(rect, dimIdx) + getWH(rect, dimIdx)
}

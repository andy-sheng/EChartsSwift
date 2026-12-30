// Ported from echarts/src/coord/matrix/matrixCoordHelper.ts — keep in sync with upstream

use jsvalue::Value;
use zrender::core::jsMath::{max as mathMax, min as mathMin, round as mathRound};
use zrender::core::BoundingRect;

use super::{MatrixDimPair, MatrixXYLocatorRange};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixCellLayoutInfoType {
    Level = 1,
    Leaf = 2,
    NonLeaf = 3,
}

/// @public Public to users in `chart.convertFromPixel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixClampOption {
    // No clamp, be falsy, equals to null/undefined. It means if the input part is
    // null/undefined/NaN/outOfBoundary, the result part is NaN, rather than clamp to
    // the boundary of the matrix.
    None = 0,
    // Clamp, where null/undefined/NaN/outOfBoundary can be used to cover the entire row/column.
    All = 1,
    Body = 2,
    Corner = 3,
}

impl MatrixClampOption {
    /// The member `clamp` of the options of `convertToPixel`, …
    pub fn parse(opt: &Value) -> MatrixClampOption {
        let clamp = opt.get("clamp");
        match clamp.as_f64() {
            _ if !clamp.truthy() => MatrixClampOption::None,
            Some(2.0) => MatrixClampOption::Body,
            Some(3.0) => MatrixClampOption::Corner,
            _ => MatrixClampOption::All,
        }
    }
}

/// `MatrixCellLayoutInfo` of a cell or of a level
#[derive(Debug, Clone, Copy)]
pub struct MatrixCellLayoutInfo {
    pub type_: MatrixCellLayoutInfoType,
    // Represents col/row, serves as both id and locator.
    // For a `MatrixDimensionCell`:
    //  it is `setDimXYValue(new Point(), dimIdx, firstLeafLocator, level - _levels.length)`.
    //  e.g., `id[dimIdx]` is `0` or `1` or `2` or `3` if there are at most `4` leaves in the tree.
    // For a `MatrixDimensionLevelInfo`:
    //  it is `setDimXYValue(new Point(), dimIdx, 0, level - _levels.length)`
    //  e.g., `id[1 - dimIdx]` is `-3` or `-2` or `-1` if the tree has `3` levels.
    // If negative, locate to corner cells; otherwise, locate to body cells.
    pub id: [f64; 2],
    // By pixel. Computed left-top x (for x dimension) or y (for y dimension).
    // Used to locate.
    pub xy: f64,
    // By pixel. Computed height (for x dimension) or width (for y dimension).
    // Used to locate.
    pub wh: f64,
    // Computed col/row span. Only of a dimension cell, where it always exists and >= 1.
    // `span[dimIdx]` is actually the leaves count of this subtree.
    pub span: Option<[f64; 2]>,
}

/// `rect[XY[dimIdx]]`
pub fn getXY(rect: &BoundingRect, dimIdx: usize) -> f64 {
    if dimIdx == 0 { rect.x } else { rect.y }
}

/// `rect[WH[dimIdx]]`
pub fn getWH(rect: &BoundingRect, dimIdx: usize) -> f64 {
    if dimIdx == 0 { rect.width } else { rect.height }
}

/// `rect[XY[dimIdx]] = xy` and `rect[WH[dimIdx]] = wh`
pub fn setXYWH(rect: &mut BoundingRect, dimIdx: usize, xy: f64, wh: f64) {
    if dimIdx == 0 {
        rect.x = xy;
        rect.width = wh;
    } else {
        rect.y = xy;
        rect.height = wh;
    }
}

/// For the x direction,
///  - find dimension cell from `xMatrixDim`,
///      - If `xDimCell` or `yDimCell` is not a leaf, return the non-leaf cell itself.
///  - otherwise find level from `yMatrixDim`.
///  - otherwise return `NullUndefined`.
///
/// For the y direction, it's the opposite.
pub fn coordDataToAllCellLevelLayout(
    coordValue: &Value,
    dims: &MatrixDimPair,
    thisDimIdx: usize, // 0 | 1
) -> Option<MatrixCellLayoutInfo> {
    // Find in body.
    let result = dims[thisDimIdx].getCell(coordValue);
    // Find in corner or dimension area.
    if let (None, Some(coordValue)) = (&result, coordValue.as_f64().filter(|coordValue| *coordValue < 0.0)) {
        return dims[1 - thisDimIdx].getUnitLayoutInfo(thisDimIdx, mathRound(coordValue));
    }
    result
}

/// upstream: `resetXYLocatorRange`
pub const NAN_XY_LOCATOR_RANGE: MatrixXYLocatorRange = [[f64::NAN; 2]; 2];

/// If illegal or out of boundary, set NaN to the result. See `isXYLocatorRangeInvalidOnDim`.
/// x dimension and y dimension are calculated separately.
pub fn parseCoordRangeOption(
    // If illegal input or can not find any target, save reason to it.
    // Do nothing if `NullUndefined`.
    mut reasonOut: Option<&mut Vec<String>>,
    data: &Value,
    dims: &MatrixDimPair,
    clamp: MatrixClampOption,
) -> MatrixXYLocatorRange {
    // x and y are supported to be handled separately - if one dimension is invalid
    // (may be users do not need that), the other one should also be calculated.
    [0, 1].map(|dimIdx| parseCoordRangeOptionOnOneDim(reasonOut.as_deref_mut(), clamp, data, dims, dimIdx))
}

fn parseCoordRangeOptionOnOneDim(
    mut reasonOut: Option<&mut Vec<String>>, clamp: MatrixClampOption, data: &Value, dims: &MatrixDimPair, dimIdx: usize,
) -> [f64; 2] {
    let mut locDimOut = [f64::INFINITY, f64::NEG_INFINITY];

    let dataOnDim = data.at(dimIdx);
    let coordValArr = dataOnDim.as_array().unwrap_or(std::slice::from_ref(dataOnDim));
    let len = coordValArr.len();
    let hasClamp = clamp != MatrixClampOption::None;

    if len >= 1 {
        parseCoordRangeOptionOnOneDimOnePart(
            &mut locDimOut, reasonOut.as_deref_mut(), coordValArr, hasClamp, dims, dimIdx, 0,
        );
        if len > 1 {
            // Users may intuitively input the coords like `[[x1, x2, x3], ...]`;
            // consider the range as `[x1, x3]` in this case.
            parseCoordRangeOptionOnOneDimOnePart(
                &mut locDimOut, reasonOut, coordValArr, hasClamp, dims, dimIdx, len - 1,
            );
        }
    } else {
        if let Some(reasonOut) = reasonOut {
            reasonOut.push(r#"Should be like [["x1", "x2"], ["y1", "y2"]], or ["x1", "y1"], rather than empty."#.into());
        }
        locDimOut = [f64::NAN; 2];
    }

    if hasClamp {
        // null/undefined/NaN or illegal data represents the entire row/column;
        // Cover the entire locator regardless of body or corner, and confine it later.
        let mut locLowerBound = -(dims[1 - dimIdx].getLocatorCount(dimIdx) as f64);
        let mut locUpperBound = dims[dimIdx].getLocatorCount(dimIdx) as f64 - 1.0;

        if clamp == MatrixClampOption::Body {
            locLowerBound = mathMax(0.0, locLowerBound);
        } else if clamp == MatrixClampOption::Corner {
            locUpperBound = mathMin(-1.0, locUpperBound);
        }

        // Also considered that both x and y has no cell.
        if locUpperBound < locLowerBound {
            locLowerBound = f64::NAN;
            locUpperBound = f64::NAN;
        }

        if locDimOut[0].is_nan() {
            locDimOut[0] = locLowerBound;
        }
        if locDimOut[1].is_nan() {
            locDimOut[1] = locUpperBound;
        }
        locDimOut = locDimOut.map(|locator| mathMax(mathMin(locator, locUpperBound), locLowerBound));
    }

    locDimOut
}

// The return val must be finite or NaN.
fn parseCoordRangeOptionOnOneDimOnePart(
    locDimOut: &mut [f64; 2],
    reasonOut: Option<&mut Vec<String>>,
    coordValArr: &[Value],
    hasClamp: bool,
    dims: &MatrixDimPair,
    dimIdx: usize,
    partIdx: usize,
) {
    let Some(layout) = coordDataToAllCellLevelLayout(&coordValArr[partIdx], dims, dimIdx) else {
        if let Some(reasonOut) = reasonOut.filter(|_| !hasClamp) {
            reasonOut.push(format!("Can not find cell by coord[{dimIdx}][{partIdx}]."));
        }
        *locDimOut = [f64::NAN; 2];
        return;
    };
    let locatorA = layout.id[dimIdx];
    let mut locatorB = locatorA;
    // Handle non-leaf
    if let Some(span) = layout.span {
        locatorB += span[dimIdx] - 1.0;
    }
    locDimOut[0] = mathMin(mathMin(locDimOut[0], locatorA), locatorB);
    locDimOut[1] = mathMax(mathMax(locDimOut[1], locatorA), locatorB);
}

/// @param locatorRange Must be the return of `parseCoordRangeOption`,
///  where if not NaN, it must be a valid locator.
pub fn isXYLocatorRangeInvalidOnDim(locatorRange: &MatrixXYLocatorRange, dimIdx: usize) -> bool {
    locatorRange[dimIdx][0].is_nan() || locatorRange[dimIdx][1].is_nan()
}

/// `locatorRange` will be expanded (modified) if an intersection is encountered.
///
/// @param mergeDefList The ranges whose cells are merged, `None` for one that is not a `cellMergeOwner`
/// @return Item indices coorespond to mergeDefList.
///  Indicating whether each item has be merged into the `locatorRange`
pub fn resolveXYLocatorRangeByCellMerge(
    inOutLocatorRange: &mut MatrixXYLocatorRange, mergeDefList: &[Option<MatrixXYLocatorRange>],
) -> Vec<bool> {
    let mut outMergedMarkList = vec![false; mergeDefList.len()];
    // In most case, cell merging definition list length is smaller than the range extent,
    // therefore, to detection intersection, travelling cell merging definition list is probably
    // performant than traveling the four edges of the rect formed by the locator range.
    loop {
        let mut expanded = false;
        for (idx, mergeDef) in mergeDefList.iter().enumerate() {
            let Some(mergeDef) = mergeDef else { continue };
            if !outMergedMarkList[idx] && expandXYLocatorRangeIfIntersect(inOutLocatorRange, mergeDef) {
                outMergedMarkList[idx] = true;
                expanded = true;
            }
        }
        if !expanded {
            break;
        }
    }
    outMergedMarkList
}

// Return whether intersect.
// `thisLocRange` will be expanded (modified) if an intersection is encountered.
fn expandXYLocatorRangeIfIntersect(thisLocRange: &mut MatrixXYLocatorRange, otherLocRange: &MatrixXYLocatorRange) -> bool {
    if !locatorRangeIntersectOneDim(&thisLocRange[0], &otherLocRange[0])
        || !locatorRangeIntersectOneDim(&thisLocRange[1], &otherLocRange[1])
    {
        return false;
    }

    for (thisLocRange, otherLocRange) in thisLocRange.iter_mut().zip(otherLocRange) {
        thisLocRange[0] = mathMin(thisLocRange[0], otherLocRange[0]);
        thisLocRange[1] = mathMax(thisLocRange[1], otherLocRange[1]);
    }

    true
}

// Notice: If containing NaN, not intersect.
fn locatorRangeIntersectOneDim(locRange1OneDim: &[f64; 2], locRange2OneDim: &[f64; 2]) -> bool {
    locRange1OneDim[1] >= locRange2OneDim[0] && locRange1OneDim[0] <= locRange2OneDim[1]
}

/// upstream: `fillIdSpanFromLocatorRange`
pub fn idSpanFromLocatorRange(locatorRange: &MatrixXYLocatorRange) -> ([f64; 2], [f64; 2]) {
    let id = [locatorRange[0][0], locatorRange[1][0]];
    (id, [locatorRange[0][1] - id[0] + 1.0, locatorRange[1][1] - id[1] + 1.0])
}

/// If illegal, the corresponding x/y/width/height is set to `NaN`.
/// `x/width` or `y/height` is supported to be calculated separately,
/// i.e., one side are NaN, the other side are normal.
/// @param oneDimOut only write to `x/width` or `y/height`, depending on `dimIdx`.
pub fn xyLocatorRangeToRectOneDim(
    oneDimOut: &mut BoundingRect, locRange: &MatrixXYLocatorRange, dims: &MatrixDimPair, dimIdx: usize,
) {
    let layoutMin = coordDataToAllCellLevelLayout(&locRange[dimIdx][0].into(), dims, dimIdx);
    let layoutMax = coordDataToAllCellLevelLayout(&locRange[dimIdx][1].into(), dims, dimIdx);

    setXYWH(oneDimOut, dimIdx, f64::NAN, f64::NAN);

    if let (Some(layoutMin), Some(layoutMax)) = (layoutMin, layoutMax) {
        setXYWH(oneDimOut, dimIdx, layoutMin.xy, layoutMax.xy + layoutMax.wh - layoutMin.xy);
    }
}

// No need currently, since `span` is not allowed to be defined directly by users: `parseSpanOption` of upstream, which is
// commented out there, too.

/// @usage To get/set on dimension, use:
///  `xyVal[dim] = val;` // set on this dimension.
///  `xyVal[1 - dim] = val;` // set on the perpendicular dimension.
pub fn setDimXYValue(
    dimIdx: usize, // 0 | 1
    valueOnThisDim: f64,
    valueOnOtherDim: f64,
) -> [f64; 2] {
    if dimIdx == 0 { [valueOnThisDim, valueOnOtherDim] } else { [valueOnOtherDim, valueOnThisDim] }
}

pub fn createNaNRectLike() -> BoundingRect {
    BoundingRect { x: f64::NAN, y: f64::NAN, width: f64::NAN, height: f64::NAN }
}

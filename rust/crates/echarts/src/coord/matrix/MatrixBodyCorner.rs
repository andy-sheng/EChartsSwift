// Ported from echarts/src/coord/matrix/MatrixBodyCorner.ts — keep in sync with upstream

use std::cell::{RefCell, RefMut};
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::Value;
use zrender::core::platform;
use zrender::core::BoundingRect;

use super::matrixCoordHelper::{
    createNaNRectLike, idSpanFromLocatorRange, isXYLocatorRangeInvalidOnDim, parseCoordRangeOption,
    resolveXYLocatorRangeByCellMerge, MatrixClampOption,
};
use super::{MatrixDimPair, MatrixXYLocatorRange};
use crate::model::Model;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixBodyOrCornerKind {
    Body,
    Corner,
}

impl MatrixBodyOrCornerKind {
    pub fn name(self) -> &'static str {
        match self {
            MatrixBodyOrCornerKind::Body => "body",
            MatrixBodyOrCornerKind::Corner => "corner",
        }
    }
}

/// The `id` of a cell. (upstream: a string, see `makeCellMapKey`)
type CellMapKey = (i64, i64);

#[derive(Debug, Clone)]
pub struct MatrixBodyCornerCell {
    // Represents col/row, serves as both id and locator.
    // Actually its `x` is `xDimCell.id.x`; its `y` is `yDimCell.id.y`
    pub id: [f64; 2],
    // raw option in `matrix.body/corner.data[i]`.
    pub option: Value,
    // `matrix.body/corner.data[i].coord` can locate a rect of cells (say, area).
    // `inSpanOf` refers to the top-left cell, which represents that area.
    // The top-left cell has `inSpanOf` refering to itself.
    inSpanOf: Option<CellMapKey>,
    // If existing, it indicates cell merging, and this cell is the top-left cell
    // of the merging area. Upstream has `cellMergeOwner: true` then.
    pub merging: Option<MatrixBodyCornerCellMerging>,
}

#[derive(Debug, Clone)]
pub struct MatrixBodyCornerCellMerging {
    // It enusres that x > 1 and y > 1 and never out of boundary.
    pub span: [f64; 2],
    // Convey the same info with `id`+`span`, but be used in different calculation.
    locatorRange: MatrixXYLocatorRange,
    pub spanRect: BoundingRect,
}

impl MatrixBodyCornerCell {
    /// In the span of another body or corner cell
    pub fn isInSpanOfOther(&self) -> bool {
        self.inSpanOf.is_some_and(|key| key != makeCellMapKey(self.id))
    }
}

#[derive(Default)]
struct CellMap {
    cells: HashMap<CellMapKey, MatrixBodyCornerCell>,
    /// The ranges of the cells that own a merging
    _cellMergeOwnerList: Vec<Option<MatrixXYLocatorRange>>,
}

/// Lifetime: the same with `MatrixModel`, but different from `coord/Matrix`.
pub struct MatrixBodyCorner {
    /// Be sparse, item exists only if needed.
    _cellMap: RefCell<Option<CellMap>>,

    _model: Model,
    _dims: Rc<MatrixDimPair>,
    _kind: MatrixBodyOrCornerKind,
}

struct TmpParsed {
    id: [f64; 2],
    span: [f64; 2],
    locatorRange: MatrixXYLocatorRange,
    option: Value,
    cellMergeOwner: bool,
}

impl MatrixBodyCorner {
    pub fn new(kind: MatrixBodyOrCornerKind, bodyOrCornerModel: Model, dims: Rc<MatrixDimPair>) -> MatrixBodyCorner {
        MatrixBodyCorner { _cellMap: RefCell::new(None), _model: bodyOrCornerModel, _dims: dims, _kind: kind }
    }

    /// Can not be called before series models initialization finished, since the ordinalMeta may
    /// use collect the values from `series.data` in series initialization.
    fn _ensureCellMap(&self) -> RefMut<'_, CellMap> {
        RefMut::map(self._cellMap.borrow_mut(), |_cellMap| _cellMap.get_or_insert_with(|| self.fillCellMap()))
    }

    fn fillCellMap(&self) -> CellMap {
        let kind = self._kind.name();
        let mut parsedList: Vec<TmpParsed> = Vec::new();

        let cellOptionList = self._model.getShallow("data");
        if cellOptionList.truthy() && !cellOptionList.is_array() {
            platform::log(&format!("matrix.{kind}.data must be an array if specified."));
        }
        for (idx, option) in cellOptionList.as_array().unwrap_or(&[]).iter().enumerate() {
            if !option.get("coord").is_array() {
                platform::log(&format!("Illegal matrix.{kind}.data[{idx}], must be a {{coord: [...], ...}}"));
                continue;
            }

            let mut reasonArr = Vec::new();
            let clamp = match self._kind {
                _ if !option.get("coordClamp").truthy() => MatrixClampOption::None,
                MatrixBodyOrCornerKind::Body => MatrixClampOption::Body,
                MatrixBodyOrCornerKind::Corner => MatrixClampOption::Corner,
            };
            let locatorRange = parseCoordRangeOption(Some(&mut reasonArr), option.get("coord"), &self._dims, clamp);
            if isXYLocatorRangeInvalidOnDim(&locatorRange, 0) || isXYLocatorRangeInvalidOnDim(&locatorRange, 1) {
                let reason = reasonArr.join(" ");
                platform::log(&format!("Can not determine cells by option matrix.{kind}.data[{idx}]: {reason}"));
                continue;
            }

            let cellMergeOwner = option.get("mergeCells").truthy();
            let (id, span) = idSpanFromLocatorRange(&locatorRange);

            // The order of the `parsedList` determines the precedence of the styles, if there
            // are overlaps between ranges specified in different items. Preserve the original
            // order of `matrix.body/corner/data` to make it predictable for users.
            parsedList.push(TmpParsed { id, span, locatorRange, option: option.clone(), cellMergeOwner });
        }

        // Resolve cell merging intersection - union to a larger rect.
        let mut parsedIdx = 0;
        while parsedIdx < parsedList.len() {
            if parsedList[parsedIdx].cellMergeOwner {
                let mut locatorRange = parsedList[parsedIdx].locatorRange;
                let mergeDefList: Vec<_> = parsedList[..parsedIdx]
                    .iter()
                    .map(|parsed| parsed.cellMergeOwner.then_some(parsed.locatorRange))
                    .collect();
                let mergedMarkList = resolveXYLocatorRangeByCellMerge(&mut locatorRange, &mergeDefList);
                for (parsed, merged) in parsedList.iter_mut().zip(mergedMarkList) {
                    if merged {
                        parsed.cellMergeOwner = false;
                    }
                }
                let parsed = &mut parsedList[parsedIdx];
                parsed.locatorRange = locatorRange;
                if locatorRange[0][0] != parsed.id[0] || locatorRange[1][0] != parsed.id[1] {
                    // The top-left cell of the unioned locatorRange is not this cell any more.
                    parsed.cellMergeOwner = false;
                    // Reconcile: simply use the last style and value option if multiple styles involved
                    // in a merged area, since there might be no commonly used merge strategy.
                    let mut newOption = parsed.option.as_object().cloned().unwrap_or_default();
                    newOption.set("coord", Value::Null);
                    let (id, span) = idSpanFromLocatorRange(&locatorRange);
                    parsedList.push(TmpParsed { id, span, locatorRange, option: newOption.into(), cellMergeOwner: true });
                }
            }
            parsedIdx += 1;
        }

        // Assign options to cells.
        let mut cellMap = CellMap::default();
        for parsed in &parsedList {
            let topLeftKey = makeCellMapKey(parsed.id);
            let topLeftCell = ensureBodyOrCornerCell(&mut cellMap, parsed.id);
            if parsed.cellMergeOwner {
                topLeftCell.merging = Some(MatrixBodyCornerCellMerging {
                    span: parsed.span,
                    locatorRange: parsed.locatorRange,
                    spanRect: createNaNRectLike(),
                });
                cellMap._cellMergeOwnerList.push(Some(parsed.locatorRange));
            }
            for yidx in 0..parsed.span[1] as usize {
                for xidx in 0..parsed.span[0] as usize {
                    let id = [parsed.id[0] + xidx as f64, parsed.id[1] + yidx as f64];
                    let cell = ensureBodyOrCornerCell(&mut cellMap, id);
                    // If multiple style options are defined on a cell, the later ones takes precedence.
                    cell.option = parsed.option.clone();
                    if parsed.cellMergeOwner {
                        cell.inSpanOf = Some(topLeftKey);
                    }
                }
            }
        }
        cellMap
    }

    /// Body cells or corner cell are not commonly defined specifically, especially in a large
    /// table, thus his is a sparse data structure - bodys or corner cells exist only if there
    /// are options specified to it (in `matrix.body.data` or `matrix.corner.data`);
    /// otherwise, return `NullUndefined`.
    pub fn getCell(&self, xy: [f64; 2]) -> Option<MatrixBodyCornerCell> {
        // Assert xy do not contain NaN
        self._ensureCellMap().cells.get(&makeCellMapKey(xy)).cloned()
    }

    /// Only cell existing (has specific definition or props) will be travelled.
    pub fn travelExistingCells(&self, cb: impl FnMut(&mut MatrixBodyCornerCell)) {
        self._ensureCellMap().cells.values_mut().for_each(cb);
    }

    /// @param locatorRange Must be the return of `parseCoordRangeOption`.
    pub fn expandRangeByCellMerge(&self, locatorRange: &mut MatrixXYLocatorRange) {
        let cellMap = self._ensureCellMap();
        if !isXYLocatorRangeInvalidOnDim(locatorRange, 0)
            && !isXYLocatorRangeInvalidOnDim(locatorRange, 1)
            && locatorRange[0][0] == locatorRange[0][1]
            && locatorRange[1][0] == locatorRange[1][1]
        {
            // If it locates to a single cell, use this quick path to avoid travelling.
            // It is based on the fact that any cell is not contained by more than one cell merging rect.
            let cell = cellMap.cells.get(&makeCellMapKey([locatorRange[0][0], locatorRange[1][0]]));
            let inSpanOf = cell.and_then(|cell| cell.inSpanOf).and_then(|key| cellMap.cells.get(&key));
            if let Some(merging) = inSpanOf.and_then(|cell| cell.merging.as_ref()) {
                *locatorRange = merging.locatorRange;
                return;
            }
        }

        resolveXYLocatorRangeByCellMerge(locatorRange, &cellMap._cellMergeOwnerList);
    }
}

fn ensureBodyOrCornerCell(cellMap: &mut CellMap, id: [f64; 2]) -> &mut MatrixBodyCornerCell {
    let create = || MatrixBodyCornerCell { id, option: Value::Null, inSpanOf: None, merging: None };
    cellMap.cells.entry(makeCellMapKey(id)).or_insert_with(create)
}

fn makeCellMapKey([x, y]: [f64; 2]) -> CellMapKey {
    (x as i64, y as i64)
}

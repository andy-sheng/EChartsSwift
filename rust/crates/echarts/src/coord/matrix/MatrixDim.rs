// Ported from echarts/src/coord/matrix/MatrixDim.ts — keep in sync with upstream
//!
//! (The cells are in `RefCell`s because the data of the series can add some, see `_initBySeriesData`. Instead of the
//! `ListIterator`s of upstream there are methods that return copies, and methods that call a function for every item.)

use std::cell::{Cell, Ref, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::platform;
use zrender::core::BoundingRect;

use super::matrixCoordHelper::{createNaNRectLike, setDimXYValue, MatrixCellLayoutInfo, MatrixCellLayoutInfoType};
use crate::data::OrdinalMeta;
use crate::model::Model;
use crate::scale::{OrdinalScale, Scale};

/// `[[xmin, xmax], [ymin, ymax]]`
/// For each internal value, be NaN if invalid or out of boundary (never be null/undefined),
/// otherwise must be valid locators.
/// @see parseCoordRangeOption
pub type MatrixXYLocatorRange = [[f64; 2]; 2];

#[derive(Debug, Clone)]
pub struct MatrixDimensionCell {
    pub info: MatrixCellLayoutInfo,
    // Computed col/row span. Always exists and >= 1.
    // `span[dimIdx]` is actually the leaves count of this subtree.
    pub span: [f64; 2],
    // Start from 0, tree depth.
    pub level: usize,
    // It is both `MatrixXYLocator` and `OrdinalNumber` and _cell[index].
    pub firstLeafLocator: usize,
    // Used to fatch its raw value by `matrixDim.getOrdinalMeta().category[ordinal]`,
    // or feach cell by `_cells[ordinal]`.
    // The ordinal of the leaf nodes is the same as `id.getOnDim(0)` for quick query,
    // but not the same for non-leaf nodes.
    pub ordinal: usize,
    // Normalized raw option of `matrix.x/y.data[i]`, not include any parents option.
    // Never be NullUndefined
    pub option: Value,
    // The layout rect for rendering. Available after matrix coordinate system resizing.
    pub rect: BoundingRect,
}

/// Computed properties of a certain tree level.
/// In most cases this is used to describe level size or locate corner cells.
#[derive(Debug, Clone)]
pub struct MatrixDimensionLevelInfo {
    pub info: MatrixCellLayoutInfo,
    // The raw option of `matrix.levels[i]`
    pub option: Value,
}

/// x, y
pub type MatrixDimPair = [MatrixDim; 2];

fn createInfo(type_: MatrixCellLayoutInfoType) -> MatrixCellLayoutInfo {
    // (`id` is set later.)
    MatrixCellLayoutInfo { type_, id: [0.0; 2], xy: f64::NAN, wh: f64::NAN, span: None }
}

fn createLevel() -> MatrixDimensionLevelInfo {
    MatrixDimensionLevelInfo { info: createInfo(MatrixCellLayoutInfoType::Level), option: Value::Null }
}

#[derive(Default)]
struct State {
    // Under the current definition, every leave corresponds a unit cell,
    // and leaves can serve as the locator of cells.
    // Therefore make sure:
    //  - The first `_leavesCount` elements in `_cells` are leaves.
    //  - `_cells[leaf.id[this.dimIdx]]` is the leaf itself.
    //  - Leaves of each subtree are placed together, that is, the leaves of a dimCell are:
    //    `this._cells.slice(dimCell.firstLeafLocator, dimCell.span[this.dimIdx])`
    _cells: RefCell<Vec<MatrixDimensionCell>>,

    // Can be visited by `_levels[cell.level]` or `_levels[cell.id[1 - dimIdx] + _levels.length]`.
    // Items are never be null/undefined after initialized.
    _levels: RefCell<Vec<MatrixDimensionLevelInfo>>,

    _leavesCount: Cell<usize>,
}

/// Lifetime: the same with `MatrixModel`, but different from `coord/Matrix`.
pub struct MatrixDim {
    // Must be `0 | 1`, corresponding to 'x' | 'y'
    pub dimIdx: usize,

    state: Rc<State>,

    _model: Model,
    _ordinalMeta: Rc<OrdinalMeta>,
    // Only for uniformly parsing.
    _scale: Scale,
}

impl MatrixDim {
    /// @param dim 'x' | 'y'
    pub fn new(dim: &str, dimModel: &Model) -> MatrixDim {
        let dimIdx = if dim == "x" { 0 } else { 1 };
        let state = Rc::new(State::default());

        let mut dimModelData = dimModel.getIgnoreParent("data");
        let length = dimModel.getIgnoreParent("length");
        if !dimModelData.is_nullish() && !dimModelData.is_array() {
            platform::log(&format!("Illegal echarts option - matrix.{dim}.data must be an array if specified."));
            dimModelData = Vec::<Value>::new().into();
        }
        let ordinalMeta = if let Some(dimModelData) = dimModelData.as_array() {
            _initByDimModelData(&state, dim, dimIdx, dimModelData)
        } else if !length.is_nullish() {
            // (Upstream throws an error if it is not a valid length, and has no limit.)
            let length = length.to_number().clamp(0.0, 1e4) as usize;
            _initByDimModelData(&state, dim, dimIdx, &vec![Value::Null; length])
        } else {
            _initBySeriesData(&state, dimIdx)
        };
        _initLevelIdOptions(&state, dimIdx, dimModel);

        let _ordinalMeta = Rc::new(ordinalMeta);
        let _scale = OrdinalScale::new(_ordinalMeta.clone(), None).into();
        MatrixDim { dimIdx, state, _model: dimModel.clone(), _ordinalMeta, _scale }
    }

    pub fn shouldShow(&self) -> bool {
        self._model.getShallowIgnoreParent("show", true).truthy()
    }

    /// Leaves (they are layout units) if dimIdx === this.dimIdx.
    /// Levels if dimIdx !== this.dimIdx.
    ///
    /// upstream: `resetLayoutIterator`
    pub fn getLayoutInfos(&self, dimIdx: usize) -> Vec<MatrixCellLayoutInfo> {
        if dimIdx == self.dimIdx {
            self.state._cells.borrow()[..self.state._leavesCount.get()].iter().map(|cell| cell.info).collect()
        } else {
            self.state._levels.borrow().iter().map(|level| level.info).collect()
        }
    }

    pub fn eachLayoutInfoMut(&self, dimIdx: usize, cb: impl FnMut(&mut MatrixCellLayoutInfo)) {
        if dimIdx == self.dimIdx {
            let leavesCount = self.state._leavesCount.get();
            self.state._cells.borrow_mut()[..leavesCount].iter_mut().map(|cell| &mut cell.info).for_each(cb);
        } else {
            self.state._levels.borrow_mut().iter_mut().map(|level| &mut level.info).for_each(cb);
        }
    }

    /// upstream: `resetCellIterator`
    pub fn getCells(&self) -> Ref<'_, Vec<MatrixDimensionCell>> {
        self.state._cells.borrow()
    }

    pub fn eachCellMut(&self, cb: impl FnMut(&mut MatrixDimensionCell)) {
        self.state._cells.borrow_mut().iter_mut().for_each(cb);
    }

    /// upstream: `resetLevelIterator`
    pub fn eachLevelMut(&self, cb: impl FnMut(&mut MatrixDimensionLevelInfo)) {
        self.state._levels.borrow_mut().iter_mut().for_each(cb);
    }

    /// upstream: `getLayout`
    ///
    /// @return xy and wh
    pub fn getLayout(&self, dimIdx: usize, locator: f64) -> [f64; 2] {
        self.getUnitLayoutInfo(dimIdx, locator).map_or([f64::NAN; 2], |layout| [layout.xy, layout.wh])
    }

    /// Get leaf cell or get level info.
    /// Should be able to return null/undefined if not found on x or y, thus input `dimIdx` is needed.
    pub fn getUnitLayoutInfo(&self, dimIdx: usize, locator: f64) -> Option<MatrixCellLayoutInfo> {
        if dimIdx == self.dimIdx {
            let index = toIndex(locator).filter(|index| *index < self.state._leavesCount.get())?;
            self.state._cells.borrow().get(index).map(|cell| cell.info)
        } else {
            let levels = self.state._levels.borrow();
            levels.get(toIndex(locator + levels.len() as f64)?).map(|level| level.info)
        }
    }

    /// Get dimension cell by data, including leaves and non-leaves.
    pub fn getCell(&self, value: &Value) -> Option<MatrixCellLayoutInfo> {
        let ordinal = self._scale.parse(value);
        self.state._cells.borrow().get(toIndex(ordinal)?).map(|cell| MatrixCellLayoutInfo {
            span: Some(cell.span),
            ..cell.info
        })
    }

    /// Get leaf count or get level count.
    pub fn getLocatorCount(&self, dimIdx: usize) -> usize {
        if dimIdx == self.dimIdx { self.state._leavesCount.get() } else { self.state._levels.borrow().len() }
    }

    pub fn getOrdinalMeta(&self) -> &Rc<OrdinalMeta> {
        &self._ordinalMeta
    }
}

/// An index of an array, if the number is one
fn toIndex(index: f64) -> Option<usize> {
    (index >= 0.0 && index.fract() == 0.0).then_some(index as usize)
}

/// Collects the cells of a tree. The cells with the same first leaf are in the same list.
struct Traverse<'a> {
    dim: &'a str,
    dimIdx: usize,
    sameLocatorCellsLists: Vec<Vec<MatrixDimensionCell>>, // Save for sorting.
    levelCount: usize,
    cellCount: usize,
}

impl Traverse<'_> {
    fn traverseInitCells(&mut self, dimModelData: &[Value], mut firstLeafLocator: usize, level: usize) -> usize {
        let mut totalSpan = 0;

        for (optionIdx, option) in dimModelData.iter().enumerate() {
            let mut invalidOption = false;
            let cellOption: Value = if option.as_str().is_some() {
                obj! { value: option.clone() }.into()
            } else if option.as_object().is_some() || option.is_array() {
                let value = option.get("value");
                if !value.is_nullish() && value.as_str().is_none() {
                    invalidOption = true;
                    obj! { value: Value::Null }.into()
                } else {
                    option.clone()
                }
            } else {
                if !option.is_nullish() {
                    invalidOption = true;
                }
                obj! { value: Value::Null }.into()
            };

            if invalidOption {
                platform::log(&format!(
                    "Illegal echarts option - matrix.{}.data[{optionIdx}] must be `string | {{value: string}}`.",
                    self.dim
                ));
            }

            let cell = MatrixDimensionCell {
                info: createInfo(MatrixCellLayoutInfoType::NonLeaf), // Update to leaf later if it's a leaf.
                ordinal: 0, // Set it later.
                level,
                firstLeafLocator,
                span: setDimXYValue(self.dimIdx, 1.0, 1.0),
                option: cellOption.clone(),
                rect: createNaNRectLike(),
            };
            self.cellCount += 1;
            if self.sameLocatorCellsLists.len() <= firstLeafLocator {
                self.sameLocatorCellsLists.push(Vec::new());
            }
            let index = self.sameLocatorCellsLists[firstLeafLocator].len();
            self.sameLocatorCellsLists[firstLeafLocator].push(cell);

            // Create a level only if at least one cell exists.
            self.levelCount = self.levelCount.max(level + 1);

            let children = cellOption.get("children").as_array().unwrap_or(&[]);
            let childrenSpan = self.traverseInitCells(children, firstLeafLocator, level + 1);
            let subSpan = childrenSpan.max(1);
            self.sameLocatorCellsLists[firstLeafLocator][index].span[self.dimIdx] = subSpan as f64;

            totalSpan += subSpan;
            firstLeafLocator += subSpan;
        }

        totalSpan
    }
}

fn _initByDimModelData(state: &Rc<State>, dim: &str, dimIdx: usize, dimModelData: &[Value]) -> OrdinalMeta {
    let mut traverse =
        Traverse { dim, dimIdx, sameLocatorCellsLists: Vec::new(), levelCount: 0, cellCount: 0 };
    let leavesCount = traverse.traverseInitCells(dimModelData, 0, 0);
    state._leavesCount.set(leavesCount);
    let Traverse { mut sameLocatorCellsLists, levelCount, cellCount, .. } = traverse;

    // Sort to make sure the leaves are at the beginning, so that
    // they can be used as the locator of body cells.
    let mut categories: Vec<Value> = Vec::new();
    let mut _cells: Vec<MatrixDimensionCell> = Vec::new();
    let mut uniqueValueGen = UniqueValueGenerator { dimUpper: dim.to_uppercase(), dupBase: 0.0 };
    while _cells.len() < cellCount {
        for list in &mut sameLocatorCellsLists {
            if let Some(mut cell) = list.pop() {
                cell.ordinal = categories.len();
                let val = cell.option.get("value").clone();
                uniqueValueGen.calcDupBase(&val);
                categories.push(val);
                _cells.push(cell);
            }
        }
    }
    uniqueValueGen.ensureValueUnique(&mut categories, &mut _cells);

    for leaf in &mut _cells[..leavesCount] {
        leaf.info.type_ = MatrixCellLayoutInfoType::Leaf;
        // Handle the tree level variation: enlarge the span of the leaves to reach the body cells.
        leaf.span[1 - dimIdx] = (levelCount - leaf.level) as f64;
    }

    for cell in &mut _cells {
        _setCellId(cell, dimIdx, levelCount);
    }
    state._cells.replace(_cells);
    state._levels.replace((0..levelCount).map(|_| createLevel()).collect());

    OrdinalMeta::new(categories, false, false, None)
}

fn _initBySeriesData(state: &Rc<State>, dimIdx: usize) -> OrdinalMeta {
    state._leavesCount.set(0);
    state._levels.replace(vec![createLevel()]);

    let weakState = Rc::downgrade(state);
    let onCollect = move |value: &Value, ordinalNumber: usize| {
        let Some(state) = weakState.upgrade() else { return };
        let mut cell = MatrixDimensionCell {
            info: createInfo(MatrixCellLayoutInfoType::Leaf),
            ordinal: ordinalNumber,
            level: 0,
            firstLeafLocator: ordinalNumber,
            span: setDimXYValue(dimIdx, 1.0, 1.0),
            // Theoretically `value` is from `dataset` or `series.data`, so it may be any type.
            // Do not restrict this case for user's convenience, and here simply convert it to
            // string for display.
            option: obj! { value: value.to_js_string() }.into(),
            rect: createNaNRectLike(),
        };
        _setCellId(&mut cell, dimIdx, state._levels.borrow().len());
        state._leavesCount.set(state._leavesCount.get() + 1);
        state._cells.borrow_mut().push(cell);
    };
    OrdinalMeta::new(Vec::new(), true, true, Some(Box::new(onCollect)))
}

fn _setCellId(cell: &mut MatrixDimensionCell, dimIdx: usize, levelsLen: usize) {
    cell.info.id = setDimXYValue(dimIdx, cell.firstLeafLocator as f64, cell.level as f64 - levelsLen as f64);
}

fn _initLevelIdOptions(state: &State, dimIdx: usize, dimModel: &Model) {
    let mut levels = state._levels.borrow_mut();
    let levelsLen = levels.len();
    let levelOptionList = dimModel.getIgnoreParent("levels");

    for (level, levelCfg) in levels.iter_mut().enumerate() {
        levelCfg.info.id = setDimXYValue(dimIdx, 0.0, level as f64 - levelsLen as f64);
        levelCfg.option = levelOptionList.at(level).clone();
    }
}

struct UniqueValueGenerator {
    dimUpper: String,
    dupBase: f64,
}

impl UniqueValueGenerator {
    fn calcDupBase(&mut self, val: &Value) {
        // `^${dimUpper}([0-9]+)$`
        let digits = val.as_str().and_then(|val| val.strip_prefix(&*self.dimUpper));
        if let Some(digits) = digits.filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())) {
            self.dupBase = self.dupBase.max(digits.parse::<f64>().unwrap_or(0.0) + 1.0);
        }
    }

    fn makeUniqueValue(&mut self) -> Str {
        let value = format!("{}{}", self.dimUpper, Value::Num(self.dupBase).to_js_string());
        self.dupBase += 1.0;
        value.into()
    }

    // Duplicated value is allowed, because the `matrix.x/y.data` can be a tree and it's reasonable
    // that leaves in different subtrees has the same text. But only the first one is allowed to be
    // queried by the text, and the other ones can only be queried by index.
    // Additionally, `matrix.x/y.data: [null, null, ...]` is allowed.
    fn ensureValueUnique(&mut self, categories: &mut [Value], cells: &mut [MatrixDimensionCell]) {
        // A simple way to deduplicate or handle illegal or not specified values to avoid unexpected behaviors.
        // The tree structure should not be broken even if duplicated.
        let mut cateMap: HashSet<Str> = HashSet::new();
        for (category, cell) in categories.iter_mut().zip(cells) {
            let known = category.as_str().filter(|value| !cateMap.contains(*value)).map(Str::new);
            // value may be set to NullUndefined by users or if illegal.
            let value = known.unwrap_or_else(|| {
                // Still display the original option.value if duplicated, but loose the ability to query by text.
                let value = self.makeUniqueValue();
                *category = value.clone().into();
                let mut option: Object = obj! { value: value.clone() };
                option.defaults(&cell.option.as_object().cloned().unwrap_or_default());
                cell.option = option.into();
                value
            });
            cateMap.insert(value);
        }
    }
}

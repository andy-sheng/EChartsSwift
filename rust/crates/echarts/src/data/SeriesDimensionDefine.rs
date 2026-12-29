// Ported from echarts/src/data/SeriesDimensionDefine.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{Object, Str};

use super::OrdinalMeta;
use crate::util::types::DimensionType;

#[derive(Debug, Clone, Default)]
pub struct SeriesDimensionDefine {
    /// Dimension type. The enumerable values are the key of
    /// Optional.
    pub type_: Option<DimensionType>,

    /// Dimension name.
    /// Mandatory (after the dimensions have been created).
    pub name: Option<Str>,
    /// The origin name in dimsDef, see source helper.
    /// If displayName given, the tooltip will displayed vertically.
    /// Optional.
    pub displayName: Option<Str>,

    // FIXME: check whether it is still used.
    // See Series.ts#formatArrayValue
    pub tooltip: Option<bool>,

    /// This dimension maps to the the dimension in dataStore by `storeDimIndex`.
    /// Notice the facts:
    /// 1. When there are too many dimensions in data store, seriesData only save the
    ///    used store dimensions.
    /// 2. We use dimensionIndex but not name to reference store dimension
    ///    because the dataset dimension definition might has no name specified by users,
    ///    or names in series dimension definition might be different from dataset.
    pub storeDimIndex: usize,

    /// Which coordSys dimension this dimension mapped to.
    /// A `coordDim` can be a "coordSysDim" that the coordSys required
    /// (for example, an item in `coordSysDims` of `model/referHelper#CoordSysInfo`),
    /// or an generated "extra coord name" if does not mapped to any "coordSysDim"
    /// (That is determined by whether `isExtraCoord` is `true`).
    /// Mandatory.
    pub coordDim: Option<Str>,

    /// The index of this dimension in `series.encode[coordDim]`.
    /// Mandatory.
    ///
    /// For example,
    ///  Suppose
    ///      - encode option: `encode: {x: [1, 3, 5], y: [0, 2]}`
    ///      - This `seriesDimensionDefine` corresponds to series dimension index `3`,
    ///      - `coordDim` is `x`
    ///  Then
    ///      coordDimIndex should be `1`, where `encode[coordDim][coordDimIndex] === 3`
    pub coordDimIndex: usize,

    /// The term "other" means "other than coord".
    /// The format of `otherDims` is `{tooltip?, label?, itemName?, seriesName?: number}`.
    ///
    /// A `series.encode` can specified these fields:
    /// `encode: {tooltip: [3, 1, 5], label: [0, 3]}`, where "3, 1, 5" is the index of data dimension.
    /// `otherDims` is the parse result of the `series.encode` above. Suppose the index of this data
    /// dimension is `3`: `{tooltip: 0, label: 1}`, because `3` is at the index `0` of the
    /// `encode.tooltip` and at the index `1` of the `encode.label`.
    pub otherDims: Object,

    /// Be `true` if this dimension is not mapped to any "coordSysDim" that the
    /// "coordSys" required.
    /// Mandatory.
    pub isExtraCoord: bool,
    /// If this dimension if for calculated value like stacking
    pub isCalculationCoord: bool,

    pub defaultTooltip: bool,

    pub ordinalMeta: Option<Rc<OrdinalMeta>>,

    /// Whether to create inverted indices.
    pub createInvertedIndices: bool,
}

impl SeriesDimensionDefine {
    pub fn named(name: impl Into<Str>) -> SeriesDimensionDefine {
        SeriesDimensionDefine { name: Some(name.into()), ..SeriesDimensionDefine::default() }
    }
}

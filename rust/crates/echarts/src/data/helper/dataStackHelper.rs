// Ported from echarts/src/data/helper/dataStackHelper.ts — keep in sync with upstream

use jsvalue::Str;

use super::SeriesDataSchema;
use crate::data::{DataCalculationInfo, DataStore, SeriesData, SeriesDimensionDefine};
use crate::model::SeriesModel;
use crate::util::types::DimensionType;

/// The dimensions of a series
pub enum DimensionsInput<'a> {
    Schema {
        schema: &'a mut SeriesDataSchema,
        // If given, stack dimension will be ensured on this store.
        // Otherwise, stack dimension will be appended at the tail, and should not
        // be used on a shared store, but should create a brand new storage later.
        store: Option<&'a DataStore>,
    },
    List(&'a mut Vec<SeriesDimensionDefine>),
}

/// Note that it is too complicated to support 3d stack by value
/// (have to create two-dimension inverted index), so in 3d case
/// we just support that stacked by index.
///
/// Stack is calculated in `src/processor/dataStack.ts`.
///
/// @param dimensionsInput The same as the input of `SeriesData`.
///        The input will be modified.
/// @param stackedCoordDimension Specify a coord dimension if needed.
/// @return calculationInfo
/// {
///     stackedDimension: string
///     stackedByDimension: string
///     isStackedByIndex: boolean
///     stackedOverDimension: string
///     stackResultDimension: string
/// }
pub fn enableDataStack(
    seriesModel: &SeriesModel,
    mut dimensionsInput: DimensionsInput,
    stackedCoordDimension: Option<&str>,
    mut byIndex: bool,
) -> DataCalculationInfo {
    let dimensionDefineList: &mut Vec<SeriesDimensionDefine> = match &mut dimensionsInput {
        DimensionsInput::Schema { schema, .. } => &mut schema.dimensions,
        DimensionsInput::List(list) => list,
    };

    // compatible: when `stack` is set as '', do not stack.
    let mayStack = seriesModel.get("stack").truthy();
    let mut stackedByDimInfo = None;
    let mut stackedDimInfo = None;

    fn dimTypeIsNotOrdinalAndTime(dimensionInfo: &SeriesDimensionDefine) -> bool {
        !matches!(dimensionInfo.type_, Some(DimensionType::Ordinal | DimensionType::Time))
    }

    let allDimTypesAreNotOrdinalAndTime = dimensionDefineList.iter().all(dimTypeIsNotOrdinalAndTime);

    for (index, dimensionInfo) in dimensionDefineList.iter().enumerate() {
        if !mayStack || dimensionInfo.isExtraCoord {
            continue;
        }
        // Find the first ordinal dimension as the stackedByDimInfo.
        if !byIndex && stackedByDimInfo.is_none() && dimensionInfo.ordinalMeta.is_some() {
            stackedByDimInfo = Some(index);
        }
        // Find the first stackable dimension as the stackedDimInfo.
        let coordDim = dimensionInfo.coordDim.as_deref();
        if stackedDimInfo.is_none()
            && dimTypeIsNotOrdinalAndTime(dimensionInfo)
            // FIXME:
            //  This rule MUST be consistent with `Cartesian2D['getBaseAxis']` and `Polar['getBaseAxis']`
            //  Need refactor - merge them!
            //  See comments in `Cartesian2D['getBaseAxis']` for details.
            && (!allDimTypesAreNotOrdinalAndTime || !matches!(coordDim, Some("x" | "angle")))
            && (stackedCoordDimension.is_none() || stackedCoordDimension == coordDim)
        {
            stackedDimInfo = Some(index);
        }
    }

    if stackedDimInfo.is_some() && !byIndex && stackedByDimInfo.is_none() {
        // "Stack by data index" makes sense only if users provide carefully constructed data - any
        // mismatch or absence of data items can cause incorrect results. By "Stack by data index"
        // is more performant - no hashmap is required.
        // PENDING:
        //  Compatible with previous design, non-category axis ("value"/"log"/"time" axis) can only
        //  stack by index. "Stack by value" will not be supported until concrete requirements arise.
        byIndex = true;
    }

    let mut info = DataCalculationInfo {
        stackedDimension: stackedDimInfo.and_then(|index: usize| dimensionDefineList[index].name.clone()),
        stackedByDimension: stackedByDimInfo.and_then(|index: usize| dimensionDefineList[index].name.clone()),
        isStackedByIndex: byIndex,
        ..DataCalculationInfo::default()
    };

    if let Some(stackedDimInfo) = stackedDimInfo {
        // Use a weird name that not duplicated with other names.
        // Also need to use seriesModel.id as postfix because different
        // series may share same data store. The stack dimension needs to be distinguished.
        let stackResultDimension = Str::from(format!("__\0ecstackresult_{}", seriesModel.id));
        let stackedOverDimension = Str::from(format!("__\0ecstackedover_{}", seriesModel.id));

        // Create inverted index to fast query index by value.
        if let Some(index) = stackedByDimInfo {
            dimensionDefineList[index].createInvertedIndices = true;
        }

        let stackedDimCoordDim = dimensionDefineList[stackedDimInfo].coordDim.clone();
        let stackedDimType = dimensionDefineList[stackedDimInfo].type_;
        let stackedDimCoordIndex =
            dimensionDefineList.iter().filter(|dimensionInfo| dimensionInfo.coordDim == stackedDimCoordDim).count();

        let mut stackedOverDimensionDefine = SeriesDimensionDefine {
            name: Some(stackResultDimension.clone()),
            coordDim: stackedDimCoordDim,
            coordDimIndex: stackedDimCoordIndex,
            type_: stackedDimType,
            isExtraCoord: true,
            isCalculationCoord: true,
            storeDimIndex: dimensionDefineList.len(),
            ..SeriesDimensionDefine::default()
        };

        let mut stackResultDimensionDefine = SeriesDimensionDefine {
            name: Some(stackedOverDimension.clone()),
            // This dimension contains stack base (generally, 0), so do not set it as
            // `stackedDimCoordDim` to avoid extent calculation, consider log scale.
            coordDim: Some(stackedOverDimension.clone()),
            coordDimIndex: stackedDimCoordIndex + 1,
            type_: stackedDimType,
            isExtraCoord: true,
            isCalculationCoord: true,
            storeDimIndex: dimensionDefineList.len() + 1,
            ..SeriesDimensionDefine::default()
        };

        match dimensionsInput {
            DimensionsInput::Schema { schema, store } => {
                if let Some(store) = store {
                    stackedOverDimensionDefine.storeDimIndex =
                        store.ensureCalculationDimension(&stackedOverDimension, stackedDimType);
                    stackResultDimensionDefine.storeDimIndex =
                        store.ensureCalculationDimension(&stackResultDimension, stackedDimType);
                }
                schema.appendCalculationDimension(stackedOverDimensionDefine);
                schema.appendCalculationDimension(stackResultDimensionDefine);
            }
            DimensionsInput::List(list) => {
                list.push(stackedOverDimensionDefine);
                list.push(stackResultDimensionDefine);
            }
        }

        info.stackedOverDimension = Some(stackedOverDimension);
        info.stackResultDimension = Some(stackResultDimension);
    }

    info
}

pub fn isDimensionStacked(data: &SeriesData, stackedDim: &str) -> bool {
    // Each single series only maps to one pair of axis. So we do not need to
    // check stackByDim, whatever stacked by a dimension or stacked by index.
    data.getCalculationInfo().stackedDimension.as_deref() == Some(stackedDim)
}

pub fn getStackedDimension(data: &SeriesData, targetDim: &Str) -> Str {
    if isDimensionStacked(data, targetDim) {
        data.getCalculationInfo().stackResultDimension.clone().unwrap_or_default()
    } else {
        targetDim.clone()
    }
}

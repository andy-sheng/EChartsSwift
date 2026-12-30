// Ported from echarts/src/chart/helper/createSeriesData.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{Object, Str, Value};

use crate::core::coordinateSystem::CoordinateSystemManager;
use crate::data::helper::createDimensions::{
    prepareSeriesDataSchema, CoordDimensionDefinition, PrepareSeriesDataSchemaParams,
};
use crate::data::helper::dataStackHelper::{enableDataStack, DimensionsInput};
use crate::data::helper::dimensionHelper::getDimensionTypeByAxis;
use crate::data::helper::sourceHelper::makeSeriesEncodeForAxisCoordSys;
use crate::data::{createSourceFromSeriesDataOption, DimValueGetter, SeriesData, SeriesDimensionDefine, Source};
use crate::model::referHelper::{getCoordSysInfoBySeries, SeriesModelCoordSysInfo};
use crate::model::SeriesModel;
use crate::util::model::getDataItemValue;
use crate::util::types::SourceFormat;

/// Makes the default encode from the source and the number of dimensions.
pub type EncodeDefaulter<'a> = &'a dyn Fn(&Source, usize) -> Object;

#[derive(Default)]
pub enum UseEncodeDefaulter<'a> {
    #[default]
    No,
    /// `true` in upstream
    Yes,
    Func(EncodeDefaulter<'a>),
}

#[derive(Default)]
pub struct CreateSeriesDataOpt<'a> {
    pub generateCoord: Option<Str>,
    pub useEncodeDefaulter: UseEncodeDefaulter<'a>,
    // By default: auto. If `true`, create inverted indices for all ordinal dimension on coordSys.
    pub createInvertedIndices: bool,
}

fn getCoordSysDimDefs(
    seriesModel: &SeriesModel, coordSysInfo: Option<&SeriesModelCoordSysInfo>,
) -> Vec<CoordDimensionDefinition> {
    if let Some(coordSysInfo) = coordSysInfo {
        let define = |dim: &Str| CoordDimensionDefinition {
            name: dim.clone(),
            type_: coordSysInfo.axis(dim).map(|axisModel| getDimensionTypeByAxis(&axisModel.get("type").to_js_string())),
            ..CoordDimensionDefinition::default()
        };
        return coordSysInfo.coordSysDims.iter().map(define).collect();
    }

    // Get dimensions from registered coordinate system
    let registeredCoordSys = seriesModel.get("coordinateSystem").as_str().and_then(CoordinateSystemManager::get);
    let (dimensions, types) = registeredCoordSys
        .map_or((&["x", "y"][..], &[][..]), |coordSys| (coordSys.dimensions, coordSys.dimensionTypes));
    let define = |dim: &&'static str| CoordDimensionDefinition {
        type_: types.iter().find(|(name, _)| name == dim).map(|(_, type_)| *type_),
        ..CoordDimensionDefinition::from(*dim)
    };
    dimensions.iter().map(define).collect()
}

fn injectOrdinalMeta(
    dimInfoList: &mut [SeriesDimensionDefine], createInvertedIndices: bool,
    coordSysInfo: Option<&SeriesModelCoordSysInfo>,
) -> Option<usize> {
    let coordSysInfo = coordSysInfo?;
    let mut firstCategoryDimIndex = None;
    let mut hasNameEncode = false;
    for (dimIndex, dimInfo) in dimInfoList.iter_mut().enumerate() {
        let categoryAxisModel = dimInfo.coordDim.as_ref().and_then(|coordDim| coordSysInfo.categoryAxis(coordDim));
        if let Some(categoryAxisModel) = categoryAxisModel {
            firstCategoryDimIndex.get_or_insert(dimIndex);
            dimInfo.ordinalMeta = categoryAxisModel.getOrdinalMeta();
            if createInvertedIndices {
                dimInfo.createInvertedIndices = true;
            }
        }
        if !dimInfo.otherDims.at("itemName").is_nullish() {
            hasNameEncode = true;
        }
    }
    if let (false, Some(firstCategoryDimIndex)) = (hasNameEncode, firstCategoryDimIndex) {
        dimInfoList[firstCategoryDimIndex].otherDims.set("itemName", 0.0);
    }
    firstCategoryDimIndex
}

/// Caution: there are side effects to `sourceManager` in this method.
/// Should better only be called in `Series['getInitialData']`.
pub fn createSeriesData(
    sourceRaw: Option<&Value>, seriesModel: &Rc<SeriesModel>, opt: CreateSeriesDataOpt,
) -> Rc<SeriesData> {
    let sourceManager = seriesModel.getSourceManager();
    let source = match sourceRaw {
        Some(sourceRaw) => createSourceFromSeriesDataOption(sourceRaw),
        None => seriesModel.getSource(),
    };
    // Is series.data. not dataset.
    let isOriginalSource = sourceRaw.is_some() || source.sourceFormat == SourceFormat::Original;

    let coordSysInfo = getCoordSysInfoBySeries(seriesModel);
    let coordSysDimDefs = getCoordSysDimDefs(seriesModel, coordSysInfo.as_ref());

    let forAxisCoordSys = |source: &Source, _: usize| makeSeriesEncodeForAxisCoordSys(&coordSysDimDefs, seriesModel, source);
    let encodeDefaulter: Option<EncodeDefaulter> = match opt.useEncodeDefaulter {
        UseEncodeDefaulter::Func(encodeDefaulter) => Some(encodeDefaulter),
        UseEncodeDefaulter::Yes => Some(&forAxisCoordSys),
        UseEncodeDefaulter::No => None,
    };
    let createDimensionOptions = PrepareSeriesDataSchemaParams {
        coordDimensions: coordSysDimDefs.clone(),
        generateCoord: opt.generateCoord,
        encodeDefine: seriesModel.getEncode(),
        encodeDefaulter,
        canOmitUnusedDimensions: !isOriginalSource,
        ..PrepareSeriesDataSchemaParams::default()
    };
    let mut schema = prepareSeriesDataSchema(&source, createDimensionOptions);
    let firstCategoryDimIndex =
        injectOrdinalMeta(&mut schema.dimensions, opt.createInvertedIndices, coordSysInfo.as_ref());

    let store = (!isOriginalSource).then(|| sourceManager.getSharedDataStore(&schema));

    let dimensionsInput = DimensionsInput::Schema { schema: &mut schema, store: store.as_deref() };
    let stackCalculationInfo = enableDataStack(seriesModel, dimensionsInput, None, false);

    let data = SeriesData::new(schema, Rc::downgrade(seriesModel));
    data.setCalculationInfo(|info| *info = stackCalculationInfo);

    // This serves this case:
    //  var echarts_option = {
    //      xAxis: { data: ['a', 'b', 'c'] },
    //      yAxis: {}
    //      series: { data: [555, 666, 777] }
    //  };
    // The `series.data` is completed to:
    //  [[0, 555], [1, 666], [2, 777]]
    let dimValueGetter = firstCategoryDimIndex.filter(|_| isNeedCompleteOrdinalData(&source)).map(|firstCategoryDimIndex| {
        // Use dataIndex as ordinal value in categoryAxis
        let getter: DimValueGetter = Rc::new(move |_, _, dataIndex, dimIndex| {
            (dimIndex == firstCategoryDimIndex).then(|| Value::Num(dataIndex as f64))
        });
        getter
    });

    data.hasItemOption.set(false);
    match store {
        // Try to reuse the data store in sourceManager if using dataset.
        Some(store) => data.initData(store, Vec::new(), dimValueGetter),
        None => data.initData(source, Vec::new(), dimValueGetter),
    }

    Rc::new(data)
}

fn isNeedCompleteOrdinalData(source: &Source) -> bool {
    source.sourceFormat == SourceFormat::Original && {
        let data = source.data.borrow();
        let sampleItem = firstDataNotNull(data.as_array().unwrap_or(&[]));
        !getDataItemValue(sampleItem).is_array()
    }
}

fn firstDataNotNull(arr: &[Value]) -> &Value {
    arr.iter().find(|item| !item.is_nullish()).unwrap_or(jsvalue::undefined())
}

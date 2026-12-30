// Ported from echarts/src/data/helper/transform.ts — keep in sync with upstream

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{obj, Str, Value};

use super::dataProvider::{getRawSourceValue, DefaultDataProvider};
use super::dataValueHelper::parseDataValue;
use crate::data::{createSource, detectSourceFormat, Source, SourceMetaRawOption};
use crate::util::log::{log, makePrintable};
use crate::util::model::normalizeToArray;
use crate::util::types::{DimensionType, SeriesLayoutBy, SourceFormat};

/// It returns `{data, dimensions}` or a list of them.
///
/// `data`: array rows or object rows.
///
/// `dimensions`: A `transform` can optionally return a dimensions definition.
/// The rule:
/// If this `transform result` have different dimensions from the upstream, it should return
/// a new dimension definition. For example, this transform inherit the upstream data totally
/// but add a extra dimension.
/// Otherwise, do not need to return that dimension definition. echarts will inherit dimension
/// definition from the upstream.
///
/// An error stops the transform, and the dataset has no data then. (upstream throws it)
pub type ExternalDataTransform = Rc<dyn Fn(&ExternalDataTransformParam) -> Result<Value, String>>;

pub struct ExternalDataTransformParam {
    pub upstreamList: Vec<Rc<ExternalSource>>,
    pub config: Value,
}

impl ExternalDataTransformParam {
    /// This is the first source in upstreamList. In most cases,
    /// there is only one upstream source.
    pub fn upstream(&self) -> &ExternalSource {
        &self.upstreamList[0]
    }

    /// The parameter as an object for a function of a host, with the names of upstream
    pub fn toValue(&self) -> Value {
        let upstreamList: Vec<Value> = self.upstreamList.iter().map(|source| source.toValue()).collect();
        obj! { upstream: upstreamList[0].clone(), upstreamList: upstreamList, config: self.config.clone() }.into()
    }
}

#[derive(Debug, Clone)]
pub struct ExternalDimensionDefinition {
    // Mandatory
    pub index: usize,
    pub name: Option<Str>,
    pub displayName: Option<Str>,
}

impl ExternalDimensionDefinition {
    fn toValue(&self) -> Value {
        let mut info = obj! { index: self.index };
        for (key, value) in [("name", &self.name), ("displayName", &self.displayName)] {
            if let Some(value) = value {
                info.set(key, value.clone());
            }
        }
        info.into()
    }
}

/// This structure will be exposed to users.
///
/// "source header count" is not provided to transform, because it's complicated to manage
/// header and dimensions definition in each transform. Source headers are all normalized to
/// dimensions definitions in transforms and their downstreams.
///
/// (upstream only allows a built-in transform to call `getRawData` and `getRawDataItem`, because it could change the data
/// of the option. Nothing can do that here. `cloneRawData` is `getRawData` for the same reason.)
pub struct ExternalSource {
    _source: Rc<Source>,
    _provider: DefaultDataProvider,
    _dimensions: Vec<ExternalDimensionDefinition>,
    _dimsByName: HashMap<Str, usize>,
}

impl ExternalSource {
    /// The source with its methods, for `ExternalDataTransformParam::toValue`
    fn toValue(self: &Rc<Self>) -> Value {
        let method = |call: fn(&ExternalSource, &[Value]) -> Value| {
            let this = self.clone();
            Value::func(move |args| call(&this, args))
        };
        fn index(args: &[Value], position: usize) -> Option<usize> {
            args.get(position).map(Value::to_number).filter(|index| *index >= 0.0).map(|index| index as usize)
        }
        let rawData = |this: &ExternalSource, _: &[Value]| {
            this.getRawData().unwrap_or_else(|error| {
                log(&error);
                Value::Undefined
            })
        };
        let retrieveValueFromItem = |this: &ExternalSource, args: &[Value]| match (args.first(), index(args, 1)) {
            (Some(dataItem), Some(dimIndex)) => this.retrieveValueFromItem(dataItem, dimIndex),
            _ => Value::Undefined,
        };
        obj! {
            sourceFormat: self.sourceFormat().as_str(),
            getRawData: method(rawData),
            getRawDataItem: method(|this, args| index(args, 0).map(|index| this.getRawDataItem(index)).into()),
            cloneRawData: method(rawData),
            getDimensionInfo: method(|this, args| {
                args.first().and_then(|dim| this.getDimensionInfo(dim)).map(ExternalDimensionDefinition::toValue).into()
            }),
            cloneAllDimensionInfo: method(|this, _| this.cloneAllDimensionInfo()),
            count: method(|this, _| this.count().into()),
            retrieveValue: method(|this, args| match (index(args, 0), index(args, 1)) {
                (Some(dataIndex), Some(dimIndex)) => this.retrieveValue(dataIndex, dimIndex),
                _ => Value::Undefined,
            }),
            retrieveValueFromItem: method(retrieveValueFromItem),
            convertValue: method(|_, args| {
                let [rawVal, dimInfo] = [0, 1].map(|index| args.get(index).unwrap_or(&Value::Undefined));
                parseDataValue(rawVal, DimensionType::parse(dimInfo.get("type")))
            }),
        }
        .into()
    }

    pub fn sourceFormat(&self) -> SourceFormat {
        self._source.sourceFormat
    }

    /// An error if the data is not a list of rows
    pub fn getRawData(&self) -> Result<Value, String> {
        let sourceFormat = self.sourceFormat();
        if !isSupportedSourceFormat(sourceFormat) {
            return Err(format!("`getRawData` is not supported in source format {}", sourceFormat.as_str()));
        }
        Ok(self._source.data.borrow().clone())
    }

    pub fn getRawDataItem(&self, dataIndex: usize) -> Value {
        self._provider.getItem(dataIndex)
    }

    /// @return If dimension not found, return null/undefined.
    pub fn getDimensionInfo(&self, dim: &Value) -> Option<&ExternalDimensionDefinition> {
        if dim.is_nullish() {
            return None;
        }
        // Keep the same logic as `List::getDimension` did.
        let byName = match dim {
            Value::Num(_) => None,
            dim => self._dimsByName.get(&*dim.to_js_string()),
        };
        let index = byName.copied().or_else(|| {
            // If being a number-like string but not being defined a dimension name.
            Some(dim.to_number()).filter(|index| index.fract() == 0.0 && *index >= 0.0).map(|index| index as usize)
        });
        self._dimensions.get(index?)
    }

    /// dimensions defined if and only if either:
    /// (a) dataset.dimensions are declared.
    /// (b) dataset data include dimensions definitions in data (detected or via specified `sourceHeader`).
    /// If dimensions are defined, `dimensionInfoAll` is corresponding to
    /// the defined dimensions.
    /// Otherwise, `dimensionInfoAll` is determined by data columns.
    /// @return Always return an array (even empty array). An item is `{index, name, displayName}`.
    pub fn cloneAllDimensionInfo(&self) -> Value {
        self._dimensions.iter().map(ExternalDimensionDefinition::toValue).collect::<Vec<_>>().into()
    }

    pub fn count(&self) -> usize {
        self._provider.count()
    }

    /// Only support by dimension index.
    /// No need to support by dimension name in transform function,
    /// because transform function is not case-specific, no need to use name literally.
    pub fn retrieveValue(&self, dataIndex: usize, dimIndex: usize) -> Value {
        self.retrieveValueFromItem(&self.getRawDataItem(dataIndex), dimIndex)
    }

    pub fn retrieveValueFromItem(&self, dataItem: &Value, dimIndex: usize) -> Value {
        match self._dimensions.get(dimIndex) {
            Some(dimDef) if !dataItem.is_nullish() => {
                getRawSourceValue(self.sourceFormat(), dataItem, Some(dimIndex), dimDef.name.as_deref())
            }
            _ => Value::Undefined,
        }
    }
}

fn createExternalSource(internalSource: &Rc<Source>) -> Result<Rc<ExternalSource>, String> {
    if internalSource.seriesLayoutBy != SeriesLayoutBy::Column {
        // For the logic simplicity in transformer, only 'culumn' is
        // supported in data transform. Otherwise, the `dimensionsDefine`
        // might be detected by 'row', which probably confuses users.
        return Err("`seriesLayoutBy` of upstream dataset can only be \"column\" in data transform.".into());
    }

    // [MEMO]
    // Create a new dimensions structure for exposing.
    // Do not expose all dimension info to users directly.
    // Because the dimension is probably auto detected from data and not might reliable.
    // Should not lead the transformers to think that is reliable and return it.
    // See [DIMENSION_INHERIT_RULE] in `sourceManager.ts`.
    let mut dimensions = Vec::new();
    let mut dimsByName = HashMap::new();

    if let Some(dimsDef) = &internalSource.dimensionsDefine {
        for (idx, dimDef) in dimsDef.iter().enumerate() {
            dimensions.push(ExternalDimensionDefinition {
                index: idx,
                name: dimDef.name.clone(),
                displayName: dimDef.displayName.clone(),
            });
            // Users probably do not specify dimension name. For simplicity, data transform
            // does not generate dimension name.
            if let Some(name) = &dimDef.name {
                // Dimension name should not be duplicated.
                // For simplicity, data transform forbids name duplication, do not generate
                // new name like module `completeDimensions.ts` did, but just tell users.
                if dimsByName.insert(name.clone(), idx).is_some() {
                    return Err(format!("dimension name \"{name}\" duplicated."));
                }
            }
        }
    }
    // If dimension definitions are not defined and can not be detected.
    // e.g., pure data `[[11, 22], ...]`.
    else {
        for i in 0..internalSource.dimensionsDetectedCount.unwrap_or(0) {
            // Do not generete name or anything others. The consequence process in
            // `transform` or `series` probably have there own name generation strategry.
            dimensions.push(ExternalDimensionDefinition { index: i, name: None, displayName: None });
        }
    }

    Ok(Rc::new(ExternalSource {
        _provider: DefaultDataProvider::new(internalSource.clone(), dimensions.len()),
        _source: internalSource.clone(),
        _dimensions: dimensions,
        _dimsByName: dimsByName,
    }))
}

thread_local! {
    static externalTransformMap: RefCell<HashMap<Str, ExternalDataTransform>> = RefCell::default();
}

/// @param type Must include namespace like: 'ecStat:regression'
pub fn registerExternalTransform(
    type_: &str,
    transform: impl Fn(&ExternalDataTransformParam) -> Result<Value, String> + 'static,
) {
    if type_.is_empty() {
        return log("Must have a `type` when `registerTransform`.");
    }
    let (namespace, name) = match type_.split_once(':') {
        Some((namespace, name)) if !name.contains(':') => (namespace, name),
        _ => return log("Name must include namespace like \"ns:regression\"."),
    };
    // Namespace 'echarts:xxx' is official namespace, where the transforms should
    // be called directly via 'xxx' rather than 'echarts:xxx'.
    let type_ = if namespace == "echarts" { name } else { type_ };
    externalTransformMap.with_borrow_mut(|map| map.insert(Str::new(type_), Rc::new(transform)));
}

/// @param rawTransOption `{type, config, print}` or a pipe of them.
///        `print`: Print the result via `log` when transform performed.
pub fn applyDataTransform(
    rawTransOption: &Value,
    mut sourceList: Vec<Rc<Source>>,
    datasetIndex: usize,
) -> Result<Vec<Rc<Source>>, String> {
    let pipedTransOption = normalizeToArray(rawTransOption);
    let pipeLen = pipedTransOption.len();

    if pipeLen == 0 {
        return Err("If `transform` declared, it should at least contain one transform.".into());
    }

    for (i, transOption) in pipedTransOption.iter().enumerate() {
        let pipeIndex = (pipeLen > 1).then_some(i);
        sourceList = applySingleDataTransform(transOption, &sourceList, datasetIndex, pipeIndex)?;
        // piped transform only support single input, except the fist one.
        // piped transform only support single output, except the last one.
        // (upstream means to cut the list to one source here with `Math.max`, which keeps all of them.)
    }

    Ok(sourceList)
}

fn applySingleDataTransform(
    transOption: &Value,
    upSourceList: &[Rc<Source>],
    datasetIndex: usize,
    // If `pipeIndex` is null/undefined, no piped transform.
    pipeIndex: Option<usize>,
) -> Result<Vec<Rc<Source>>, String> {
    let Some(firstUpSource) = upSourceList.first() else {
        return Err("Must have at least one upstream dataset.".into());
    };
    if !transOption.is_object() {
        let transOption = makePrintable(std::slice::from_ref(transOption));
        return Err(format!("transform declaration must be an object rather than {transOption}."));
    }

    let transType = transOption.get("type").to_js_string();
    let externalTransform = externalTransformMap.with_borrow(|map| map.get(&*transType).cloned());
    let externalTransform =
        externalTransform.ok_or_else(|| format!("Can not find transform on type \"{transType}\"."))?;

    // Prepare source
    let extUpSourceList: Result<Vec<_>, _> = upSourceList.iter().map(createExternalSource).collect();

    let resultList = normalizeToArray(&externalTransform(&ExternalDataTransformParam {
        upstreamList: extUpSourceList?,
        config: transOption.get("config").clone(),
    })?);

    if transOption.get("print").truthy() {
        let pipeIndexStr = pipeIndex.map_or(String::new(), |pipeIndex| format!(" === pipe index: {pipeIndex}"));
        let print = |extSource: &Value| {
            [
                format!("=== dataset index: {datasetIndex}{pipeIndexStr} ==="),
                "- transform result data:".into(),
                makePrintable(&[extSource.get("data").clone()]),
                "- transform result dimensions:".into(),
                makePrintable(&[extSource.get("dimensions").clone()]),
            ]
            .join("\n")
        };
        log(&resultList.iter().map(print).collect::<Vec<_>>().join("\n"));
    }

    let toSource = |(resultIndex, result): (usize, &Value)| {
        let Some(result) = result.as_object() else {
            return Err("A transform should not return some empty results.".to_string());
        };

        let mut data = result.at("data").clone();
        if !data.truthy() {
            return Err("Transform result data should be not be null or undefined".into());
        }

        let sourceFormat = detectSourceFormat(&data);
        if !isSupportedSourceFormat(sourceFormat) {
            return Err("Transform result data should be array rows or object rows.".into());
        }

        // Intuitively, the end users known the content of the original `dataset.source`,
        // calucating the transform result in mind.
        // Suppose the original `dataset.source` is:
        // ```js
        // [
        //     ['product', '2012', '2013', '2014', '2015'],
        //     ['AAA', 41.1, 30.4, 65.1, 53.3],
        //     ['BBB', 86.5, 92.1, 85.7, 83.1],
        //     ['CCC', 24.1, 67.2, 79.5, 86.4]
        // ]
        // ```
        // The dimension info have to be detected from the source data.
        // Some of the transformers (like filter, sort) will follow the dimension info
        // of upstream, while others use new dimensions (like aggregate).
        // Transformer can output a field `dimensions` to define the its own output dimensions.
        // We also allow transformers to ignore the output `dimensions` field, and
        // inherit the upstream dimensions definition. It can reduce the burden of handling
        // dimensions in transformers.
        //
        // See also [DIMENSION_INHERIT_RULE] in `sourceManager.ts`.
        let resultMetaRawOption = if resultIndex == 0
            // If transformer returns `dimensions`, it means that the transformer has different
            // dimensions definitions. We do not inherit anything from upstream.
            && !result.at("dimensions").truthy()
        {
            let startIndex = firstUpSource.startIndex;
            // We copy the header of upstream to the result, because:
            // (1) The returned data always does not contain header line and can not be used
            // as dimension-detection. In this case we can not use "detected dimensions" of
            // upstream directly, because it might be detected based on different `seriesLayoutBy`.
            // (2) We should support that the series read the upstream source in `seriesLayoutBy: 'row'`.
            // So the original detected header should be add to the result, otherwise they can not be read.
            if startIndex > 0 {
                let upData = firstUpSource.data.borrow();
                let header = upData.as_array().unwrap_or(&[]).iter().take(startIndex);
                data = header.chain(data.as_array().unwrap_or(&[])).cloned().collect::<Vec<_>>().into();
            }

            SourceMetaRawOption {
                seriesLayoutBy: "column".into(),
                sourceHeader: startIndex.into(),
                // (upstream throws an error if the upstream dataset has been made by `fromTransformResult`.)
                dimensions: firstUpSource.metaRawOption.as_ref().map_or(Value::Undefined, |meta| meta.dimensions.clone()),
            }
        } else {
            SourceMetaRawOption {
                seriesLayoutBy: "column".into(),
                sourceHeader: 0.into(),
                dimensions: result.at("dimensions").clone(),
            }
        };

        Ok(createSource(&data, resultMetaRawOption, None))
    };
    resultList.iter().enumerate().map(toSource).collect()
}

fn isSupportedSourceFormat(sourceFormat: SourceFormat) -> bool {
    matches!(sourceFormat, SourceFormat::ArrayRows | SourceFormat::ObjectRows)
}

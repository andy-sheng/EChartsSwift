// Ported from echarts/src/component/toolbox/feature/DataView.ts — keep in sync with upstream
//! The elements of the page are the host's, see `platform::DataView`.

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{num_to_string, obj, str_to_number, Object, Str, Value};
use zrender::core::platform;

use crate::component::toolbox::featureManager::{ToolboxFeature, ToolboxFeatureHooks};
use crate::coord::cartesian::cartesianAxisHelper::getCartesianAxisHashKey;
use crate::coord::Axis;
use crate::core::{registerAction, ActionInfo, Api};
use crate::model::{GlobalModel, SeriesModel};
use crate::visual::tokens;

/// upstream: `new Array(60).join('-')`
const BLOCK_SPLITER: &str = "-----------------------------------------------------------";
const ITEM_SPLITER: char = '\t';

struct SeriesGroupMeta {
    axisDim: Str,
    axisIndex: usize,
}

struct SeriesGroup {
    series: Vec<Rc<SeriesModel>>,
    categoryAxis: Rc<Axis>,
    valueAxis: Rc<Axis>,
}

struct GroupSeriesResult {
    seriesGroupByCategoryAxis: Vec<(String, SeriesGroup)>,
    other: Vec<Rc<SeriesModel>>,
    meta: Vec<SeriesGroupMeta>,
}

/// Group series into two types
///  1. on category axis, like line, bar
///  2. others, like scatter, pie
fn groupSeries(ecModel: &GlobalModel) -> GroupSeriesResult {
    let mut seriesGroupByCategoryAxis: Vec<(String, SeriesGroup)> = Vec::new();
    let mut otherSeries = Vec::new();
    let mut meta = Vec::new();
    ecModel.eachRawSeries(|seriesModel, _| {
        let coordSys = seriesModel.coordinateSystem();
        let coordSys = coordSys.filter(|coordSys| ["cartesian2d", "polar"].contains(&coordSys.type_()));

        // TODO: TYPE Consider polar? Include polar may increase unnecessary bundle size.
        let axes = coordSys.and_then(|coordSys| {
            let baseAxis = coordSys.getBaseAxis().filter(|baseAxis| baseAxis.type_ == "category")?;
            let valueAxis = coordSys.getOtherAxis(&baseAxis)?;
            Some((baseAxis, valueAxis))
        });
        let Some((baseAxis, valueAxis)) = axes else {
            otherSeries.push(seriesModel.clone());
            return;
        };
        let key = getCartesianAxisHashKey(&baseAxis);
        let at = seriesGroupByCategoryAxis.iter().position(|(known, _)| *known == key).unwrap_or_else(|| {
            meta.push(SeriesGroupMeta { axisDim: baseAxis.dim.clone(), axisIndex: baseAxis.index.get() });
            let group = SeriesGroup { categoryAxis: baseAxis, valueAxis, series: Vec::new() };
            seriesGroupByCategoryAxis.push((key, group));
            seriesGroupByCategoryAxis.len() - 1
        });
        seriesGroupByCategoryAxis[at].1.series.push(seriesModel.clone());
    });

    GroupSeriesResult { seriesGroupByCategoryAxis, other: otherSeries, meta }
}

fn joinBlocks(blocks: &[String]) -> String {
    blocks.join(&format!("\n\n{BLOCK_SPLITER}\n\n"))
}

/// `[].join(ITEM_SPLITER)`
fn joinItems(items: impl IntoIterator<Item = String>) -> String {
    items.into_iter().collect::<Vec<_>>().join("\t")
}

/// Assemble content of series on cateogory axis
/// @inner
fn assembleSeriesWithCategoryAxis(groups: &[(String, SeriesGroup)]) -> String {
    let mut tables = Vec::new();
    for (_key, group) in groups {
        let valueAxisDim = &group.valueAxis.dim;

        let headers = std::iter::once(" ".to_string()).chain(group.series.iter().map(|series| series.name().to_string()));
        let categories = group.categoryAxis.model().getCategories().unwrap_or_default();
        let columns: Vec<Vec<f64>> = group
            .series
            .iter()
            .map(|series| {
                let rawData = series.getRawData();
                let mut column = Vec::new();
                match rawData.mapDimension(valueAxisDim) {
                    Some(dim) => rawData.each(&[dim], |val, _| column.push(val[0])),
                    None => column.extend((0..rawData.count()).map(|idx| idx as f64)),
                }
                column
            })
            .collect();
        // Assemble table content
        let mut lines = vec![joinItems(headers)];
        for (i, category) in categories.iter().enumerate() {
            let category = if category.is_nullish() { String::new() } else { category.to_js_string() };
            let vals = columns.iter().map(|column| column.get(i).map_or_else(String::new, |val| num_to_string(*val)));
            lines.push(joinItems(std::iter::once(category).chain(vals)));
        }
        tables.push(lines.join("\n"));
    }
    joinBlocks(&tables)
}

/// Assemble content of other series
fn assembleOtherSeries(series: &[Rc<SeriesModel>]) -> String {
    let blocks: Vec<String> = series
        .iter()
        .map(|series| {
            let data = series.getRawData();
            let mut lines = vec![series.name().to_string()];
            data.each(&data.dimensions, |vals, dataIndex| {
                let name = data.getName(dataIndex);
                let vals = joinItems(vals.iter().map(|val| num_to_string(*val)));
                lines.push(if name.is_empty() { vals } else { format!("{name}{ITEM_SPLITER}{vals}") });
            });
            lines.join("\n")
        })
        .collect();
    joinBlocks(&blocks)
}

fn getContentFromModel(ecModel: &GlobalModel) -> (String, Vec<SeriesGroupMeta>) {
    let result = groupSeries(ecModel);

    let mut value =
        vec![assembleSeriesWithCategoryAxis(&result.seriesGroupByCategoryAxis), assembleOtherSeries(&result.other)];
    value.retain(|str| !trim(str).is_empty());

    (joinBlocks(&value), result.meta)
}

/// Also what `\s` matches
fn trim(str: &str) -> &str {
    str.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

/// `text.split(/[separator]+/g)`
fn splitByRuns(text: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(separator) {
        parts.push(&rest[..at]);
        rest = rest[at..].trim_start_matches(separator);
    }
    parts.push(rest);
    parts
}

/// If a block is tsv format
fn isTSVFormat(block: &str) -> bool {
    // Simple method to find out if a block is tsv format
    let firstLine = match block.find('\n') {
        Some(at) => &block[..at],
        // `slice(0, -1)`
        None => block.char_indices().next_back().map_or("", |(last, _)| &block[..last]),
    };
    firstLine.contains(ITEM_SPLITER)
}

/// `array[index] = value`
fn setAt(array: &mut Vec<Value>, index: usize, value: Value) {
    if array.len() <= index {
        array.resize(index + 1, Value::Undefined);
    }
    array[index] = value;
}

/// @return The series and the categories
fn parseTSVContents(tsv: &str) -> (Vec<Value>, Vec<Value>) {
    let tsvLines = splitByRuns(tsv, '\n');
    let headers = splitByRuns(trim(tsvLines[0]), ITEM_SPLITER);

    let mut categories: Vec<Value> = Vec::new();
    let mut series: Vec<Vec<Value>> = vec![Vec::new(); headers.len()];
    for (i, line) in tsvLines[1..].iter().enumerate() {
        let items = splitByRuns(trim(line), ITEM_SPLITER);
        categories.push(Value::str(items[0]));
        for (series, item) in series.iter_mut().zip(&items[1..]) {
            setAt(series, i, Value::str(item));
        }
    }
    let series = headers.iter().zip(series).map(|(name, data)| obj! { name: Value::str(name), data: data }.into());
    (series.collect(), categories)
}

fn parseListContents(str: &str) -> Object {
    let lines = splitByRuns(str, '\n');
    let seriesName = trim(lines[0]);

    let mut data: Vec<Value> = Vec::new();
    for (i, line) in lines[1..].iter().enumerate() {
        // if line is empty, ignore it.
        // there is a case that a user forgot to delete `\n`.
        let line = trim(line);
        if line.is_empty() {
            continue;
        }
        let mut items = splitByRuns(line, ITEM_SPLITER);

        // First item is name
        let name = str_to_number(items[0]).is_nan().then(|| items.remove(0));
        let mut value: Vec<Value> = items.iter().map(|item| str_to_number(item).into()).collect();
        let value = if value.len() == 1 { value.remove(0) } else { value.into() };
        let item = match name {
            Some(name) => obj! { name: Value::str(name), value: value }.into(),
            None => value,
        };
        setAt(&mut data, i, item);
    }

    obj! { name: Value::str(seriesName), data: data }
}

/// `str.split(new RegExp('\n*' + BLOCK_SPLITER + '\n*', 'g'))`
fn splitBlocks(str: &str) -> Vec<&str> {
    let mut blocks = Vec::new();
    let mut rest = str;
    while let Some(at) = rest.find(BLOCK_SPLITER) {
        blocks.push(rest[..at].trim_end_matches('\n'));
        rest = rest[at + BLOCK_SPLITER.len()..].trim_start_matches('\n');
    }
    blocks.push(rest);
    blocks
}

fn parseContents(str: &str, blockMetaList: &[SeriesGroupMeta]) -> Result<Object, &'static str> {
    let mut newOption = Object::new();
    let mut newSeries: Vec<Value> = Vec::new();
    newOption.set("series", Value::Null);
    for (idx, block) in splitBlocks(str).into_iter().enumerate() {
        if isTSVFormat(block) {
            let (series, categories) = parseTSVContents(block);
            // (Reading the dimension of a missing one throws in upstream.)
            let blockMeta = blockMetaList.get(idx).ok_or("a table without an axis")?;
            let axisKey = format!("{}Axis", blockMeta.axisDim);

            let mut axes = newOption.at(&axisKey).as_array().map(<[Value]>::to_vec).unwrap_or_default();
            setAt(&mut axes, blockMeta.axisIndex, obj! { data: categories }.into());
            newOption.set(axisKey, axes);
            newSeries.extend(series);
        } else {
            newSeries.push(parseListContents(block).into());
        }
    }
    newOption.set("series", newSeries);
    Ok(newOption)
}

#[derive(Default)]
pub struct DataViewFeature {
    _dom: Rc<RefCell<Option<Rc<platform::DataView>>>>,
}

impl ToolboxFeatureHooks for DataViewFeature {
    fn onclick(&self, this: &Rc<ToolboxFeature>, ecModel: &Rc<GlobalModel>, api: &Api, _type: &Str) {
        // FIXME: better way?
        {
            let api = Rc::downgrade(api);
            platform::setTimeout(
                move || {
                    if let Some(api) = api.upgrade() {
                        api.dispatchAction(obj! { type: "hideTip" }.into());
                    }
                },
                0.0,
            );
        }

        let Some(model) = this.model() else { return };
        if let Some(dom) = self._dom.take() {
            platform::hideDataView(&dom);
        }

        let lang = model.get("lang");
        let text = |value: &Value| if value.is_nullish() { String::new() } else { value.to_js_string() };

        let optionToContent = model.get("optionToContent");
        let contentToOption = model.get("contentToOption");
        let (value, blockMetaList) = getContentFromModel(ecModel);
        let content = match optionToContent.as_func() {
            // TODO: `optionToContent` that returns an element of the page
            Some(optionToContent) => platform::DataViewContent::Html(
                (optionToContent.0)(&[api.getModel().getOption()]).as_str().unwrap_or_default().into(),
            ),
            // Use default textarea
            None => platform::DataViewContent::Text(value),
        };

        let onRefresh = {
            let api = Rc::downgrade(api);
            move |content: &str| {
                let Some(api) = api.upgrade() else { return };
                if contentToOption.is_nullish() != optionToContent.is_nullish() {
                    platform::log(
                        "It seems you have just provided one of `contentToOption` and `optionToContent` functions but missed the other one. Data change is ignored.",
                    );
                    return;
                }

                let newOption = match contentToOption.as_func() {
                    // (Upstream passes the element that shows the content, a host passes what the user has left in it.)
                    Some(contentToOption) => {
                        (contentToOption.0)(&[Value::str(content), api.getModel().getOption()])
                    }
                    None => match parseContents(content, &blockMetaList) {
                        Ok(newOption) => newOption.into(),
                        Err(e) => {
                            platform::log(&format!("Data view format error {e}"));
                            return;
                        }
                    },
                };
                if newOption.truthy() {
                    api.dispatchAction(obj! { type: "changeDataView", newOption: newOption }.into());
                }
            }
        };

        let current = self._dom.clone();
        let dom = Rc::new(platform::DataView {
            zr: api.getZr(),
            title: text(&lang.at(0).clone().or_falsy(model.get("title"))),
            content,
            readOnly: model.get("readOnly").truthy(),
            closeText: text(lang.at(1)),
            refreshText: text(lang.at(2)),
            backgroundColor: model.get("backgroundColor").or_falsy(tokens::color::neutral00),
            textColor: model.get("textColor"),
            textareaColor: model.get("textareaColor"),
            textareaBorderColor: model.get("textareaBorderColor"),
            buttonColor: model.get("buttonColor"),
            buttonTextColor: model.get("buttonTextColor"),
            onRefresh: Box::new(onRefresh),
            onClose: Box::new(move |dom| {
                platform::hideDataView(dom);
                current.take();
            }),
        });

        platform::showDataView(&dom);
        self._dom.replace(Some(dom));
    }

    fn dispose(&self, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        if let Some(dom) = self._dom.take() {
            platform::hideDataView(&dom);
        }
    }
}

impl DataViewFeature {
    pub fn getDefaultOption(ecModel: &GlobalModel) -> Object {
        obj! {
            show: true,
            readOnly: false,
            optionToContent: Value::Null,
            contentToOption: Value::Null,

            icon: "M17.5,17.3H33 M17.5,17.3H33 M45.4,29.5h-28 M11.5,2v56H51V14.8L38.4,2H11.5z M38.4,2.2v12.7H51 M45.4,41.7h-28",
            title: ecModel.getLocaleModel().get(["toolbox", "dataView", "title"]),
            lang: ecModel.getLocaleModel().get(["toolbox", "dataView", "lang"]),
            backgroundColor: tokens::color::background,
            textColor: tokens::color::primary,
            textareaColor: tokens::color::background,
            textareaBorderColor: tokens::color::border,
            buttonColor: tokens::color::accent50,
            buttonTextColor: tokens::color::neutral00
        }
    }
}

/// @inner
fn tryMergeDataOption(newData: &Value, originalData: &Value) -> Vec<Value> {
    let merge = |(idx, newVal): (usize, &Value)| {
        let original = originalData.at(idx);
        // (`map` does not call back for the holes of a list.)
        let (Some(originalItem), false) = (original.as_object(), matches!(newVal, Value::Undefined)) else {
            return newVal.clone();
        };
        let mut newItem = match newVal.as_object() {
            Some(newItem) => newItem.clone(),
            None => obj! { value: newVal.clone() },
        };
        // original data has name but new data has no name
        let shouldDeleteName = !originalItem.at("name").is_nullish() && newItem.at("name").is_nullish();
        // Original data has option
        newItem.defaults(originalItem);
        if shouldDeleteName {
            newItem.remove("name");
        }
        newItem.into()
    };
    newData.as_array().unwrap_or(&[]).iter().enumerate().map(merge).collect()
}

// TODO: SELF REGISTERED.
pub fn installDataView() {
    let action = ActionInfo::new("changeDataView", |payload, ecModel, _api| {
        let newOption = payload.get("newOption");
        let mut newSeriesOptList: Vec<Value> = Vec::new();
        for seriesOpt in newOption.get("series").as_array().unwrap_or(&[]) {
            let name = seriesOpt.get("name");
            let seriesModel = (!name.is_nullish())
                .then(|| ecModel.getSeriesByName(&name.to_js_string()).into_iter().next())
                .flatten();
            newSeriesOptList.push(match seriesModel {
                // New created series
                // Geuss the series type
                None => {
                    // Default is scatter
                    let mut newSeriesOpt = obj! { type: "scatter" };
                    if let Some(seriesOpt) = seriesOpt.as_object() {
                        newSeriesOpt.extend(seriesOpt);
                    }
                    newSeriesOpt.into()
                }
                Some(seriesModel) => {
                    let originalData = seriesModel.get("data");
                    obj! { name: name.clone(), data: tryMergeDataOption(seriesOpt.get("data"), &originalData) }.into()
                }
            });
        }

        let mut option = obj! { series: newSeriesOptList };
        if let Some(newOption) = newOption.as_object() {
            option.defaults(newOption);
        }
        ecModel.mergeOption(option.into());
        None
    });
    registerAction(action.event("dataViewChanged").update("prepareAndUpdate"));
}

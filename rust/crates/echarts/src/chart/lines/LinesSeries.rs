// Ported from echarts/src/chart/lines/LinesSeries.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};

use crate::component::tooltip::{TooltipMarkupFragment, TooltipMarkupNameValueBlock};
use crate::data::{SeriesData, SeriesDimensionDefine};
use crate::model::mixin::TooltipFormatResult;
use crate::model::{
    registerClass, ComponentClass, ComponentHooks, ComponentModel, DrawType, GlobalModel, SeriesModel, SeriesProps,
};

fn compatEc2(seriesOpt: &mut Object) {
    let data = seriesOpt.at("data");
    if data.at(0).at(0).get("coord").truthy() {
        let itemOf = |itemOpt: &Value| {
            let coords: Vec<Value> = vec![itemOpt.at(0).get("coord").clone(), itemOpt.at(1).get("coord").clone()];
            let mut target = obj! { coords: coords };
            if itemOpt.at(0).get("name").truthy() {
                target.set("fromName", itemOpt.at(0).get("name").clone());
            }
            if itemOpt.at(1).get("name").truthy() {
                target.set("toName", itemOpt.at(1).get("name").clone());
            }
            Value::from(target).merge(itemOpt.at(0), false).merge(itemOpt.at(1), false)
        };
        let data: Vec<Value> = data.as_array().unwrap_or_default().iter().map(itemOf).collect();
        seriesOpt.set("data", data);
    }
}

/// upstream: `_flatCoords` and `_flatCoordsOffset` of `LinesSeriesModel`
#[derive(Default)]
struct LinesSeriesMembers {
    _flatCoords: RefCell<Option<Vec<f64>>>,
    /// The offset and the count of the points of each line
    _flatCoordsOffset: RefCell<Option<Vec<[usize; 2]>>>,
}

/// Takes the coordinates from `option.data`, if it is a flat array.
fn takeFlatCoords(this: &ComponentModel, option: &mut Object) {
    let members = this.inner::<LinesSeriesMembers>();
    let result = _processFlatCoordsArray(&members, option.at("data"));
    let (flatCoords, flatCoordsOffset) = result.unzip();
    if let Some(flatCoordsOffset) = &flatCoordsOffset {
        option.set("data", placeholders(flatCoordsOffset.len()));
    }
    members._flatCoords.replace(flatCoords);
    members._flatCoordsOffset.replace(flatCoordsOffset);
}

/// One item for each line. upstream: `new Float32Array(result.count)`
fn placeholders(count: usize) -> Value {
    Value::Native(Rc::new(vec![0.0_f64; count]))
}

/// The coordinates, and the offset and the count of the points of each line
fn _processFlatCoordsArray(members: &LinesSeriesMembers, data: &Value) -> Option<(Vec<f64>, Vec<[usize; 2]>)> {
    // In `mergeOption` the new coordinates replace the old ones, but upstream counts these as well. So the lines that
    // are set a second time are beyond the end and disappear.
    let startOffset = members._flatCoords.borrow().as_ref().map_or(0, Vec::len);

    // Stored as a typed array. In format
    // Points Count(2) | x | y | x | y | Points Count(3) | x |  y | x | y | x | y |
    let data: Rc<Vec<f64>> = match data.native::<Vec<f64>>() {
        Some(data) if !data.is_empty() => data,
        None if data.at(0).as_f64().is_some() => {
            Rc::new(data.as_array().unwrap_or_default().iter().map(Value::to_number).collect())
        }
        _ => return None,
    };

    let len = data.len();
    let number = |i: usize| data.get(i).copied().unwrap_or(f64::NAN);
    // Store offset and len of each segment
    let mut coordsOffsetAndLenStorage = Vec::new();
    let mut coordsStorage = vec![0.0; len];
    let mut coordsCursor = 0;
    let mut i = 0;
    while i < len {
        let count = number(i) as usize;
        i += 1;
        coordsOffsetAndLenStorage.push([coordsCursor + startOffset, count]);
        for _ in 0..count {
            for value in [number(i), number(i + 1)] {
                // Like a write beyond the end of a typed array
                if let Some(coord) = coordsStorage.get_mut(coordsCursor) {
                    *coord = value;
                }
                coordsCursor += 1;
            }
            i += 2;

            if i > len {
                // Upstream throws 'Invalid data format.' in development.
                break;
            }
        }
    }

    Some((coordsStorage, coordsOffsetAndLenStorage))
}

fn _getCoordsFromItemModel(this: &SeriesModel, idx: usize) -> Value {
    let itemModel = this.getData().getItemModel(idx);
    let option = itemModel.option().clone();
    if option.is_array() { option } else { itemModel.getShallow("coords") }
}

/// upstream: the method of `LinesSeriesModel`
pub fn getLineCoordsCount(this: &SeriesModel, idx: usize) -> usize {
    if let Some(flatCoordsOffset) = &*this.inner::<LinesSeriesMembers>()._flatCoordsOffset.borrow() {
        flatCoordsOffset.get(idx).map_or(0, |segment| segment[1])
    } else {
        _getCoordsFromItemModel(this, idx).as_array().map_or(0, <[Value]>::len)
    }
}

/// Writes the points into `out`, which can be longer than the returned count.
///
/// upstream: the method of `LinesSeriesModel`
pub fn getLineCoords(this: &SeriesModel, idx: usize, out: &mut Vec<[Value; 2]>) -> usize {
    let mut write = |i: usize, point: [Value; 2]| match out.get_mut(i) {
        Some(existing) => *existing = point,
        None => out.push(point),
    };
    let members = this.inner::<LinesSeriesMembers>();
    let (flatCoords, flatCoordsOffset) = (members._flatCoords.borrow(), members._flatCoordsOffset.borrow());
    if let (Some(flatCoords), Some(flatCoordsOffset)) = (&*flatCoords, &*flatCoordsOffset) {
        let [offset, len] = flatCoordsOffset.get(idx).copied().unwrap_or_default();
        let coord = |i: usize| Value::from(flatCoords.get(i).copied());
        for i in 0..len {
            write(i, [coord(offset + i * 2), coord(offset + i * 2 + 1)]);
        }
        len
    } else {
        let coords = _getCoordsFromItemModel(this, idx);
        let coords = coords.as_array().unwrap_or_default();
        for (i, coord) in coords.iter().enumerate() {
            write(i, [coord.at(0).clone(), coord.at(1).clone()]);
        }
        coords.len()
    }
}

struct LinesSeriesModel;

impl ComponentHooks for LinesSeriesModel {
    fn seriesProps(&self) -> SeriesProps {
        SeriesProps {
            visualStyleAccessPath: "lineStyle",
            visualDrawType: DrawType::Stroke,
            ..SeriesProps::default()
        }
    }

    fn init(&self, this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
        this.updateOption(|option| {
            // The input data may be null/undefined.
            let data = option.at("data").clone().or_falsy(Vec::<Value>::new());
            option.set("data", data);

            // Not using preprocessor because mergeOption may not have series.type
            compatEc2(option);

            takeFlatCoords(this, option);
        });

        this.superInit(ecModel);
    }

    fn mergeOption(&self, this: &Rc<ComponentModel>, option: &Value, ecModel: &Rc<GlobalModel>) {
        let mut option = option.clone();
        if let Some(option) = option.object_mut() {
            compatEc2(option);

            // Only update when have option data to merge.
            if option.at("data").truthy() {
                takeFlatCoords(this, option);
            }
        }

        this.superMergeOption(&option, ecModel);
    }

    fn appendData(&self, this: &Rc<ComponentModel>, data: &Value) {
        let members = this.inner::<LinesSeriesMembers>();
        let Some((flatCoords, flatCoordsOffset)) = _processFlatCoordsArray(&members, data) else {
            this.superAppendData(data);
            return;
        };
        let count = flatCoordsOffset.len();
        // (Upstream concatenates them, if there are some already.)
        members._flatCoords.borrow_mut().get_or_insert_default().extend(flatCoords);
        members._flatCoordsOffset.borrow_mut().get_or_insert_default().extend(flatCoordsOffset);
        this.superAppendData(&placeholders(count));
    }

    fn getInitialData(&self, this: &Rc<ComponentModel>, _: &GlobalModel) -> Option<Rc<SeriesData>> {
        let value = SeriesDimensionDefine { name: Some("value".into()), ..SeriesDimensionDefine::default() };
        let lineData = Rc::new(SeriesData::fromDimensions(vec![value], Rc::downgrade(this)));
        lineData.hasItemOption.set(false);

        // (The data has the getter, which is called for appended items as well.)
        let owner = Rc::downgrade(&lineData);
        let data = this.get("data");
        lineData.initData(
            &data,
            Vec::new(),
            Some(Rc::new(move |dataItem, _dimName, _dataIndex, dimIndex| {
                // dataItem is simply coords
                Some(if dataItem.is_array() {
                    f64::NAN.into()
                } else {
                    if let Some(lineData) = owner.upgrade() {
                        lineData.hasItemOption.set(true);
                    }
                    let value = dataItem.get("value");
                    if value.is_array() { value.at(dimIndex).clone() } else { value.clone() }
                })
            })),
        );

        Some(lineData)
    }

    fn formatTooltip(
        &self, this: &Rc<ComponentModel>, dataIndex: usize, _multipleSeries: bool, _dataType: Option<&str>,
    ) -> TooltipFormatResult {
        let data = this.getData();
        let value = this.getRawValue(dataIndex, None);
        let itemModel = data.getItemModel(dataIndex);
        let mut itemName = itemModel.get("name");
        if !itemName.truthy() {
            let names = [itemModel.get("fromName"), itemModel.get("toName")];
            let nameArr: Vec<_> = names.iter().filter(|name| !name.is_nullish()).map(Value::to_js_string).collect();
            itemName = nameArr.join(" > ").into();
        }

        TooltipFormatResult::Fragment(TooltipMarkupFragment::NameValue(TooltipMarkupNameValueBlock {
            name: itemName,
            // NOTE: here `value` may be `coords` (an 2D-array) if ec option is like
            //  series: {
            //      type: 'lines',
            //      data: [
            //          [[2.122232, 100.1133], [5.122232, 104.1133]],
            //          [[22.122232, 0.1133], [25.122232, 4.1133]],
            //      ]
            //  }
            // Do not display `value` in that case.
            noValue: value.is_nullish() || value.to_number().is_nan(),
            value,
            ..Default::default()
        }))
    }

    fn preventIncremental(&self, this: &ComponentModel) -> bool {
        this.get(["effect", "show"]).truthy()
    }

    fn getProgressive(&self, this: &ComponentModel) -> f64 {
        let progressive = this.getShallowIgnoreParent("progressive", true);
        if progressive.is_nullish() {
            let large = this.getShallowIgnoreParent("large", true).truthy();
            return if large { 1e4 } else { this.get("progressive").to_number() };
        }
        progressive.to_number()
    }

    fn getProgressiveThreshold(&self, this: &ComponentModel) -> f64 {
        let progressiveThreshold = this.getShallowIgnoreParent("progressiveThreshold", true);
        if progressiveThreshold.is_nullish() {
            let large = this.getShallowIgnoreParent("large", true).truthy();
            return if large { 2e4 } else { this.get("progressiveThreshold").to_number() };
        }
        progressiveThreshold.to_number()
    }

    fn getZLevelKey(&self, this: &ComponentModel) -> Str {
        let effectModel = this.getModel("effect");
        let trailLength = effectModel.get("trailLength");
        if this.getData().count() as f64 > self.getProgressiveThreshold(this) {
            // PENDING: See `GET_ZLEVEL_KEY_FOR_PROGRESSIVE`
            this.id.clone()
        } else if effectModel.get("show").truthy() && trailLength.to_number() > 0.0 {
            trailLength.to_js_string().into()
        } else {
            "".into()
        }
    }
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.lines".into(),
        dependencies: &["grid", "polar", "geo", "calendar"],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.lines.json"),
        hooks: || Box::new(LinesSeriesModel),
    });
}

// Ported from echarts/src/component/marker/MarkAreaView.ts — keep in sync with upstream
// TODO Optimize on polar

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Str, Value};
use zrender::graphic::shape::{PolygonShape, ShapeField};
use zrender::graphic::{Group, Path};
use zrender::tool::color as colorUtil;
use zrender::El;

use super::markerHelper;
use super::markerModel::mapData;
use super::markerView::{MarkerDraw, MarkerKind};
use crate::animation::basicTransition::updateProps;
use crate::coord::CoordinateSystem;
use crate::core::Api;
use crate::data::helper::dataValueHelper::parseDataValue;
use crate::data::{DiffOp, SeriesData, SeriesDimensionDefine};
use crate::label::labelStyle::{
    getLabelStatesModels, seriesLabelFetcher, setLabelStyle, DefaultText, SetLabelStyleOpt, TextCommonParams,
};
use crate::model::{ComponentModel, SeriesModel};
use crate::util::innerStore::getECData;
use crate::util::number as numberUtil;
use crate::util::states::{setStatesStylesFromModel, toggleHoverEmphasis};
use crate::util::types::DimensionType;
use crate::visual::helper::getVisualFromData;
use crate::visual::tokens;

pub struct MarkAreaDrawGroup {
    group: El,
    /// upstream: `inner(polygonGroup).data`
    data: RefCell<Option<Rc<SeriesData>>>,
}

impl Default for MarkAreaDrawGroup {
    fn default() -> Self {
        MarkAreaDrawGroup { group: Group::new(), data: RefCell::default() }
    }
}

impl MarkerDraw for MarkAreaDrawGroup {
    fn group(&self) -> &El {
        &self.group
    }
}

/// Merge two ends option into one.
///
/// @param item It may be null.
fn markAreaTransform(seriesModel: &SeriesModel, item: &mut Value) -> Value {
    let Some([item0, item1, ..]) = item.array_mut().map(Vec::as_mut_slice) else { return Value::Undefined };
    if !item0.truthy() || !item1.truthy() {
        return Value::Undefined;
    }

    let lt = markerHelper::dataTransform(seriesModel, item0);
    let rb = markerHelper::dataTransform(seriesModel, item1);

    // FIXME make sure lt is less than rb
    let coordOf = |item: &Value, default: f64| {
        Value::from([0, 1].map(|i| item.get("coord").at(i).clone().or(default)).to_vec())
    };
    let ltCoord = coordOf(&lt, f64::NEG_INFINITY);
    let rbCoord = coordOf(&rb, f64::INFINITY);

    // Merge option into one
    let mut result = lt.as_object().cloned().unwrap_or_default();
    if let Some(rb) = rb.as_object() {
        result.merge(rb, false);
    }

    result.set("coord", vec![ltCoord, rbCoord]);
    result.set("x0", lt.get("x").clone());
    result.set("y0", lt.get("y").clone());
    result.set("x1", rb.get("x").clone());
    result.set("y1", rb.get("y").clone());
    result.into()
}

fn isInfinity(val: &Value) -> bool {
    val.to_number().is_infinite()
}

// If a markArea has one dim
fn ifMarkAreaHasOnlyDim(dimIndex: usize, fromCoord: &Value, toCoord: &Value) -> bool {
    let otherDimIndex = 1 - dimIndex;
    isInfinity(fromCoord.at(otherDimIndex)) && isInfinity(toCoord.at(otherDimIndex))
}

fn markAreaFilter(coordSys: Option<&dyn CoordinateSystem>, item: &Value) -> bool {
    // (An item without both ends is an error in upstream.)
    if !item.is_object() {
        return false;
    }
    let fromCoord = item.get("coord").at(0);
    let toCoord = item.get("coord").at(1);
    let item0 = Value::from(obj! {
        coord: fromCoord.clone(),
        x: item.get("x0").clone(),
        y: item.get("y0").clone()
    });
    let item1 = Value::from(obj! {
        coord: toCoord.clone(),
        x: item.get("x1").clone(),
        y: item.get("y1").clone()
    });
    if coordSys.is_some_and(|coordSys| coordSys.type_() == "cartesian2d") {
        // In case
        // {
        //  markArea: {
        //    data: [{ yAxis: 2 }]
        //  }
        // }
        if fromCoord.truthy() && toCoord.truthy()
            && (ifMarkAreaHasOnlyDim(1, fromCoord, toCoord) || ifMarkAreaHasOnlyDim(0, fromCoord, toCoord))
        {
            return true;
        }
        // Directly returning true may also do the work,
        // because markArea will not be shown automatically
        // when it's not included in coordinate system.
        // But filtering ahead can avoid keeping rendering markArea
        // when there are too many of them.
        return markerHelper::zoneFilter(coordSys, &item0, &item1);
    }
    markerHelper::dataFilter(coordSys, &item0) || markerHelper::dataFilter(coordSys, &item1)
}

/// dims can be ['x0', 'y0'], ['x1', 'y1'], ['x0', 'y1'], ['x1', 'y0']
fn getSingleMarkerEndPoint(
    data: &SeriesData, idx: usize, dims: [&'static str; 2], seriesModel: &SeriesModel, coordSys: &dyn CoordinateSystem,
    api: &Api,
) -> [f64; 2] {
    let itemModel = data.getItemModel(idx);

    let xPx = numberUtil::parsePercent(&itemModel.get(dims[0]), api.getWidth(), 0.0);
    let yPx = numberUtil::parsePercent(&itemModel.get(dims[1]), api.getHeight(), 0.0);
    if !xPx.is_nan() && !yPx.is_nan() {
        return [xPx, yPx];
    }

    let getValues = |dims: [&'static str; 2]| data.getValues(&dims.map(Str::from), idx);

    // Consider the case that user input the right-bottom point first
    // Pick the larger x and y as 'x1' and 'y1'
    let pointValue0 = getValues(["x0", "y0"]);
    let pointValue1 = getValues(["x1", "y1"]);
    let clampPointValue0 = coordSys.clampData(&pointValue0);
    let clampPointValue1 = coordSys.clampData(&pointValue1);
    let pick = |i: usize| {
        let isFirst = dims[i] == ["x0", "y0"][i];
        if (clampPointValue0[i] > clampPointValue1[i]) == isFirst { &pointValue1[i] } else { &pointValue0[i] }.clone()
    };
    let pointValue = [pick(0), pick(1)];
    // Chart like bar may have there own marker positioning logic
    // Use the getMarkerPosition
    let mut point = seriesModel.hooks.getMarkerPosition(seriesModel, &pointValue, Some(dims), true).unwrap_or_else(|| {
        let pt = coordSys.clampData(&getValues(dims));
        coordSys.dataToPoint(&pt.into_iter().map(Value::from).collect::<Vec<_>>(), true)
    });
    if coordSys.type_() == "cartesian2d" {
        let axisEnd = |i: usize| {
            let axis = coordSys.getAxis(["x", "y"][i])?;
            Some(axis.toGlobalCoord(axis.getExtent()[if dims[i] == ["x0", "y0"][i] { 0 } else { 1 }]))
        };
        let value = getValues(dims);
        if isInfinity(&value[0]) {
            point[0] = axisEnd(0).unwrap_or(point[0]);
        } else if isInfinity(&value[1]) {
            point[1] = axisEnd(1).unwrap_or(point[1]);
        }
    }

    // Use x, y if has any
    if !xPx.is_nan() {
        point[0] = xPx;
    }
    if !yPx.is_nan() {
        point[1] = yPx;
    }

    point
}

pub const dimPermutations: [[&str; 2]; 4] = [["x0", "y0"], ["x1", "y0"], ["x1", "y1"], ["x0", "y1"]];

pub struct MarkAreaView;

impl MarkerKind for MarkAreaView {
    const type_: &'static str = "markArea";

    type Draw = MarkAreaDrawGroup;

    fn updateSeriesTransform(_: &MarkAreaDrawGroup, seriesModel: &Rc<SeriesModel>, maModel: &Rc<ComponentModel>, api: &Api) {
        let Some(coordSys) = seriesModel.coordinateSystem() else { return };
        let areaData = maModel.getData();
        for idx in 0..areaData.count() {
            let points = dimPermutations.map(|dim| getSingleMarkerEndPoint(&areaData, idx, dim, seriesModel, &*coordSys, api));
            let points = Rc::new(points.to_vec()).to_value();
            // Layout
            // (A list only here, as in upstream. `render` always makes the layout again.)
            areaData.setItemLayout(idx, points.clone());
            if let Some(el) = areaData.getItemGraphicEl(idx) {
                el.setShapeValue("points", points);
            }
        }
    }

    fn renderSeries(
        polygonGroup: &MarkAreaDrawGroup, seriesModel: &Rc<SeriesModel>, maModel: &Rc<ComponentModel>, api: &Api,
    ) {
        let coordSys = seriesModel.coordinateSystem();
        let seriesData = seriesModel.getData();

        // (Upstream needs the axes `x` and `y` here, so other coordinate systems only work without an area.)
        let axes = coordSys.as_ref().and_then(|coordSys| Some((coordSys, coordSys.getAxis("x")?, coordSys.getAxis("y")?)));

        let areaData = createList(coordSys.as_deref(), seriesModel, maModel, axes.is_some());

        // Line data for tooltip and formatter
        maModel.setData(areaData.clone());

        // Update visual and layout of line
        for idx in 0..areaData.count() {
            let Some((coordSys, xAxis, yAxis)) = &axes else { break };
            // Layout
            let points = dimPermutations.map(|dim| getSingleMarkerEndPoint(&areaData, idx, dim, seriesModel, &***coordSys, api));
            let isOverlapped = |scale: &crate::scale::Scale, dims: [&'static str; 2]| {
                let axisExtent = scale.getExtent();
                let mut pointExtent = [0, 1].map(|i| scale.parse(&areaData.getValues(&dims.map(Str::from), idx)[i]));
                numberUtil::asc(&mut pointExtent);
                !(axisExtent[0] > pointExtent[1] || axisExtent[1] < pointExtent[0])
            };
            let overlapped = isOverlapped(&xAxis.scale, ["x0", "x1"]) && isOverlapped(&yAxis.scale, ["y0", "y1"]);
            // If none of the area is inside coordSys, allClipped is set to be true
            // in layout so that label will not be displayed. See #12591
            let allClipped = !overlapped;
            areaData.setItemLayout(idx, obj! { points: Rc::new(points.to_vec()).to_value(), allClipped: allClipped });

            let itemModel = areaData.getItemModel(idx);
            let mut style = itemModel.getModel("itemStyle").getItemStyle(&[], None);
            let z2 = itemModel.get("z2");
            let color = getVisualFromData(&seriesData, "color");
            if !style.at("fill").truthy() {
                let fill = match color.as_str() {
                    Some(color) => colorUtil::modifyAlpha(color, 0.4).into(),
                    None => color.clone(),
                };
                style.set("fill", fill);
            }
            if !style.at("stroke").truthy() {
                style.set("stroke", color);
            }
            // Visual
            areaData.setItemVisual(idx, "style", style);
            areaData.setItemVisual(idx, "z2", z2.or(0.0));
        }

        let group = &polygonGroup.group;
        let oldData = polygonGroup.data.borrow().clone();
        let oldEl = |oldIdx: usize| oldData.as_ref().and_then(|oldData| oldData.getItemGraphicEl(oldIdx));
        for op in areaData.diff(oldData.as_deref()).execute() {
            match op {
                DiffOp::Add(idx) => {
                    let layout = areaData.getItemLayout(idx);
                    let z2 = areaData.getItemVisual(idx, "z2");
                    if !layout.get("allClipped").truthy() {
                        let points = ShapeField::from_value(layout.get("points"));
                        let polygon = Path::new(PolygonShape { points, ..Default::default() });
                        polygon.z2.set(z2.to_number());
                        areaData.setItemGraphicEl(idx, Some(&polygon));
                        group.add(&polygon);
                    }
                }
                DiffOp::Update(newIdx, oldIdx) => {
                    let polygon = oldEl(oldIdx);
                    let layout = areaData.getItemLayout(newIdx);
                    let z2 = areaData.getItemVisual(newIdx, "z2");
                    if !layout.get("allClipped").truthy() {
                        let polygon = match polygon {
                            Some(polygon) => {
                                let target = obj! {
                                    z2: z2.or(0.0),
                                    shape: obj! {
                                        points: layout.get("points").clone()
                                    }
                                };
                                updateProps(&polygon, &target, maModel, newIdx);
                                polygon
                            }
                            None => {
                                let points = ShapeField::from_value(layout.get("points"));
                                Path::new(PolygonShape { points, ..Default::default() })
                            }
                        };
                        areaData.setItemGraphicEl(newIdx, Some(&polygon));
                        group.add(&polygon);
                    } else if let Some(polygon) = polygon {
                        group.remove(&polygon);
                    }
                }
                DiffOp::Remove(idx) => {
                    if let Some(polygon) = oldEl(idx) {
                        group.remove(&polygon);
                    }
                }
                _ => {}
            }
        }

        areaData.eachItemGraphicEl(|polygon, idx| {
            let itemModel = areaData.getItemModel(idx);
            let style = areaData.getItemVisual(idx, "style").as_object().cloned().unwrap_or_default();
            let inheritColor = match style.at("fill").as_str() {
                Some(fill) => colorUtil::modifyAlpha(fill, 1.0).into(),
                None => tokens::color::neutral99.into(),
            };
            polygon.useStyle(style);

            setLabelStyle(
                polygon,
                &getLabelStatesModels(&itemModel, "label"),
                &SetLabelStyleOpt {
                    labelFetcher: Some(seriesLabelFetcher(maModel)),
                    labelDataIndex: idx,
                    defaultText: DefaultText::Text(areaData.getName(idx).into()),
                    common: TextCommonParams { inheritColor, ..Default::default() },
                    ..Default::default()
                },
                None,
            );

            setStatesStylesFromModel(polygon, &itemModel, "itemStyle", None);

            toggleHoverEmphasis(polygon, &Value::Null, &Value::Null, itemModel.get(["emphasis", "disabled"]).truthy());

            getECData(polygon).borrow_mut().dataModel = Some(Rc::downgrade(maModel));
        });

        polygonGroup.data.replace(Some(areaData));
    }
}

/// @param hasAxes If there are no axes, there are no items.
fn createList(
    coordSys: Option<&dyn CoordinateSystem>, seriesModel: &SeriesModel, maModel: &Rc<ComponentModel>, hasAxes: bool,
) -> Rc<SeriesData> {
    let coordDimsInfos = markerHelper::createCoordDimsInfos(coordSys, seriesModel);
    let dataDims: Vec<SeriesDimensionDefine> = if coordSys.is_some() {
        let dims = ["x0", "y0", "x1", "y1"].into_iter().enumerate();
        let type_ = |idx: usize| coordDimsInfos.get(idx % 2).and_then(|info| info.type_);
        dims.map(|(idx, dim)| SeriesDimensionDefine { type_: type_(idx), ..SeriesDimensionDefine::named(dim) }).collect()
    } else {
        coordDimsInfos
    };
    let types: Vec<Option<DimensionType>> = dataDims.iter().map(|dim| dim.type_).collect();
    let areaData = SeriesData::fromDimensions(dataDims, Rc::downgrade(maModel));

    let mut optData = mapData(maModel, seriesModel, |item| markAreaTransform(seriesModel, item));
    optData.retain(|item| hasAxes && markAreaFilter(coordSys, item));

    let dimValueGetter = move |item: &Value, _: Option<&str>, _: usize, dimIndex: usize| {
        // TODO should convert to ParsedValue?
        let rawVal = item.get("coord").at(dimIndex / 2).at(dimIndex % 2);
        Some(parseDataValue(rawVal, types.get(dimIndex).copied().flatten()))
    };
    areaData.initData(&Value::from(optData), Vec::new(), Some(Rc::new(dimValueGetter)));
    areaData.hasItemOption.set(true);
    Rc::new(areaData)
}

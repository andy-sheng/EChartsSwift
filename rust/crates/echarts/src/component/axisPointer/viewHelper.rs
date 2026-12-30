// Ported from echarts/src/component/axisPointer/viewHelper.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::contain::text as textContain;
use zrender::core::vector::VectorArray;
use zrender::core::{jsMath, matrix};

use crate::component::axis::{AxisBuilder, AxisBuilderCfg};
use crate::coord::axisBand::{calcBandWidth, CalculateBandWidthOpt, FromStat};
use crate::coord::{axisHelper, Axis};
use crate::core::Api;
use crate::label::labelStyle::{createTextStyle, TextCommonParams};
use crate::model::{ComponentModel, GlobalModel, Model, SeriesModel};
use crate::scale::ScaleTick;
use crate::util::format;
use crate::util::graphic;

pub struct AxisTransformedPositionLayoutInfo {
    pub position: VectorArray,
    pub rotation: f64,
    pub labelOffset: Option<f64>,
    pub labelDirection: Option<f64>,
    pub labelMargin: Option<f64>,
}

impl From<&AxisBuilderCfg> for AxisTransformedPositionLayoutInfo {
    fn from(layout: &AxisBuilderCfg) -> Self {
        AxisTransformedPositionLayoutInfo {
            position: layout.position,
            rotation: layout.rotation,
            labelOffset: layout.labelOffset,
            labelDirection: layout.labelDirection,
            labelMargin: None,
        }
    }
}

/// upstream: the `labelPos` parameter of `buildLabelElOption`
pub struct LabelPos {
    pub align: Option<&'static str>,
    pub verticalAlign: Option<&'static str>,
    pub position: [f64; 2],
}

pub fn buildElStyle(axisPointerModel: &Model) -> Object {
    let axisPointerType = axisPointerModel.get("type");
    let styleModel = axisPointerModel.getModel(&*format!("{}Style", axisPointerType.to_js_string()));
    let mut style = Object::new();
    if axisPointerType.is("line") {
        style = styleModel.getLineStyle(&[]);
        style.set("fill", Value::Null);
    } else if axisPointerType.is("shadow") {
        style = styleModel.getAreaStyle(&[], None);
        style.set("stroke", Value::Null);
    }
    style
}

/// @param labelPos {align, verticalAlign, position}
pub fn buildLabelElOption(
    elOption: &mut Object,
    axisModel: &Rc<ComponentModel>,
    axisPointerModel: &Model,
    api: &Api,
    labelPos: LabelPos,
) {
    let value = axisPointerModel.get("value");
    let Some(axis) = axisModel.axis() else { return };
    let text = getValueLabel(
        &value,
        &axis,
        &axisModel.ecModel(),
        axisPointerModel.get("seriesDataIndices").as_array().unwrap_or(&[]),
        &GetValueLabelOpt {
            precision: axisPointerModel.get(["label", "precision"]),
            formatter: axisPointerModel.get(["label", "formatter"]),
        },
    );
    let labelModel = axisPointerModel.getModel("label");
    let paddings = format::normalizeCssArray(&labelModel.get("padding").or_falsy(0.0));

    let font = labelModel.getFont();
    let textRect = textContain::getBoundingRect(&text, &font, None, None);

    let mut position = labelPos.position;
    let width = textRect.width + paddings.at(1).to_number() + paddings.at(3).to_number();
    let height = textRect.height + paddings.at(0).to_number() + paddings.at(2).to_number();

    // Adjust by align.
    let align = labelPos.align;
    if align == Some("right") {
        position[0] -= width;
    }
    if align == Some("center") {
        position[0] -= width / 2.0;
    }
    let verticalAlign = labelPos.verticalAlign;
    if verticalAlign == Some("bottom") {
        position[1] -= height;
    }
    if verticalAlign == Some("middle") {
        position[1] -= height / 2.0;
    }

    // Not overflow ec container
    confineInContainer(&mut position, width, height, api);

    let mut bgColor = labelModel.get("backgroundColor");
    if !bgColor.truthy() || bgColor.is("auto") {
        bgColor = axisModel.get(["axisLine", "lineStyle", "color"]);
    }

    elOption.set(
        "label",
        obj! {
            // shape: {x: 0, y: 0, width: width, height: height, r: labelModel.get('borderRadius')},
            x: position[0],
            y: position[1],
            style: createTextStyle(
                &labelModel,
                Some(&obj! {
                    text: text,
                    font: font,
                    fill: labelModel.getTextColor(false),
                    padding: paddings,
                    backgroundColor: bgColor
                }),
                &TextCommonParams::default(),
                false,
                false,
            ),
            // Label should be over axisPointer.
            z2: 10
        },
    );
}

// Do not overflow ec container
fn confineInContainer(position: &mut [f64; 2], width: f64, height: f64, api: &Api) {
    let viewWidth = api.getWidth();
    let viewHeight = api.getHeight();
    position[0] = jsMath::min(position[0] + width, viewWidth) - width;
    position[1] = jsMath::min(position[1] + height, viewHeight) - height;
    position[0] = jsMath::max(position[0], 0.0);
    position[1] = jsMath::max(position[1], 0.0);
}

/// upstream: the `opt` parameter of `getValueLabel`
pub struct GetValueLabelOpt {
    /// number | 'auto'
    pub precision: Value,
    /// string | Function
    pub formatter: Value,
}

pub fn getValueLabel(
    value: &Value,
    axis: &Rc<Axis>,
    ecModel: &Rc<GlobalModel>,
    seriesDataIndices: &[Value],
    opt: &GetValueLabelOpt,
) -> String {
    let value = axis.scale.parse(value);
    let mut text = axis
        .scale
        .getLabelWithPrecision(
            &ScaleTick::new(value),
            // If `precision` is set, width can be fixed (like '12.00500'), which
            // helps to debounce when when moving label.
            &opt.precision,
        )
        .to_string();
    let formatter = &opt.formatter;

    if formatter.truthy() {
        let mut params = obj! {
            value: axisHelper::getAxisRawValue(axis, &ScaleTick::new(value)),
            axisDimension: axis.dim.clone(),
            // Only Carteian Axis has index
            axisIndex: if matches!(&*axis.dim, "x" | "y") { axis.index.get().into() } else { Value::Undefined },
            seriesData: Vec::<Value>::new()
        };
        let mut seriesData: Vec<Value> = Vec::new();
        for idxItem in seriesDataIndices {
            let series = ecModel.getSeriesByIndex(idxItem.get("seriesIndex").to_number() as usize);
            let dataIndex = idxItem.get("dataIndexInside").to_number() as usize;
            if let Some(series) = series {
                seriesData.push(series.getDataParams(dataIndex, None).into());
            }
        }
        params.set("seriesData", seriesData);

        if let Some(formatter) = formatter.as_str() {
            text = formatter.replacen("{value}", &text, 1);
        } else if let Value::Func(formatter) = formatter {
            text = (formatter.0)(&[params.into()]).to_js_string();
        }
    }

    text
}

pub fn getTransformedPosition(
    axis: &Axis,
    value: &Value,
    layoutInfo: &AxisTransformedPositionLayoutInfo,
) -> [f64; 2] {
    let transform = matrix::create();
    let transform = matrix::rotate(&transform, layoutInfo.rotation, [0.0, 0.0]);
    let transform = matrix::translate(&transform, layoutInfo.position);

    graphic::applyTransform(
        [
            axis.dataToCoord(value.clone(), false),
            layoutInfo.labelOffset.unwrap_or(0.0)
                + layoutInfo.labelDirection.unwrap_or(1.0) * layoutInfo.labelMargin.unwrap_or(0.0),
        ],
        &transform,
        false,
    )
}

pub fn buildCartesianSingleLabelElOption(
    value: &Value,
    elOption: &mut Object,
    layoutInfo: &mut AxisTransformedPositionLayoutInfo,
    axisModel: &Rc<ComponentModel>,
    axisPointerModel: &Model,
    api: &Api,
) {
    let textLayout =
        AxisBuilder::innerTextLayout(layoutInfo.rotation, 0.0, layoutInfo.labelDirection.unwrap_or(1.0));
    layoutInfo.labelMargin = Some(axisPointerModel.get(["label", "margin"]).to_number());
    let Some(axis) = axisModel.axis() else { return };
    buildLabelElOption(
        elOption,
        axisModel,
        axisPointerModel,
        api,
        LabelPos {
            position: getTransformedPosition(&axis, value, layoutInfo),
            align: Some(textLayout.textAlign),
            verticalAlign: Some(textLayout.textVerticalAlign),
        },
    );
}

pub fn makeLineShape(p1: [f64; 2], p2: [f64; 2], xDimIndex: usize) -> Object {
    obj! {
        x1: p1[xDimIndex],
        y1: p1[1 - xDimIndex],
        x2: p2[xDimIndex],
        y2: p2[1 - xDimIndex]
    }
}

pub fn makeRectShape(xy: [f64; 2], wh: [f64; 2], xDimIndex: usize) -> Object {
    obj! {
        x: xy[xDimIndex],
        y: xy[1 - xDimIndex],
        width: wh[xDimIndex],
        height: wh[1 - xDimIndex]
    }
}

pub fn makeSectorShape(cx: f64, cy: f64, r0: f64, r: f64, startAngle: f64, endAngle: f64) -> Object {
    obj! {
        cx: cx,
        cy: cy,
        r0: r0,
        r: r,
        startAngle: startAngle,
        endAngle: endAngle,
        clockwise: true
    }
}

pub fn calcAxisPointerShadowBandWidth(
    axis: &Axis,
    seriesDataIndices: &[Value],
    ecModel: &GlobalModel,
) -> f64 {
    let sers: Vec<Rc<SeriesModel>> = seriesDataIndices
        .iter()
        .filter_map(|item| ecModel.getSeriesByIndex(item.get("seriesIndex").to_number() as usize))
        .collect();
    calcBandWidth(axis, CalculateBandWidthOpt { fromStat: Some(FromStat::Sers(&sers)), min: Some(1.0) }).w
}

/// Return a [min, max] in pixel clampped by `axisExtent`.
pub fn calcAxisPointerShadowEnds(val: f64, axisExtent: [f64; 2], bandWidth: f64) -> [f64; 2] {
    [
        jsMath::max(jsMath::min(axisExtent[0], axisExtent[1]), val - bandWidth / 2.0),
        jsMath::min(val + bandWidth / 2.0, jsMath::max(axisExtent[0], axisExtent[1])),
    ]
}

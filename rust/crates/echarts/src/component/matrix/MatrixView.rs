// Ported from echarts/src/component/matrix/MatrixView.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::jsMath::round;
use zrender::core::matrix::invert;
use zrender::core::BoundingRect;
use zrender::graphic::helper::subPixelOptimize::subPixelOptimize;
use zrender::graphic::shape::{LineShape, RectShape};
use zrender::graphic::Path;
use zrender::El;

use crate::coord::matrix::{
    getBody, getCorner, getDimensionModel, getDims, matrixOf, MatrixBodyCorner, MatrixBodyOrCornerKind, MatrixDim,
};
use crate::core::Api;
use crate::label::labelStyle::{setLabelStyle, DefaultText, LabelStatesModels, SetLabelStyleOpt, TextCommonParams};
use crate::model::{ComponentModel, GlobalModel, Model};
use crate::util::format::formatTplSimple;
use crate::util::graphic::{expandOrShrinkRect, setTooltipConfig};
use crate::util::innerStore::getECData;
use crate::view::{View, ViewHooks};

// When special border style is defined on cell, it
// should be over all of the other borders.
struct Z2CellDefault {
    normal: f64,
    special: f64,
}

const Z2_BACKGROUND: f64 = 0.0;
const Z2_OUTER_BORDER: f64 = 99.0;
const Z2_BODY_CORNER_CELL_DEFAULT: Z2CellDefault = Z2CellDefault { normal: 25.0, special: 100.0 };
const Z2_DIMENSION_CELL_DEFAULT: Z2CellDefault = Z2CellDefault { normal: 50.0, special: 125.0 };

pub struct MatrixView;

impl ViewHooks for MatrixView {
    fn render(
        &self, this: &Rc<View>, matrixModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, _api: &Api, _payload: &Value,
    ) {
        this.group.removeAll();

        let group = &this.group;
        let Some(coordSys) = matrixOf(matrixModel) else { return };
        let rect = coordSys.getRect();
        let dims = getDims(matrixModel);
        let [xDim, yDim] = &*dims;

        // PENDING:
        //  reuse the existing text and rect elements for performance?

        renderDimensionCells(group, matrixModel, ecModel);

        createBodyAndCorner(group, matrixModel, xDim, yDim, ecModel);

        let borderZ2Option = matrixModel.getShallowIgnoreParent("borderZ2", true);
        let outerBorderZ2 = borderZ2Option.or(Z2_OUTER_BORDER).to_number();
        let dividerLineZ2 = outerBorderZ2 - 1.0;

        // Outer border and overall background. Use separate elements because of z-order:
        // The overall background should appear below any other elements.
        // But in most cases, the outer border and the divider line should be above the normal cell borders -
        // especially when cell borders have different colors. But users may highlight some specific cells by
        // overstirking their border, in which case it should be above the outer border.
        let backgroundStyleModel = matrixModel.getModel("backgroundStyle");
        let mut bgStyle = backgroundStyleModel.getItemStyle(&["borderWidth"], None);
        bgStyle.set("lineWidth", 0.0);
        let mut borderStyle = backgroundStyleModel.getItemStyle(
            &["color", "decal", "shadowColor", "shadowBlur", "shadowOffsetX", "shadowOffsetY"],
            None,
        );
        borderStyle.set("fill", "none");
        let bgRect = createMatrixRect(rect, &bgStyle, Z2_BACKGROUND);
        let borderRect = createMatrixRect(rect, &borderStyle, outerBorderZ2);
        bgRect.silent.set(true);
        borderRect.silent.set(true);
        group.add(&bgRect);
        group.add(&borderRect);

        // Header split line.
        let xDimCell0 = xDim.getUnitLayoutInfo(0, 0.0);
        let yDimCell0 = yDim.getUnitLayoutInfo(1, 0.0);
        if let (Some(xDimCell0), Some(yDimCell0)) = (xDimCell0, yDimCell0) {
            let dividerLineStyle =
                |dimIdx: usize| getDimensionModel(matrixModel, dimIdx).getModel("dividerLineStyle").getLineStyle(&[]);
            if xDim.shouldShow() {
                let line = [rect.x, yDimCell0.xy, rect.x + rect.width, yDimCell0.xy];
                group.add(&createMatrixLine(line, &dividerLineStyle(0), dividerLineZ2));
            }
            if yDim.shouldShow() {
                let line = [xDimCell0.xy, rect.y, xDimCell0.xy, rect.y + rect.height];
                group.add(&createMatrixLine(line, &dividerLineStyle(1), dividerLineZ2));
            }
        }
    }
}

fn renderDimensionCells(group: &El, matrixModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
    let dims = getDims(matrixModel);
    for (dimIdx, thisDim) in dims.iter().enumerate() {
        let thisDimModel = getDimensionModel(matrixModel, dimIdx);

        if !thisDim.shouldShow() {
            continue;
        }

        let parents = ParentModels::new(&thisDimModel);
        let tooltipOption = matrixModel.getShallowIgnoreParent("tooltip", true);

        for dimCell in &*thisDim.getCells() {
            createMatrixCell(
                dimCell.info.id,
                matrixModel,
                group,
                ecModel,
                &dimCell.option,
                &parents,
                dimCell.rect,
                dimCell.option.get("value"),
                &Z2_DIMENSION_CELL_DEFAULT,
                &tooltipOption,
                if dimIdx == 0 { "x" } else { "y" },
            );
        }
    }
}

fn createBodyAndCorner(
    group: &El, matrixModel: &Rc<ComponentModel>, xDim: &MatrixDim, yDim: &MatrixDim, ecModel: &Rc<GlobalModel>,
) {
    let createBodyOrCornerCells = |bodyCornerOptionRoot: MatrixBodyOrCornerKind,
                                   bodyOrCorner: &MatrixBodyCorner,
                                   // Can be `matrix.y` (transposed) for corners.
                                   dimForCoordX: &MatrixDim,
                                   // Can be `matrix.x` (trnasposed) for corners.
                                   dimForCoordY: &MatrixDim| {
        let bodyCornerOptionRoot = bodyCornerOptionRoot.name();
        // Prevent inheriting from ancestor.
        let option = matrixModel.getShallowIgnoreParent(bodyCornerOptionRoot, true);
        let parents = ParentModels::new(&Model::new(option, None, Rc::downgrade(ecModel)));

        let tooltipOption = matrixModel.getShallowIgnoreParent("tooltip", true);

        for yLayout in dimForCoordY.getLayoutInfos(1) {
            for xLayout in dimForCoordX.getLayoutInfos(0) {
                let xyLocator = [xLayout.id[0], yLayout.id[1]];
                let bodyCornerCell = bodyOrCorner.getCell(xyLocator);

                // If in span of an other body or corner cell, never render it.
                if bodyCornerCell.as_ref().is_some_and(|cell| cell.isInSpanOfOther()) {
                    continue;
                }

                let merging = bodyCornerCell.as_ref().and_then(|cell| cell.merging.as_ref());
                let shape = merging.map(|merging| merging.spanRect).unwrap_or_else(|| {
                    let [x, width] = dimForCoordX.getLayout(0, xyLocator[0]);
                    let [y, height] = dimForCoordY.getLayout(1, xyLocator[1]);
                    BoundingRect { x, y, width, height }
                });

                let bodyCornerCellOption = bodyCornerCell.map(|cell| cell.option).unwrap_or_default();

                createMatrixCell(
                    xyLocator,
                    matrixModel,
                    group,
                    ecModel,
                    &bodyCornerCellOption,
                    &parents,
                    shape,
                    bodyCornerCellOption.get("value"),
                    &Z2_BODY_CORNER_CELL_DEFAULT,
                    &tooltipOption,
                    bodyCornerOptionRoot,
                );
            }
        }
    };

    createBodyOrCornerCells(MatrixBodyOrCornerKind::Body, &getBody(matrixModel), xDim, yDim);
    if xDim.shouldShow() && yDim.shouldShow() {
        createBodyOrCornerCells(MatrixBodyOrCornerKind::Corner, &getCorner(matrixModel), yDim, xDim);
    }
}

/// The models that a cell inherits from
struct ParentModels {
    parentCellModel: Model,
    parentItemStyleModel: Model,
    parentLabelModel: Model,
}

impl ParentModels {
    fn new(parentCellModel: &Model) -> ParentModels {
        ParentModels {
            parentCellModel: parentCellModel.clone(),
            parentItemStyleModel: parentCellModel.getModel("itemStyle"),
            parentLabelModel: parentCellModel.getModel("label"),
        }
    }
}

/// @param targetType 'x' | 'y' | 'body' | 'corner'
#[allow(clippy::too_many_arguments)]
fn createMatrixCell(
    xyLocator: [f64; 2],
    matrixModel: &Rc<ComponentModel>,
    group: &El,
    ecModel: &Rc<GlobalModel>,
    cellOption: &Value,
    parents: &ParentModels,
    shape: BoundingRect,
    textValue: &Value,
    zrCellDefault: &Z2CellDefault,
    tooltipOption: &Value,
    targetType: &'static str,
) {
    // Do not use getModel - a quick performance optimization.
    let createModel = |option: &Value, parentModel: &Model| {
        Model::new(option.clone(), Some(parentModel.clone()), Rc::downgrade(ecModel))
    };
    let cellItemStyleModel = createModel(cellOption.get("itemStyle"), &parents.parentItemStyleModel);
    let cellModel = createModel(cellOption, &parents.parentCellModel);
    let cellLabelModel = createModel(cellOption.get("label"), &parents.parentLabelModel);

    // Use different z2 because special border may be defined in itemStyle.
    let z2Default =
        if cellOption.get("itemStyle").truthy() { zrCellDefault.special } else { zrCellDefault.normal };
    let z2 = cellModel.getShallow("z2").or(z2Default).to_number();
    let tooltipOptionShow = tooltipOption.get("show").truthy();

    let itemStyle = cellItemStyleModel.getItemStyle(&[], None);
    let shape = optimizeRect(shape, &itemStyle);
    let cellRect = createMatrixRect(shape, &itemStyle, z2);
    group.add(&cellRect);

    let cursorOption = cellModel.get("cursor");
    if !cursorOption.is_nullish() {
        cellRect.attrKey("cursor", cursorOption);
    }
    let mut cellText = None;

    if !textValue.is_nullish() {
        let mut text = textValue.to_js_string();

        let formatter = cellLabelModel.getShallow("formatter");
        if formatter.truthy() {
            let mut params = obj! {
                componentType: "matrix",
                componentIndex: matrixModel.componentIndex,
                name: text.clone(),
                value: textValue.clone(),
                coord: xyLocator.to_vec(),
            };
            params.set("$vars", vec![Value::from("name"), "value".into(), "coord".into()]);
            if let Some(formatter) = formatter.as_str() {
                text = formatTplSimple(formatter, &params, false);
            } else if let Some(formatter) = formatter.as_func() {
                let formattedText = (formatter.0)(&[params.into()]);
                if !formattedText.is_nullish() {
                    text = formattedText.to_js_string();
                }
            }
        }

        setLabelStyle(
            &cellRect,
            // Currently do not support other states (`emphasis`, `select`, `blur`)
            &LabelStatesModels::normal(cellLabelModel.clone()),
            &SetLabelStyleOpt {
                defaultText: DefaultText::Text(text.clone().into()),
                common: TextCommonParams {
                    autoOverflowArea: Some(true),
                    // By default based on boundingRect. But boundingRect contains borderWidth,
                    // and borderWidth is half outside the cell. Thus specific `layoutRect` explicitly.
                    layoutRect: Some(shape),
                    ..TextCommonParams::default()
                },
                ..SetLabelStyleOpt::default()
            },
            None,
        );
        cellText = cellRect.getTextContent();
        if let Some(cellText) = &cellText {
            cellText.z2.set(z2 + 1.0);

            let isTruncated = {
                let style = cellText.style();
                let overflow = style.at("overflow");
                overflow.truthy() && !overflow.is("none") && style.at("lineOverflow").truthy()
            };
            if isTruncated {
                // `overflow: 'break'/'breakAll'/'truncate'` does not guarantee prevention of overflow
                // when space is insufficient. Use a `clipPath` in such case.
                let mut clipShape = shape;
                // `lineWidth` is half outside half inside the bounding rect.
                let lineWidth = cellRect.style().at("lineWidth").clone().or_falsy(0.0).to_number();
                expandOrShrinkRect(&mut clipShape, [lineWidth / 2.0; 4], true, true, [0.0; 2]);
                cellRect.updateInnerText(false);
                let innerTextTrans = invert(&cellText.getLocalTransform());
                clipShape.applyTransform(innerTextTrans.as_ref());
                cellText.setClipPath(&Path::new(toRectShape(clipShape)));
            }
        }

        // At least for text overflow.
        setTooltipConfig(
            &cellRect,
            matrixModel,
            &Str::from(text),
            tooltipOption,
            Some(&obj! { xyLocator: xyLocator.to_vec() }),
        );
    }

    // Set silent
    let triggerEvent = matrixModel.getIgnoreParent("triggerEvent").truthy();
    if let Some(cellText) = &cellText {
        // By default, silent: false is needed for triggerEvent or tooltip interaction.
        let labelSilent = cellLabelModel.get("silent").or(!(triggerEvent || tooltipOptionShow));
        cellText.silent.set(labelSilent.truthy());
        cellText.ignoreHostSilent.set(true);
    }
    let rectSilent = cellModel.get("silent");
    let rectSilent = if rectSilent.is_nullish() {
        // If no background color in cell, set `rect.silent: false` will cause that only
        // the border response to mouse hovering, which is probably weird.
        // So we deliberately make rect non-interactive if `silent` is not explicitly specified,
        // even if `triggerEvent` is set as `true`.
        let style = cellRect.style();
        let fill = style.at("fill");
        fill.is("none") || !fill.truthy()
    } else {
        rectSilent.truthy()
    };
    cellRect.silent.set(rectSilent);

    // Both `cellRect` (typically non-transparent) and `cellText` may trigger events, depending on both
    // `matrix.triggerEvent`, `matrix.xxx.silent` and `matrix.xxx.label.silent` settings.
    if triggerEvent {
        let eventData = obj! {
            componentType: "matrix",
            componentIndex: matrixModel.componentIndex,
            matrixIndex: matrixModel.componentIndex,
            targetType: targetType,
            name: cellText.as_ref().map(|cellText| cellText.style().at("text").clone()).unwrap_or_default(),
            value: textValue.clone(),
            coord: xyLocator.to_vec(),
        };
        getECData(&cellRect).borrow_mut().eventData = Some(eventData);
    }
}

fn toRectShape(rect: BoundingRect) -> RectShape {
    RectShape { x: rect.x, y: rect.y, width: rect.width, height: rect.height, ..RectShape::default() }
}

// Currently `subPixelOptimizeRect` can not be used here because it will break rect alignment.
// Optimize line and rect with the same direction.
fn optimizeRect(mut shape: BoundingRect, style: &Object) -> BoundingRect {
    let lineWidth = style.at("lineWidth");
    if lineWidth.truthy() {
        let lineWidth = lineWidth.to_number();
        let x2Original = shape.x + shape.width;
        let y2Original = shape.y + shape.height;
        shape.x = subPixelOptimize(shape.x, lineWidth, true);
        shape.y = subPixelOptimize(shape.y, lineWidth, true);
        shape.width = subPixelOptimize(x2Original, lineWidth, true) - shape.x;
        shape.height = subPixelOptimize(y2Original, lineWidth, true) - shape.y;
    }
    shape
}

// FIXME: move all of the subpixel process to Matrix.ts resize, otherwise the result of
// `dataToLayout` is not consistent with this rendering, and the caller (like heatmap) can
// not precisely align with the matrix border.
fn createMatrixRect(shape: BoundingRect, style: &Object, z2: f64) -> El {
    let rect = Path::new(toRectShape(optimizeRect(shape, style)));
    rect.setStyle(style);
    rect.z2.set(z2);
    rect
}

/// @param shape x1, y1, x2, y2
fn createMatrixLine(shape: [f64; 4], style: &Object, z2: f64) -> El {
    let [mut x1, mut y1, mut x2, mut y2] = shape;
    let lineWidth = style.at("lineWidth");
    if lineWidth.truthy() {
        let lineWidth = lineWidth.to_number();
        if round(x1 * 2.0) == round(x2 * 2.0) {
            x1 = subPixelOptimize(x1, lineWidth, true);
            x2 = x1;
        }
        if round(y1 * 2.0) == round(y2 * 2.0) {
            y1 = subPixelOptimize(y1, lineWidth, true);
            y2 = y1;
        }
    }
    let line = Path::new(LineShape { x1, y1, x2, y2, ..LineShape::default() });
    line.setStyle(style);
    line.silent.set(true);
    line.z2.set(z2);
    line
}

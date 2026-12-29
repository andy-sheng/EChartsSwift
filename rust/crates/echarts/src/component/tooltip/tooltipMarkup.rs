// Ported from echarts/src/component/tooltip/tooltipMarkup.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};

use crate::data::helper::dataValueHelper::SortOrderComparator;
use crate::model::{Model, SeriesModel};
use crate::util::format::{convertToColorString, encodeHTML, getTooltipMarker, makeValueReadable, TooltipMarkerOpt};
use crate::util::number::getRandomIdBase;
use crate::visual::tokens;

const TOOLTIP_LINE_HEIGHT_CSS: &str = "line-height:1";

fn getTooltipLineHeight(textStyle: &Value) -> String {
    let lineHeight = textStyle.get("lineHeight");
    if lineHeight.is_nullish() {
        TOOLTIP_LINE_HEIGHT_CSS.into()
    } else {
        format!("line-height:{}px", encodeHTML(&lineHeight.to_js_string()))
    }
}

// TODO: more textStyle option
/// nameStyle, valueStyle: a CSS string for 'html', a rich style object for 'richText'
fn getTooltipTextStyle(textStyle: &Value, renderMode: &str) -> (Value, Value) {
    let nameFontColor = textStyle.get("color").clone().or_falsy(tokens::color::tertiary);
    let nameFontSize = textStyle.get("fontSize").clone().or_falsy(12.0);
    let nameFontWeight = textStyle.get("fontWeight").clone().or_falsy("400");
    let valueFontColor = textStyle.get("color").clone().or_falsy(tokens::color::secondary);
    let valueFontSize = textStyle.get("fontSize").clone().or_falsy(14.0);
    let valueFontWeight = textStyle.get("fontWeight").clone().or_falsy("900");

    if renderMode == "html" {
        // `textStyle` is probably from user input, should be encoded to reduce security risk.
        let css = |size: &Value, color: &Value, weight: &Value| {
            format!(
                "font-size:{}px;color:{};font-weight:{}",
                encodeHTML(&size.to_js_string()),
                encodeHTML(&color.to_js_string()),
                encodeHTML(&weight.to_js_string())
            )
        };
        (
            css(&nameFontSize, &nameFontColor, &nameFontWeight).into(),
            css(&valueFontSize, &valueFontColor, &valueFontWeight).into(),
        )
    } else {
        (
            obj! { fontSize: nameFontSize, fill: nameFontColor, fontWeight: nameFontWeight }.into(),
            obj! { fontSize: valueFontSize, fill: valueFontColor, fontWeight: valueFontWeight }.into(),
        )
    }
}

// 0: no gap in this block.
// 1: has max gap in level 1 in this block.
// ...
// See `TooltipMarkupLayoutIntent['innerGapLevel']`.
// (value from UI design)
const HTML_GAPS: [f64; 4] = [0.0, 10.0, 20.0, 30.0];
const RICH_TEXT_GAPS: [&str; 4] = ["", "\n", "\n\n", "\n\n\n"];

/// This is an abstract layer to insulate the upper usage of tooltip content
/// from the different backends according to different `renderMode` ('html' or 'richText').
/// With the help of the abstract layer, it does not need to consider how to create and
/// assemble html or richText snippets when making tooltip content.
///
/// @usage: see `formatTooltip` in `ComponentHooks`, which returns `createTooltipMarkup('section', …)` upstream.
#[derive(Clone)]
pub enum TooltipMarkupFragment {
    Section(TooltipMarkupSection),
    NameValue(TooltipMarkupNameValueBlock),
}

#[derive(Clone, Default)]
pub struct TooltipMarkupSection {
    // Use to make comparison when `sortBlocks: true`.
    pub sortParam: Value,
    pub header: Value,
    // If `noHeader` is `true`, do not display header.
    // Otherwise, always display it even if it is
    // null/undefined/NaN/''... (displayed as '-').
    pub noHeader: bool,
    pub blocks: Vec<TooltipMarkupFragment>,
    // Enable to sort blocks when making final html or richText.
    pub sortBlocks: bool,
    pub valueFormatter: Value,
}

#[derive(Clone, Default)]
pub struct TooltipMarkupNameValueBlock {
    pub sortParam: Value,
    // If `markerType` is nullish, tooltip marker is not used. 'item' or 'subItem' otherwise.
    pub markerType: Value,
    pub markerColor: Value,
    pub name: Value,
    // Also support value is `[121, 555, 94.2]`.
    pub value: Value,
    // If not specified, treat value as normal string or numeric.
    // If needs to display formatted time, set as 'time'.
    // If needs to display original string with numeric guessing, set as 'ordinal'.
    // If both `value` and `valueType` are array, each valueType[i] cooresponds to value[i].
    pub valueType: Value,
    // If `noName` or `noValue` is `true`, do not display name or value.
    // Otherwise, always display them even if they are
    // null/undefined/NaN/''... (displayed as '-').
    pub noName: bool,
    pub noValue: bool,
    pub rawDataIndex: Value,
    pub valueFormatter: Value,
}

impl TooltipMarkupFragment {
    fn sortParam(&self) -> &Value {
        match self {
            TooltipMarkupFragment::Section(frag) => &frag.sortParam,
            TooltipMarkupFragment::NameValue(frag) => &frag.sortParam,
        }
    }

    fn valueFormatter(&self) -> &Value {
        match self {
            TooltipMarkupFragment::Section(frag) => &frag.valueFormatter,
            TooltipMarkupFragment::NameValue(frag) => &frag.valueFormatter,
        }
    }

    /// Clone with another `valueFormatter`; upstream: `extend({ valueFormatter }, frag)`.
    pub fn withValueFormatter(&self, valueFormatter: &Value) -> TooltipMarkupFragment {
        let mut frag = self.clone();
        match &mut frag {
            TooltipMarkupFragment::Section(frag) => frag.valueFormatter = valueFormatter.clone(),
            TooltipMarkupFragment::NameValue(frag) => frag.valueFormatter = valueFormatter.clone(),
        }
        frag
    }
}

// (`createTooltipMarkup` of upstream is the struct construction.)

fn getBuilder(
    frag: &TooltipMarkupFragment,
) -> fn(&TooltipMarkupBuildContext, &TooltipMarkupFragment, f64, &Value) -> Option<String> {
    match frag {
        TooltipMarkupFragment::Section(_) => |ctx, frag, gap, style| {
            let TooltipMarkupFragment::Section(frag) = frag else { unreachable!() };
            buildSection(ctx, frag, gap, style)
        },
        TooltipMarkupFragment::NameValue(_) => |ctx, frag, gap, style| {
            let TooltipMarkupFragment::NameValue(frag) = frag else { unreachable!() };
            buildNameValue(ctx, frag, gap, style)
        },
    }
}

fn getBlockGapLevel(frag: &TooltipMarkupFragment) -> usize {
    if let TooltipMarkupFragment::Section(frag) = frag {
        let mut gapLevel = 0;
        let subBlockLen = frag.blocks.len();
        let hasInnerGap = subBlockLen > 1 || (subBlockLen > 0 && !frag.noHeader);
        for subBlock in &frag.blocks {
            let subGapLevel = getBlockGapLevel(subBlock);
            // If the some of the sub-blocks have some gaps (like 10px) inside, this block
            // should use a larger gap (like 20px) to distinguish those sub-blocks.
            if subGapLevel >= gapLevel {
                let noHeaderSection = matches!(subBlock, TooltipMarkupFragment::Section(sub) if !sub.noHeader);
                gapLevel = subGapLevel
                    + usize::from(
                        hasInnerGap && (
                            // 0 always can not be readable gap level.
                            subGapLevel == 0 || noHeaderSection
                        ),
                    );
            }
        }
        return gapLevel;
    }
    0
}

fn buildSection(
    ctx: &TooltipMarkupBuildContext,
    fragment: &TooltipMarkupSection,
    topMarginForOuterGap: f64,
    toolTipTextStyle: &Value,
) -> Option<String> {
    let noHeader = fragment.noHeader;

    let gaps = getGap(getBlockGapLevel(&TooltipMarkupFragment::Section(fragment.clone())));

    let mut subMarkupTextList: Vec<String> = Vec::new();
    let mut subBlocks: Vec<&TooltipMarkupFragment> = fragment.blocks.iter().collect();

    let orderMode = &ctx.orderMode;
    if fragment.sortBlocks && orderMode.truthy() {
        if orderMode.is("valueAsc") || orderMode.is("valueDesc") {
            let order = if orderMode.is("valueAsc") { "asc" } else { "desc" };
            let comparator = SortOrderComparator::new(order, None);
            subBlocks.sort_by(|a, b| comparator.evaluate(a.sortParam(), b.sortParam()));
        }
        // FIXME 'seriesDesc' necessary?
        else if orderMode.is("seriesDesc") {
            subBlocks.reverse();
        }
    }

    for (idx, subBlock) in subBlocks.iter().enumerate() {
        let valueFormatter = &fragment.valueFormatter;
        // Inherit valueFormatter
        let inherited;
        let subCtx = if valueFormatter.truthy() {
            inherited = TooltipMarkupBuildContext { valueFormatter: valueFormatter.clone(), ..ctx.clone() };
            &inherited
        } else {
            ctx
        };
        let subMarkupText =
            getBuilder(subBlock)(subCtx, subBlock, if idx > 0 { gaps.0 } else { 0.0 }, toolTipTextStyle);
        if let Some(subMarkupText) = subMarkupText {
            subMarkupTextList.push(subMarkupText);
        }
    }

    let subMarkupText = if ctx.renderMode == "richText" {
        subMarkupTextList.join(gaps.1)
    } else {
        wrapBlockHTML(
            toolTipTextStyle,
            &subMarkupTextList.join(""),
            if noHeader { topMarginForOuterGap } else { gaps.0 },
        )
    };

    if noHeader {
        return Some(subMarkupText);
    }

    let displayableHeader = makeValueReadable(&fragment.header, "ordinal", ctx.useUTC);
    let (nameStyle, _) = getTooltipTextStyle(toolTipTextStyle, &ctx.renderMode);
    let tooltipLineHeight = getTooltipLineHeight(toolTipTextStyle);
    if ctx.renderMode == "richText" {
        Some(wrapInlineNameRichText(ctx, &displayableHeader, &nameStyle) + gaps.1 + &subMarkupText)
    } else {
        Some(wrapBlockHTML(
            toolTipTextStyle,
            &format!(
                "<div style=\"{};{};\">{}</div>{}",
                nameStyle.to_js_string(),
                tooltipLineHeight,
                encodeHTML(&displayableHeader),
                subMarkupText
            ),
            topMarginForOuterGap,
        ))
    }
}

fn buildNameValue(
    ctx: &TooltipMarkupBuildContext,
    fragment: &TooltipMarkupNameValueBlock,
    topMarginForOuterGap: f64,
    toolTipTextStyle: &Value,
) -> Option<String> {
    let renderMode = &ctx.renderMode;
    let noName = fragment.noName;
    let noValue = fragment.noValue;
    let noMarker = !fragment.markerType.truthy();
    let name = &fragment.name;
    let useUTC = ctx.useUTC;
    let valueTypeOption = &fragment.valueType;
    let valueFormatter = fragment.valueFormatter.clone().or_falsy(ctx.valueFormatter.clone());

    if noName && noValue {
        return None;
    }

    let markerStr = if noMarker {
        Str::default()
    } else {
        let color = fragment.markerColor.clone().or_falsy(tokens::color::secondary);
        ctx.markupStyleCreator.makeTooltipMarker(&fragment.markerType, &color.to_js_string(), renderMode)
    };
    let readableName = if noName { String::new() } else { makeValueReadable(name, "ordinal", useUTC) };
    let readableValueList: Vec<String> = if noValue {
        Vec::new()
    } else if let Value::Func(formatter) = &valueFormatter {
        let result = (formatter.0)(&[fragment.value.clone(), fragment.rawDataIndex.clone()]);
        match result.as_array() {
            // (Without a result this is empty. Upstream writes "undefined" in a rich text.)
            Some(values) => values.iter().map(Value::to_js_string).collect(),
            None => vec![result.to_js_string()],
        }
    } else {
        let values = fragment.value.as_array().map_or_else(|| vec![fragment.value.clone()], <[Value]>::to_vec);
        values
            .iter()
            .enumerate()
            .map(|(idx, val)| {
                let valueType =
                    if valueTypeOption.as_array().is_some() { valueTypeOption.at(idx) } else { valueTypeOption };
                makeValueReadable(val, valueType.as_str().unwrap_or(""), useUTC)
            })
            .collect()
    };
    let valueAlignRight = !noMarker || !noName;
    // It little weird if only value next to marker but far from marker.
    let valueCloseToMarker = !noMarker && noName;

    let (nameStyle, valueStyle) = getTooltipTextStyle(toolTipTextStyle, renderMode);

    if *renderMode == "richText" {
        Some(
            (if noMarker { String::new() } else { markerStr.to_string() })
                + &(if noName { String::new() } else { wrapInlineNameRichText(ctx, &readableName, &nameStyle) })
                // Value has commas inside, so use ' ' as delimiter for multiple values.
                + &(if noValue {
                    String::new()
                } else {
                    wrapInlineValueRichText(ctx, &readableValueList, valueAlignRight, valueCloseToMarker, &valueStyle)
                }),
        )
    } else {
        Some(wrapBlockHTML(
            toolTipTextStyle,
            &((if noMarker { String::new() } else { markerStr.to_string() })
                + &(if noName { String::new() } else { wrapInlineNameHTML(&readableName, !noMarker, &nameStyle) })
                + &(if noValue {
                    String::new()
                } else {
                    wrapInlineValueHTML(&readableValueList, valueAlignRight, valueCloseToMarker, &valueStyle)
                })),
            topMarginForOuterGap,
        ))
    }
}

#[derive(Clone)]
struct TooltipMarkupBuildContext {
    useUTC: bool,
    renderMode: Str,
    orderMode: Value,
    markupStyleCreator: Rc<TooltipMarkupStyleCreator>,
    valueFormatter: Value,
}

/// @return markupText. `None` means no content.
pub fn buildTooltipMarkup(
    fragment: Option<&TooltipMarkupFragment>,
    markupStyleCreator: &Rc<TooltipMarkupStyleCreator>,
    renderMode: &str,
    orderMode: &Value,
    useUTC: bool,
    toolTipTextStyle: &Value,
) -> Option<String> {
    let fragment = fragment?;

    let builder = getBuilder(fragment);
    let ctx = TooltipMarkupBuildContext {
        useUTC,
        renderMode: Str::new(renderMode),
        orderMode: orderMode.clone(),
        markupStyleCreator: markupStyleCreator.clone(),
        valueFormatter: fragment.valueFormatter().clone(),
    };
    builder(&ctx, fragment, 0.0, toolTipTextStyle)
}

/// html gap, richText gap
fn getGap(gapLevel: usize) -> (f64, &'static str) {
    let gapLevel = gapLevel.min(3);
    (HTML_GAPS[gapLevel], RICH_TEXT_GAPS[gapLevel])
}

fn wrapBlockHTML(textStyle: &Value, encodedContent: &str, topGap: f64) -> String {
    let clearfix = "<div style=\"clear:both\"></div>";
    let marginCSS = format!("margin: {}px 0 0", jsvalue::num_to_string(topGap));
    let tooltipLineHeight = getTooltipLineHeight(textStyle);
    format!("<div style=\"{marginCSS};{tooltipLineHeight};\">{encodedContent}{clearfix}</div>")
}

fn wrapInlineNameHTML(name: &str, leftHasMarker: bool, style: &Value) -> String {
    let marginCss = if leftHasMarker { "margin-left:2px" } else { "" };
    format!("<span style=\"{};{}\">{}</span>", style.to_js_string(), marginCss, encodeHTML(name))
}

fn wrapInlineValueHTML(valueList: &[String], alignRight: bool, valueCloseToMarker: bool, style: &Value) -> String {
    // Do not too close to marker, considering there are multiple values separated by spaces.
    let paddingStr = if valueCloseToMarker { "10px" } else { "20px" };
    let alignCSS = if alignRight { format!("float:right;margin-left:{paddingStr}") } else { String::new() };
    let values: Vec<String> = valueList.iter().map(|value| encodeHTML(value)).collect();
    // Value has commas inside, so use '  ' as delimiter for multiple values.
    format!("<span style=\"{};{}\">{}</span>", alignCSS, style.to_js_string(), values.join("&nbsp;&nbsp;"))
}

fn wrapInlineNameRichText(ctx: &TooltipMarkupBuildContext, name: &str, style: &Value) -> String {
    ctx.markupStyleCreator.wrapRichTextStyle(name, std::slice::from_ref(style))
}

fn wrapInlineValueRichText(
    ctx: &TooltipMarkupBuildContext,
    values: &[String],
    alignRight: bool,
    valueCloseToMarker: bool,
    style: &Value,
) -> String {
    let mut styles = vec![style.clone()];
    let paddingLeft = if valueCloseToMarker { 10.0 } else { 20.0 };
    if alignRight {
        styles.push(obj! { padding: vec![0.0, 0.0, 0.0, paddingLeft], align: "right" }.into());
    }
    // Value has commas inside, so use '  ' as delimiter for multiple values.
    ctx.markupStyleCreator.wrapRichTextStyle(&values.join("  "), &styles)
}

pub fn retrieveVisualColorForTooltipMarker(series: &SeriesModel, dataIndex: usize) -> Str {
    let style = series.getData().getItemVisual(dataIndex, "style");
    let color = style.get(series.hooks.seriesProps().visualDrawType.as_str());
    convertToColorString(color, None)
}

pub fn getPaddingFromTooltipModel(model: &Model, renderMode: &str) -> Value {
    let padding = model.get("padding");
    if !padding.is_nullish() {
        padding
    }
    // We give slightly different to look pretty.
    else if renderMode == "richText" {
        vec![8.0, 10.0].into()
    } else {
        10.0.into()
    }
}

/// The major feature is generate styles for `renderMode: 'richText'`.
/// But it also serves `renderMode: 'html'` to provide
/// "renderMode-independent" API.
pub struct TooltipMarkupStyleCreator {
    pub richTextStyles: RefCell<Object>,

    // Notice that "generate a style name" usually happens repeatedly when mouse is moving and
    // a tooltip is displayed. So we put the `_nextStyleNameId` as a member of each creator
    // rather than static shared by all creators (which will cause it increase to fast).
    _nextStyleNameId: Cell<f64>,
}

impl Default for TooltipMarkupStyleCreator {
    fn default() -> Self {
        TooltipMarkupStyleCreator { richTextStyles: RefCell::default(), _nextStyleNameId: Cell::new(getRandomIdBase()) }
    }
}

impl TooltipMarkupStyleCreator {
    pub fn new() -> Rc<TooltipMarkupStyleCreator> {
        Rc::new(TooltipMarkupStyleCreator::default())
    }

    fn _generateStyleName(&self) -> String {
        let id = self._nextStyleNameId.replace(self._nextStyleNameId.get() + 1.0);
        format!("__EC_aUTo_{}", jsvalue::num_to_string(id))
    }

    /// `markerType`: 'item' or 'subItem'
    pub fn makeTooltipMarker(&self, markerType: &Value, colorStr: &str, renderMode: &str) -> Str {
        let markerId = if renderMode == "richText" { Some(self._generateStyleName()) } else { None };
        let marker = getTooltipMarker(&TooltipMarkerOpt {
            color: colorStr,
            subItem: markerType.is("subItem"),
            richText: renderMode == "richText",
            markerId: markerId.as_deref(),
            ..Default::default()
        });
        match &marker {
            Value::Str(marker) => marker.clone(),
            _ => {
                let markerId = markerId.expect("rich text markers have an id");
                self.richTextStyles.borrow_mut().set(Str::from(markerId), marker.get("style").clone());
                marker.get("content").to_js_string().into()
            }
        }
    }

    /// @usage
    /// ```text
    /// const styledText = markupStyleCreator.wrapRichTextStyle([
    ///     // The styles will be auto merged.
    ///     { fontSize: 12, color: 'blue' },
    ///     { padding: 20 }
    /// ]);
    /// ```
    pub fn wrapRichTextStyle(&self, text: &str, styles: &[Value]) -> String {
        let mut finalStl = Object::new();
        for stl in styles {
            if let Some(stl) = stl.as_object() {
                finalStl.extend(stl);
            }
        }
        let styleName = self._generateStyleName();
        self.richTextStyles.borrow_mut().set(Str::from(styleName.clone()), finalStl);
        format!("{{{styleName}|{text}}}")
    }
}

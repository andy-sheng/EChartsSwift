// Ported from zrender/src/graphic/helper/parseText.ts — keep in sync with upstream
//! Lengths are numbers of UTF-16 units like upstream's, but no character is ever cut in two.

use super::image;
use crate::contain::text::{
    adjustTextX, adjustTextY, ensureFontMeasureInfo, getLineHeight, measureCharWidth, measureWidth, parsePercent,
    FontMeasureInfo,
};
use crate::core::jsMath::max as mathMax;
use crate::core::{BoundingRect, BoundingRectIntersectOpt};
use crate::element::Element;
use crate::tool::color::parseFloat;
use jsvalue::{Object, Str, Value};
use std::rc::Rc;

#[derive(Default)]
pub struct InnerTruncateOption<'a> {
    // If truncate result are less than minChar, ellipsis will not show
    // which is better for user hint in some cases
    pub minChar: Option<f64>,
    // When all truncated, use the placeholder
    pub placeholder: Option<&'a str>,
    pub maxIterations: Option<usize>,
}

struct InnerPreparedTruncateOption<'a> {
    maxIterations: usize,
    placeholder: &'a str,
    ellipsis: &'a str,
    contentWidth: f64,
    containerWidth: f64,
    fontMeasureInfo: Rc<FontMeasureInfo>,
}

/// Show ellipsis if overflow. Returns the text, and whether it is truncated.
pub fn truncateText(
    text: &str, containerWidth: f64, font: &str, ellipsis: Option<&str>, options: &InnerTruncateOption,
) -> (String, bool) {
    if containerWidth == 0.0 || containerWidth.is_nan() {
        return (String::new(), false);
    }

    let options = prepareTruncateOptions(containerWidth, font, ellipsis, options);

    // FIXME
    // It is not appropriate that every line has '...' when truncate multiple lines.
    let mut isTruncated = false;
    let textLines: Vec<String> = text
        .split('\n')
        .map(|line| {
            let (textLine, truncated) = truncateSingleLine(line, &options);
            isTruncated |= truncated;
            textLine
        })
        .collect();
    (textLines.join("\n"), isTruncated)
}

fn prepareTruncateOptions<'a>(
    containerWidth: f64, font: &str, ellipsis: Option<&'a str>, options: &InnerTruncateOption<'a>,
) -> InnerPreparedTruncateOption<'a> {
    let mut ellipsis = ellipsis.unwrap_or("...");
    let minChar = options.minChar.unwrap_or(0.0);
    let fontMeasureInfo = ensureFontMeasureInfo(font);
    let ascCharWidth = fontMeasureInfo.asciiCharWidth;

    // Example 1: minChar: 3, text: 'asdfzxcv', truncate result: 'asdf', but not: 'a...'.
    // Example 2: minChar: 3, text: '维度', truncate result: '维', but not: '...'.
    let containerWidth = mathMax(0.0, containerWidth - 1.0); // Reserve some gap.
    let mut contentWidth = containerWidth;
    let mut i = 0.0;
    while i < minChar && contentWidth >= ascCharWidth {
        contentWidth -= ascCharWidth;
        i += 1.0;
    }

    let mut ellipsisWidth = measureWidth(&fontMeasureInfo, ellipsis);
    if ellipsisWidth > contentWidth {
        ellipsis = "";
        ellipsisWidth = 0.0;
    }

    InnerPreparedTruncateOption {
        maxIterations: options.maxIterations.unwrap_or(2),
        placeholder: options.placeholder.unwrap_or(""),
        ellipsis,
        contentWidth: containerWidth - ellipsisWidth,
        containerWidth,
        fontMeasureInfo,
    }
}

fn truncateSingleLine(textLine: &str, options: &InnerPreparedTruncateOption) -> (String, bool) {
    let containerWidth = options.containerWidth;
    let contentWidth = options.contentWidth;
    let fontMeasureInfo = &options.fontMeasureInfo;

    if containerWidth == 0.0 {
        return (String::new(), false);
    }

    let mut lineWidth = measureWidth(fontMeasureInfo, textLine);

    if lineWidth <= containerWidth {
        return (textLine.to_string(), false);
    }

    let mut textLine = textLine;
    let mut j = 0;
    while !(lineWidth <= contentWidth || j >= options.maxIterations) {
        let subLength = if j == 0 {
            estimateLength(textLine, contentWidth, fontMeasureInfo)
        } else if lineWidth > 0.0 {
            (utf16Length(textLine) as f64 * contentWidth / lineWidth).floor() as usize
        } else {
            0
        };

        textLine = prefix(textLine, subLength);
        lineWidth = measureWidth(fontMeasureInfo, textLine);
        j += 1;
    }

    // upstream also compares after it has added the ellipsis.
    let result = format!("{textLine}{}", options.ellipsis);
    (if result.is_empty() { options.placeholder.to_string() } else { result }, true)
}

fn utf16Length(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// `text.substr(0, length)`
fn prefix(text: &str, length: usize) -> &str {
    let mut units = 0;
    for (i, c) in text.char_indices() {
        units += c.len_utf16();
        if units > length {
            return &text[..i];
        }
    }
    text
}

fn estimateLength(text: &str, contentWidth: f64, fontMeasureInfo: &FontMeasureInfo) -> usize {
    let mut width = 0.0;
    let mut length = 0;
    for c in text.chars() {
        if width >= contentWidth {
            break;
        }
        width += measureCharWidth(fontMeasureInfo, c as u32);
        length += c.len_utf16();
    }
    length
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlainTextContentBlock {
    pub lineHeight: f64,
    // Line height of actual content.
    pub calculatedLineHeight: f64,

    // Calculated based on the text.
    pub contentWidth: f64,
    pub contentHeight: f64,

    // i.e., `retrieve2(style.width/height, contentWidth/contentHeight)`
    pub width: f64,
    pub height: f64,

    // i.e., `contentBlock.width/height + style.padding`
    // `borderWidth` is not included here, because historically Path is placed regardless of `lineWidth`,
    // and `outerWidth`/`outerHeight` is used to calculate placement.
    pub outerWidth: f64,
    pub outerHeight: f64,

    pub lines: Vec<String>,

    // Be `true` if and only if the result text is modified due to overflow, due to
    // settings on either `overflow` or `lineOverflow`
    pub isTruncated: bool,
}

/// The number, also if it is in a string. None if it is missing.
fn number(value: &Value) -> Option<f64> {
    if value.is_nullish() { None } else { Some(value.to_number()) }
}

/// `padding` after it has been normalized: top, right, bottom, left.
pub fn paddingOf(style: &Object) -> Option<[f64; 4]> {
    let padding = style.at("padding");
    padding.truthy().then(|| std::array::from_fn(|i| padding.at(i).to_number()))
}

fn fontOf(style: &Object) -> &str {
    style.at("font").as_str().unwrap_or("")
}

pub fn parsePlainText(
    rawText: &Value, style: &Object, defaultOuterWidth: Option<f64>, defaultOuterHeight: Option<f64>,
) -> PlainTextContentBlock {
    let text = formatText(rawText);

    // textPadding has been normalized
    let overflow = style.at("overflow").as_str();
    let padding = paddingOf(style);
    let paddingH = padding.map_or(0.0, |p| p[1] + p[3]);
    let paddingV = padding.map_or(0.0, |p| p[0] + p[2]);
    let font = fontOf(style);
    let truncate = overflow == Some("truncate");
    let calculatedLineHeight = getLineHeight(font);
    let lineHeight = number(style.at("lineHeight")).unwrap_or(calculatedLineHeight);

    let truncateLineOverflow = style.at("lineOverflow").is("truncate");
    let mut isTruncated = false;

    let width = number(style.at("width")).or(defaultOuterWidth.map(|w| w - paddingH));
    let height = number(style.at("height")).or(defaultOuterHeight.map(|h| h - paddingV));

    let mut lines: Vec<String> = match width {
        _ if text.is_empty() => Vec::new(),
        Some(width) if matches!(overflow, Some("break" | "breakAll")) => {
            wrapText(&text, font, width, overflow == Some("breakAll"), 0.0).lines
        }
        _ => text.split('\n').map(str::to_string).collect(),
    };

    let mut contentHeight = lines.len() as f64 * lineHeight;
    let height = height.unwrap_or(contentHeight);

    // Truncate lines.
    if contentHeight > height && truncateLineOverflow {
        let lineCount = (height / lineHeight).floor();

        isTruncated = isTruncated || lines.len() as f64 > lineCount;
        // `lines.slice(0, lineCount)`: a negative number, which a height smaller than the padding has, counts from the end.
        lines.truncate(if lineCount < 0.0 { lines.len() as f64 + lineCount } else { lineCount } as usize);
        contentHeight = lines.len() as f64 * lineHeight;

        // TODO If show ellipse for line truncate
    }

    if let (false, true, Some(width)) = (text.is_empty(), truncate, width) {
        let options = InnerTruncateOption {
            minChar: number(style.at("truncateMinChar")),
            placeholder: style.at("placeholder").as_str(),
            maxIterations: None,
        };
        let options = prepareTruncateOptions(width, font, style.at("ellipsis").as_str(), &options);
        // Having every line has '...' when truncate multiple lines.
        for line in &mut lines {
            let (textLine, truncated) = truncateSingleLine(line, &options);
            *line = textLine;
            isTruncated |= truncated;
        }
    }

    // Calculate real text width and height
    let fontMeasureInfo = ensureFontMeasureInfo(font);
    let contentWidth = lines.iter().fold(0.0, |width, line| mathMax(measureWidth(&fontMeasureInfo, line), width));
    // When width is not explicitly set, use contentWidth as width.
    let width = width.unwrap_or(contentWidth);

    PlainTextContentBlock {
        lines,
        height,
        outerWidth: width + paddingH,
        outerHeight: height + paddingV,
        lineHeight,
        calculatedLineHeight,
        contentWidth,
        contentHeight,
        width,
        isTruncated,
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RichTextToken {
    pub styleName: Option<Str>,
    pub text: String,

    // Includes `tokenStyle.padding`
    pub width: f64,
    pub height: f64,

    // Inner height exclude padding
    // i.e., `retrieve2(tokenStyle.height, token.contentHeight)`
    pub innerHeight: f64,

    // Width and height of actual text content.
    pub contentHeight: f64,
    pub contentWidth: f64,

    pub lineHeight: f64,
    pub font: String,
    pub align: Option<Str>,
    pub verticalAlign: Option<Str>,

    pub textPadding: Option<[f64; 4]>,

    pub isLineHolder: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RichTextLine {
    pub lineHeight: f64,
    pub width: f64,
    pub tokens: Vec<RichTextToken>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RichTextContentBlock {
    // i.e. `retrieve2(outermostStyle.width, contentWidth)`.
    // exclude outermost style.padding.
    pub width: f64,
    pub height: f64,
    // Calculated text width/height based on content (including tokenStyle.padding).
    pub contentWidth: f64,
    pub contentHeight: f64,
    // i.e., contentBlock.width/height + outermostStyle.padding
    // `borderWidth` is not included here, because historically Path is placed regardless of `lineWidth`,
    // and `outerWidth`/`outerHeight` is used to calculate placement.
    pub outerWidth: f64,
    pub outerHeight: f64,
    pub lines: Vec<RichTextLine>,
    // Be `true` if and only if the result text is modified due to overflow, due to
    // settings on either `overflow` or `lineOverflow`
    pub isTruncated: bool,
}

struct WrapInfo {
    width: f64,
    accumWidth: f64,
    breakAll: bool,
}

/// The next `{name|text}`: where it starts and ends, the name and the text.
///
/// upstream: `STYLE_REG = /\{([a-zA-Z0-9_]+)\|([^}]*)\}/g`
fn nextStyled(text: &str, from: usize) -> Option<(usize, usize, &str, &str)> {
    let bytes = text.as_bytes();
    let mut start = from;
    loop {
        start += text[start..].find('{')?;
        let name = start + 1;
        let bar = name + bytes[name..].iter().take_while(|b| b.is_ascii_alphanumeric() || **b == b'_').count();
        if bar > name && bytes.get(bar) == Some(&b'|') {
            // No later one has an end either.
            let end = bar + 1 + text[bar + 1..].find('}')?;
            return Some((start, end + 1, &text[name..bar], &text[bar + 1..end]));
        }
        start += 1;
    }
}

/// `style.rich[styleName] || {}`
fn richStyle<'a>(style: &'a Object, styleName: Option<&str>, empty: &'a Object) -> &'a Object {
    styleName.and_then(|name| style.at("rich").get(name).as_object()).unwrap_or(empty)
}

/// For example: 'some text {a|some text}other text{b|some text}xxx{c|}xxx'
/// Also consider 'bbbb{a|xxx\nzzz}xxxx\naaaa'.
/// If styleName is undefined, it is plain text.
pub fn parseRichText(
    rawText: &Value, style: &Object, defaultOuterWidth: Option<f64>, defaultOuterHeight: Option<f64>,
    topTextAlign: Option<&Str>, hostEl: &Element,
) -> RichTextContentBlock {
    let mut contentBlock = RichTextContentBlock::default();

    let text = formatText(rawText);
    if text.is_empty() {
        return contentBlock;
    }

    let stlPadding = paddingOf(style);
    let stlPaddingH = stlPadding.map_or(0.0, |p| p[1] + p[3]);
    let stlPaddingV = stlPadding.map_or(0.0, |p| p[0] + p[2]);

    let topWidth = number(style.at("width")).or(defaultOuterWidth.map(|w| w - stlPaddingH));
    let topHeight = number(style.at("height")).or(defaultOuterHeight.map(|h| h - stlPaddingV));

    let overflow = style.at("overflow").as_str();
    let mut wrapInfo = topWidth
        .filter(|_| matches!(overflow, Some("break" | "breakAll")))
        .map(|width| WrapInfo { width, accumWidth: 0.0, breakAll: overflow == Some("breakAll") });

    let mut lastIndex = 0;
    while let Some((start, end, name, inner)) = nextStyled(&text, lastIndex) {
        if start > lastIndex {
            pushTokens(&mut contentBlock, &text[lastIndex..start], style, &mut wrapInfo, None);
        }
        pushTokens(&mut contentBlock, inner, style, &mut wrapInfo, Some(name));
        lastIndex = end;
    }

    if lastIndex < text.len() {
        pushTokens(&mut contentBlock, &text[lastIndex..], style, &mut wrapInfo, None);
    }

    // For `textWidth: xx%`: the line, the token and the percentage.
    let mut pendingList: Vec<(usize, usize, f64)> = Vec::new();

    let mut calculatedHeight = 0.0;
    let mut calculatedWidth = 0.0;

    let truncate = overflow == Some("truncate");
    let truncateLine = style.at("lineOverflow").is("truncate");
    let empty = Object::new();

    // Calculate layout info of tokens.
    let originalLength = contentBlock.lines.len();
    'outer: for i in 0..originalLength {
        let line = &mut contentBlock.lines[i];
        let mut lineHeight = 0.0;
        let mut lineWidth = 0.0;

        for j in 0..line.tokens.len() {
            let token = &mut line.tokens[j];
            let tokenStyle = richStyle(style, token.styleName.as_deref(), &empty);
            // textPadding should not inherit from style.
            let textPadding = paddingOf(tokenStyle);
            token.textPadding = textPadding;
            let paddingH = textPadding.map_or(0.0, |p| p[1] + p[3]);

            token.font = tokenFont(tokenStyle, style).to_string();

            token.contentHeight = getLineHeight(&token.font);
            // textHeight can be used when textVerticalAlign is specified in token.
            // textHeight should not be inherited, consider it can be specified
            // as box height of the block.
            let mut tokenHeight = number(tokenStyle.at("height")).unwrap_or(token.contentHeight);
            token.innerHeight = tokenHeight;

            tokenHeight += textPadding.map_or(0.0, |p| p[0] + p[2]);
            token.height = tokenHeight;
            // Include padding in lineHeight.
            token.lineHeight = number(tokenStyle.at("lineHeight"))
                .or(number(style.at("lineHeight")))
                .unwrap_or(tokenHeight);

            let own = |key: &str| tokenStyle.at(key).as_str().filter(|v| !v.is_empty()).map(Str::new);
            token.align = own("align").or(topTextAlign.cloned());
            token.verticalAlign = own("verticalAlign").or(Some("middle".into()));

            if truncateLine && topHeight.is_some_and(|h| calculatedHeight + token.lineHeight > h) {
                // TODO Add ellipsis on the previous token.
                if j > 0 {
                    line.tokens.truncate(j);
                    line.width = lineWidth;
                    line.lineHeight = lineHeight;
                    calculatedHeight += lineHeight;
                    calculatedWidth = mathMax(calculatedWidth, lineWidth);
                    contentBlock.lines.truncate(i + 1);
                } else {
                    contentBlock.lines.truncate(i);
                }
                contentBlock.isTruncated = contentBlock.isTruncated || contentBlock.lines.len() < originalLength;
                break 'outer;
            }

            let styleTokenWidth = tokenStyle.at("width");
            let tokenWidthNotSpecified = styleTokenWidth.is_nullish() || styleTokenWidth.is("auto");
            let fontMeasureInfo = ensureFontMeasureInfo(&token.font);

            // Percent width, can be `100%`, can be used in drawing separate
            // line when box width is needed to be auto.
            if let Some(percentWidth) = styleTokenWidth.as_str().filter(|w| w.ends_with('%')) {
                pendingList.push((i, j, parseFloat(percentWidth).trunc()));

                token.contentWidth = measureWidth(&fontMeasureInfo, &token.text);
                // Do not truncate in this case, because there is no user case
                // and it is too complicated.
            } else {
                if tokenWidthNotSpecified {
                    // If image is not loaded and textWidth is not specified, calling `getBoundingRect()` will not get
                    // correct result. `hostEl` is laid out again then.
                    let bgImg = tokenStyle.at("backgroundColor").get("image");
                    let size = if bgImg.is_nullish() { None } else { image::sizeOfForLayout(bgImg, hostEl) };
                    if let Some([width, height]) = size {
                        // Update token width from image size.
                        token.width = mathMax(token.width, width * tokenHeight / height);
                    }
                }

                let remainTruncWidth = topWidth.filter(|_| truncate).map(|w| w - lineWidth);

                match remainTruncWidth {
                    Some(remain) if remain < token.width => {
                        if !tokenWidthNotSpecified || remain < paddingH {
                            token.text = String::new();
                            token.width = 0.0;
                            token.contentWidth = 0.0;
                        } else {
                            let options = InnerTruncateOption {
                                minChar: number(style.at("truncateMinChar")),
                                ..Default::default()
                            };
                            let ellipsis = style.at("ellipsis").as_str();
                            let (text, isTruncated) =
                                truncateText(&token.text, remain - paddingH, &token.font, ellipsis, &options);
                            token.text = text;
                            contentBlock.isTruncated |= isTruncated;
                            token.contentWidth = measureWidth(&fontMeasureInfo, &token.text);
                            token.width = token.contentWidth;
                        }
                    }
                    _ => token.contentWidth = measureWidth(&fontMeasureInfo, &token.text),
                }
            }

            token.width += paddingH;

            lineWidth += token.width;
            lineHeight = mathMax(lineHeight, token.lineHeight);
        }

        line.width = lineWidth;
        line.lineHeight = lineHeight;
        calculatedHeight += lineHeight;
        calculatedWidth = mathMax(calculatedWidth, lineWidth);
    }

    contentBlock.width = topWidth.unwrap_or(calculatedWidth);
    contentBlock.height = topHeight.unwrap_or(calculatedHeight);
    contentBlock.contentHeight = calculatedHeight;
    contentBlock.contentWidth = calculatedWidth;

    contentBlock.outerWidth = contentBlock.width + stlPaddingH;
    contentBlock.outerHeight = contentBlock.height + stlPaddingV;

    for (i, j, percentWidth) in pendingList {
        // Should not base on outerWidth, because token can not be placed out of padding.
        if let Some(token) = contentBlock.lines.get_mut(i).and_then(|line| line.tokens.get_mut(j)) {
            token.width = percentWidth / 100.0 * contentBlock.width;
        }
    }

    contentBlock
}

/// `tokenStyle.font || style.font`
fn tokenFont<'a>(tokenStyle: &'a Object, style: &'a Object) -> &'a str {
    let font = fontOf(tokenStyle);
    if font.is_empty() { fontOf(style) } else { font }
}

fn pushTokens(
    block: &mut RichTextContentBlock, str: &str, style: &Object, wrapInfo: &mut Option<WrapInfo>,
    styleName: Option<&str>,
) {
    let isEmptyStr = str.is_empty();
    let empty = Object::new();
    let tokenStyle = richStyle(style, styleName, &empty);
    let lines = &mut block.lines;
    let font = tokenFont(tokenStyle, style);
    let mut newLine = false;
    let mut strLines: Option<Vec<String>> = None;
    let mut linesWidths: Option<Vec<f64>> = None;
    let width = tokenStyle.at("width");

    if let Some(wrapInfo) = wrapInfo {
        let tokenPaddingH = paddingOf(tokenStyle).map_or(0.0, |p| p[1] + p[3]);
        if !width.is_nullish() && !width.is("auto") {
            // Wrap the whole token if tokenWidth if fixed.
            let outerWidth = parsePercent(width, wrapInfo.width) + tokenPaddingH;
            // Not first line
            if !lines.is_empty() && outerWidth + wrapInfo.accumWidth > wrapInfo.width {
                // TODO Support wrap text in token.
                newLine = true;
            }

            wrapInfo.accumWidth = outerWidth;
        } else {
            let res = wrapText(str, font, wrapInfo.width, wrapInfo.breakAll, wrapInfo.accumWidth);
            wrapInfo.accumWidth = res.accumWidth + tokenPaddingH;
            linesWidths = Some(res.linesWidths);
            strLines = Some(res.lines);
        }
    }

    let strLines = strLines.unwrap_or_else(|| str.split('\n').map(str::to_string).collect());

    let fontMeasureInfo = ensureFontMeasureInfo(font);
    for (i, text) in strLines.into_iter().enumerate() {
        let isEmpty = text.is_empty();
        let token = RichTextToken {
            styleName: styleName.map(Str::new),
            isLineHolder: isEmpty && !isEmptyStr,
            width: width.as_f64().unwrap_or_else(|| match &linesWidths {
                Some(widths) => widths[i], // Calculated width in the wrap
                None => measureWidth(&fontMeasureInfo, &text),
            }),
            text,
            ..Default::default()
        };

        // The first token should be appended to the last line if not new line.
        if i == 0 && !newLine {
            if lines.is_empty() {
                lines.push(RichTextLine::default());
            }
            let Some(RichTextLine { tokens, .. }) = lines.last_mut() else { return };

            // Consider cases:
            // (1) ''.split('\n') => ['', '\n', ''], the '' at the first item
            // (which is a placeholder) should be replaced by new token.
            // (2) A image backage, where token likes {a|}.
            // (3) A redundant '' will affect textAlign in line.
            // (4) tokens with the same tplName should not be merged, because
            // they should be displayed in different box (with border and padding).
            if tokens.len() == 1 && tokens[0].isLineHolder {
                tokens[0] = token;
            }
            // Consider text is '', only insert when it is the "lineHolder" or
            // "emptyStr". Otherwise a redundant '' will affect textAlign in line.
            else if !isEmpty || tokens.is_empty() || isEmptyStr {
                tokens.push(token);
            }
        }
        // Other tokens always start a new line.
        else {
            // If there is '', insert it as a placeholder.
            lines.push(RichTextLine { tokens: vec![token], ..Default::default() });
        }
    }
}

fn isAlphabeticLetter(ch: char) -> bool {
    // Unicode Character Ranges
    // https://jrgraphix.net/research/unicode_blocks.php
    // The following ranges may not cover all letter ranges but only the more
    // popular ones. Developers could make pull requests when they find those
    // not covered.
    matches!(ch as u32,
        0x20..=0x24F // Latin
        | 0x370..=0x10FF // Greek, Coptic, Cyrilic, and etc.
        | 0x1200..=0x13FF // Ethiopic and Cherokee
        | 0x1E00..=0x206F // Latin and Greek extended
    )
}

/// If break by word. For latin languages.
fn isWordBreakChar(ch: char) -> bool {
    !isAlphabeticLetter(ch) || ",&?/;] ".contains(ch)
}

#[derive(Debug, Default)]
struct WrappedText {
    // Accum width of last line
    accumWidth: f64,
    lines: Vec<String>,
    linesWidths: Vec<f64>,
}

/// NOTE: The current strategy is that if no enough space, all the text is
/// still displayed, regardless of overflow.
/// A clip path can be used to completely avoid overflow.
fn wrapText(text: &str, font: &str, lineWidth: f64, isBreakAll: bool, lastAccumWidth: f64) -> WrappedText {
    let mut lines: Vec<String> = Vec::new();
    let mut linesWidths: Vec<f64> = Vec::new();
    let mut line = String::new();
    let mut currentWord = String::new();
    let mut currentWordWidth = 0.0;
    let mut accumWidth = 0.0;
    let fontMeasureInfo = ensureFontMeasureInfo(font);

    for ch in text.chars() {
        if ch == '\n' {
            if !currentWord.is_empty() {
                line.push_str(&currentWord);
                accumWidth += currentWordWidth;
            }
            lines.push(std::mem::take(&mut line));
            linesWidths.push(accumWidth);
            // Reset
            currentWord.clear();
            currentWordWidth = 0.0;
            accumWidth = 0.0;
            continue;
        }

        let chWidth = measureCharWidth(&fontMeasureInfo, ch as u32);
        let inWord = !isBreakAll && !isWordBreakChar(ch);

        let before = if lines.is_empty() { lastAccumWidth } else { 0.0 };
        if before + accumWidth + chWidth > lineWidth {
            if accumWidth == 0.0 {
                // If nothing appended yet.
                if inWord {
                    // The word length is still too long for one line
                    // Force break the word
                    lines.push(std::mem::take(&mut currentWord));
                    linesWidths.push(currentWordWidth);

                    currentWord.push(ch);
                    currentWordWidth = chWidth;
                } else {
                    // lineWidth is too small for ch
                    lines.push(ch.to_string());
                    linesWidths.push(chWidth);
                }
            } else if !line.is_empty() || !currentWord.is_empty() {
                if inWord {
                    if line.is_empty() {
                        // The one word is still too long for one line
                        // Force break the word
                        // TODO Keep the word?
                        line = std::mem::take(&mut currentWord);
                        currentWordWidth = 0.0;
                        accumWidth = currentWordWidth;
                    }

                    lines.push(std::mem::take(&mut line));
                    linesWidths.push(accumWidth - currentWordWidth);

                    // Break the whole word
                    currentWord.push(ch);
                    currentWordWidth += chWidth;
                    accumWidth = currentWordWidth;
                } else {
                    // Append lastWord if have
                    if !currentWord.is_empty() {
                        line.push_str(&currentWord);
                        currentWord.clear();
                        currentWordWidth = 0.0;
                    }
                    lines.push(std::mem::take(&mut line));
                    linesWidths.push(accumWidth);

                    line.push(ch);
                    accumWidth = chWidth;
                }
            }

            continue;
        }

        accumWidth += chWidth;

        if inWord {
            currentWord.push(ch);
            currentWordWidth += chWidth;
        } else {
            // Append whole word
            if !currentWord.is_empty() {
                line.push_str(&currentWord);
                // Reset
                currentWord.clear();
                currentWordWidth = 0.0;
            }

            // Append character
            line.push(ch);
        }
    }

    // Append last line.
    line.push_str(&currentWord);
    if !line.is_empty() {
        lines.push(line);
        linesWidths.push(accumWidth);
    }

    if lines.len() == 1 {
        // No new line.
        accumWidth += lastAccumWidth;
    }

    WrappedText { accumWidth, lines, linesWidths }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalcInnerTextOverflowAreaOut {
    // The input baseX/baseY or modified baseX/baseY, must exists.
    pub baseX: f64,
    pub baseY: f64,
    // Calculated outer size based on overflowRect
    // NaN indicates don't draw.
    pub outerWidth: Option<f64>,
    pub outerHeight: Option<f64>,
}

/// see `ElementTextConfig['autoOverflowArea']`
pub fn calcInnerTextOverflowArea(
    overflowRect: Option<&BoundingRect>, baseX: f64, baseY: f64, textAlign: Option<&str>,
    textVerticalAlign: Option<&str>,
) -> CalcInnerTextOverflowAreaOut {
    let Some(overflowRect) = overflowRect else {
        return CalcInnerTextOverflowAreaOut { baseX, baseY, outerWidth: None, outerHeight: None };
    };

    let textWidth = overflowRect.width * 2.0;
    let textHeight = overflowRect.height * 2.0;
    let textRect = BoundingRect::new(
        adjustTextX(baseX, textWidth, textAlign, false),
        adjustTextY(baseY, textHeight, textVerticalAlign, false),
        textWidth,
        textHeight,
    );
    // If `overflow: break` and no intersection or intersect but no enough space, we still display all text
    // on the edge regardless of the overflow. Although that might be meaningless in production env, it is
    // logically sound and helps in debug. Therefore we use `intersectOpt.clamp`.
    let opt = BoundingRectIntersectOpt { clamp: true, ..Default::default() };
    let mut outIntersectRect = BoundingRect::default();
    BoundingRect::intersect(overflowRect, &textRect, None, &opt, Some(&mut outIntersectRect));
    CalcInnerTextOverflowAreaOut {
        outerWidth: Some(outIntersectRect.width),
        outerHeight: Some(outIntersectRect.height),
        baseX: adjustTextX(outIntersectRect.x, outIntersectRect.width, textAlign, true),
        baseY: adjustTextY(outIntersectRect.y, outIntersectRect.height, textVerticalAlign, true),
    }
}

/// `text != null ? text + '' : ''`
pub fn formatText(text: &Value) -> String {
    if text.is_nullish() { String::new() } else { text.to_js_string() }
}

pub fn tSpanCreateBoundingRect2(
    el: &Element, contentWidth: f64, contentHeight: f64, forceLineWidth: Option<f64>,
) -> BoundingRect {
    let number = |key: &str| el.styleValue(key).or_falsy(0.0).to_number();
    let mut rect = BoundingRect::new(
        adjustTextX(number("x"), contentWidth, el.styleValue("textAlign").as_str(), false),
        adjustTextY(number("y"), contentHeight, el.styleValue("textBaseline").as_str(), false),
        // Text boundary should be the real text width.
        // Otherwise, there will be extra space in the
        // bounding rect calculated.
        contentWidth,
        contentHeight,
    );

    let lineWidth = forceLineWidth.unwrap_or_else(|| if el.hasStroke() { number("lineWidth") } else { 0.0 });
    if lineWidth > 0.0 {
        rect.x -= lineWidth / 2.0;
        rect.y -= lineWidth / 2.0;
        rect.width += lineWidth;
        rect.height += lineWidth;
    }

    rect
}

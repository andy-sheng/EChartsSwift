// Ported from zrender/src/graphic/Text.ts — keep in sync with upstream

use super::constants::*;
use super::displayable::{commonAnimationStyleProp, commonDefaultStyle};
use super::helper::parseText::{
    calcInnerTextOverflowArea, paddingOf, parsePlainText, parseRichText, tSpanCreateBoundingRect2, RichTextToken,
};
use super::shape::RectShape;
use super::{Path, TSpan, ZRImage};
use crate::contain::text::{adjustTextX, adjustTextY};
use crate::core::platform::DEFAULT_FONT;
use crate::core::{BoundingRect, Transformable};
use crate::element::{DefaultTextStyle, El, Element, Kind};
use jsvalue::{num_to_string, obj, Object, Str, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const DEFAULT_STROKE_LINE_WIDTH: f64 = 2.0;

/// upstream: `DEFAULT_TEXT_ANIMATION_PROPS.style`
pub fn textAnimationStyleProp(key: &str) -> bool {
    matches!(
        key,
        "fill" | "stroke" | "fillOpacity" | "strokeOpacity" | "lineWidth" | "fontSize" | "lineHeight" | "width"
            | "height" | "textShadowColor" | "textShadowBlur" | "textShadowOffsetX" | "textShadowOffsetY"
            | "backgroundColor"
            | "padding" // TODO needs normalize padding before animate
            | "borderColor" | "borderWidth"
            | "borderRadius" // TODO needs normalize radius before animate
    ) || commonAnimationStyleProp(key)
}

/// The members of a text that other elements do not have.
pub struct TextData {
    /// Will use this to calculate transform matrix
    /// instead of Element itself if it's give.
    /// Not exposed to developers
    pub(crate) innerTransformable: RefCell<Option<Transformable>>,
    /// Whether the host is the parent of `innerTransformable`.
    pub(crate) innerLocal: Cell<bool>,

    // Be `true` if and only if the result text is modified due to overflow, due to
    // settings on either `overflow` or `lineOverflow`. Based on this the caller can
    // take some action like showing the original text in a particular tip.
    // Only take effect after rendering. So do not visit it before it.
    pub isTruncated: Cell<bool>,

    pub(crate) _children: RefCell<Vec<El>>,
    _childCursor: Cell<usize>,

    _defaultStyle: RefCell<Rc<DefaultTextStyle>>,
}

impl TextData {
    // Can be set in Element. To calculate text fill automatically when textContent is inside element
    pub(crate) fn setDefaultTextStyle(&self, defaultTextStyle: DefaultTextStyle) {
        *self._defaultStyle.borrow_mut() = Rc::new(defaultTextStyle);
    }
}

/// Creates texts, for example `ZRText::new(obj! { text: "hello", fill: "red" })`.
pub struct ZRText;

impl ZRText {
    pub fn new(style: Object) -> El {
        let data = TextData {
            innerTransformable: RefCell::new(None),
            innerLocal: Cell::new(false),
            isTruncated: Cell::new(false),
            _children: RefCell::default(),
            _childCursor: Cell::new(0),
            _defaultStyle: RefCell::new(Rc::new(DefaultTextStyle { fill: "#000".into(), ..Default::default() })),
        };
        let el = Element::create("text", Kind::Text(data), REDRAW_BIT | STYLE_CHANGED_BIT);
        *el.style.borrow_mut() = style;
        el
    }
}

impl Element {
    /// The members that only a text has.
    pub fn asText(&self) -> Option<&TextData> {
        if let Kind::Text(text) = &self.kind { Some(text) } else { None }
    }

    pub(crate) fn _updateText(&self, data: &TextData) {
        // Update children
        if self.styleChanged() {
            // PENDING: (See HOVER_LAYER_CONSTRAINTS_TEXT)
            self._updateSubTexts(data);
        }

        for child in data._children.borrow().iter() {
            // Set common properties.
            child.zlevel.set(self.zlevel.get());
            child.z.set(self.z.get());
            child.z2.set(self.z2.get());
            child.culling.set(self.culling.get());
            child.cursor.replace(self.cursor.borrow().clone());
            child.invisible.set(self.invisible.get());
        }
    }

    /// False if the text is not attached to a host and has its own transform.
    pub(crate) fn _updateInnerTransform(&self, data: &TextData) -> bool {
        let mut inner = data.innerTransformable.borrow_mut();
        let Some(inner) = &mut *inner else { return false };
        let host = if data.innerLocal.get() { self.hostTarget() } else { None };
        inner.updateTransform(host.and_then(|host| host.transform()).as_ref());
        if inner.transform.is_some() {
            self.tfMut().transform = inner.transform;
        }
        true
    }

    fn _updateSubTexts(&self, data: &TextData) {
        // Reset child visit cursor
        data._childCursor.set(0);

        normalizeTextStyle(&mut self.style.borrow_mut());
        let style = self.style.borrow().clone();
        if style.at("rich").truthy() {
            self._updateRichTexts(data, &style);
        } else {
            self._updatePlainTexts(data, &style);
        }

        data._children.borrow_mut().truncate(data._childCursor.get());

        self.styleUpdated();
    }

    pub(crate) fn _textBoundingRect(&self, data: &TextData) -> BoundingRect {
        if self.styleChanged() {
            self._updateSubTexts(data);
        }
        self._rect.get().unwrap_or_else(|| {
            // TODO: Optimize when using width and overflow: wrap/truncate
            let mut rect: Option<BoundingRect> = None;
            for child in data._children.borrow().iter() {
                let mut childRect = child.getBoundingRect();
                childRect.applyTransform(Some(&child.getLocalTransform()));
                match &mut rect {
                    Some(rect) => rect.union(&childRect),
                    None => rect = Some(childRect),
                }
            }
            let rect = rect.unwrap_or_default();
            self._rect.set(Some(rect));
            rect
        })
    }

    /// `isType`: whether an old child can be used again.
    fn _getOrCreateChild(&self, data: &TextData, isType: fn(&Element) -> bool, create: fn() -> El) -> El {
        let cursor = data._childCursor.replace(data._childCursor.get() + 1);
        let mut children = data._children.borrow_mut();
        let child = match children.get(cursor) {
            Some(child) if isType(child) => child.clone(),
            old => {
                let exists = old.is_some();
                let child = create();
                if exists {
                    children[cursor] = child.clone();
                } else {
                    children.push(child.clone());
                }
                child
            }
        };
        child.setZr(self.zr().as_ref());
        // TODO to users parent can only be group.
        *child.parent.borrow_mut() = Rc::downgrade(&self.el());
        child
    }

    fn _createTSpan(&self, data: &TextData) -> El {
        self._getOrCreateChild(data, |el| matches!(el.kind, Kind::TSpan), || TSpan::new(Object::new()))
    }

    fn _updatePlainTexts(&self, data: &TextData, style: &Object) {
        let textFont = style.at("font").clone().or_falsy(DEFAULT_FONT);
        let textPadding = paddingOf(style);

        let defaultStyle = data._defaultStyle.borrow().clone();
        let textAlign = stringOf(style.at("align")).or(defaultStyle.align.clone()).unwrap_or("left".into());
        let verticalAlign =
            stringOf(style.at("verticalAlign")).or(defaultStyle.verticalAlign.clone()).unwrap_or("top".into());

        let area = calcInnerTextOverflowArea(
            defaultStyle.overflowRect.as_ref(),
            numberOf(style, "x"),
            numberOf(style, "y"),
            Some(&textAlign),
            Some(&verticalAlign),
        );
        let baseX = area.baseX;
        let baseY = area.baseY;

        let contentBlock = parsePlainText(style.at("text"), style, area.outerWidth, area.outerHeight);
        let needDrawBg = needDrawBackground(style);
        let bgColorDrawn = style.at("backgroundColor").truthy();

        let outerHeight = contentBlock.outerHeight;
        let outerWidth = contentBlock.outerWidth;

        let lineHeight = contentBlock.lineHeight;

        data.isTruncated.set(contentBlock.isTruncated);

        let mut textX = baseX;
        let mut textY = adjustTextY(baseY, contentBlock.contentHeight, Some(&verticalAlign), false);

        if needDrawBg {
            // Consider performance, do not call getTextWidth util necessary.
            let boxX = adjustTextX(baseX, outerWidth, Some(&textAlign), false);
            let boxY = adjustTextY(baseY, outerHeight, Some(&verticalAlign), false);
            self._renderBackground(data, style, style, boxX, boxY, outerWidth, outerHeight);
        }
        // PENDING:
        //  Should text bounding rect contains style.padding, style.width, style.height when NO background
        //  and border displayed? It depends on how to define "boundingRect". HTML `getBoundingClientRect`
        //  contains padding in that case. But currently ZRText does not.
        //  If implement that, an extra invisible Rect may need to be added as the placeholder for the bounding
        //  rect computation, considering animation of padding. But will it degrade performance for the most
        //  used plain texts cases?

        // `textBaseline` is set as 'middle'.
        textY += lineHeight / 2.0;

        if let Some(textPadding) = &textPadding {
            textX = getTextXForPadding(baseX, &textAlign, textPadding);
            if verticalAlign == "top" {
                textY += textPadding[0];
            } else if verticalAlign == "bottom" {
                textY -= textPadding[2];
            }
        }

        let useDefaultFill = !style.contains_key("fill");
        let textFill = getFill(if useDefaultFill { &defaultStyle.fill } else { style.at("fill") });
        // If we use "auto lineWidth" widely, it probably bring about some bad case.
        // So the current strategy is:
        // If `style.fill` is specified (i.e., `useDefaultFill` is `false`)
        // (A) And if `textConfig.insideStroke/outsideStroke` is not specified as a color
        //   (i.e., `defaultStyle.autoStroke` is `true`), we do not actually display
        //   the auto stroke because we can not make sure wether the stoke is approperiate to
        //   the given `fill`.
        // (B) But if `textConfig.insideStroke/outsideStroke` is specified as a color,
        // we give the auto lineWidth to display the given stoke color.
        let usingDefaultStroke =
            !style.contains_key("stroke") && !bgColorDrawn && (!defaultStyle.autoStroke || useDefaultFill);
        let defaultLineWidth = if usingDefaultStroke { DEFAULT_STROKE_LINE_WIDTH } else { 0.0 };
        let textStroke = getStroke(if usingDefaultStroke { &defaultStyle.stroke } else { style.at("stroke") });

        let hasShadow = style.at("textShadowBlur").to_number() > 0.0;

        for line in contentBlock.lines {
            let el = self._createTSpan(data);
            // Always create new style.
            let mut subElStyle = Object::new();
            subElStyle.set("text", line);
            subElStyle.set("x", textX);
            subElStyle.set("y", textY);
            // Always set textAlign and textBase line, because it is difficute to calculate
            // textAlign from prevEl, and we dont sure whether textAlign will be reset if
            // font set happened.
            subElStyle.set("textAlign", textAlign.clone());
            // Force baseline to be "middle". Otherwise, if using "top", the
            // text will offset downward a little bit in font "Microsoft YaHei".
            subElStyle.set("textBaseline", "middle");
            subElStyle.set("opacity", self.styleValue("opacity"));
            // Fill after stroke so the outline will not cover the main part.
            subElStyle.set("strokeFirst", true);

            if hasShadow {
                subElStyle.set("shadowBlur", style.at("textShadowBlur").clone().or_falsy(0.0));
                subElStyle.set("shadowColor", style.at("textShadowColor").clone().or_falsy("transparent"));
                subElStyle.set("shadowOffsetX", style.at("textShadowOffsetX").clone().or_falsy(0.0));
                subElStyle.set("shadowOffsetY", style.at("textShadowOffsetY").clone().or_falsy(0.0));
            }

            // Always override default fill and stroke value.
            subElStyle.set("stroke", textStroke.clone());
            subElStyle.set("fill", textFill.clone());

            if textStroke.truthy() {
                subElStyle.set("lineWidth", style.at("lineWidth").clone().or_falsy(defaultLineWidth));
                subElStyle.set("lineDash", style.at("lineDash").clone());
                subElStyle.set("lineDashOffset", style.at("lineDashOffset").clone().or_falsy(0.0));
            }

            subElStyle.set("font", textFont.clone());
            setSeparateFont(&mut subElStyle, style);
            el.useStyle(subElStyle);

            textY += lineHeight;

            // Always set tspan bounding rect to guarantee the consistency if users lays out based
            // on these bounding rects.
            el.setBoundingRect(tSpanCreateBoundingRect2(
                &el,
                contentBlock.contentWidth,
                contentBlock.calculatedLineHeight,
                // Should text bounding rect includes text stroke width?
                // Pros:
                //   - Intuitively, and by convention, bounding rect of `Path` always includes stroke width.
                // Cons:
                //   - It's unpredictable for users whether "auto stroke" is applied. If stroke width is included
                //     and multiple texts are laid out based on its bounding rect, the position of texts may vary
                //     and is unpredictable - especially in limited space (e.g., see echarts pie label cases).
                //   - "auto stroke" attempts to use the same color as the background to make the border to be
                //     invisible in most cases, thus it might be more reasonable to be excluded from bounding rect.
                // Conclusion:
                //   - If users specifies style.stroke, it will be included into the bounding rect as normal.
                //     Otherwise, keep the stroke width as `0` in this case to guarantee consistency of bounding
                //     rect based layout, regardless of whether "auto stroke" is applied.
                usingDefaultStroke.then_some(0.0),
            ));
        }
    }

    fn _updateRichTexts(&self, data: &TextData, style: &Object) {
        let defaultStyle = data._defaultStyle.borrow().clone();

        let textAlign = stringOf(style.at("align")).or(defaultStyle.align.clone());
        let verticalAlign = stringOf(style.at("verticalAlign")).or(defaultStyle.verticalAlign.clone());

        let area = calcInnerTextOverflowArea(
            defaultStyle.overflowRect.as_ref(),
            numberOf(style, "x"),
            numberOf(style, "y"),
            textAlign.as_deref(),
            verticalAlign.as_deref(),
        );

        // TODO Only parse when text changed?
        let contentBlock =
            parseRichText(style.at("text"), style, area.outerWidth, area.outerHeight, textAlign.as_ref(), self);

        let contentWidth = contentBlock.width;
        let outerWidth = contentBlock.outerWidth;
        let outerHeight = contentBlock.outerHeight;

        data.isTruncated.set(contentBlock.isTruncated);

        let boxX = adjustTextX(area.baseX, outerWidth, textAlign.as_deref(), false);
        let boxY = adjustTextY(area.baseY, outerHeight, verticalAlign.as_deref(), false);
        let mut xLeft = boxX;
        let mut lineTop = boxY;

        if let Some(textPadding) = paddingOf(style) {
            xLeft += textPadding[3];
            lineTop += textPadding[0];
        }

        let xRight = xLeft + contentWidth;

        if needDrawBackground(style) {
            self._renderBackground(data, style, style, boxX, boxY, outerWidth, outerHeight);
        }
        let bgColorDrawn = style.at("backgroundColor").truthy();

        for line in &contentBlock.lines {
            let tokens = &line.tokens;
            let lineHeight = line.lineHeight;

            let mut remainedWidth = line.width;
            let mut leftIndex = 0;
            let mut lineXLeft = xLeft;
            let mut lineXRight = xRight;
            // One more than upstream's, which can be -1.
            let mut rightEnd = tokens.len();
            let place = |token: &RichTextToken, x: f64, textAlign: &'static str| {
                self._placeToken(data, token, style, lineHeight, lineTop, x, textAlign, bgColorDrawn);
            };

            while let Some(token) = tokens.get(leftIndex).filter(|t| t.align.as_deref().is_none_or(|a| a == "left")) {
                place(token, lineXLeft, "left");
                remainedWidth -= token.width;
                lineXLeft += token.width;
                leftIndex += 1;
            }

            while rightEnd > 0 && tokens[rightEnd - 1].align.as_deref() == Some("right") {
                let token = &tokens[rightEnd - 1];
                place(token, lineXRight, "right");
                remainedWidth -= token.width;
                lineXRight -= token.width;
                rightEnd -= 1;
            }

            // The other tokens are placed as textAlign 'center' if there is enough space.
            lineXLeft += (contentWidth - (lineXLeft - xLeft) - (xRight - lineXRight) - remainedWidth) / 2.0;
            while leftIndex < rightEnd {
                let token = &tokens[leftIndex];
                // Consider width specified by user, use 'center' rather than 'left'.
                place(token, lineXLeft + token.width / 2.0, "center");
                lineXLeft += token.width;
                leftIndex += 1;
            }

            lineTop += lineHeight;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn _placeToken(
        &self, data: &TextData, token: &RichTextToken, style: &Object, lineHeight: f64, lineTop: f64, mut x: f64,
        textAlign: &'static str, parentBgColorDrawn: bool,
    ) {
        let empty = Object::new();
        let rich = token.styleName.as_deref().map(|name| style.at("rich").get(name));
        let tokenStyle = rich.and_then(Value::as_object).unwrap_or(&empty);

        // 'ctx.textBaseline' is always set as 'middle', for sake of
        // the bias of "Microsoft YaHei".
        let mut y = match token.verticalAlign.as_deref() {
            Some("top") => lineTop + token.height / 2.0,
            Some("bottom") => lineTop + lineHeight - token.height / 2.0,
            _ => lineTop + lineHeight / 2.0,
        };

        if !token.isLineHolder && needDrawBackground(tokenStyle) {
            let left = match textAlign {
                "right" => x - token.width,
                "center" => x - token.width / 2.0,
                _ => x,
            };
            let top = y - token.height / 2.0;
            self._renderBackground(data, tokenStyle, style, left, top, token.width, token.height);
        }
        let bgColorDrawn = tokenStyle.at("backgroundColor").truthy();

        if let Some(textPadding) = &token.textPadding {
            x = getTextXForPadding(x, textAlign, textPadding);
            y -= token.height / 2.0 - textPadding[0] - token.innerHeight / 2.0;
        }

        let el = self._createTSpan(data);
        // Always create new style.
        let mut subElStyle = Object::new();

        let defaultStyle = data._defaultStyle.borrow().clone();
        // The first of the two styles that has the key
        let own = |key: &str| tokenStyle.get(key).or_else(|| style.get(key));
        let ownFill = own("fill");
        let useDefaultFill = ownFill.is_none();
        let textFill = getFill(ownFill.unwrap_or(&defaultStyle.fill));
        let ownStroke = own("stroke");
        // See the strategy explained `_updatePlainTexts`.
        let usingDefaultStroke = ownStroke.is_none()
            && !bgColorDrawn
            && !parentBgColorDrawn
            && (!defaultStyle.autoStroke || useDefaultFill);
        let defaultLineWidth = if usingDefaultStroke { DEFAULT_STROKE_LINE_WIDTH } else { 0.0 };
        let textStroke = match ownStroke {
            Some(stroke) => getStroke(stroke),
            None if usingDefaultStroke => getStroke(&defaultStyle.stroke),
            None => Value::Null,
        };

        // `tokenStyle[key] || style[key]`
        let either = |key: &str| tokenStyle.at(key).clone().or_falsy(style.at(key).clone());
        // The first one of these that is not null
        let retrieve = |key: &str| tokenStyle.at(key).clone().or(style.at(key).clone());
        let hasShadow =
            tokenStyle.at("textShadowBlur").to_number() > 0.0 || style.at("textShadowBlur").to_number() > 0.0;

        subElStyle.set("text", token.text.clone());
        subElStyle.set("x", x);
        subElStyle.set("y", y);
        if hasShadow {
            subElStyle.set("shadowBlur", either("textShadowBlur").or_falsy(0.0));
            subElStyle.set("shadowColor", either("textShadowColor").or_falsy("transparent"));
            subElStyle.set("shadowOffsetX", either("textShadowOffsetX").or_falsy(0.0));
            subElStyle.set("shadowOffsetY", either("textShadowOffsetY").or_falsy(0.0));
        }

        subElStyle.set("textAlign", textAlign);
        // Force baseline to be "middle". Otherwise, if using "top", the
        // text will offset downward a little bit in font "Microsoft YaHei".
        subElStyle.set("textBaseline", "middle");
        let font = if token.font.is_empty() { DEFAULT_FONT.into() } else { Str::new(&token.font) };
        subElStyle.set("font", font);
        subElStyle.set("opacity", retrieve("opacity").or(1.0));

        // TODO inherit each item from top style in token style?
        setSeparateFont(&mut subElStyle, tokenStyle);

        if textStroke.truthy() {
            subElStyle.set("lineWidth", retrieve("lineWidth").or(defaultLineWidth));
            subElStyle.set("lineDash", retrieve("lineDash"));
            subElStyle.set("lineDashOffset", style.at("lineDashOffset").clone().or_falsy(0.0));
            subElStyle.set("stroke", textStroke);
        }
        if textFill.truthy() {
            subElStyle.set("fill", textFill);
        }
        el.useStyle(subElStyle);

        // NOTE: Should not call dirtyStyle after setBoundingRect. Or it will be cleared.
        el.setBoundingRect(tSpanCreateBoundingRect2(
            &el,
            token.contentWidth,
            token.contentHeight,
            // See the strategy explained `_updatePlainTexts`.
            usingDefaultStroke.then_some(0.0),
        ));
    }

    #[allow(clippy::too_many_arguments)]
    fn _renderBackground(
        &self, data: &TextData, style: &Object, topStyle: &Object, x: f64, y: f64, width: f64, height: f64,
    ) {
        let textBackgroundColor = style.at("backgroundColor");
        let textBorderWidth = style.at("borderWidth");
        let textBorderColor = style.at("borderColor");
        let hasBorder = textBorderWidth.truthy() && textBorderColor.truthy();
        let isImageBg = textBackgroundColor.get("image").truthy();
        let isPlainOrGradientBg = textBackgroundColor.truthy() && !isImageBg;

        let mut rectEl = None;
        let mut rectStyle = obj! { fill: Value::Null };
        if isPlainOrGradientBg || style.at("lineHeight").truthy() || hasBorder {
            // Background is color
            let el = self._getOrCreateChild(
                data,
                |el| el.shape::<RectShape>().is_some(),
                || Path::new(RectShape::default()),
            );
            if let Some(mut rectShape) = el.shapeMut::<RectShape>() {
                rectShape.x = x;
                rectShape.y = y;
                rectShape.width = width;
                rectShape.height = height;
                rectShape.r = style.at("borderRadius").clone();
            }
            el.dirtyShape();
            rectEl = Some(el);
        }

        let mut imgEl = None;
        if isPlainOrGradientBg {
            rectStyle.set("fill", textBackgroundColor.clone());
            rectStyle.set("fillOpacity", style.at("fillOpacity").clone().or(1.0));
        } else if isImageBg {
            let el = self._getOrCreateChild(
                data,
                |el| matches!(el.kind, Kind::Image(_)),
                || ZRImage::new(Object::new()),
            );
            // TODO: upstream does the layout again after the image is loaded.
            el.setStyle(&obj! {
                image: textBackgroundColor.get("image").clone(), x: x, y: y, width: width, height: height,
            });
            imgEl = Some(el);
        }

        if let (true, Some(rectEl)) = (hasBorder, &rectEl) {
            rectStyle.set("lineWidth", textBorderWidth.clone());
            rectStyle.set("stroke", textBorderColor.clone());
            rectStyle.set("strokeOpacity", style.at("strokeOpacity").clone().or(1.0));
            rectStyle.set("lineDash", style.at("borderDash").clone());
            rectStyle.set("lineDashOffset", style.at("borderDashOffset").clone().or_falsy(0.0));
            if let Some(path) = rectEl.asPath() {
                path.strokeContainThreshold.set(0.0);
            }

            // Making shadow looks better.
            let lineWidth = textBorderWidth.to_number();
            if isPlainOrGradientBg && !textBackgroundColor.is("none") && !textBorderColor.is("none") && lineWidth > 0.0
            {
                rectStyle.set("strokeFirst", true);
                rectStyle.set("lineWidth", lineWidth * 2.0);
            }
        }

        // The style of the text has default values, unlike the one of a token.
        let shadowColor = if std::ptr::eq(style, topStyle) { commonDefaultStyle("shadowColor") } else { None };
        let commonStyle = obj! {
            shadowBlur: style.at("shadowBlur").clone().or_falsy(0.0),
            shadowColor: style.get("shadowColor").cloned().or(shadowColor).unwrap_or_default().or_falsy("transparent"),
            shadowOffsetX: style.at("shadowOffsetX").clone().or_falsy(0.0),
            shadowOffsetY: style.at("shadowOffsetY").clone().or_falsy(0.0),
            opacity: style.at("opacity").clone().or(topStyle.at("opacity").clone()).or(1.0),
        };
        match (rectEl, imgEl) {
            (Some(rectEl), _) => {
                rectStyle.extend(&commonStyle);
                rectEl.useStyle(rectStyle);
            }
            (None, Some(imgEl)) => imgEl.setStyle(&commonStyle),
            (None, None) => {}
        }
    }
}

/// upstream: `ZRText.prototype._mergeStyle`
pub fn mergeTextStyle(targetStyle: &mut Object, sourceStyle: &Object) {
    // DO deep merge on rich configurations.
    let sourceRich = sourceStyle.at("rich").as_object();
    let targetRich = targetStyle.at("rich").as_object().cloned();

    targetStyle.extend(sourceStyle);

    // Create a new one if source have rich but target don't
    if let Some(mut rich) = targetRich.or_else(|| sourceRich.map(|_| Object::new())) {
        // If source rich not exists. DON'T override the target rich
        if let Some(sourceRich) = sourceRich {
            // merge rich and assign rich again.
            mergeRich(&mut rich, sourceRich);
        }
        targetStyle.set("rich", rich);
    }
}

fn mergeRich(targetRich: &mut Object, sourceRich: &Object) {
    // Merge by rich names.
    for (richName, source) in sourceRich.iter() {
        let mut target = targetRich.at(richName).as_object().cloned().unwrap_or_default();
        if let Some(source) = source.as_object() {
            target.extend(source);
        }
        targetRich.set(richName.clone(), target);
    }
}

/// upstream: `ZRText.makeFont`
pub fn makeFont(style: &Object) -> Value {
    // FIXME in node-canvas fontWeight is before fontStyle
    // Use `fontSize` `fontFamily` to check whether font properties are defined.
    if hasSeparateFont(style) {
        let part = |key: &str| Some(style.at(key)).filter(|v| !v.is_nullish()).map_or(String::new(), Value::to_js_string);
        let fontSize = parseFontSize(style.at("fontSize"));
        // If font properties are defined, `fontFamily` should not be ignored.
        let fontFamily = style.at("fontFamily").clone().or_falsy("sans-serif").to_js_string();
        let font = [part("fontStyle"), part("fontWeight"), fontSize, fontFamily].join(" ");
        return font.trim().to_string().into();
    }
    style.at("textFont").clone().or_falsy(style.at("font").clone())
}

const FONT_PARTS: [&str; 4] = ["fontStyle", "fontWeight", "fontSize", "fontFamily"];

pub fn parseFontSize(fontSize: &Value) -> String {
    if let Some(fontSize) = fontSize.as_str().filter(|s| s.contains("px") || s.contains("rem") || s.contains("em")) {
        return fontSize.to_string();
    }
    // `+null` is 0, and then upstream writes `nullpx`.
    let size = if fontSize.is_nullish() { f64::NAN } else { fontSize.to_number() };
    if size.is_nan() { "12px".to_string() } else { num_to_string(size) + "px" }
}

fn setSeparateFont(targetStyle: &mut Object, sourceStyle: &Object) {
    for fontProp in FONT_PARTS {
        let val = sourceStyle.at(fontProp);
        if !val.is_nullish() {
            targetStyle.set(fontProp, val.clone());
        }
    }
}

pub fn hasSeparateFont(style: &Object) -> bool {
    !style.at("fontSize").is_nullish() || style.at("fontFamily").truthy() || style.at("fontWeight").truthy()
}

pub fn normalizeTextStyle(style: &mut Object) {
    normalizeStyle(style);
    // TODO inherit each item from top style in token style?
    if let Some(rich) = style.get_mut("rich").and_then(Value::object_mut) {
        rich.values_mut().filter_map(Value::object_mut).for_each(normalizeStyle);
    }
}

fn normalizeStyle(style: &mut Object) {
    let font = makeFont(style);
    style.set("font", font);

    // 'middle' is invalid, convert it to 'center'
    let textAlign = style.at("align").clone();
    style.set("align", match textAlign.as_str() {
        Some("middle") => "center".into(),
        Some("left" | "right" | "center") => textAlign,
        None if textAlign.is_nullish() => textAlign,
        _ => "left".into(),
    });

    // Compatible with textBaseline.
    let verticalAlign = style.at("verticalAlign").clone();
    style.set("verticalAlign", match verticalAlign.as_str() {
        Some("center") => "middle".into(),
        Some("top" | "bottom" | "middle") => verticalAlign,
        None if verticalAlign.is_nullish() => verticalAlign,
        _ => "top".into(),
    });

    // TODO Should not change the orignal value.
    let textPadding = style.at("padding");
    if textPadding.truthy() {
        let padding = normalizeCssArray(textPadding);
        style.set("padding", padding);
    }
}

/// upstream: `core/util.normalizeCssArray`. Normalize css liked array configuration
/// e.g.
///  3 => [3, 3, 3, 3]
///  [4, 2] => [4, 2, 4, 2]
///  [4, 3, 2] => [4, 3, 2, 3]
pub fn normalizeCssArray(val: &Value) -> Value {
    let Some(array) = val.as_array() else { return vec![val.clone(); 4].into() };
    let at = |i: usize| array[i].clone();
    match array.len() {
        // vertical | horizontal
        2 => vec![at(0), at(1), at(0), at(1)].into(),
        // top | horizontal | bottom
        3 => vec![at(0), at(1), at(2), at(1)].into(),
        _ => val.clone(),
    }
}

/// `value || undefined` for a string
fn stringOf(value: &Value) -> Option<Str> {
    if let Value::Str(s) = value { Some(s.clone()).filter(|s| !s.is_empty()) } else { None }
}

/// `style[key] || 0`
fn numberOf(style: &Object, key: &str) -> f64 {
    let n = style.at(key).to_number();
    if n.is_nan() { 0.0 } else { n }
}

fn getStroke(stroke: &Value) -> Value {
    if stroke.is("transparent") { Value::Null } else { getFill(stroke) }
}

fn getFill(fill: &Value) -> Value {
    if fill.is_nullish() || fill.is("none") {
        Value::Null
    }
    // TODO pattern and gradient?
    else if fill.get("image").truthy() || fill.get("colorStops").truthy() {
        "#000".into()
    } else {
        fill.clone()
    }
}

fn getTextXForPadding(x: f64, textAlign: &str, textPadding: &[f64; 4]) -> f64 {
    match textAlign {
        "right" => x - textPadding[1],
        "center" => x + textPadding[3] / 2.0 - textPadding[1] / 2.0,
        _ => x + textPadding[3],
    }
}

fn needDrawBackground(style: &Object) -> bool {
    style.at("backgroundColor").truthy()
        || style.at("lineHeight").truthy()
        || (style.at("borderWidth").truthy() && style.at("borderColor").truthy())
}

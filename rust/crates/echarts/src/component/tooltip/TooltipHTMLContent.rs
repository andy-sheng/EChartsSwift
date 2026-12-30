// Ported from echarts/src/component/tooltip/TooltipHTMLContent.ts — keep in sync with upstream
//! upstream: a `<div>` above the canvas, which the browser fills with the HTML of the content, places and moves.
//!
//! A native host has no DOM. `htmlLayout` does what the browser does with the HTML, and `el` is a group in the canvas of the
//! chart, above everything else, that has the size, the place, the delays and the transitions of the `<div>`. What only a page
//! has is left out: `className`, `appendTo`, `appendToBody`.

use std::cell::{Cell, RefCell};
use std::f64::consts::{PI, SQRT_2};
use std::rc::{Rc, Weak};

use jsvalue::{num_to_string, obj, Str, Value};
use zrender::animation::{AnimationEasing, Clip, ClipProps};
use zrender::core::{platform, PathProxy};
use zrender::graphic::shape::{shape, BuildOptions, RectShape};
use zrender::graphic::{Group, Path, TSpan, ZRImage};
use zrender::tool::color;
use zrender::{El, ElementEvent, ZRender};

use super::helper::shouldTooltipConfine;
use super::htmlLayout::{layoutHTML, Layout, Part, Shadow};
use super::tooltipMarkup::{getPaddingFromTooltipModel, TooltipMarkupStyleCreator};
use super::TooltipContent;
use crate::core::Api;
use crate::model::Model;
use crate::util::format::convertToColorString;

/// upstream: the `z-index` of `gCssText`
const Z_INDEX: f64 = 9999999.0;

// (`position`, `display`, `border-style` and `z-index` are what `el` is.)
const gCssText: &str = "border-style:solid;white-space:nowrap;";

const transitionCurve: &str = "cubic-bezier(0.23,1,0.32,1)";

/// Marks `el`. An image of the chart has no tooltip, see `getDataURL`.
pub struct IsHTMLTooltip;

fn mirrorPos(pos: &str) -> &'static str {
    match pos {
        "left" => "right",
        "right" => "left",
        "top" => "bottom",
        _ => "top",
    }
}

/// A corner of a square that points at the element. upstream: the HTML of it
struct Arrow {
    /// The side of the tooltip where it is
    pos: &'static str,
    /// The distance from that side to the square before it is rotated
    offset: f64,
    size: f64,
    /// Clockwise
    rotateDeg: f64,
    borderWidth: f64,
    borderColor: Str,
    backgroundColor: Value,
}

fn assembleArrow(tooltipModel: &Model, borderColor: &Value, arrowPosition: &Value) -> Option<Arrow> {
    let arrowPosition = arrowPosition.as_str().filter(|position| *position != "inside")?;

    let backgroundColor = tooltipModel.get("backgroundColor");
    let borderWidth = tooltipModel.get("borderWidth").to_number();

    let borderColor = convertToColorString(borderColor, None);
    let arrowPos = mirrorPos(arrowPosition);
    let arrowSize = f64::max(borderWidth.round() * 1.5, 6.0);
    let rotateDeg: f64 = match arrowPos {
        "left" => -225.0,
        "right" => -45.0,
        "top" => 225.0,
        _ => 45.0,
    };
    let rotateRadian = rotateDeg * PI / 180.0;
    let arrowWH = arrowSize + borderWidth;
    let rotatedWH = arrowWH * rotateRadian.cos().abs() + arrowWH * rotateRadian.sin().abs();
    let arrowOffset =
        (((rotatedWH - SQRT_2 * borderWidth) / 2.0 + SQRT_2 * borderWidth - (rotatedWH - arrowWH) / 2.0) * 100.0).round() / 100.0;

    Some(Arrow { pos: arrowPos, offset: arrowOffset, size: arrowSize, rotateDeg, borderWidth, borderColor, backgroundColor })
}

/// Milliseconds of the transitions that the style has. `None`: it changes at once.
///
/// upstream: the CSS property `transition`
#[derive(Clone, Copy, Default)]
struct Transition {
    display: Option<f64>,
    place: Option<f64>,
}

fn assembleTransition(duration: f64, onlyFadeTransition: bool, enableDisplayTransition: bool) -> Transition {
    Transition {
        display: enableDisplayTransition.then_some(duration * 1000.0 / 2.0),
        place: (!onlyFadeTransition).then_some(duration * 1000.0),
    }
}

/// If using float on style, the final width of the dom might
/// keep changing slightly while mouse move. So `toFixed(0)` them.
fn assembleTransform(x: f64, y: f64) -> [f64; 2] {
    [x.round(), y.round()]
}

fn assembleFont(textStyleModel: &Model) -> String {
    let mut cssText: Vec<String> = Vec::new();

    let fontSize = textStyleModel.get("fontSize");
    let color = textStyleModel.getTextColor(false);

    if color.truthy() {
        cssText.push(format!("color:{}", color.to_js_string()));
    }

    cssText.push(format!("font:{}", textStyleModel.getFont()));

    let lineHeight = textStyleModel.get("lineHeight").or((fontSize.to_number() * 3.0 / 2.0).round());

    if fontSize.truthy() {
        cssText.push(format!("line-height:{}px", lineHeight.to_js_string()));
    }

    let shadowColor = textStyleModel.get("textShadowColor");
    let shadowBlur = textStyleModel.get("textShadowBlur").or_falsy(0.0);
    let shadowOffsetX = textStyleModel.get("textShadowOffsetX").or_falsy(0.0);
    let shadowOffsetY = textStyleModel.get("textShadowOffsetY").or_falsy(0.0);
    if shadowColor.truthy() && shadowBlur.truthy() {
        cssText.push(format!(
            "text-shadow:{}px {}px {}px {}",
            shadowOffsetX.to_js_string(),
            shadowOffsetY.to_js_string(),
            shadowBlur.to_js_string(),
            shadowColor.to_js_string()
        ));
    }

    for name in ["decoration", "align"] {
        let val = textStyleModel.get(name);
        if val.truthy() {
            cssText.push(format!("text-{name}:{}", val.to_js_string()));
        }
    }

    cssText.join(";")
}

/// (The transition is not in it, see `show`.)
fn assembleCssText(tooltipModel: &Model) -> String {
    let mut cssText: Vec<String> = Vec::new();
    let backgroundColor = tooltipModel.get("backgroundColor");
    let textStyleModel = tooltipModel.getModel("textStyle");
    let padding = getPaddingFromTooltipModel(tooltipModel, "html");
    let shadow = |name: &str| tooltipModel.get(name).to_js_string();
    let boxShadow = format!(
        "{}px {}px {}px {}",
        shadow("shadowOffsetX"),
        shadow("shadowOffsetY"),
        shadow("shadowBlur"),
        shadow("shadowColor")
    );

    cssText.push(format!("box-shadow:{boxShadow}"));

    if backgroundColor.truthy() {
        cssText.push(format!("background-color:{}", backgroundColor.to_js_string()));
    }

    // Border style
    for (name, camelCase) in [("width", "borderWidth"), ("color", "borderColor"), ("radius", "borderRadius")] {
        let val = tooltipModel.get(camelCase);
        if !val.is_nullish() {
            let unit = if name == "color" { "" } else { "px" };
            let values: Vec<String> =
                val.as_array().unwrap_or(std::slice::from_ref(&val)).iter().map(|val| val.to_js_string() + unit).collect();
            cssText.push(format!("border-{name}:{}", values.join(" ")));
        }
    }

    // Text style
    cssText.push(assembleFont(&textStyleModel));

    // Padding
    if !padding.is_nullish() {
        let sides = padding.as_array().unwrap_or(std::slice::from_ref(&padding));
        cssText.push(format!("padding:{}px", sides.iter().map(Value::to_js_string).collect::<Vec<_>>().join("px ")));
    }

    cssText.join(";") + ";"
}

fn makeStyleCoord(zr: &ZRender, zrX: f64, zrY: f64) -> [f64; 4] {
    [zrX, zrY, zrX / zr.getWidth(), zrY / zr.getHeight()]
}

pub struct TooltipHTMLContent {
    /// The content knows itself for its timers and event handlers.
    this: Weak<TooltipHTMLContent>,

    pub el: El,

    _zr: Rc<ZRender>,

    _show: Cell<bool>,

    _styleCoord: Cell<[f64; 4]>,

    _enterable: Cell<bool>,

    _alwaysShowContent: Cell<bool>,
    /// A `platform::setTimeout` id; `0` is none.
    _hideTimeout: Cell<f64>,
    /// Hide delay time
    _hideDelay: Cell<f64>,

    _inContent: Cell<bool>,
    _firstShow: Cell<bool>,
    _longHide: Cell<bool>,
    /// Record long-time hide
    _longHideTimeout: Cell<f64>,

    _enableDisplayTransition: Cell<bool>,

    // What the browser keeps of a `<div>`
    innerHTML: RefCell<String>,
    arrow: RefCell<Option<Arrow>>,
    cssText: RefCell<String>,
    transition: Cell<Transition>,
    /// `tooltip.textStyle.rich`. This is not in upstream: a formatter of an app can use `{name|text}`, as in the formatters of
    /// labels, instead of HTML with styles.
    rich: RefCell<Value>,
    /// Whether the content or the style have changed since the elements were created
    isStale: Cell<bool>,
    size: Cell<[f64; 2]>,
    /// The part of `opacity` that belongs to the style, and the one that belongs to showing and hiding
    opacity: Cell<f64>,
    visibility: Cell<f64>,
    /// What `visibility` is, or is changing to
    isVisible: Cell<bool>,
    fading: RefCell<Option<Rc<Clip>>>,
    /// Where it is, or where it is moving to
    place: Cell<[f64; 2]>,
    moving: RefCell<Option<Rc<Clip>>>,
}

impl TooltipHTMLContent {
    pub fn new(api: &Api) -> Rc<TooltipHTMLContent> {
        let zr = api.getZr();
        let el = Group::new();
        el.setInner(Rc::new(IsHTMLTooltip));
        el.ignore.set(true);
        zr.add(&el);

        let content = Rc::new_cyclic(|this: &Weak<TooltipHTMLContent>| TooltipHTMLContent {
            this: this.clone(),
            el,
            _styleCoord: Cell::new(makeStyleCoord(&zr, api.getWidth() / 2.0, api.getHeight() / 2.0)),
            _zr: zr,
            _show: Cell::new(false),
            _enterable: Cell::new(true),
            _alwaysShowContent: Cell::new(false),
            _hideTimeout: Cell::new(0.0),
            _hideDelay: Cell::new(0.0),
            _inContent: Cell::new(false),
            _firstShow: Cell::new(true),
            _longHide: Cell::new(true),
            _longHideTimeout: Cell::new(0.0),
            _enableDisplayTransition: Cell::new(false),
            innerHTML: RefCell::default(),
            arrow: RefCell::default(),
            cssText: RefCell::default(),
            transition: Cell::default(),
            rich: RefCell::default(),
            isStale: Cell::new(false),
            size: Cell::new([0.0, 0.0]),
            opacity: Cell::new(1.0),
            visibility: Cell::new(0.0),
            isVisible: Cell::new(false),
            fading: RefCell::default(),
            place: Cell::new([0.0, 0.0]),
            moving: RefCell::default(),
        });

        let handler = |handle: fn(&TooltipHTMLContent, &ElementEvent)| {
            let this = Rc::downgrade(&content);
            move |event: &ElementEvent| {
                if let Some(this) = this.upgrade() {
                    handle(&this, event);
                }
            }
        };
        content.el.events.on(
            "mouseover",
            handler(|this, _| {
                // clear the timeout in hideLater and keep showing tooltip
                if this._enterable.get() {
                    platform::clearTimeout(this._hideTimeout.replace(0.0));
                    this._show.set(true);
                }
                this._inContent.set(true);
            }),
        );
        content.el.events.on(
            "mouseout",
            handler(|this, event| {
                // (`mouseleave` is not for the way from one element in it to another one.)
                let ([x, y], [width, height]) = (this._currentPlace(), this.size.get());
                let [dx, dy] = [event.offsetX - x, event.offsetY - y];
                if dx >= 0.0 && dy >= 0.0 && dx < width && dy < height {
                    return;
                }
                // set `_inContent` to `false` before `hideLater`
                this._inContent.set(false);

                if this._enterable.get() && this._show.get() {
                    this.hideLater(this._hideDelay.get());
                }
            }),
        );
        // What happens on a `<div>` above the canvas does not happen on the chart.
        for name in ["mousemove", "mousedown", "mouseup", "click", "dblclick", "contextmenu", "mousewheel"] {
            content.el.events.on(name, |event: &ElementEvent| event.cancelBubble.set(true));
        }

        content
    }

    fn _currentPlace(&self) -> [f64; 2] {
        let tf = self.el.tf();
        [tf.x, tf.y]
    }

    /// Creates the elements for the present content and style, as a browser does it before somebody asks for the size.
    fn _updateLayout(&self) {
        if !self.isStale.replace(false) {
            return;
        }
        // They stay in the display list until the next frame, where a touch that has just changed the content would find them.
        self.el.eachChild(|child, _| child.ignore.set(true));
        self.el.removeAll();
        let html = self.innerHTML.borrow();
        if html.is_empty() {
            self.size.set([0.0, 0.0]);
            return;
        }
        let layout = layoutHTML(&self.cssText.borrow(), &html, self._zr.getWidth(), &self.rich.borrow());
        self.size.set([layout.width, layout.height]);
        self.opacity.set(layout.opacity);
        for child in createElements(&layout, self.arrow.borrow().as_ref()) {
            child.zlevel.set(Z_INDEX);
            self.el.add(&child);
        }
        self._applyOpacity();
    }

    fn _applyOpacity(&self) {
        let opacity = self.opacity.get() * self.visibility.get();
        self.el.eachChild(|child, _| child.setStyleValue("opacity", opacity));
    }

    /// Starts a transition of the style, or changes it at once.
    fn _transit(
        &self, clip: &RefCell<Option<Rc<Clip>>>, duration: Option<f64>, onframe: impl Fn(&TooltipHTMLContent, f64) + 'static,
    ) {
        if let Some(clip) = clip.take() {
            self._zr.animation.removeClip(&clip);
        }
        let Some(life) = duration.filter(|duration| *duration > 0.0) else {
            return onframe(self, 1.0);
        };
        let this = self.this.clone();
        let started = Clip::new(ClipProps {
            life,
            onframe: Box::new(move |percent| match this.upgrade() {
                Some(this) => {
                    onframe(&this, percent);
                    this.el.markRedraw();
                    true
                }
                None => false,
            }),
            ..Default::default()
        });
        started.setEasing(&AnimationEasing::Name(transitionCurve.into()));
        self._zr.animation.addClip(&started);
        self._zr.wakeUp();
        clip.replace(Some(started));
    }

    fn _setVisible(&self, visible: bool, duration: Option<f64>) {
        if self.isVisible.replace(visible) == visible && duration.is_some() {
            return;
        }
        let from = self.visibility.get();
        let to = visible as u8 as f64;
        self._transit(&self.fading, duration, move |this, percent| {
            this.visibility.set(from + (to - from) * percent);
            this._applyOpacity();
            if percent == 1.0 && !visible {
                this.el.hide();
            }
        });
    }

    fn _setTransform(&self, place: [f64; 2], duration: Option<f64>) {
        if self.place.replace(place) == place && duration.is_some() {
            // It is there, or on its way.
            return;
        }
        let from = self._currentPlace();
        self._transit(&self.moving, duration.filter(|_| from != place), move |this, percent| {
            this.el.setPosition(from[0] + (place[0] - from[0]) * percent, from[1] + (place[1] - from[1]) * percent);
            this.el.markRedraw();
        });
    }

    /// when `alwaysShowContent` is true,
    /// move the tooltip after chart resized
    fn _moveIfResized(&self) {
        // The ratio of left to width
        let ratioX = self._styleCoord.get()[2];
        // The ratio of top to height
        let ratioY = self._styleCoord.get()[3];
        self.moveTo(ratioX * self._zr.getWidth(), ratioY * self._zr.getHeight());
    }

    fn hide(&self) {
        self._setVisible(false, self.transition.get().display.filter(|_| self._enableDisplayTransition.get()));
        self._show.set(false);
        let this = self.this.clone();
        self._longHideTimeout.set(platform::setTimeout(
            move || {
                if let Some(this) = this.upgrade() {
                    this._longHide.set(true);
                }
            },
            500.0,
        ));
    }
}

impl TooltipContent for TooltipHTMLContent {
    /// Update when tooltip is rendered
    fn update(&self, tooltipModel: &Model) {
        // move tooltip if chart resized
        let alwaysShowContent = tooltipModel.get("alwaysShowContent").truthy();
        if alwaysShowContent {
            self._moveIfResized();
        }

        // update alwaysShowContent
        self._alwaysShowContent.set(alwaysShowContent);

        self._enableDisplayTransition
            .set(tooltipModel.get("displayTransition").truthy() && tooltipModel.get("transitionDuration").to_number() > 0.0);
    }

    fn show(&self, tooltipModel: &Model, nearPointColor: &Value) {
        platform::clearTimeout(self._hideTimeout.replace(0.0));
        platform::clearTimeout(self._longHideTimeout.replace(0.0));
        if self.innerHTML.borrow().is_empty() {
            self._setVisible(false, None);
        } else {
            let styleCoord = self._styleCoord.get();
            let transitionDuration = tooltipModel.get("transitionDuration").to_number();
            // Animation transition. Do not animate when transitionDuration <= 0.
            let transition = if !self._firstShow.get() && transitionDuration > 0.0 {
                assembleTransition(transitionDuration, self._longHide.get(), self._enableDisplayTransition.get())
            } else {
                Transition::default()
            };
            self.transition.set(transition);
            // If mouse occasionally move over the tooltip, a mouseout event will be
            // triggered by canvas, and cause some unexpectable result like dragging
            // stop, "unfocusAdjacency". Here `pointer-events: none` is used to solve
            // it. Although it is not supported by IE8~IE10, fortunately it is a rare
            // scenario.
            self.el.silent.set(!self._enterable.get());
            // initial transform
            self._setTransform(assembleTransform(styleCoord[0], styleCoord[1]), transition.place);
            let extraCssText = tooltipModel.get("extraCssText").or_falsy("").to_js_string();
            let nearPointColor = convertToColorString(nearPointColor, None);
            let cssText = format!("{gCssText}{}border-color:{nearPointColor};{extraCssText}", assembleCssText(tooltipModel));
            let rich = tooltipModel.get(["textStyle", "rich"]);
            if *self.cssText.borrow() != cssText || *self.rich.borrow() != rich {
                self.cssText.replace(cssText);
                self.rich.replace(rich);
                self.isStale.set(true);
            }
            self.el.show();
            self._setVisible(true, transition.display);
        }

        self._show.set(true);
        self._firstShow.set(false);
        self._longHide.set(false);
    }

    fn setContent(
        &self,
        content: &Value,
        _markers: &Rc<TooltipMarkupStyleCreator>,
        tooltipModel: &Model,
        borderColor: &Value,
        arrowPosition: &Value,
    ) {
        self.isStale.set(true);
        let mut arrow = None;
        if arrowPosition.as_str().is_some() && tooltipModel.get("trigger").is("item") && !shouldTooltipConfine(tooltipModel) {
            arrow = assembleArrow(tooltipModel, borderColor, arrowPosition);
        }
        self.arrow.replace(arrow);
        self.innerHTML.replace(match content {
            Value::Str(content) => content.to_string(),
            // (upstream shows nothing, because it expects DOM nodes, which cannot exist here.)
            Value::Num(content) => num_to_string(*content),
            _ => String::new(),
        });
    }

    fn setEnterable(&self, enterable: bool) {
        self._enterable.set(enterable);
    }

    fn getSize(&self) -> [f64; 2] {
        self._updateLayout();
        self.size.get()
    }

    fn removeArrow(&self) {
        if self.arrow.take().is_some() {
            self.isStale.set(true);
            self._updateLayout();
        }
    }

    fn moveTo(&self, zrX: f64, zrY: f64) {
        let styleCoord = makeStyleCoord(&self._zr, zrX, zrY);
        self._styleCoord.set(styleCoord);
        self._setTransform(assembleTransform(styleCoord[0], styleCoord[1]), self.transition.get().place);
    }

    fn hideLater(&self, time: f64) {
        if self._show.get() && !(self._inContent.get() && self._enterable.get()) && !self._alwaysShowContent.get() {
            if time != 0.0 && !time.is_nan() {
                self._hideDelay.set(time);
                // Set show false to avoid invoke hideLater multiple times
                self._show.set(false);
                let this = self.this.clone();
                self._hideTimeout.set(platform::setTimeout(
                    move || {
                        if let Some(this) = this.upgrade() {
                            this.hide();
                        }
                    },
                    time,
                ));
            } else {
                self.hide();
            }
        }
    }

    fn isShow(&self) -> bool {
        self._show.get()
    }

    fn dispose(&self) {
        platform::clearTimeout(self._hideTimeout.replace(0.0));
        platform::clearTimeout(self._longHideTimeout.replace(0.0));
        for clip in [&self.fading, &self.moving] {
            if let Some(clip) = clip.take() {
                self._zr.animation.removeClip(&clip);
            }
        }
        self._zr.remove(&self.el);
    }
}

// ------------------------------------------------------------------ What a browser paints

shape! {
    /// Everything around a rounded rectangle, up to a distance
    AroundShape, "around" {
        width: f64 = 0.0,
        height: f64 = 0.0,
        r: f64 = 0.0,
        distance: f64 = 0.0,
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let AroundShape { width, height, distance, .. } = *self;
            let r = f64::min(self.r, f64::min(width, height) / 2.0);
            ctx.rect(-distance, -distance, width + 2.0 * distance, height + 2.0 * distance);
            // The other way around, so it is a hole.
            ctx.moveTo(r, 0.0);
            ctx.arc(r, r, r, -PI / 2.0, -PI, true);
            ctx.lineTo(0.0, height - r);
            ctx.arc(r, height - r, r, PI, PI / 2.0, true);
            ctx.lineTo(width - r, height);
            ctx.arc(width - r, height - r, r, PI / 2.0, 0.0, true);
            ctx.lineTo(width, r);
            ctx.arc(width - r, r, r, 0.0, -PI / 2.0, true);
            ctx.closePath();
        }
    }
}

fn createElements(layout: &Layout, arrow: Option<&Arrow>) -> Vec<El> {
    let mut elements = Vec::new();
    let Layout { width, height, borderWidth, radius, .. } = *layout;
    let background = Path::new(RectShape { width, height, r: radius.into(), ..Default::default() });
    // (Also without a color, because the pointer has to find it.)
    let color = layout.background.clone().unwrap_or_else(|| "transparent".into());
    background.setStyleValue("fill", color.clone());
    if let Some(shadow) = &layout.shadow {
        if color::parse(&color).is_some_and(|[.., alpha]| alpha >= 1.0) {
            setShadow(&background, shadow);
        } else {
            // In a browser, the shadow does not depend on the background and is not below it, where one would see it.
            let below = Path::new(RectShape { width, height, r: radius.into(), ..Default::default() });
            below.silent.set(true);
            setShadow(&below, shadow);
            let distance = 2.0 * shadow.blur + shadow.offsetX.abs() + shadow.offsetY.abs();
            below.setClipPath(&Path::new(AroundShape { width, height, r: radius, distance }));
            elements.push(below);
        }
    }
    elements.push(background);
    if borderWidth > 0.0 {
        if let Some(color) = &layout.borderColor {
            elements.push(createBorder([0.0, 0.0, width, height], [radius; 4], color, borderWidth));
        }
    }
    if let Some(arrow) = arrow {
        elements.extend(createArrow(layout, arrow));
    }
    for part in &layout.parts {
        match part {
            Part::Rect { rect: [x, y, width, height], radius, color } => {
                let r = Value::from(&radius[..]);
                let el = Path::new(RectShape { x: *x, y: *y, width: *width, height: *height, r });
                el.setStyleValue("fill", color.clone());
                elements.push(el);
            }
            Part::Border { rect, radius, color, width } => elements.push(createBorder(*rect, *radius, color, *width)),
            Part::Image { rect: [x, y, width, height], src } => {
                let style = obj! { image: src.clone(), x: *x, y: *y, width: *width, height: *height };
                elements.push(ZRImage::new(style));
            }
            Part::Text { x, y, width, text, style } => {
                let el = TSpan::new(obj! {
                    text: text.clone(),
                    font: style.font(),
                    fill: style.color.clone(),
                    x: *x,
                    y: *y,
                    textAlign: "left",
                    textBaseline: "middle"
                });
                if let Some(shadow) = &style.shadow {
                    setShadow(&el, shadow);
                }
                if let Some(link) = style.link.clone() {
                    el.cursor.replace("pointer".into());
                    el.events.on("click", move |_| platform::openLink(&link.href, &link.target));
                }
                elements.push(el);
                let lineWidth = f64::max((style.fontSize / 16.0).round(), 1.0);
                for (has, dy) in [(style.underline, 0.45), (style.lineThrough, 0.05)] {
                    if has {
                        let y = (*y + dy * style.fontSize).round();
                        let line = Path::new(RectShape { x: *x, y, width: *width, height: lineWidth, ..Default::default() });
                        line.setStyleValue("fill", style.color.clone());
                        line.silent.set(true);
                        elements.push(line);
                    }
                }
            }
        }
    }
    elements
}

fn setShadow(el: &El, shadow: &Shadow) {
    el.setStyle(&obj! {
        shadowBlur: shadow.blur,
        shadowColor: shadow.color.clone(),
        shadowOffsetX: shadow.offsetX,
        shadowOffsetY: shadow.offsetY
    });
}

/// `rect` and `radius` are those of the outer side of the border.
fn createBorder(rect: [f64; 4], radius: [f64; 4], color: &Str, lineWidth: f64) -> El {
    let half = lineWidth / 2.0;
    let [x, y, width, height] = rect;
    let r = Value::from(&radius.map(|radius| f64::max(radius - half, 0.0))[..]);
    let el = Path::new(RectShape { x: x + half, y: y + half, width: width - lineWidth, height: height - lineWidth, r });
    el.setStyle(&obj! { fill: "none", stroke: color.clone(), lineWidth: lineWidth });
    el
}

fn createArrow(layout: &Layout, arrow: &Arrow) -> Vec<El> {
    let whole = arrow.size + arrow.borderWidth;
    // Inside of the border of the tooltip
    let [width, height] = [layout.width - 2.0 * layout.borderWidth, layout.height - 2.0 * layout.borderWidth];
    let center = match arrow.pos {
        "left" => [-arrow.offset + whole / 2.0, height / 2.0],
        "right" => [width + arrow.offset - whole / 2.0, height / 2.0],
        "top" => [width / 2.0, -arrow.offset + whole / 2.0],
        _ => [width / 2.0, height + arrow.offset - whole / 2.0],
    };
    let inner = arrow.size;
    let rects = [
        ([0.0, 0.0, whole, whole], arrow.backgroundColor.clone()),
        ([0.0, inner, whole, arrow.borderWidth], arrow.borderColor.clone().into()),
        ([inner, 0.0, arrow.borderWidth, whole], arrow.borderColor.clone().into()),
    ];
    let create = |([x, y, width, height], color): ([f64; 4], Value)| {
        let el = Path::new(RectShape { x: x - whole / 2.0, y: y - whole / 2.0, width, height, ..Default::default() });
        el.setStyleValue("fill", color);
        el.setPosition(center[0] + layout.borderWidth, center[1] + layout.borderWidth);
        el.tfMut().rotation = -arrow.rotateDeg * PI / 180.0;
        el
    };
    rects.into_iter().map(create).collect()
}

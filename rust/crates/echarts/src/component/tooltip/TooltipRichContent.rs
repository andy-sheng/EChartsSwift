// Ported from echarts/src/component/tooltip/TooltipRichContent.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Value};
use zrender::core::platform;
use zrender::graphic::ZRText;
use zrender::{El, ZRender};

use super::tooltipMarkup::{getPaddingFromTooltipModel, TooltipMarkupStyleCreator};
use super::TooltipContent;
use crate::core::Api;
use crate::model::Model;

pub struct TooltipRichContent {
    /// The content knows itself for its timers and event handlers.
    this: RefCell<Weak<TooltipRichContent>>,

    _zr: Rc<ZRender>,

    _show: Cell<bool>,

    _styleCoord: RefCell<[f64; 4]>,

    /// A `platform::setTimeout` id; `0` is none.
    _hideTimeout: Cell<f64>,

    _alwaysShowContent: Cell<bool>,

    _enterable: Cell<bool>,

    _inContent: Cell<bool>,

    _hideDelay: Cell<f64>,

    pub el: RefCell<Option<El>>,
}

impl TooltipRichContent {
    pub fn new(api: &Api) -> Rc<TooltipRichContent> {
        let zr = api.getZr();
        let content = Rc::new(TooltipRichContent {
            this: RefCell::new(Weak::new()),
            _styleCoord: RefCell::new(makeStyleCoord(&zr, api.getWidth() / 2.0, api.getHeight() / 2.0)),
            _zr: zr,
            _show: Cell::new(false),
            _hideTimeout: Cell::new(0.0),
            _alwaysShowContent: Cell::new(false),
            _enterable: Cell::new(true),
            _inContent: Cell::new(false),
            _hideDelay: Cell::new(0.0),
            el: RefCell::default(),
        });
        content.this.replace(Rc::downgrade(&content));
        content
    }

    /// when `alwaysShowContent` is true,
    /// move the tooltip after chart resized
    fn _moveIfResized(&self) {
        let styleCoord = *self._styleCoord.borrow();
        // The ratio of left to width
        let ratioX = styleCoord[2];
        // The ratio of top to height
        let ratioY = styleCoord[3];
        self.moveTo(ratioX * self._zr.getWidth(), ratioY * self._zr.getHeight());
    }

    fn hide(&self) {
        if let Some(el) = &*self.el.borrow() {
            el.hide();
        }
        self._show.set(false);
    }
}

impl TooltipContent for TooltipRichContent {
    /// Update when tooltip is rendered
    fn update(&self, tooltipModel: &Model) {
        let alwaysShowContent = tooltipModel.get("alwaysShowContent").truthy();
        if alwaysShowContent {
            self._moveIfResized();
        }

        // update alwaysShowContent
        self._alwaysShowContent.set(alwaysShowContent);
    }

    fn show(&self, _tooltipModel: &Model, _nearPointColor: &Value) {
        platform::clearTimeout(self._hideTimeout.replace(0.0));

        if let Some(el) = &*self.el.borrow() {
            el.show();
        }
        self._show.set(true);
    }

    /// Set tooltip content
    fn setContent(
        &self,
        content: &Value,
        markupStyleCreator: &Rc<TooltipMarkupStyleCreator>,
        tooltipModel: &Model,
        borderColor: &Value,
        _arrowPosition: &Value,
    ) {
        // (upstream throws on DOM nodes as content, which cannot exist here)
        if let Some(el) = self.el.borrow_mut().take() {
            self._zr.remove(&el);
        }

        let textStyleModel = tooltipModel.getModel("textStyle");

        let el = ZRText::new(obj! {
            rich: markupStyleCreator.richTextStyles.borrow().clone(),
            text: content.clone(),
            lineHeight: 22,
            borderWidth: 1,
            borderColor: borderColor.clone(),
            textShadowColor: textStyleModel.get("textShadowColor"),
            fill: tooltipModel.get(["textStyle", "color"]),
            padding: getPaddingFromTooltipModel(tooltipModel, "richText"),
            verticalAlign: "top",
            align: "left"
        });
        el.z.set(tooltipModel.get("z").to_number());
        for propName in ["backgroundColor", "borderRadius", "shadowColor", "shadowBlur", "shadowOffsetX", "shadowOffsetY"] {
            el.setStyleValue(propName, tooltipModel.get(propName));
        }
        for propName in ["textShadowBlur", "textShadowOffsetX", "textShadowOffsetY"] {
            el.setStyleValue(propName, textStyleModel.get(propName).or_falsy(0.0));
        }

        self._zr.add(&el);

        let this = self.this.borrow().clone();
        el.events.on("mouseover", {
            let this = this.clone();
            move |_| {
                let Some(this) = this.upgrade() else { return };
                // clear the timeout in hideLater and keep showing tooltip
                if this._enterable.get() {
                    platform::clearTimeout(this._hideTimeout.replace(0.0));
                    this._show.set(true);
                }
                this._inContent.set(true);
            }
        });
        el.events.on("mouseout", {
            let this = this.clone();
            move |_| {
                let Some(this) = this.upgrade() else { return };
                if this._enterable.get() && this._show.get() {
                    this.hideLater(this._hideDelay.get());
                }
                this._inContent.set(false);
            }
        });

        self.el.replace(Some(el));
    }

    fn setEnterable(&self, enterable: bool) {
        self._enterable.set(enterable);
    }

    fn getSize(&self) -> [f64; 2] {
        let Some(el) = self.el.borrow().clone() else { return [0.0, 0.0] };
        let bounding = el.getBoundingRect();
        // bounding rect does not include shadow. For renderMode richText,
        // if overflow, it will be cut. So calculate them accurately.
        let shadowOuterSize = calcShadowOuterSize(&el.style());
        [
            bounding.width + shadowOuterSize.left + shadowOuterSize.right,
            bounding.height + shadowOuterSize.top + shadowOuterSize.bottom,
        ]
    }

    fn moveTo(&self, x: f64, y: f64) {
        if let Some(el) = self.el.borrow().clone() {
            let styleCoord = makeStyleCoord(&self._zr, x, y);
            self._styleCoord.replace(styleCoord);
            let x = styleCoord[0];
            let y = styleCoord[1];
            let (borderWidth, shadowOuterSize) = {
                let style = el.style();
                (mathMaxWith0(style.at("borderWidth").clone().or_falsy(0.0).to_number()), calcShadowOuterSize(&style))
            };
            // rich text x, y do not include border.
            el.setProp("x", (x + borderWidth + shadowOuterSize.left).into());
            el.setProp("y", (y + borderWidth + shadowOuterSize.top).into());
            el.markRedraw();
        }
    }

    fn hideLater(&self, time: f64) {
        if self._show.get() && !(self._inContent.get() && self._enterable.get()) && !self._alwaysShowContent.get() {
            if time != 0.0 && !time.is_nan() {
                self._hideDelay.set(time);
                // Set show false to avoid invoke hideLater multiple times
                self._show.set(false);
                let this = self.this.borrow().clone();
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
        if let Some(el) = &*self.el.borrow() {
            self._zr.remove(el);
        }
    }
}

fn mathMaxWith0(val: f64) -> f64 {
    f64::max(0.0, val)
}

struct ShadowOuterSize {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
}

fn calcShadowOuterSize(style: &Object) -> ShadowOuterSize {
    let shadowBlur = mathMaxWith0(style.at("shadowBlur").clone().or_falsy(0.0).to_number());
    let shadowOffsetX = mathMaxWith0(style.at("shadowOffsetX").clone().or_falsy(0.0).to_number());
    let shadowOffsetY = mathMaxWith0(style.at("shadowOffsetY").clone().or_falsy(0.0).to_number());
    ShadowOuterSize {
        left: mathMaxWith0(shadowBlur - shadowOffsetX),
        right: mathMaxWith0(shadowBlur + shadowOffsetX),
        top: mathMaxWith0(shadowBlur - shadowOffsetY),
        bottom: mathMaxWith0(shadowBlur + shadowOffsetY),
    }
}

fn makeStyleCoord(zr: &ZRender, zrX: f64, zrY: f64) -> [f64; 4] {
    [zrX, zrY, zrX / zr.getWidth(), zrY / zr.getHeight()]
}

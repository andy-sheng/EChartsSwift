// Ported from echarts/src/model/mixin/textStyle.ts — keep in sync with upstream

use jsvalue::{obj, Object, Str, Value};
use zrender::core::BoundingRect;
use zrender::graphic::ZRText;

use crate::label::labelStyle::getFont;
use crate::model::Model;

const PATH_COLOR: [&str; 2] = ["textStyle", "color"];

const textStyleParams: [&str; 10] = [
    "fontStyle",
    "fontWeight",
    "fontSize",
    "fontFamily",
    "padding",
    "lineHeight",
    "rich",
    "width",
    "height",
    "overflow",
];

impl Model {
    /// Get color property or get color from option.textStyle.color
    // TODO Callback
    pub fn getTextColor(&self, isEmphasis: bool) -> Value {
        match self.getShallow("color") {
            color if color.truthy() => color,
            _ if isEmphasis => Value::Null,
            _ => self.ecModel().map_or(Value::Null, |ecModel| ecModel.get(PATH_COLOR)),
        }
    }

    /// Create font string from fontStyle, fontWeight, fontSize, fontFamily
    pub fn getFont(&self) -> Str {
        let opt = obj! {
            fontStyle: self.getShallow("fontStyle"),
            fontWeight: self.getShallow("fontWeight"),
            fontSize: self.getShallow("fontSize"),
            fontFamily: self.getShallow("fontFamily")
        };
        getFont(&opt, self.ecModel().as_deref())
    }

    pub fn getTextRect(&self, text: &str) -> BoundingRect {
        let mut style = Object::new();
        style.set("text", Value::str(text));
        style.set("verticalAlign", self.getShallow("verticalAlign").or_falsy(self.getShallow("baseline")));
        for param in textStyleParams {
            style.set(param, self.getShallow(param));
        }
        ZRText::new(style).getBoundingRect()
    }
}

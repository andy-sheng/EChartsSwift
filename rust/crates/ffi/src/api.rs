//! The global functions of ECharts that an app needs in its callbacks: `echarts.format`, `time`, `number`, `graphic` and
//! `color`, and `getMap`. Hand-written, not a translation; the functions themselves are the ports.
//!
//! They have one entry, [`ech_call`], with the name that they have in ECharts. The hosts put typed functions over it.

use std::ffi::{c_char, CStr};

use echarts::chart::custom::registerCustomSeries;
use echarts::core::locale::getLocale;
use echarts::core::{getMap, version};
use echarts::util::graphic::{clipPointsByRect, clipRectByRect, rectFrom, rectToObject, registerShape};
use echarts::util::number::{self, NiceMode};
use echarts::util::time::{self, primaryTimeUnits};
use echarts::util::{format, number::parseDate};
use jsvalue::{Func, Object, Str, Value};
use zrender::core::platform;
use zrender::core::PathProxy;
use zrender::graphic::helper::parseText::{truncateText, InnerTruncateOption};
use zrender::graphic::shape::{BuildOptions, Shape};
use zrender::graphic::{Path, ZRText};
use zrender::tool::color::{self, HSLValue, Rgba};

use crate::functions::host_function;
use crate::guarded;
use crate::value::{encode_data, returned, EchValue};

/// The arguments of a call. One that is missing is undefined.
struct Args<'a>(&'a [Value]);

impl<'a> Args<'a> {
    fn at(&self, index: usize) -> &'a Value {
        self.0.get(index).unwrap_or(&Value::Undefined)
    }

    fn number(&self, index: usize) -> f64 {
        self.at(index).to_number()
    }

    fn text(&self, index: usize) -> &'a str {
        self.at(index).as_str().unwrap_or("")
    }

    fn is(&self, index: usize) -> bool {
        self.at(index).truthy()
    }

    fn numbers(&self, index: usize) -> Vec<f64> {
        let list = self.at(index);
        match list.native::<Vec<f64>>() {
            Some(numbers) => numbers.to_vec(),
            None => list.as_array().unwrap_or(&[]).iter().map(Value::to_number).collect(),
        }
    }

    fn pair(&self, index: usize) -> [f64; 2] {
        let numbers = self.numbers(index);
        [0, 1].map(|i| numbers.get(i).copied().unwrap_or(f64::NAN))
    }

    fn rgba(value: &Value) -> Option<Rgba> {
        let at = |i: usize| value.as_array()?.get(i)?.as_f64();
        Some([at(0)?, at(1)?, at(2)?, at(3).unwrap_or(1.0)])
    }

    /// A number, a text like `50%`, a function or nothing
    fn hsl(&self, index: usize, apply: &'a dyn Fn(f64) -> f64) -> Option<HSLValue<'a>> {
        match self.at(index) {
            Value::Num(number) => Some(HSLValue::Num(*number)),
            Value::Str(text) => Some(HSLValue::Str(text)),
            Value::Func(_) => Some(HSLValue::Func(apply)),
            _ => None,
        }
    }

    fn call(&self, index: usize) -> impl Fn(f64) -> f64 + 'a {
        let function = self.at(index).as_func();
        move |old| function.map_or(old, |function| (function.0)(&[old.into()]).to_number())
    }
}

/// `None` if there is no function with this name.
fn call(name: &str, args: Args) -> Option<Value> {
    Some(match name {
        "version" => version.into(),
        "getMap" => getMap(args.text(0)).map(Value::from).unwrap_or_default(),

        "format.addCommas" => format::addCommas(args.at(0)).into(),
        "format.toCamelCase" => format::toCamelCase(args.text(0), args.is(1)).into(),
        "format.normalizeCssArray" => format::normalizeCssArray(args.at(0)),
        "format.encodeHTML" => match args.at(0) {
            source if source.is_nullish() => "".into(),
            source => format::encodeHTML(&source.to_js_string()).into(),
        },
        "format.formatTpl" => {
            let list = match args.at(1) {
                Value::Object(params) => vec![(**params).clone()],
                list => list.as_array().unwrap_or(&[]).iter().filter_map(|p| p.as_object().cloned()).collect(),
            };
            format::formatTpl(args.text(0), &list, args.is(2)).into()
        }
        "format.getTooltipMarker" => {
            let (opt, extraCssText) = (args.at(0), args.at(1));
            let (color, extra) = match opt.as_str() {
                Some(color) => (color, extraCssText),
                None => (opt.get("color").as_str().unwrap_or(""), opt.get("extraCssText")),
            };
            format::getTooltipMarker(&format::TooltipMarkerOpt {
                color,
                extraCssText: extra.as_str().unwrap_or(""),
                subItem: opt.get("type").as_str() == Some("subItem"),
                richText: opt.get("renderMode").as_str() == Some("richText"),
                markerId: opt.get("markerId").as_str(),
            })
        }
        "format.formatTime" => format::formatTime(args.text(0), args.at(1), args.is(2)).into(),
        "format.capitalFirst" => format::capitalFirst(args.text(0)).into(),
        "format.truncateText" => {
            let options = args.at(4);
            let options = InnerTruncateOption {
                minChar: options.get("minChar").as_f64(),
                placeholder: options.get("placeholder").as_str(),
                maxIterations: options.get("maxIterations").as_f64().map(|n| n as usize),
            };
            truncateText(&args.at(0).to_js_string(), args.number(1), args.text(2), args.at(3).as_str(), &options).0.into()
        }
        // upstream: legacy/getTextRect.ts
        "format.getTextRect" => {
            let mut style = Object::new();
            for (index, key) in ["text", "font", "align", "verticalAlign", "padding", "rich"].into_iter().enumerate() {
                style.set(key, args.at(index).clone());
            }
            style.set("overflow", if args.is(6) { "truncate".into() } else { Value::Null });
            style.set("lineHeight", args.at(7).clone());
            rectToObject(&ZRText::new(style).getBoundingRect()).into()
        }

        "time.parse" | "number.parseDate" => parseDate(args.at(0)).0.into(),
        "time.format" => {
            let locale = args.at(3).as_str().and_then(|lang| getLocale(&lang.to_uppercase()));
            time::format(parseDate(args.at(0)), args.text(1), args.is(2), locale.as_ref()).into()
        }
        "time.roundTime" => {
            let names = ["year", "month", "day", "hour", "minute", "second", "millisecond"];
            let date = parseDate(args.at(0));
            match names.iter().position(|name| *name == args.text(1)) {
                Some(unit) => time::roundTime(date, primaryTimeUnits[unit], args.is(2)).0.into(),
                None => date.0.into(),
            }
        }

        "number.linearMap" => number::linearMap(args.number(0), args.pair(1), args.pair(2), args.is(3)).into(),
        "number.round" => {
            let precision = if args.at(1).is_nullish() { 10.0 } else { args.number(1) };
            match args.is(2) {
                true => number::roundToString(args.number(0), precision).into(),
                false => number::round(args.number(0), precision).into(),
            }
        }
        "number.asc" => {
            let mut numbers = args.numbers(0);
            number::asc(&mut numbers);
            numbers.into()
        }
        "number.getPrecision" => number::getPrecision(args.number(0)).into(),
        "number.getPrecisionSafe" => number::getPrecisionSafe(args.number(0)).into(),
        "number.getPixelPrecision" => number::getPixelPrecision(args.pair(0), args.pair(1)).into(),
        "number.getPercentWithPrecision" => match args.number(1) {
            index if index >= 0.0 => {
                number::getPercentWithPrecision(&args.numbers(0), index as usize, args.number(2) as i32).into()
            }
            _ => 0.into(),
        },
        "number.parsePercent" => number::parsePercent(args.at(0), args.number(1), 0.0).into(),
        "number.remRadian" => number::remRadian(args.number(0)).into(),
        "number.isRadianAroundZero" => number::isRadianAroundZero(args.number(0)).into(),
        "number.quantity" => number::quantity(args.number(0)).into(),
        "number.quantityExponent" => number::quantityExponent(args.number(0)).into(),
        "number.nice" => {
            let mode = if args.is(1) { NiceMode::Round } else { NiceMode::Default };
            number::nice(args.number(0), mode).into()
        }
        "number.quantile" => number::quantile(&args.numbers(0), args.number(1)).into(),
        "number.isNumeric" => number::isNumeric(args.at(0)).into(),
        "number.numericToNumber" => number::numericToNumber(args.at(0)).into(),

        "graphic.clipPointsByRect" => {
            let points = args.at(0).as_array().unwrap_or(&[]).iter();
            let points: Vec<[f64; 2]> = points.map(|point| [0, 1].map(|i| point.at(i).to_number())).collect();
            match rectFrom(args.at(1)) {
                Some(rect) => clipPointsByRect(&points, &rect).into_iter().map(|p| p.to_vec().into()).collect::<Vec<Value>>().into(),
                None => args.at(0).clone(),
            }
        }
        "graphic.clipRectByRect" => match (rectFrom(args.at(0)), rectFrom(args.at(1))) {
            (Some(target), Some(rect)) => clipRectByRect(&target, &rect).map(|r| rectToObject(&r).into()).unwrap_or_default(),
            _ => Value::Undefined,
        },

        "color.parse" => color::parse(args.text(0)).map(|rgba| rgba.to_vec().into()).unwrap_or_default(),
        "color.lift" => text(color::lift(args.text(0), args.number(1))),
        "color.toHex" => text(color::toHex(args.text(0))),
        "color.fastLerp" => {
            let colors: Option<Vec<Rgba>> = args.at(1).as_array().unwrap_or(&[]).iter().map(Args::rgba).collect();
            let result = colors.and_then(|colors| color::fastLerp(args.number(0), &colors));
            result.map(|rgba| rgba.to_vec().into()).unwrap_or_default()
        }
        "color.lerp" => {
            let colors: Vec<&str> = args.at(1).as_array().unwrap_or(&[]).iter().filter_map(Value::as_str).collect();
            text(color::lerp(args.number(0), &colors))
        }
        "color.modifyHSL" => {
            let functions = [args.call(1), args.call(2), args.call(3)];
            let [h, s, l] = [1, 2, 3].map(|i| args.hsl(i, &functions[i - 1]));
            text(color::modifyHSL(args.text(0), h, s, l))
        }
        "color.modifyAlpha" => text(color::modifyAlpha(args.text(0), args.number(1))),
        "color.stringify" => text(Args::rgba(args.at(0)).map(|rgba| color::stringify(&rgba, args.text(1)))),
        "color.lum" => color::lum(args.text(0), args.number(1)).into(),
        "color.random" => color::random().into(),
        "color.liftColor" => color::liftColor(args.at(0)),
        _ => return None,
    })
}

fn text(text: Option<String>) -> Value {
    text.map(Value::from).unwrap_or_default()
}

/// Calls a global function of ECharts by its name, like `format.addCommas`. `arguments` is an array. The result is valid
/// until the next call of this interface on the thread.
///
/// # Safety
/// `name` is NUL-terminated UTF-8; `arguments` is readable.
#[no_mangle]
pub unsafe extern "C" fn ech_call(name: *const c_char, arguments: EchValue) -> EchValue {
    returned(guarded(Vec::new(), || {
        let Ok(name) = (unsafe { CStr::from_ptr(name) }).to_str() else { return Vec::new() };
        let arguments = unsafe { arguments.read(0) }.unwrap_or_default();
        let result = call(name, Args(arguments.as_array().unwrap_or(&[])));
        if result.is_none() {
            platform::log(&format!("ECharts has no function {name} for the app."));
        }
        encode_data(&result.unwrap_or_default())
    }))
}

/// Registers a `renderItem` under a name for this thread, to be used as `{"type": "custom", "renderItem": name}`. The core
/// calls the function `id` of the host with `[params, api]`.
///
/// # Safety
/// `type_` is NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ech_register_custom_series(type_: *const c_char, id: f64) {
    guarded((), || {
        let Ok(type_) = (unsafe { CStr::from_ptr(type_) }).to_str() else { return };
        registerCustomSeries(type_, host_function(id, 0));
    })
}

/// Registers a shape for this thread, to be used as `{"type": name, "shape": {…}}` in a custom series and in `graphic`.
/// `shape` has the members with their defaults. The core calls the function `id` of the host with one argument, the shape
/// of an element, and it returns the path as a list of numbers, see `echarts.h`.
///
/// # Safety
/// `name` is NUL-terminated UTF-8; `shape` is readable.
#[no_mangle]
pub unsafe extern "C" fn ech_register_shape(name: *const c_char, shape: EchValue, id: f64) {
    guarded((), || {
        let Ok(name) = (unsafe { CStr::from_ptr(name) }).to_str() else { return };
        let Value::Func(buildPath) = host_function(id, 0) else { return };
        let shape = unsafe { shape.read(0) }.and_then(|shape| shape.as_object().cloned()).unwrap_or_default();
        // The names live as long as the app: a shape is registered once.
        let keys = shape.keys().map(|key| &*String::from(&**key).leak()).collect::<Vec<&'static str>>();
        let shape = ShapeOfHost { type_: String::from(name).leak(), keys: keys.leak(), members: shape, buildPath };
        registerShape(name, move || Path::fromShape(Box::new(shape.clone())));
    })
}

#[derive(Clone)]
struct ShapeOfHost {
    type_: &'static str,
    keys: &'static [&'static str],
    members: Object,
    buildPath: Func,
}

impl Shape for ShapeOfHost {
    fn type_name(&self) -> &'static str {
        self.type_
    }

    fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
        let path = (self.buildPath.0)(&[self.members.clone().into()]);
        if !draw(&Args(&[path]).numbers(0), ctx) {
            platform::log(&format!("The path of the shape {} is broken.", self.type_));
        }
    }

    fn get(&self, key: &str) -> Option<Value> {
        self.members.get(key).cloned()
    }

    fn set(&mut self, key: &str, value: &Value) -> bool {
        self.members.set(Str::new(key), value.clone());
        true
    }

    fn keys(&self) -> &'static [&'static str] {
        self.keys
    }

    fn clone_shape(&self) -> Box<dyn Shape> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// Draws the commands of a path, each a number and its arguments. False if something else is in between.
fn draw(mut path: &[f64], ctx: &mut PathProxy) -> bool {
    while let Some((command, rest)) = path.split_first() {
        let count = match *command as i64 {
            1 | 2 => 2,
            3 => 6,
            4 => 4,
            5 => 6,
            6 => 0,
            7 => 4,
            _ => return false,
        };
        let Some((a, rest)) = rest.split_at_checked(count) else { return false };
        match *command as i64 {
            1 => ctx.moveTo(a[0], a[1]),
            2 => ctx.lineTo(a[0], a[1]),
            3 => ctx.bezierCurveTo(a[0], a[1], a[2], a[3], a[4], a[5]),
            4 => ctx.quadraticCurveTo(a[0], a[1], a[2], a[3]),
            5 => ctx.arc(a[0], a[1], a[2], a[3], a[4], a[5] != 0.0),
            6 => ctx.closePath(),
            _ => ctx.rect(a[0], a[1], a[2], a[3]),
        };
        path = rest;
    }
    true
}

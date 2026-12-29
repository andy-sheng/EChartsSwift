//! The `shape` and the `buildPath` of each path element of upstream. Hand-written frame, translated shapes.
//!
//! In JavaScript a shape is an object whose members an animation reads and writes by name. Here a shape is a struct,
//! and `shape!` adds the access by name.

use crate::core::vector::VectorArray;
use crate::core::PathProxy;
use jsvalue::{Str, Value};
use std::any::Any;
use std::rc::Rc;

impl ShapeField for Str {
    fn to_value(&self) -> Value {
        Value::Str(self.clone())
    }
    fn from_value(value: &Value) -> Option<Str> {
        if let Value::Str(value) = value { Some(value.clone()) } else { None }
    }
}

/// The points of a polyline or a polygon. Shared, because the same points are often used by several elements.
pub type Points = Rc<Vec<VectorArray>>;

/// `[x0, y0, x1, y1, …]`, a typed array in upstream. As a value it is a `Native`.
pub type FlatPoints = Rc<Vec<f64>>;

impl ShapeField for FlatPoints {
    fn to_value(&self) -> Value {
        Value::Native(self.clone())
    }
    fn from_value(value: &Value) -> Option<FlatPoints> {
        value.native::<Vec<f64>>()
    }
}

/// A type that a member of a shape can have.
pub trait ShapeField: Clone {
    fn to_value(&self) -> Value;
    /// None if the value has another type. The member then stays as it is.
    fn from_value(value: &Value) -> Option<Self>;
}

impl ShapeField for f64 {
    fn to_value(&self) -> Value {
        Value::Num(*self)
    }
    fn from_value(value: &Value) -> Option<f64> {
        value.as_f64()
    }
}

impl ShapeField for bool {
    fn to_value(&self) -> Value {
        Value::Bool(*self)
    }
    fn from_value(value: &Value) -> Option<bool> {
        // (`clockwise: 0` is false.)
        if value.is_nullish() { None } else { Some(value.truthy()) }
    }
}

impl ShapeField for Value {
    fn to_value(&self) -> Value {
        self.clone()
    }
    fn from_value(value: &Value) -> Option<Value> {
        Some(value.clone())
    }
}

impl ShapeField for VectorArray {
    fn to_value(&self) -> Value {
        vec![Value::Num(self[0]), Value::Num(self[1])].into()
    }
    fn from_value(value: &Value) -> Option<VectorArray> {
        let number = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
        value.as_array().map(|p| [0, 1].map(|i| p.get(i).map_or(f64::NAN, number)))
    }
}

impl ShapeField for Points {
    fn to_value(&self) -> Value {
        self.iter().map(|p| Value::from(vec![Value::Num(p[0]), Value::Num(p[1])])).collect::<Vec<_>>().into()
    }
    fn from_value(value: &Value) -> Option<Points> {
        let number = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
        value.as_array().map(|a| Rc::new(a.iter().map(|p| [number(p.at(0)), number(p.at(1))]).collect()))
    }
}

/// A member that can be missing.
impl<T: ShapeField> ShapeField for Option<T> {
    fn to_value(&self) -> Value {
        self.as_ref().map_or(Value::Undefined, ShapeField::to_value)
    }
    fn from_value(value: &Value) -> Option<Option<T>> {
        if value.is_nullish() { Some(None) } else { T::from_value(value).map(Some) }
    }
}

/// What `buildPath` reads from the element besides the shape.
#[derive(Debug, Clone, Copy, Default)]
pub struct BuildOptions {
    pub subPixelOptimize: bool,
    /// `style.lineWidth`
    pub lineWidth: f64,
    /// `el.incremental`
    pub incremental: bool,
}

pub trait Shape: Any {
    /// `el.type`
    fn type_name(&self) -> &'static str;
    fn buildPath(&self, ctx: &mut PathProxy, options: &BuildOptions);
    fn isZeroArea(&self) -> bool {
        false
    }
    /// upstream: `getDefaultStyle` returns a black stroke and no fill, instead of a black fill.
    fn strokedByDefault(&self) -> bool {
        false
    }

    /// `shape[key]`. None if the shape has no such member.
    fn get(&self, key: &str) -> Option<Value>;
    /// `shape[key] = value`. False if the shape has no such member, or `value` is not of its type.
    fn set(&mut self, key: &str, value: &Value) -> bool;
    fn keys(&self) -> &'static [&'static str];

    fn clone_shape(&self) -> Box<dyn Shape>;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl Clone for Box<dyn Shape> {
    fn clone(&self) -> Box<dyn Shape> {
        self.clone_shape()
    }
}

/// Defines a shape and its access by name. The first block has the members with their defaults, the second one the
/// methods of `Shape` that the element of upstream has.
#[macro_export]
macro_rules! shape {
    (
        $(#[$meta:meta])*
        $name:ident, $type:literal {
            $($(#[$field_meta:meta])* $field:ident: $t:ty = $default:expr),* $(,)?
        }
        { $($methods:tt)* }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone)]
        pub struct $name { $($(#[$field_meta])* pub $field: $t),* }

        impl Default for $name {
            fn default() -> $name {
                $name { $($field: $default),* }
            }
        }

        impl $crate::graphic::shape::Shape for $name {
            fn type_name(&self) -> &'static str { $type }
            $($methods)*

            fn get(&self, key: &str) -> Option<jsvalue::Value> {
                use $crate::graphic::shape::ShapeField;
                match key {
                    $(stringify!($field) => Some(self.$field.to_value()),)*
                    _ => None,
                }
            }
            fn set(&mut self, key: &str, value: &jsvalue::Value) -> bool {
                use $crate::graphic::shape::ShapeField;
                match key {
                    $(stringify!($field) => <$t>::from_value(value).map(|v| self.$field = v).is_some(),)*
                    _ => false,
                }
            }
            fn keys(&self) -> &'static [&'static str] { &[$(stringify!($field)),*] }
            fn clone_shape(&self) -> Box<dyn $crate::graphic::shape::Shape> { Box::new(self.clone()) }
            fn as_any(&self) -> &dyn std::any::Any { self }
            fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
        }
    };
}
pub use shape;

/// Declares the modules. The files are named like upstream's.
macro_rules! shapes {
    ($($file:literal $module:ident $shape:ident;)*) => { $(#[path = $file] mod $module; pub use $module::$shape;)* };
}
shapes! {
    "Arc.rs" arc ArcShape;
    "BezierCurve.rs" bezier_curve BezierCurveShape;
    "Circle.rs" circle CircleShape;
    "Droplet.rs" droplet DropletShape;
    "Ellipse.rs" ellipse EllipseShape;
    "Heart.rs" heart HeartShape;
    "Isogon.rs" isogon IsogonShape;
    "Line.rs" line LineShape;
    "Polygon.rs" polygon PolygonShape;
    "Polyline.rs" polyline PolylineShape;
    "Rect.rs" rect RectShape;
    "Ring.rs" ring RingShape;
    "Rose.rs" rose RoseShape;
    "Sector.rs" sector SectorShape;
    "Star.rs" star StarShape;
    "Trochoid.rs" trochoid TrochoidShape;
}

/// A shape with its default values, by the `type` of the element.
pub fn create(type_name: &str) -> Option<Box<dyn Shape>> {
    Some(match type_name {
        "arc" => Box::<ArcShape>::default(),
        "bezier-curve" => Box::<BezierCurveShape>::default(),
        "circle" => Box::<CircleShape>::default(),
        "droplet" => Box::<DropletShape>::default(),
        "ellipse" => Box::<EllipseShape>::default(),
        "heart" => Box::<HeartShape>::default(),
        "isogon" => Box::<IsogonShape>::default(),
        "line" => Box::<LineShape>::default(),
        "polygon" => Box::<PolygonShape>::default(),
        "polyline" => Box::<PolylineShape>::default(),
        "rect" => Box::<RectShape>::default(),
        "ring" => Box::<RingShape>::default(),
        "rose" => Box::<RoseShape>::default(),
        "sector" => Box::<SectorShape>::default(),
        "star" => Box::<StarShape>::default(),
        "trochoid" => Box::<TrochoidShape>::default(),
        _ => return None,
    })
}

fn constraint(points: &Option<Points>) -> Option<[VectorArray; 2]> {
    let points = points.as_ref()?;
    Some([*points.first()?, *points.get(1)?])
}

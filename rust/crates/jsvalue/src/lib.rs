//! The values of a chart option. Hand-written, not a translation.
//!
//! An option of ECharts is a tree of JavaScript values. `Value` is that tree. Arrays and objects are shared until
//! somebody changes them (`Rc::make_mut`), so cloning a `Value` is cheap and a clone never changes with the original.

mod convert;
mod json;
mod object;

pub use convert::{num_to_string, parse_float, str_to_number, to_fixed};
pub use json::{parse, ParseError};
pub use object::{Object, Str};

use std::any::Any;
use std::fmt;
use std::rc::Rc;

/// A function inside an option, for example a `formatter`.
#[derive(Clone)]
pub struct Func(pub Rc<dyn Fn(&[Value]) -> Value>);

#[derive(Clone, Default)]
pub enum Value {
    /// The key is absent, or it was set to `undefined`.
    #[default]
    Undefined,
    Null,
    Bool(bool),
    Num(f64),
    Str(Str),
    Array(Rc<Vec<Value>>),
    Object(Rc<Object>),
    Func(Func),
    /// An object that is not made of values, for example an element of zrender.
    Native(Rc<dyn Any>),
}

impl Value {
    /// The object of a `Native` value if it is a `T`.
    pub fn native<T: 'static>(&self) -> Option<Rc<T>> {
        if let Value::Native(object) = self { object.clone().downcast().ok() } else { None }
    }

    pub fn func(f: impl Fn(&[Value]) -> Value + 'static) -> Value {
        Value::Func(Func(Rc::new(f)))
    }

    /// A copy of a string that is not a literal.
    pub fn str(s: &str) -> Value {
        Value::Str(Str::new(s))
    }

    /// `value === other` in JavaScript. Two arrays or two objects are only the same if they are one and the same.
    pub fn strict_eq(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Array(a), Value::Array(b)) => Rc::ptr_eq(a, b),
            (Value::Object(a), Value::Object(b)) => Rc::ptr_eq(a, b),
            _ => self == other,
        }
    }

    /// `value == null` in JavaScript: null or undefined.
    pub fn is_nullish(&self) -> bool {
        matches!(self, Value::Undefined | Value::Null)
    }

    pub fn is_object(&self) -> bool {
        matches!(self, Value::Object(_))
    }

    pub fn is_array(&self) -> bool {
        matches!(self, Value::Array(_))
    }

    pub fn as_f64(&self) -> Option<f64> {
        if let Value::Num(n) = self { Some(*n) } else { None }
    }

    pub fn as_bool(&self) -> Option<bool> {
        if let Value::Bool(b) = self { Some(*b) } else { None }
    }

    pub fn as_str(&self) -> Option<&str> {
        if let Value::Str(s) = self { Some(s) } else { None }
    }

    pub fn as_array(&self) -> Option<&[Value]> {
        if let Value::Array(a) = self { Some(a) } else { None }
    }

    pub fn as_object(&self) -> Option<&Object> {
        if let Value::Object(o) = self { Some(o) } else { None }
    }

    pub fn as_func(&self) -> Option<&Func> {
        if let Value::Func(f) = self { Some(f) } else { None }
    }

    /// The array to change, after a copy if somebody else has it too.
    pub fn array_mut(&mut self) -> Option<&mut Vec<Value>> {
        if let Value::Array(a) = self { Some(Rc::make_mut(a)) } else { None }
    }

    /// The object to change, after a copy if somebody else has it too.
    pub fn object_mut(&mut self) -> Option<&mut Object> {
        if let Value::Object(o) = self { Some(Rc::make_mut(o)) } else { None }
    }

    /// `value[key]`. Undefined if `self` is not an object or has no such key.
    pub fn get(&self, key: &str) -> &Value {
        self.as_object().and_then(|o| o.get(key)).unwrap_or(&UNDEFINED)
    }

    /// `value[index]`. Undefined if `self` is not an array or is shorter.
    pub fn at(&self, index: usize) -> &Value {
        self.as_array().and_then(|a| a.get(index)).unwrap_or(&UNDEFINED)
    }

    /// `merge(self, source, overwrite)`, see `Object::merge`. Two arrays are merged index by index as well, so after
    /// `color: ['red', 'green']` a `color: ['blue']` leaves the green. (Arrays inside of objects are replaced.)
    // TODO: an array and an object: JavaScript sets the indices of the array as members of the object, or the other way
    // round. Here the source replaces the target.
    pub fn merge(mut self, source: &Value, overwrite: bool) -> Value {
        match (&mut self, source) {
            (Value::Object(target), Value::Object(source)) => Rc::make_mut(target).merge(source, overwrite),
            (Value::Array(target), Value::Array(source)) => {
                let target = Rc::make_mut(target);
                for (index, value) in source.iter().enumerate() {
                    match (target.get_mut(index), value) {
                        (Some(Value::Object(target)), Value::Object(value)) => {
                            Rc::make_mut(target).merge(value, overwrite);
                        }
                        (Some(target), _) if overwrite => *target = value.clone(),
                        (Some(_), _) => {}
                        (None, _) => target.push(value.clone()),
                    }
                }
            }
            _ if overwrite => return source.clone(),
            _ => {}
        }
        self
    }

    /// `value != null ? value : other`
    pub fn or(self, other: impl Into<Value>) -> Value {
        if self.is_nullish() { other.into() } else { self }
    }

    /// `value || other`
    pub fn or_falsy(self, other: impl Into<Value>) -> Value {
        if self.truthy() { self } else { other.into() }
    }

    /// `value || other`
    pub fn or_falsy_ref<'a>(&'a self, other: &'a Value) -> &'a Value {
        if self.truthy() { self } else { other }
    }

    /// Whether the value is this string.
    pub fn is(&self, s: &str) -> bool {
        self.as_str() == Some(s)
    }

    /// Whether `if (value)` runs its body.
    pub fn truthy(&self) -> bool {
        match self {
            Value::Undefined | Value::Null => false,
            Value::Bool(b) => *b,
            Value::Num(n) => *n != 0.0 && !n.is_nan(),
            Value::Str(s) => !s.is_empty(),
            Value::Array(_) | Value::Object(_) | Value::Func(_) | Value::Native(_) => true,
        }
    }
}

/// The value of a member that does not exist.
pub fn undefined() -> &'static Value {
    &UNDEFINED
}

static UNDEFINED: Shared = Shared(Value::Undefined);

/// `Value` has `Rc`s and therefore is not `Sync`. This one is `Undefined` for ever, so sharing it is fine.
struct Shared(Value);
unsafe impl Sync for Shared {}
impl std::ops::Deref for Shared {
    type Target = Value;
    fn deref(&self) -> &Value {
        &self.0
    }
}

/// `===`, except that arrays and objects are equal when their contents are. Functions are equal if they are the same.
impl PartialEq for Value {
    fn eq(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Undefined, Value::Undefined) | (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Array(a), Value::Array(b)) => Rc::ptr_eq(a, b) || a == b,
            (Value::Object(a), Value::Object(b)) => Rc::ptr_eq(a, b) || a == b,
            (Value::Func(a), Value::Func(b)) => Rc::ptr_eq(&a.0, &b.0),
            (Value::Native(a), Value::Native(b)) => std::ptr::addr_eq(Rc::as_ptr(a), Rc::as_ptr(b)),
            _ => false,
        }
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Undefined => f.write_str("undefined"),
            Value::Func(_) => f.write_str("function"),
            Value::Native(_) => f.write_str("native"),
            _ => f.write_str(&self.to_json()),
        }
    }
}

macro_rules! from {
    ($($t:ty => |$v:ident| $e:expr),* $(,)?) => { $(impl From<$t> for Value { fn from($v: $t) -> Value { $e } })* };
}
from! {
    bool => |v| Value::Bool(v),
    f64 => |v| Value::Num(v),
    i32 => |v| Value::Num(v as f64),
    usize => |v| Value::Num(v as f64),
    &'static str => |v| Value::Str(v.into()),
    String => |v| Value::Str(v.into()),
    Rc<str> => |v| Value::Str(v.into()),
    Str => |v| Value::Str(v),
    u32 => |v| Value::Num(v as f64),
    Vec<Value> => |v| Value::Array(Rc::new(v)),
    &[f64] => |v| Value::Array(Rc::new(v.iter().map(|n| Value::Num(*n)).collect())),
    Vec<f64> => |v| Value::from(&*v),
    Rc<Object> => |v| Value::Object(v),
    Object => |v| Value::Object(Rc::new(v)),
}
impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(v: Option<T>) -> Value {
        v.map_or(Value::Undefined, Into::into)
    }
}

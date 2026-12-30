use crate::Value;
use std::borrow::Borrow;
use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::rc::Rc;

/// A string. Most strings are literals in the code, and these are not copied.
#[derive(Clone)]
pub struct Str(Repr);

impl Default for Str {
    fn default() -> Str {
        Str::from("")
    }
}

impl Str {
    /// A copy of a string that is not a literal.
    pub fn new(s: &str) -> Str {
        Str(Repr::Shared(s.into()))
    }
}

#[derive(Clone)]
enum Repr {
    Static(&'static str),
    Shared(Rc<str>),
}

impl Deref for Str {
    type Target = str;
    fn deref(&self) -> &str {
        match &self.0 {
            Repr::Static(s) => s,
            Repr::Shared(s) => s,
        }
    }
}
impl Borrow<str> for Str {
    fn borrow(&self) -> &str {
        self
    }
}
impl PartialEq for Str {
    fn eq(&self, other: &Str) -> bool {
        **self == **other
    }
}
impl Eq for Str {}
impl Hash for Str {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (**self).hash(state)
    }
}
impl PartialEq<str> for Str {
    fn eq(&self, other: &str) -> bool {
        **self == *other
    }
}
impl PartialEq<&str> for Str {
    fn eq(&self, other: &&str) -> bool {
        **self == **other
    }
}
impl fmt::Debug for Str {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}
impl fmt::Display for Str {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self)
    }
}
impl From<&'static str> for Str {
    fn from(s: &'static str) -> Str {
        Str(Repr::Static(s))
    }
}
impl From<String> for Str {
    fn from(s: String) -> Str {
        Str(Repr::Shared(s.into()))
    }
}
impl From<Rc<str>> for Str {
    fn from(s: Rc<str>) -> Str {
        Str(Repr::Shared(s))
    }
}

/// Up to this many keys a linear search is faster than hashing, and most objects of an option are smaller.
const LINEAR: usize = 16;

/// An object of JavaScript: it keeps the order in which its keys were added.
// TODO: JavaScript lists keys that are integers first, in ascending order.
#[derive(Clone, Default)]
pub struct Object {
    entries: Vec<(Str, Value)>,
    index: Option<HashMap<Str, usize>>,
}

impl Object {
    pub fn new() -> Object {
        Object::default()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn position(&self, key: &str) -> Option<usize> {
        match &self.index {
            Some(index) => index.get(key).copied(),
            None => self.entries.iter().position(|(k, _)| &**k == key),
        }
    }

    /// `hasOwnProperty(key)`
    pub fn contains_key(&self, key: &str) -> bool {
        self.position(key).is_some()
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.position(key).map(|i| &self.entries[i].1)
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.position(key).map(|i| &mut self.entries[i].1)
    }

    /// `object[key]`, and undefined if there is no such key.
    pub fn at(&self, key: &str) -> &Value {
        self.get(key).unwrap_or(&crate::UNDEFINED)
    }

    /// `object[key] = value`
    pub fn set(&mut self, key: impl Into<Str>, value: impl Into<Value>) {
        let (key, value) = (key.into(), value.into());
        if let Some(i) = self.position(&key) {
            self.entries[i].1 = value;
            return;
        }
        if let Some(index) = &mut self.index {
            index.insert(key.clone(), self.entries.len());
        }
        self.entries.push((key, value));
        if self.index.is_none() && self.entries.len() > LINEAR {
            self.reindex();
        }
    }

    /// `delete object[key]`
    pub fn remove(&mut self, key: &str) -> Option<Value> {
        let i = self.position(key)?;
        let (_, value) = self.entries.remove(i);
        if self.index.is_some() {
            self.reindex();
        }
        Some(value)
    }

    fn reindex(&mut self) {
        self.index = Some(self.entries.iter().enumerate().map(|(i, (k, _))| (k.clone(), i)).collect());
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Str, &Value)> {
        self.entries.iter().map(|(k, v)| (k, v))
    }

    /// `extend(self, source)`: takes over all members of `source`.
    pub fn extend(&mut self, source: &Object) {
        for (k, v) in source.iter() {
            self.set(k.clone(), v.clone());
        }
    }

    /// `merge(self, source, overwrite)` of zrender/src/core/util.ts: takes over the members of `source`, and those of the
    /// objects in it one by one. Without `overwrite`, only the ones that are missing.
    pub fn merge(&mut self, source: &Object, overwrite: bool) {
        for (key, value) in source.iter() {
            match (self.get_mut(key), value) {
                (Some(Value::Object(target)), Value::Object(value)) => {
                    if !Rc::ptr_eq(target, value) {
                        Rc::make_mut(target).merge(value, overwrite);
                    }
                }
                (Some(target), _) if overwrite => *target = value.clone(),
                (Some(_), _) => {}
                (None, _) => self.set(key.clone(), value.clone()),
            }
        }
    }

    /// `defaults(self, source)`: takes over the members of `source` that this object lacks (or has as `null`).
    pub fn defaults(&mut self, source: &Object) {
        for (key, value) in source.iter() {
            if self.at(key).is_nullish() {
                self.set(key.clone(), value.clone());
            }
        }
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut Value> {
        self.entries.iter_mut().map(|(_, v)| v)
    }

    pub fn keys(&self) -> impl Iterator<Item = &Str> {
        self.entries.iter().map(|(k, _)| k)
    }
}

/// An object literal: `obj! { fill: "red", lineWidth: 2.0 }`.
#[macro_export]
macro_rules! obj {
    ($($key:ident: $value:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut object = $crate::Object::new();
        $(object.set(stringify!($key), $value);)*
        object
    }};
}

impl std::fmt::Debug for Object {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map().entries(self.iter().map(|(k, v)| (&**k, v))).finish()
    }
}

/// The order of the keys does not matter.
impl PartialEq for Object {
    fn eq(&self, other: &Object) -> bool {
        self.len() == other.len() && self.iter().all(|(k, v)| other.get(k) == Some(v))
    }
}

impl<K: Into<Str>, V: Into<Value>> FromIterator<(K, V)> for Object {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(entries: I) -> Object {
        let mut object = Object::new();
        for (k, v) in entries {
            object.set(k, v);
        }
        object
    }
}

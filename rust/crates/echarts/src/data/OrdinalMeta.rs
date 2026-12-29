// Ported from echarts/src/data/OrdinalMeta.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{Str, Value};

use crate::model::Model;

thread_local! {
    static uidBase: Cell<u32> = const { Cell::new(0) };
}

/// A key of a JS `Map`
#[derive(Debug, PartialEq, Eq, Hash)]
enum Key {
    Str(Str),
    Num(u64),
    Bool(bool),
    Null,
    Undefined,
    Object(usize),
}

impl Key {
    fn new(value: &Value) -> Key {
        match value {
            Value::Str(s) => Key::Str(s.clone()),
            Value::Num(n) if n.is_nan() => Key::Num(f64::NAN.to_bits()),
            // -0 is the same key as 0
            Value::Num(n) => Key::Num((n + 0.0).to_bits()),
            Value::Bool(b) => Key::Bool(*b),
            Value::Null => Key::Null,
            Value::Undefined => Key::Undefined,
            Value::Array(a) => Key::Object(Rc::as_ptr(a) as *const () as usize),
            Value::Object(o) => Key::Object(Rc::as_ptr(o) as *const () as usize),
            Value::Func(f) => Key::Object(Rc::as_ptr(&f.0) as *const () as usize),
            Value::Native(n) => Key::Object(Rc::as_ptr(n) as *const () as usize),
        }
    }
}

type OnCollect = Box<dyn Fn(&Value, usize)>;

pub struct OrdinalMeta {
    pub categories: RefCell<Vec<Value>>,

    _needCollect: bool,

    _deduplication: bool,

    _map: RefCell<Option<HashMap<Key, usize>>>,

    _onCollect: Option<OnCollect>,

    pub uid: u32,
}

impl std::fmt::Debug for OrdinalMeta {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "OrdinalMeta#{}({:?})", self.uid, self.categories.borrow())
    }
}

impl OrdinalMeta {
    /// PENDING - Regarding forcibly converting to string:
    ///  In the early days, the underlying hash map impl used JS plain object and converted the key to
    ///  string; later in <https://github.com/ecomfe/zrender/pull/966> it was changed to a JS Map (in supported
    ///  platforms), which does not require string keys. But consider any input that `scale/Ordinal['parse']`
    ///  is involved, a number input represents an `OrdinalNumber` (i.e., an index), and affect the query
    ///  behavior. (See upstream for the pros and cons.)
    ///  Since there's no sufficient good solution to offset cost of the breaking change, we preserve the
    ///  current behavior, until real issues is reported.
    pub fn new(
        categories: Vec<Value>,
        needCollect: bool,
        deduplication: bool,
        // Called only on `needCollect` is true and collect happens.
        onCollect: Option<OnCollect>,
    ) -> OrdinalMeta {
        OrdinalMeta {
            categories: RefCell::new(categories),
            _needCollect: needCollect,
            _deduplication: deduplication,
            _map: RefCell::new(None),
            _onCollect: onCollect,
            uid: uidBase.with(|base| {
                base.set(base.get() + 1);
                base.get()
            }),
        }
    }

    pub fn createByAxisModel(axisModel: &Model) -> OrdinalMeta {
        let data = axisModel.option().get("data").clone();
        let categories = data.as_array().map(|data| data.iter().map(getName).collect::<Vec<_>>());
        OrdinalMeta::new(
            categories.clone().unwrap_or_default(),
            categories.is_none(),
            // deduplication is default in axis.
            axisModel.option().get("dedplication").as_bool() != Some(false),
            None,
        )
    }

    pub fn getOrdinal(&self, category: &Value) -> Option<usize> {
        self._withMap(|map| map.get(&Key::new(category)).copied())
    }

    /// @return The ordinal. If not found, return NaN.
    pub fn parseAndCollect(&self, category: &Value) -> Value {
        let needCollect = self._needCollect;

        // The value of category dim can be the index of the given category set.
        // This feature is only supported when !needCollect, because we should
        // consider a common case: a value is 2017, which is a number but is
        // expected to be tread as a category. This case usually happen in dataset,
        // where it happent to be no need of the index feature.
        if category.as_str().is_none() && !needCollect {
            return category.clone();
        }

        // Optimize for the scenario:
        // category is ['2012-01-01', '2012-01-02', ...], where the input
        // data has been ensured not duplicate and is large data.
        // Notice, if a dataset dimension provide categroies, usually echarts
        // should remove duplication except user tell echarts dont do that
        // (set axis.deduplication = false), because echarts do not know whether
        // the values in the category dimension has duplication (consider the
        // parallel-aqi example)
        if needCollect && !self._deduplication {
            return self._collect(category).into();
        }

        match self.getOrdinal(category) {
            Some(index) => index.into(),
            None if needCollect => {
                let index = self._collect(category);
                self._withMap(|map| map.insert(Key::new(category), index));
                index.into()
            }
            None => f64::NAN.into(),
        }
    }

    fn _collect(&self, category: &Value) -> usize {
        let index = self.categories.borrow().len();
        self.categories.borrow_mut().push(category.clone());
        if let Some(onCollect) = &self._onCollect {
            onCollect(category, index);
        }
        index
    }

    // Consider big data, do not create map until needed.
    fn _withMap<R>(&self, f: impl FnOnce(&mut HashMap<Key, usize>) -> R) -> R {
        f(self._map.borrow_mut().get_or_insert_with(|| {
            self.categories.borrow().iter().enumerate().map(|(index, category)| (Key::new(category), index)).collect()
        }))
    }
}

fn getName(obj: &Value) -> Value {
    match obj.get("value") {
        value if !value.is_nullish() => value.clone(),
        _ => obj.to_js_string().into(),
    }
}

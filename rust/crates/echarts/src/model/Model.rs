// Ported from echarts/src/model/Model.ts — keep in sync with upstream

use std::cell::{Ref, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{Object, Value};

use super::{ComponentModel, GlobalModel};

/// A path like `["itemStyle", "color"]` or `"itemStyle.color"`
pub trait ModelPath {
    fn segments(&self) -> Vec<&str>;
}

impl ModelPath for str {
    fn segments(&self) -> Vec<&str> {
        self.split('.').collect()
    }
}
impl ModelPath for [&str] {
    fn segments(&self) -> Vec<&str> {
        self.to_vec()
    }
}
impl<const N: usize> ModelPath for [&str; N] {
    fn segments(&self) -> Vec<&str> {
        self.to_vec()
    }
}
impl ModelPath for Vec<&str> {
    fn segments(&self) -> Vec<&str> {
        self.clone()
    }
}
impl<T: ModelPath + ?Sized> ModelPath for &T {
    fn segments(&self) -> Vec<&str> {
        (**self).segments()
    }
}

/// Resolve path for parent. Perhaps useful when parent use a different property.
pub type ResolveParentPath = Rc<dyn Fn(&[&str]) -> Vec<String>>;

struct Inner {
    option: RefCell<Value>,
    parentModel: Option<Model>,
    ecModel: Weak<GlobalModel>,
    resolveParentPath: Option<ResolveParentPath>,
    /// The `resolveParentPath` of what `getModel` returns
    resolveParentPathOfChildren: Option<ResolveParentPath>,
}

/// A part of the option, which refers to its parent for what it does not contain.
///
/// It is a handle, its clones are the same model.
#[derive(Clone)]
pub struct Model(Rc<Inner>);

impl Model {
    pub fn new(option: Value, parentModel: Option<Model>, ecModel: Weak<GlobalModel>) -> Model {
        Model(Rc::new(Inner {
            option: RefCell::new(option),
            parentModel,
            ecModel,
            resolveParentPath: None,
            resolveParentPathOfChildren: None,
        }))
    }

    /// A model whose parent is a component, like the model of a data item
    pub fn child(option: Value, parentModel: &ComponentModel) -> Model {
        Model::new(option, Some(parentModel.model.clone()), parentModel.model.0.ecModel.clone())
    }

    /// The same option and parent, with another `resolveParentPath`. Upstream assigns it to the model.
    pub fn withResolveParentPath(&self, resolve: impl Fn(&[&str]) -> Vec<String> + 'static) -> Model {
        Model(Rc::new(Inner {
            option: self.0.option.clone(),
            parentModel: self.0.parentModel.clone(),
            ecModel: self.0.ecModel.clone(),
            resolveParentPath: Some(Rc::new(resolve)),
            resolveParentPathOfChildren: None,
        }))
    }

    /// The same for this model and for the models that its `getModel` returns, but not for those of them. Upstream
    /// assigns `model.resolveParentPath` and replaces `model.getModel` with a function that assigns it, too.
    pub fn withResolveParentPathOfChildren(&self, resolve: ResolveParentPath) -> Model {
        Model(Rc::new(Inner {
            option: self.0.option.clone(),
            parentModel: self.0.parentModel.clone(),
            ecModel: self.0.ecModel.clone(),
            resolveParentPath: Some(resolve.clone()),
            resolveParentPathOfChildren: Some(resolve),
        }))
    }

    /// The same option, with another parent. Upstream assigns `model.parentModel`.
    pub fn withParentModel(&self, parentModel: Model) -> Model {
        Model(Rc::new(Inner {
            option: self.0.option.clone(),
            parentModel: Some(parentModel),
            ecModel: self.0.ecModel.clone(),
            resolveParentPath: self.0.resolveParentPath.clone(),
            resolveParentPathOfChildren: self.0.resolveParentPathOfChildren.clone(),
        }))
    }

    pub fn parentModel(&self) -> Option<&Model> {
        self.0.parentModel.as_ref()
    }

    pub fn ecModel(&self) -> Option<Rc<GlobalModel>> {
        self.0.ecModel.upgrade()
    }

    pub fn ptr_eq(&self, other: &Model) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    pub fn option(&self) -> Ref<'_, Value> {
        self.0.option.borrow()
    }

    pub fn setOption(&self, option: Value) {
        self.0.option.replace(option);
    }

    /// Changes the option in place.
    pub fn updateOption<R>(&self, change: impl FnOnce(&mut Object) -> R) -> R {
        let mut option = self.0.option.borrow_mut();
        if option.as_object().is_none() {
            *option = Object::new().into();
        }
        change(option.object_mut().expect("it is an object"))
    }

    /// Merge the input option to me.
    pub fn mergeOption(&self, option: &Value) {
        let mut own = self.0.option.borrow_mut();
        *own = std::mem::take(&mut *own).merge(option, true);
    }

    pub fn get(&self, path: impl ModelPath) -> Value {
        self._doGet(&path.segments(), false)
    }

    /// upstream: `get(path, true)`
    pub fn getIgnoreParent(&self, path: impl ModelPath) -> Value {
        self._doGet(&path.segments(), true)
    }

    pub fn getShallow(&self, key: &str) -> Value {
        self.getShallowIgnoreParent(key, false)
    }

    pub fn getShallowIgnoreParent(&self, key: &str, ignoreParent: bool) -> Value {
        let val = self.option().get(key).clone();
        match self.parentModel() {
            Some(parentModel) if val.is_nullish() && !ignoreParent => parentModel.getShallow(key),
            _ => val,
        }
    }

    // TODO At most 3 depth?
    pub fn getModel(&self, path: impl ModelPath) -> Model {
        let path = path.segments();
        let parentModel = self.parentModel().map(|parentModel| self._withParentPath(&path, |path| parentModel.getModel(path)));
        self._child(self._doGet(&path, true), parentModel)
    }

    pub fn getModelWithParent(&self, path: impl ModelPath, parentModel: Option<&Model>) -> Model {
        match parentModel {
            Some(parentModel) => self._child(self.getIgnoreParent(path), Some(parentModel.clone())),
            None => self.getModel(path),
        }
    }

    fn _child(&self, option: Value, parentModel: Option<Model>) -> Model {
        Model(Rc::new(Inner {
            option: RefCell::new(option),
            parentModel,
            ecModel: self.0.ecModel.clone(),
            resolveParentPath: self.0.resolveParentPathOfChildren.clone(),
            resolveParentPathOfChildren: None,
        }))
    }

    /// If model has option
    pub fn isEmpty(&self) -> bool {
        self.option().is_nullish()
    }

    fn _withParentPath<R>(&self, path: &[&str], f: impl FnOnce(&[&str]) -> R) -> R {
        match &self.0.resolveParentPath {
            Some(resolve) => {
                let resolved = resolve(path);
                f(&resolved.iter().map(String::as_str).collect::<Vec<_>>())
            }
            None => f(path),
        }
    }

    // FIXME:TS check whether put this method here
    pub fn isAnimationEnabled(&self) -> bool {
        let option = self.option();
        if option.is_nullish() {
            return false;
        }
        match option.get("animation") {
            animation if !animation.is_nullish() => animation.truthy(),
            _ => self.parentModel().is_some_and(Model::isAnimationEnabled),
        }
    }

    fn _doGet(&self, pathArr: &[&str], ignoreParent: bool) -> Value {
        let option = self.option();
        let mut obj = &*option;
        // Ignore empty
        for segment in pathArr.iter().filter(|segment| !segment.is_empty()) {
            // obj could be number/string/... (like 0)
            obj = match obj {
                Value::Array(list) => {
                    segment.parse().ok().and_then(|index: usize| list.get(index)).unwrap_or(jsvalue::undefined())
                }
                Value::Object(_) => obj.get(segment),
                // (`null`, which is 0 as a number, and not `undefined`)
                _ => &Value::Null,
            };
            if obj.is_nullish() {
                break;
            }
        }
        match self.parentModel() {
            Some(parentModel) if obj.is_nullish() && !ignoreParent => {
                self._withParentPath(pathArr, |path| parentModel._doGet(path, false))
            }
            _ => obj.clone(),
        }
    }
}

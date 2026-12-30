// Ported from echarts/src/data/helper/linkSeriesData.ts — keep in sync with upstream
//! Link lists and struct (graph or tree)

use std::any::Any;
use std::cell::RefCell;
use std::rc::{Rc, Weak};

use jsvalue::Str;

use crate::data::SeriesData;

// Caution:
// In most case, either seriesData or its shallow clones (see seriesData.cloneShallow)
// is active in echarts process. So considering heap memory consumption,
// we do not clone tree or graph, but share them among seriesData and its shallow clones.
// But in some rare case, we have to keep old seriesData (like do animation in chart). So
// please take care that both the old seriesData and the new seriesData share the same tree/graph.

/// upstream: the `struct` of `LinkSeriesDataOpt` with its `structAttr` and `datasAttr`: what `linkSeriesData`
/// needs of an instance of Graph or Tree.
pub struct LinkedStructOpt {
    /// The struct itself: `data.tree` or `data.graph` (upstream: `data[structAttr] = struct`)
    pub struct_: Rc<dyn Any>,
    /// `struct.update()`
    pub update: Rc<dyn Fn()>,
    /// upstream: `struct[datasAttr[dataType]] = list`. The callback gets the dataType and maps it to the
    /// data member of the struct itself ("data" or "edgeData").
    pub setData: Rc<dyn Fn(&str, &Rc<SeriesData>)>,
}

/// An entry of `datas`. The main data keeps the other datas alive, but not itself (the model keeps it).
pub(crate) enum LinkedDataRef {
    /// The main data itself
    Main,
    Other(Rc<SeriesData>),
}

/// `tree.data`, `graph.data` or `graph.edgeData`: the newest one that is still alive.
///
/// Upstream keeps the newest one alive. Here the series does, and the view keeps the data that it has rendered. While a
/// legend hides the series, its data are cloned without being rendered, and the next option drops this clone.
#[derive(Default)]
pub(crate) struct DataOfStruct(RefCell<Vec<Weak<SeriesData>>>);

impl DataOfStruct {
    pub fn set(&self, data: &Rc<SeriesData>) {
        let mut all = self.0.borrow_mut();
        all.retain(|known| known.strong_count() > 0 && !std::ptr::eq(known.as_ptr(), Rc::as_ptr(data)));
        all.push(Rc::downgrade(data));
    }

    pub fn get(&self) -> Option<Rc<SeriesData>> {
        self.0.borrow().iter().rev().find_map(Weak::upgrade)
    }
}

/// upstream: the object of `makeInner()` on every linked `SeriesData`
#[derive(Default)]
pub(crate) struct DataLink {
    /// Only on the main data: `{ dataType: data }`, like `{ node: nodeList, edge: edgeList }`.
    /// Contains mainData. (A `Vec`, so that the order of `getLinkedDataAll` is the insertion order.)
    pub datas: RefCell<Vec<(Str, LinkedDataRef)>>,
    pub mainData: RefCell<Weak<SeriesData>>,
    /// The struct of the link that this data belongs to, `None` if the data is not linked
    pub struct_: RefCell<Option<Rc<LinkedStructOpt>>>,
}

/// @param datas That is: `{ dataType: data }`, like: `{ node: nodeList, edge: edgeList }`. Should contain mainData.
pub fn linkSeriesData(mainData: &Rc<SeriesData>, struct_: Rc<LinkedStructOpt>, datas: Option<Vec<(Str, Rc<SeriesData>)>>) {
    // (upstream defaults `datasAttr` to `{main: 'data'}` here; the Rust `setData` callback maps the type itself.)
    let datas = datas.unwrap_or_else(|| vec![(Str::from("main"), mainData.clone())]);

    linkAll(mainData, &datas, &struct_);

    // upstream proxies the datas' original TRANSFERABLE_METHODS, the mainData's `cloneShallow` and the mainData's
    // CHANGABLE_METHODS with `wrapMethod` here. The Rust `SeriesData` calls `transferInjection`,
    // `cloneShallowInjection` and `changeInjection` itself instead, see `_cloneForMapAndSample`, `cloneShallow`,
    // `filterSelf` and `selectRange`.

    // Make sure datas contains mainData.
    debug_assert!(datas.iter().any(|(_, data)| Rc::ptr_eq(data, mainData)));
}

/// After a method of `TRANSFERABLE_METHODS` made the new data `res` of `this`
pub(crate) fn transferInjection(this: &SeriesData, res: &Rc<SeriesData>) {
    let Some(mainData) = this._link.mainData.borrow().upgrade() else {
        return; // not linked
    };
    let Some(opt) = this._link.struct_.borrow().clone() else { return };
    if isMainData(this, &mainData) {
        // Transfer datas to new main data.
        let datas: Vec<(Str, Rc<SeriesData>)> = this
            ._link
            .datas
            .borrow()
            .iter()
            .map(|(dataType, data)| {
                let data = match data {
                    // `datas[this.dataType] = res`, which is the entry of the old main data
                    LinkedDataRef::Main => res.clone(),
                    LinkedDataRef::Other(data) => data.clone(),
                };
                (dataType.clone(), data)
            })
            .collect();
        linkAll(res, &datas, &opt);
    } else {
        // Modify the reference in main data to point newData.
        let dataType = this.dataType.borrow().clone().unwrap_or_default();
        linkSingle(res, &dataType, &mainData, &opt);
    }
}

/// After a method of `CHANGABLE_METHODS` changed `this`
pub(crate) fn changeInjection(this: &SeriesData) {
    // Only mainData trigger change, because struct.update may trigger
    // another changable methods, which may bring about dead lock.
    let Some(mainData) = this._link.mainData.borrow().upgrade() else { return };
    if !isMainData(this, &mainData) {
        return;
    }
    if let Some(opt) = this._link.struct_.borrow().clone() {
        (opt.update)();
    }
}

/// After `cloneShallow` made (and `transferInjection` linked) the new data `res`
pub(crate) fn cloneShallowInjection(res: &Rc<SeriesData>) {
    // cloneShallow, which brings about some fragilities, may be inappropriate
    // to be exposed as an API. So for implementation simplicity we can make
    // the restriction that cloneShallow of not-mainData should not be invoked
    // outside, but only be invoked here.
    let Some(mainData) = res._link.mainData.borrow().upgrade() else { return };
    if !isMainData(res, &mainData) {
        return;
    }
    let Some(opt) = res._link.struct_.borrow().clone() else { return };
    let others: Vec<(Str, Rc<SeriesData>)> = res
        ._link
        .datas
        .borrow()
        .iter()
        .filter_map(|(dataType, data)| match data {
            // `data !== res`
            LinkedDataRef::Main => None,
            LinkedDataRef::Other(data) => Some((dataType.clone(), data.clone())),
        })
        .collect();
    for (dataType, data) in others {
        linkSingle(&data.cloneShallow(), &dataType, res, &opt);
    }
}

impl SeriesData {
    /// Supplement method to List.
    ///
    /// @param dataType If not specified, return mainData. `None` if this data is not linked.
    pub fn getLinkedData(&self, dataType: Option<&str>) -> Option<Rc<SeriesData>> {
        let mainData = self._link.mainData.borrow().upgrade()?;
        let Some(dataType) = dataType else { return Some(mainData) };
        let datas = mainData._link.datas.borrow();
        let (_, data) = datas.iter().find(|(key, _)| &**key == dataType)?;
        Some(match data {
            LinkedDataRef::Main => mainData.clone(),
            LinkedDataRef::Other(data) => data.clone(),
        })
    }

    /// Get list of all linked data
    pub fn getLinkedDataAll(&self) -> Vec<(Str, Rc<SeriesData>)> {
        let Some(mainData) = self._link.mainData.borrow().upgrade() else { return Vec::new() };
        let datas = mainData._link.datas.borrow();
        let all = datas
            .iter()
            .map(|(dataType, data)| {
                let data = match data {
                    LinkedDataRef::Main => mainData.clone(),
                    LinkedDataRef::Other(data) => data.clone(),
                };
                (dataType.clone(), data)
            })
            .collect();
        drop(datas);
        all
    }

    /// Whether the data belongs to a link (upstream: whether it has `getLinkedData`)
    pub fn isLinked(&self) -> bool {
        self._link.mainData.borrow().upgrade().is_some()
    }

    /// The struct that the data belongs to: `data.tree` or `data.graph` (upstream: `data[structAttr]`)
    pub fn linkedStruct<T: 'static>(&self) -> Option<Rc<T>> {
        let struct_ = self._link.struct_.borrow().clone()?;
        struct_.struct_.clone().downcast::<T>().ok()
    }
}

fn isMainData(data: &SeriesData, mainData: &Rc<SeriesData>) -> bool {
    std::ptr::eq(&**mainData, data)
}

fn linkAll(mainData: &Rc<SeriesData>, datas: &[(Str, Rc<SeriesData>)], opt: &Rc<LinkedStructOpt>) {
    mainData._link.datas.borrow_mut().clear();
    for (dataType, data) in datas {
        linkSingle(data, dataType, mainData, opt);
    }
}

fn linkSingle(data: &Rc<SeriesData>, dataType: &Str, mainData: &Rc<SeriesData>, opt: &Rc<LinkedStructOpt>) {
    {
        let entry = if Rc::ptr_eq(data, mainData) { LinkedDataRef::Main } else { LinkedDataRef::Other(data.clone()) };
        let mut datas = mainData._link.datas.borrow_mut();
        match datas.iter_mut().find(|(key, _)| key == dataType) {
            Some((_, existing)) => *existing = entry,
            None => datas.push((dataType.clone(), entry)),
        }
    }
    data._link.mainData.replace(Rc::downgrade(mainData));

    data.dataType.replace(Some(dataType.clone()));

    data._link.struct_.replace(Some(opt.clone()));
    (opt.setData)(dataType, data);

    // (upstream supplements `getLinkedData` and `getLinkedDataAll` here; in Rust every `SeriesData` has them.)
}

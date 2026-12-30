// Ported from echarts/src/data/DataDiffer.ts — keep in sync with upstream
//! Upstream calls a callback for each step, `execute` returns the steps in the same order.

use std::collections::HashMap;

use jsvalue::Str;

#[derive(Debug, Clone, PartialEq)]
pub enum DiffOp {
    /// (newIndex)
    Add(usize),
    /// (newIndex, oldIndex)
    Update(usize, usize),
    /// (oldIndex)
    Remove(usize),
    // Only in the mode `Multiple`:
    UpdateManyToOne(usize, Vec<usize>),
    UpdateOneToMany(Vec<usize>, usize),
    UpdateManyToMany(Vec<usize>, Vec<usize>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DataDiffMode {
    #[default]
    OneToOne,
    Multiple,
}

/// The indices of a key, in order. Upstream uses a number if there is only one of them.
type DataIndexMap = HashMap<Str, Vec<usize>>;

pub struct DataDiffer {
    _old: Vec<Str>,
    _new: Vec<Str>,
    _diffMode: DataDiffMode,
}

impl DataDiffer {
    /// The keys of the old and the new items.
    pub fn new(oldKeys: Vec<Str>, newKeys: Vec<Str>, diffMode: DataDiffMode) -> DataDiffer {
        DataDiffer { _old: oldKeys, _new: newKeys, _diffMode: diffMode }
    }

    pub fn execute(self) -> Vec<DiffOp> {
        match self._diffMode {
            DataDiffMode::OneToOne => self._executeOneToOne(),
            DataDiffMode::Multiple => self._executeMultiple(),
        }
    }

    fn _executeOneToOne(self) -> Vec<DiffOp> {
        let mut ops = Vec::with_capacity(self._new.len());
        let (mut newDataIndexMap, _) = initIndexMap(&self._new);

        for (i, oldKey) in self._old.iter().enumerate() {
            match newDataIndexMap.get_mut(oldKey) {
                // Consider there is duplicate key (for example, use dataItem.name as key).
                // We should make sure every item in newArr and oldArr can be visited.
                Some(newIndices) if !newIndices.is_empty() => ops.push(DiffOp::Update(newIndices.remove(0), i)),
                _ => ops.push(DiffOp::Remove(i)),
            }
        }

        performRestAdd(&self._new, newDataIndexMap, &mut ops);
        ops
    }

    /// For example, consider the case:
    /// oldData: [o0, o1, o2, o3, o4, o5, o6, o7],
    /// newData: [n0, n1, n2, n3, n4, n5, n6, n7, n8],
    /// Where:
    ///     o0, o1, n0 has key 'a' (many to one)
    ///     o5, n4, n5, n6 has key 'b' (one to many)
    ///     o2, n1 has key 'c' (one to one)
    ///     n2, n3 has key 'd' (add)
    ///     o3, o4 has key 'e' (remove)
    ///     o6, o7, n7, n8 has key 'f' (many to many, treated as add and remove)
    /// Then:
    ///     (The order of the following directives are not ensured.)
    ///     this._updateManyToOne(n0, [o0, o1]);
    ///     this._updateOneToMany([n4, n5, n6], o5);
    ///     this._update(n1, o2);
    ///     this._remove(o3);
    ///     this._remove(o4);
    ///     this._remove(o6);
    ///     this._remove(o7);
    ///     this._add(n2);
    ///     this._add(n3);
    ///     this._add(n7);
    ///     this._add(n8);
    fn _executeMultiple(self) -> Vec<DiffOp> {
        let mut ops = Vec::new();
        let (mut oldDataIndexMap, oldDataKeyArr) = initIndexMap(&self._old);
        let (mut newDataIndexMap, newDataKeyArr) = initIndexMap(&self._new);

        for oldKey in &oldDataKeyArr {
            let old = oldDataIndexMap.remove(oldKey).unwrap_or_default();
            let new = newDataIndexMap.remove(oldKey).unwrap_or_default();
            match (old.len(), new.len()) {
                (_, 0) => ops.extend(old.into_iter().map(DiffOp::Remove)),
                (1, 1) => ops.push(DiffOp::Update(new[0], old[0])),
                (_, 1) => ops.push(DiffOp::UpdateManyToOne(new[0], old)),
                (1, _) => ops.push(DiffOp::UpdateOneToMany(new, old[0])),
                _ => ops.push(DiffOp::UpdateManyToMany(new, old)),
            }
        }

        performRestAdd(&newDataKeyArr, newDataIndexMap, &mut ops);
        ops
    }
}

fn performRestAdd(newDataKeyArr: &[Str], mut newDataIndexMap: DataIndexMap, ops: &mut Vec<DiffOp>) {
    for newKey in newDataKeyArr {
        // Support both `newDataKeyArr` are duplication removed or not removed.
        ops.extend(newDataIndexMap.remove(newKey).unwrap_or_default().into_iter().map(DiffOp::Add));
    }
}

/// The indices of each key, and the keys without duplicates
fn initIndexMap(keys: &[Str]) -> (DataIndexMap, Vec<Str>) {
    let mut map = DataIndexMap::with_capacity(keys.len());
    let mut keyArr = Vec::with_capacity(keys.len());
    for (i, key) in keys.iter().enumerate() {
        map.entry(key.clone())
            .or_insert_with(|| {
                keyArr.push(key.clone());
                Vec::with_capacity(1)
            })
            .push(i);
    }
    (map, keyArr)
}

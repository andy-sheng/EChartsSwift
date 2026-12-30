// Ported from echarts/src/component/dataZoom/history.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Object, Value};

use crate::model::{ComponentQuery, GlobalModel};

use super::dataZoomModel;

/// Key: `dataZoomId`, value: `DataZoomPayloadBatchItem`
pub type DataZoomStoreSnapshot = Object;

/// upstream: `makeInner<Store, GlobalModel>()`
#[derive(Default)]
struct Store {
    snapshots: RefCell<Option<Vec<DataZoomStoreSnapshot>>>,
}

fn inner(ecModel: &GlobalModel) -> Rc<Store> {
    ecModel.inner::<Store>()
}

/// @param ecModel
/// @param newSnapshot key is dataZoomId
pub fn push(ecModel: &Rc<GlobalModel>, newSnapshot: DataZoomStoreSnapshot) {
    updateStoreSnapshots(ecModel, |storedSnapshots| {
        // If previous dataZoom can not be found,
        // complete an range with current range.
        for (dataZoomId, _batchItem) in newSnapshot.iter() {
            if !storedSnapshots.iter().any(|snapshot| snapshot.at(dataZoomId).truthy()) {
                // No origin range set, create one by current range.
                let dataZoomModel = ecModel
                    .queryComponents(&ComponentQuery {
                        mainType: "dataZoom".into(),
                        subType: Some("select".into()),
                        id: dataZoomId.clone().into(),
                        ..ComponentQuery::default()
                    })
                    .into_iter()
                    .next();
                if let Some(percentRange) = dataZoomModel.and_then(|model| dataZoomModel::getPercentRange(&model)) {
                    storedSnapshots[0].set(
                        dataZoomId.clone(),
                        obj! {
                            dataZoomId: dataZoomId.clone(),
                            start: percentRange[0],
                            end: percentRange[1]
                        },
                    );
                }
            }
        }

        storedSnapshots.push(newSnapshot);
    });
}

pub fn pop(ecModel: &GlobalModel) -> DataZoomStoreSnapshot {
    updateStoreSnapshots(ecModel, |storedSnapshots| {
        let head = storedSnapshots[storedSnapshots.len() - 1].clone();
        if storedSnapshots.len() > 1 {
            storedSnapshots.pop();
        }

        // Find top for all dataZoom.
        let mut snapshot = DataZoomStoreSnapshot::new();
        for (dataZoomId, _batchItem) in head.iter() {
            let batchItem: Option<&Value> =
                storedSnapshots.iter().rev().map(|snapshot| snapshot.at(dataZoomId)).find(|batchItem| batchItem.truthy());
            if let Some(batchItem) = batchItem {
                snapshot.set(dataZoomId.clone(), batchItem.clone());
            }
        }

        snapshot
    })
}

pub fn clear(ecModel: &GlobalModel) {
    inner(ecModel).snapshots.replace(None);
}

pub fn count(ecModel: &GlobalModel) -> usize {
    updateStoreSnapshots(ecModel, |storedSnapshots| storedSnapshots.len())
}

/// History length of each dataZoom may be different.
/// this._history[0] is used to store origin range.
///
/// upstream: `getStoreSnapshots`, whose result is changed in place
fn updateStoreSnapshots<R>(ecModel: &GlobalModel, change: impl FnOnce(&mut Vec<DataZoomStoreSnapshot>) -> R) -> R {
    let store = inner(ecModel);
    let mut snapshots = store.snapshots.borrow_mut();
    change(snapshots.get_or_insert_with(|| vec![DataZoomStoreSnapshot::new()]))
}

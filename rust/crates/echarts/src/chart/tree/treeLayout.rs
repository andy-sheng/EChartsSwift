// Ported from echarts/src/chart/tree/treeLayout.ts — keep in sync with upstream

use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::core::jsMath;

use super::layoutHelper::{
    firstWalk, init, radialCoordinate, secondWalk, separation as sep, HierTable, SeparationFunc,
};
use super::tree_series::{getOrient, treeSeriesState, SERIES_TYPE_TREE};
use super::traversalHelper::{eachAfter, eachBefore};
use crate::core::Api;
use crate::model::{GlobalModel, SeriesModel};
use crate::util::layout::{getLayoutRect, getRefContainer};

// NOTE: preserve it as a function rather than StageHandler as a test case of
// `Scheduler['wrapStageHandler']` and `detectSeriseType`.
pub fn treeLayout(ecModel: &Rc<GlobalModel>, api: &Api) {
    ecModel.eachSeriesByType(SERIES_TYPE_TREE, |seriesModel, _| {
        commonLayout(seriesModel, api);
    });
}

fn commonLayout(seriesModel: &Rc<SeriesModel>, api: &Api) {
    let refContainer = getRefContainer(seriesModel, api);
    let layoutInfo = getLayoutRect(&seriesModel.getBoxLayoutParams(), &refContainer, &Value::Undefined);
    treeSeriesState(seriesModel).layoutInfo.replace(Some(layoutInfo));
    let layout = seriesModel.get("layout");
    let width;
    let height;
    let separation: Box<SeparationFunc>;

    if layout.is("radial") {
        width = 2.0 * PI;
        height = jsMath::min(layoutInfo.height, layoutInfo.width) / 2.0;
        separation = sep(Some(Box::new(|node1, node2| {
            let sameParent = match (node1.parentNode.borrow().upgrade(), node2.parentNode.borrow().upgrade()) {
                (Some(a), Some(b)) => Rc::ptr_eq(&a, &b),
                (None, None) => true,
                _ => false,
            };
            (if sameParent { 1.0 } else { 2.0 }) / node1.depth.get() as f64
        })));
    } else {
        width = layoutInfo.width;
        height = layoutInfo.height;
        separation = sep(None);
    }

    let virtualRoot = seriesModel.getData().tree().expect("the data of a tree series hosts a tree").root();
    let realRoot = virtualRoot.children.borrow().first().cloned();

    if let Some(realRoot) = realRoot {
        let mut table = HierTable::default();
        init(&virtualRoot, &mut table);
        eachAfter(&realRoot, &mut |node, separation| firstWalk(node, separation, &table), &*separation);
        table.of(&virtualRoot).borrow_mut().modifier = -table.of(&realRoot).borrow().prelim;
        eachBefore(&realRoot, &mut |node| secondWalk(node, &table));

        let mut left = realRoot.clone();
        let mut right = realRoot.clone();
        let mut bottom = realRoot.clone();
        eachBefore(&realRoot, &mut |node| {
            let x = node.getLayout().get("x").to_number();
            if x < left.getLayout().get("x").to_number() {
                left = node.clone();
            }
            if x > right.getLayout().get("x").to_number() {
                right = node.clone();
            }
            if node.depth.get() > bottom.depth.get() {
                bottom = node.clone();
            }
        });

        let delta = if Rc::ptr_eq(&left, &right) { 1.0 } else { separation(&left, &right) / 2.0 };
        let tx = delta - left.getLayout().get("x").to_number();
        // here we use (node.depth - 1), bucause the real root's depth is 1
        // (`|| 1` of upstream: the depth of the bottom is at least that of the real root)
        let bottomDepth = jsMath::max(bottom.depth.get() as f64 - 1.0, 1.0);
        if layout.is("radial") {
            let kx = width / (right.getLayout().get("x").to_number() + delta + tx);
            let ky = height / bottomDepth;
            eachBefore(&realRoot, &mut |node| {
                let coorX = (node.getLayout().get("x").to_number() + tx) * kx;
                let coorY = (node.depth.get() as f64 - 1.0) * ky;
                let finalCoor = radialCoordinate(coorX, coorY);
                node.setLayout(&obj! { x: finalCoor.x, y: finalCoor.y, rawX: coorX, rawY: coorY }, true);
            });
        } else {
            let orient = getOrient(seriesModel);
            if orient == "RL" || orient == "LR" {
                let ky = height / (right.getLayout().get("x").to_number() + delta + tx);
                let kx = width / bottomDepth;
                eachBefore(&realRoot, &mut |node| {
                    let coorY = (node.getLayout().get("x").to_number() + tx) * ky;
                    let coorX = if orient == "LR" {
                        (node.depth.get() as f64 - 1.0) * kx
                    } else {
                        width - (node.depth.get() as f64 - 1.0) * kx
                    };
                    node.setLayout(&obj! { x: coorX, y: coorY }, true);
                });
            } else if orient == "TB" || orient == "BT" {
                let kx = width / (right.getLayout().get("x").to_number() + delta + tx);
                let ky = height / bottomDepth;
                eachBefore(&realRoot, &mut |node| {
                    let coorX = (node.getLayout().get("x").to_number() + tx) * kx;
                    let coorY = if orient == "TB" {
                        (node.depth.get() as f64 - 1.0) * ky
                    } else {
                        height - (node.depth.get() as f64 - 1.0) * ky
                    };
                    node.setLayout(&obj! { x: coorX, y: coorY }, true);
                });
            }
        }
    }
}

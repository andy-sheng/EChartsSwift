// Ported from echarts/src/chart/chord/ChordView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Value};

use super::chord_edge::ChordEdge;
use super::chord_piece::ChordPiece;
use super::chord_series::getEdgeData;
use crate::animation::basicTransition::{initProps, removeElementWithFadeOut, AnimateOrSetPropsOption};
use crate::core::Api;
use crate::data::{DiffOp, SeriesData};
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::util::innerStore::getECData;
use crate::util::number::parsePercent;
use crate::view::{View, ViewHooks};

#[derive(Default)]
pub struct ChordView {
    _data: RefCell<Option<Rc<SeriesData>>>,
    _edgeData: RefCell<Option<Rc<SeriesData>>>,
}

impl ViewHooks for ChordView {
    fn render(&self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, api: &Api, _: &Value) {
        let data = seriesModel.getData();
        let oldData = self._data.borrow().clone();
        let group = &this.group;

        // (Upstream passes `startAngle` on to the pieces and the edges, which do not use it.)

        let oldEl = |oldIdx| oldData.as_ref().and_then(|oldData| oldData.getItemGraphicEl(oldIdx));
        for op in data.diff(oldData.as_deref()).execute() {
            match op {
                DiffOp::Add(newIdx) => {
                    /* Consider the case when there are only two nodes A and B,
                     * and there is a link between A and B.
                     * At first, they are both disselected from legend. And then
                     * when A is selected, A will go into `add` method. But since
                     * there are no edges to be displayed, A should not be added.
                     * So we should only add A when layout is defined.
                     */

                    let layout = data.getItemLayout(newIdx);
                    if layout.truthy() {
                        let el = ChordPiece::new(&data, newIdx, seriesModel);
                        getECData(&el).borrow_mut().dataIndex = Some(newIdx);
                        group.add(&el);
                    }
                }

                DiffOp::Update(newIdx, oldIdx) => {
                    let el = oldEl(oldIdx);
                    let layout = data.getItemLayout(newIdx);

                    /* Consider the case when there are only two nodes A and B,
                     * and there is a link between A and B.
                     * and when A is disselected from legend, there should be
                     * nothing to display. But in the `data.diff` method, B will go
                     * into `update` method and having no layout.
                     * In this case, we need to remove B.
                     */
                    if !layout.truthy() {
                        if let Some(el) = el {
                            removeElementWithFadeOut(&el, seriesModel, Some(oldIdx));
                        }
                        continue;
                    }

                    let el = match el {
                        None => ChordPiece::new(&data, newIdx, seriesModel),
                        Some(el) => {
                            ChordPiece::updateData(&el, &data, newIdx, seriesModel, false);
                            el
                        }
                    };
                    group.add(&el);
                }

                DiffOp::Remove(oldIdx) => {
                    if let Some(el) = oldEl(oldIdx) {
                        removeElementWithFadeOut(&el, seriesModel, Some(oldIdx));
                    }
                }
                _ => {}
            }
        }

        if oldData.is_none() {
            let center = seriesModel.get("center");
            {
                let mut tf = group.tfMut();
                tf.scaleX = 0.01;
                tf.scaleY = 0.01;
                tf.originX = parsePercent(center.at(0), api.getWidth(), 0.0);
                tf.originY = parsePercent(center.at(1), api.getHeight(), 0.0);
            }
            initProps(group, &obj! { scaleX: 1.0, scaleY: 1.0 }, seriesModel, AnimateOrSetPropsOption::default());
        }

        self._data.replace(Some(data));

        self.renderEdges(this, seriesModel);
    }
}

impl ChordView {
    fn renderEdges(&self, this: &Rc<View>, seriesModel: &Rc<SeriesModel>) {
        let nodeData = seriesModel.getData();
        let edgeData = getEdgeData(seriesModel);
        let oldData = self._edgeData.borrow().clone();
        let group = &this.group;

        let oldEl = |oldIdx| oldData.as_ref().and_then(|oldData| oldData.getItemGraphicEl(oldIdx));
        for op in edgeData.diff(oldData.as_deref()).execute() {
            match op {
                DiffOp::Add(newIdx) => {
                    let el = ChordEdge::new(&nodeData, &edgeData, newIdx, seriesModel);
                    getECData(&el).borrow_mut().dataIndex = Some(newIdx);
                    group.add(&el);
                }

                DiffOp::Update(newIdx, oldIdx) => {
                    // (Without an old element upstream throws an error.)
                    let Some(el) = oldEl(oldIdx) else { continue };
                    ChordEdge::updateData(&el, &nodeData, &edgeData, newIdx, seriesModel, false);
                    group.add(&el);
                }

                DiffOp::Remove(oldIdx) => {
                    if let Some(el) = oldEl(oldIdx) {
                        removeElementWithFadeOut(&el, seriesModel, Some(oldIdx));
                    }
                }
                _ => {}
            }
        }

        self._edgeData.replace(Some(edgeData));
    }
}

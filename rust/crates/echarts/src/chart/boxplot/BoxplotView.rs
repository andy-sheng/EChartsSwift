// Ported from echarts/src/chart/boxplot/BoxplotView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::core::PathProxy;
use zrender::graphic::shape::{BuildOptions, Points, ShapeField};
use zrender::graphic::Path;
use zrender::El;

use crate::animation::basicTransition::{initProps, saveOldStyle, updateProps};
use crate::chart::helper::createClipPathFromCoordSys::{createClipPath, updateClipPath, ShapeClipKind};
use crate::chart::helper::whiskerBoxCommon::{getWhiskerBoxesLayout, resolveNormalBoxClipping};
use crate::core::Api;
use crate::data::{DiffOp, SeriesData};
use crate::model::{ComponentModel, GlobalModel};
use crate::util::states::{setStatesStylesFromModel, toggleHoverEmphasis};
use crate::view::{View, ViewHooks};

#[derive(Default)]
pub struct BoxplotView {
    _data: RefCell<Option<Rc<SeriesData>>>,
}

impl ViewHooks for BoxplotView {
    fn render(&self, this: &Rc<View>, seriesModel: &Rc<ComponentModel>, _: &Rc<GlobalModel>, _: &Api, _: &Value) {
        let data = seriesModel.getData();
        let group = &this.group;
        let oldData = self._data.borrow().clone();

        // There is no old data only when first rendering or switching from
        // stream mode to normal mode, where previous elements should be removed.
        if oldData.is_none() {
            group.removeAll();
        }

        let constDim = if getWhiskerBoxesLayout(seriesModel) == "horizontal" { 1 } else { 0 };
        let needClip = seriesModel.getIgnoreParent("clip").truthy();
        let coordSys = seriesModel.coordinateSystem();
        let clipArea = coordSys.as_ref().and_then(|coordSys| coordSys.getArea(0.0)?.rect());
        let clipPath =
            if needClip { createClipPath(coordSys.as_ref(), false, seriesModel, None, None) } else { None };

        let resolveClipping = |itemLayout: &Value| -> ShapeClipKind {
            match clipArea.as_ref().filter(|_| needClip) {
                Some(clipArea) => resolveNormalBoxClipping(clipArea, &toPoints(itemLayout.get("ends"))),
                None => ShapeClipKind::NOT_CLIPPED,
            }
        };

        for op in data.diff(oldData.as_deref()).execute() {
            match op {
                DiffOp::Add(newIdx) => {
                    if data.hasValue(newIdx) {
                        let itemLayout = data.getItemLayout(newIdx);

                        let clipKind = resolveClipping(&itemLayout);
                        if clipKind == ShapeClipKind::FULLY_CLIPPED {
                            continue;
                        }

                        let symbolEl = createNormalBox(&itemLayout, &data, newIdx, constDim, true);
                        // One axis tick can corresponds to a group of box items (from different series),
                        // so it may be visually misleading when a group of items are partially outside
                        // but no clipping is applied.
                        // Consider performance of zr Element['clipPath'], only set to partially clipped elements.
                        updateClipPath(clipKind == ShapeClipKind::PARTIALLY_CLIPPED, &symbolEl, clipPath.as_ref());

                        data.setItemGraphicEl(newIdx, Some(&symbolEl));
                        group.add(&symbolEl);
                    }
                }
                DiffOp::Update(newIdx, oldIdx) => {
                    let symbolEl = oldData.as_ref().and_then(|oldData| oldData.getItemGraphicEl(oldIdx));

                    // Empty data
                    if !data.hasValue(newIdx) {
                        if let Some(symbolEl) = symbolEl {
                            group.remove(&symbolEl);
                        }
                        continue;
                    }

                    let itemLayout = data.getItemLayout(newIdx);

                    let clipKind = resolveClipping(&itemLayout);
                    if clipKind == ShapeClipKind::FULLY_CLIPPED {
                        if let Some(symbolEl) = symbolEl {
                            group.remove(&symbolEl);
                        }
                        continue;
                    }

                    let symbolEl = match symbolEl {
                        None => createNormalBox(&itemLayout, &data, newIdx, constDim, false),
                        Some(symbolEl) => {
                            saveOldStyle(&symbolEl);
                            updateNormalBoxData(&itemLayout, &symbolEl, &data, newIdx, false);
                            symbolEl
                        }
                    };

                    // See `updateClipPath` in `add`.
                    updateClipPath(clipKind == ShapeClipKind::PARTIALLY_CLIPPED, &symbolEl, clipPath.as_ref());

                    group.add(&symbolEl);

                    data.setItemGraphicEl(newIdx, Some(&symbolEl));
                }
                DiffOp::Remove(oldIdx) => {
                    if let Some(el) = oldData.as_ref().and_then(|oldData| oldData.getItemGraphicEl(oldIdx)) {
                        group.remove(&el);
                    }
                }
                _ => {}
            }
        }

        *self._data.borrow_mut() = Some(data);
    }

    fn remove(&self, this: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        let group = &this.group;
        let data = self._data.borrow_mut().take();
        if let Some(data) = data {
            data.eachItemGraphicEl(|el, _| {
                group.remove(el);
            });
        }
    }
}

zrender::shape! {
    /// upstream: `BoxPath`
    BoxPathShape, "boxplotBoxPath" {
        points: Points = Points::default(),
    }
    {
        fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
            let ends = &self.points;
            if ends.len() < 4 {
                return;
            }

            let mut i = 0;
            ctx.moveTo(ends[i][0], ends[i][1]);
            i += 1;
            while i < 4 {
                ctx.lineTo(ends[i][0], ends[i][1]);
                i += 1;
            }
            ctx.closePath();

            while i + 1 < ends.len() {
                ctx.moveTo(ends[i][0], ends[i][1]);
                i += 1;
                ctx.lineTo(ends[i][0], ends[i][1]);
                i += 1;
            }
        }
    }
}

fn toPoints(ends: &Value) -> Points {
    Points::from_value(ends).unwrap_or_default()
}

fn createNormalBox(itemLayout: &Value, data: &Rc<SeriesData>, dataIndex: usize, constDim: usize, isInit: bool) -> El {
    let ends = itemLayout.get("ends");

    let points = if isInit { transInit(ends, constDim, itemLayout) } else { toPoints(ends) };
    let el = Path::new(BoxPathShape { points });

    updateNormalBoxData(itemLayout, &el, data, dataIndex, isInit);

    el
}

fn updateNormalBoxData(itemLayout: &Value, el: &El, data: &Rc<SeriesData>, dataIndex: usize, isInit: bool) {
    let Some(seriesModel) = data.hostModel.upgrade() else { return };
    let updateMethod = if isInit { initProps } else { updateProps };

    updateMethod(el, &obj! { shape: obj! { points: itemLayout.get("ends").clone() } }, &seriesModel, dataIndex);

    el.useStyle(data.getItemVisual(dataIndex, "style").as_object().cloned().unwrap_or_default());
    el.setStyleValue("strokeNoScale", true);

    el.z2.set(100.0);

    let itemModel = data.getItemModel(dataIndex);
    let emphasisModel = itemModel.getModel("emphasis");

    setStatesStylesFromModel(el, &itemModel, "itemStyle", None);

    toggleHoverEmphasis(
        el,
        &emphasisModel.get("focus"),
        &emphasisModel.get("blurScope"),
        emphasisModel.get("disabled").truthy(),
    );
}

fn transInit(points: &Value, dim: usize, itemLayout: &Value) -> Points {
    let initBaseline = itemLayout.get("initBaseline").to_number();
    let transformed = toPoints(points)
        .iter()
        .map(|point| {
            let mut point = *point;
            point[dim] = initBaseline;
            point
        })
        .collect();
    Rc::new(transformed)
}

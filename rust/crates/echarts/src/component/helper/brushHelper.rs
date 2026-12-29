// Ported from echarts/src/component/helper/brushHelper.ts — keep in sync with upstream

use std::rc::Rc;

use zrender::core::matrix::MatrixArray;
use zrender::core::BoundingRect;
use zrender::ElementEvent;

use super::cursorHelper::onIrrelevantElement;
use crate::core::Api;
use crate::model::ComponentModel;
use crate::util::graphic::clipPointsByRect;

pub fn makeRectPanelClipPath(rect: &BoundingRect) -> impl Fn(&[[f64; 2]], &MatrixArray) -> Vec<[f64; 2]> {
    let rect = normalizeRect(rect);
    move |localPoints, _| clipPointsByRect(localPoints, &rect)
}

pub fn makeLinearBrushOtherExtent(rect: &BoundingRect, specifiedXYIndex: Option<usize>) -> impl Fn(usize) -> [f64; 2] {
    let rect = normalizeRect(rect);
    move |xyIndex| {
        let idx = specifiedXYIndex.unwrap_or(xyIndex);
        let brushWidth = if idx != 0 { rect.width } else { rect.height };
        let base = if idx != 0 { rect.x } else { rect.y };
        [base, base + if brushWidth.is_nan() { 0.0 } else { brushWidth }]
    }
}

pub fn makeRectIsTargetByCursor(
    rect: &BoundingRect, api: &Api, targetModel: &Rc<ComponentModel>,
) -> impl Fn(&ElementEvent, [f64; 2], &MatrixArray) -> bool {
    let boundingRect = normalizeRect(rect);
    // (Weak: the chart owns the view that owns the controller with this function.)
    let (api, targetModel) = (Rc::downgrade(api), Rc::downgrade(targetModel));
    move |e, localCursorPoint, _| {
        boundingRect.contain(localCursorPoint[0], localCursorPoint[1])
            && match (api.upgrade(), targetModel.upgrade()) {
                (Some(api), Some(targetModel)) => !onIrrelevantElement(e, &api, &targetModel),
                _ => false,
            }
    }
}

// Consider width/height is negative.
fn normalizeRect(rect: &BoundingRect) -> BoundingRect {
    BoundingRect::new(rect.x, rect.y, rect.width, rect.height)
}

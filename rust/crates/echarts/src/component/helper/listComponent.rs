// Ported from echarts/src/component/helper/listComponent.ts — keep in sync with upstream

use zrender::core::BoundingRect;
use zrender::graphic::shape::RectShape;
use zrender::graphic::Path;
use zrender::El;

use crate::model::Model;
use crate::util::layout::parseMargin;

pub fn makeBackground(rect: &BoundingRect, componentModel: &Model) -> El {
    let padding = parseMargin(&componentModel.get("padding"));
    let mut style = componentModel.getItemStyle(&["color", "opacity"], None);
    style.set("fill", componentModel.get("backgroundColor"));
    let bgRect = Path::new(RectShape {
        x: rect.x - padding[3],
        y: rect.y - padding[0],
        width: rect.width + padding[1] + padding[3],
        height: rect.height + padding[0] + padding[2],
        r: componentModel.get("borderRadius"),
    });
    bgRect.setStyle(&style);
    bgRect.silent.set(true);
    bgRect.z2.set(-1.0);
    // FIXME
    // `subPixelOptimizeRect` may bring some gap between edge of viewpart
    // and background rect when setting like `left: 0`, `top: 0`.
    // graphic.subPixelOptimizeRect(rect);

    bgRect
}

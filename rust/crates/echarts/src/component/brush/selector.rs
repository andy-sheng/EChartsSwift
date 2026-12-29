// Ported from echarts/src/component/brush/selector.ts — keep in sync with upstream

use jsvalue::Value;
use zrender::contain::polygon as polygonContain;
use zrender::core::BoundingRect;

use crate::component::helper::{BrushAreaRange, BrushDimensionMinMax, BrushType};
use crate::util::graphic::linePolygonIntersect;

/// An area with what the selectors need of it
///
/// upstream: `BrushSelectableArea` and `BrushCommonSelectorsForSeries`, whose functions are bound to an area
pub struct BrushCommonSelectorsForSeries {
    pub brushType: BrushType,
    pub range: BrushAreaRange,
    /// Only of a rect and a polygon
    pub boundingRect: Option<BoundingRect>,
}

/// upstream: `selector`, with `brushType` as the key of the first level
///
/// itemLayout: fetch from data.getItemLayout(dataIndex)
///
/// return: Whether in the given brush.
impl BrushCommonSelectorsForSeries {
    /// For chart element type "point"
    pub fn point(&self, itemLayout: &Value) -> bool {
        if !itemLayout.truthy() {
            return false;
        }
        let [x, y] = [itemLayout.at(0).to_number(), itemLayout.at(1).to_number()];
        let inBoundingRect = || self.boundingRect.as_ref().is_some_and(|boundingRect| boundingRect.contain(x, y));
        match self.brushType {
            BrushType::LineX => inLineRange(x, self.range.minMax()),
            BrushType::LineY => inLineRange(y, self.range.minMax()),
            BrushType::Rect => inBoundingRect(),
            BrushType::Polygon => inBoundingRect() && polygonContain::contain(self.range.list(), x, y),
        }
    }

    /// For chart element type "rect"
    pub fn rect(&self, itemLayout: &Value) -> bool {
        if !itemLayout.truthy() {
            return false;
        }
        let [x, y, width, height] = ["x", "y", "width", "height"].map(|key| itemLayout.get(key).to_number());
        match self.brushType {
            BrushType::LineX => lineRect([x, x + width], self.range.minMax()),
            BrushType::LineY => lineRect([y, y + height], self.range.minMax()),
            BrushType::Rect => self.boundingRect.as_ref().is_some_and(|boundingRect| {
                BoundingRect::intersect(
                    boundingRect,
                    &BoundingRect { x, y, width, height },
                    None,
                    &Default::default(),
                    None,
                )
            }),
            BrushType::Polygon => {
                let points = self.range.list();

                if points.len() <= 1 {
                    return false;
                }

                let p = points[0];

                polygonContain::contain(points, x, y)
                    || polygonContain::contain(points, x + width, y)
                    || polygonContain::contain(points, x, y + height)
                    || polygonContain::contain(points, x + width, y + height)
                    || BoundingRect::new(x, y, width, height).contain(p[0], p[1])
                    || linePolygonIntersect([x, y], [x + width, y], points)
                    || linePolygonIntersect([x, y], [x, y + height], points)
                    || linePolygonIntersect([x + width, y], [x + width, y + height], points)
                    || linePolygonIntersect([x, y + height], [x + width, y + height], points)
            }
        }
    }
}

/// upstream: `rect` of `getLineSelectors`
fn lineRect(mut layoutRange: [f64; 2], range: BrushDimensionMinMax) -> bool {
    if layoutRange[1] < layoutRange[0] {
        layoutRange.reverse();
    }
    inLineRange(layoutRange[0], range)
        || inLineRange(layoutRange[1], range)
        || inLineRange(range[0], layoutRange)
        || inLineRange(range[1], layoutRange)
}

fn inLineRange(p: f64, range: BrushDimensionMinMax) -> bool {
    range[0] <= p && p <= range[1]
}

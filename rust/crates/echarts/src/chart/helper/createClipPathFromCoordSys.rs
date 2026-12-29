// Ported from echarts/src/chart/helper/createClipPathFromCoordSys.ts — keep in sync with upstream
//!
//! TODO: polar

use std::rc::Rc;

use jsvalue::obj;
use zrender::core::BoundingRect;
use zrender::graphic::shape::RectShape;
use zrender::graphic::Path;
use zrender::{El, Element};

use crate::animation::basicTransition::{initProps, AnimateOrSetPropsOption};
use crate::coord::cartesian::Cartesian2D;
use crate::coord::{downcast, CoordinateSystem};
use crate::model::SeriesModel;

pub type ClipDone = Rc<dyn Fn()>;
/// (percent, clipRect)
pub type ClipDuring = Rc<dyn Fn(f64, &El)>;

pub fn createGridClipPath(
    cartesian: &Cartesian2D, hasAnimation: bool, seriesModel: &Rc<SeriesModel>, done: Option<ClipDone>,
    during: Option<ClipDuring>,
) -> El {
    let BoundingRect { mut x, mut y, mut width, mut height } = cartesian.getAreaRect(0.0);

    let lineWidth = seriesModel.get(["lineStyle", "width"]).or_falsy(0.0).to_number();
    // Expand the clip path a bit to avoid the border is clipped and looks thinner
    x -= lineWidth / 2.0;
    y -= lineWidth / 2.0;
    width += lineWidth;
    height += lineWidth;

    // fix: https://github.com/apache/incubator-echarts/issues/11369
    width = width.ceil();
    if x != x.floor() {
        x = x.floor();
        // if no extra 1px on `width`, it will still be clipped since `x` is floored
        width += 1.0;
    }

    let mut shape = RectShape { x, y, width, height, ..RectShape::default() };

    if !hasAnimation {
        return Path::new(shape);
    }

    let baseAxis = cartesian.getBaseAxis().expect("a cartesian has axes");
    let isAxisInversed = baseAxis.inverse.get();

    if baseAxis.isHorizontal() {
        if isAxisInversed {
            shape.x += width;
        }
        shape.width = 0.0;
    } else {
        if !isAxisInversed {
            shape.y += height;
        }
        shape.height = 0.0;
    }
    let clipPath = Path::new(shape);

    let duringCb = during.map(|during| -> Rc<dyn Fn(f64)> {
        let clipPath = Rc::downgrade(&clipPath);
        Rc::new(move |percent| {
            if let Some(clipPath) = clipPath.upgrade() {
                during(percent, &clipPath);
            }
        })
    });

    initProps(
        &clipPath,
        &obj! { shape: obj! { width: width, height: height, x: x, y: y } },
        seriesModel,
        AnimateOrSetPropsOption { cb: done, during: duringCb, ..Default::default() },
    );

    clipPath
}

pub fn createClipPath(
    coordSys: Option<&Rc<dyn CoordinateSystem>>, hasAnimation: bool, seriesModel: &Rc<SeriesModel>,
    done: Option<ClipDone>, during: Option<ClipDuring>,
) -> Option<El> {
    let cartesian = downcast::<Cartesian2D>(coordSys?.clone())?;
    Some(createGridClipPath(&cartesian, hasAnimation, seriesModel, done, during))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[allow(non_camel_case_types)]
pub enum ShapeClipKind {
    NOT_CLIPPED,
    PARTIALLY_CLIPPED,
    FULLY_CLIPPED,
}

pub fn updateClipPath(clip: bool, symbolEl: &Element, clipPath: Option<&El>) {
    match clipPath.filter(|_| clip) {
        Some(clipPath) => symbolEl.setClipPath(clipPath),
        None => symbolEl.removeClipPath(),
    }
}

pub fn createCoordSysClipAreaSimply(seriesModel: &SeriesModel) -> Option<BoundingRect> {
    let coordSys = seriesModel.coordinateSystem()?;
    // The effect would be odd if geo is not clip but series is clipped.
    if seriesModel.getShallowIgnoreParent("clip", true).truthy() && coordSys.shouldClip() {
        // PENDING make `0.1` configurable, for example, `clipTolerance`?
        return coordSys.getArea(0.1);
    }
    None
}

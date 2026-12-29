// Ported from echarts/src/chart/helper/createClipPathFromCoordSys.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::obj;
use zrender::core::BoundingRect;
use zrender::graphic::shape::{RectShape, SectorShape};
use zrender::graphic::Path;
use zrender::{El, Element};

use crate::animation::basicTransition::{initProps, AnimateOrSetPropsOption};
use crate::coord::cartesian::Cartesian2D;
use crate::coord::polar::Polar;
use crate::coord::{downcast, CoordinateSystem, CoordinateSystemClipArea};
use crate::model::SeriesModel;
use crate::util::number::round;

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

pub fn createPolarClipPath(polar: &Polar, hasAnimation: bool, seriesModel: &Rc<SeriesModel>) -> El {
    let sectorArea = polar.getPolarArea();
    // Avoid float number rounding error for symbol on the edge of axis extent.

    let r0 = round(sectorArea.r0, 1.0);
    let r = round(sectorArea.r, 1.0);
    let mut shape = SectorShape {
        cx: round(polar.cx.get(), 1.0),
        cy: round(polar.cy.get(), 1.0),
        r0,
        r,
        startAngle: sectorArea.startAngle,
        endAngle: sectorArea.endAngle,
        clockwise: sectorArea.clockwise,
        ..SectorShape::default()
    };

    if hasAnimation {
        let isRadial = polar.getBaseAxis().is_some_and(|baseAxis| baseAxis.dim == "angle");

        if isRadial {
            shape.endAngle = sectorArea.startAngle;
        } else {
            shape.r = r0;
        }
    }
    let clipPath = Path::new(shape);
    if hasAnimation {
        initProps(&clipPath, &obj! { shape: obj! { endAngle: sectorArea.endAngle, r: r } }, seriesModel, None);
    }

    clipPath
}

pub fn createClipPath(
    coordSys: Option<&Rc<dyn CoordinateSystem>>, hasAnimation: bool, seriesModel: &Rc<SeriesModel>,
    done: Option<ClipDone>, during: Option<ClipDuring>,
) -> Option<El> {
    let coordSys = coordSys?;
    if let Some(polar) = downcast::<Polar>(coordSys.clone()) {
        return Some(createPolarClipPath(&polar, hasAnimation, seriesModel));
    }
    let cartesian = downcast::<Cartesian2D>(coordSys.clone())?;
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

pub fn createCoordSysClipAreaSimply(seriesModel: &SeriesModel) -> Option<CoordinateSystemClipArea> {
    let coordSys = seriesModel.coordinateSystem()?;
    // The effect would be odd if geo is not clip but series is clipped.
    if seriesModel.getShallowIgnoreParent("clip", true).truthy() && coordSys.shouldClip() {
        // PENDING make `0.1` configurable, for example, `clipTolerance`?
        return coordSys.getArea(0.1);
    }
    None
}

// Ported from zrender/src/animation/cubicEasing.ts — keep in sync with upstream

use super::EasingFunc;
use crate::core::curve::{cubicAt, cubicRootAt};
use jsvalue::str_to_number;
use std::rc::Rc;

/// `cubic-bezier(a, b, c, d)`. None if `cubicEasingStr` is something else.
pub fn createCubicEasingFunc(cubicEasingStr: &str) -> Option<EasingFunc> {
    let (_, points) = cubicEasingStr.split_once("cubic-bezier(")?;
    let (points, _) = points.split_once(')')?;
    let mut points = points.split(',').map(str_to_number);
    let (a, b, c, d) = (points.next()?, points.next()?, points.next()?, points.next()?);
    if (a + b + c + d).is_nan() {
        return None;
    }

    Some(Rc::new(move |p| {
        if p <= 0.0 {
            0.0
        } else if p >= 1.0 {
            1.0
        } else {
            let mut roots = [0.0; 3];
            if cubicRootAt(0.0, a, c, 1.0, p, &mut roots) == 0 { 0.0 } else { cubicAt(0.0, b, d, 1.0, roots[0]) }
        }
    }))
}

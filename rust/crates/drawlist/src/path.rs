//! The path commands of zrender as segments of a draw list.
//!
//! Arcs and ellipses become cubic curves here, once for all hosts: every platform has another idea of angles, directions
//! and the line to the start of an arc.

use crate::format::{float, verb};
use std::f64::consts::PI;
use zrender::core::PathRebuilder;

#[derive(Default)]
pub struct PathEncoder {
    pub words: Vec<u32>,
    /// The present point. None: there is no subpath, and as in canvas the next segment starts one.
    point: Option<[f64; 2]>,
    start: [f64; 2],
}

fn finite(values: &[f64]) -> bool {
    values.iter().all(|v| v.is_finite())
}

impl PathEncoder {
    fn put(&mut self, verb: u32, values: &[f64]) {
        self.words.push(verb);
        self.words.extend(values.iter().map(|v| float(*v)));
    }
}

/// How far a canvas `arc` goes, negative for anticlockwise.
fn arc_sweep(start: f64, end: f64, anticlockwise: bool) -> f64 {
    let full = 2.0 * PI;
    let distance = if anticlockwise { start - end } else { end - start };
    let sweep = if distance >= full { full } else { distance.rem_euclid(full) };
    if anticlockwise { -sweep } else { sweep }
}

// As in canvas, a segment with a value that is not finite is ignored.
#[allow(non_snake_case)]
impl PathRebuilder for PathEncoder {
    fn moveTo(&mut self, x: f64, y: f64) {
        if finite(&[x, y]) {
            self.put(verb::MOVE, &[x, y]);
            self.point = Some([x, y]);
            self.start = [x, y];
        }
    }

    fn lineTo(&mut self, x: f64, y: f64) {
        if !finite(&[x, y]) {
            return;
        }
        if self.point.is_none() {
            return self.moveTo(x, y);
        }
        self.put(verb::LINE, &[x, y]);
        self.point = Some([x, y]);
    }

    fn bezierCurveTo(&mut self, x: f64, y: f64, x2: f64, y2: f64, x3: f64, y3: f64) {
        if !finite(&[x, y, x2, y2, x3, y3]) {
            return;
        }
        if self.point.is_none() {
            self.moveTo(x, y);
        }
        self.put(verb::CUBIC, &[x, y, x2, y2, x3, y3]);
        self.point = Some([x3, y3]);
    }

    fn quadraticCurveTo(&mut self, x: f64, y: f64, x2: f64, y2: f64) {
        if !finite(&[x, y, x2, y2]) {
            return;
        }
        if self.point.is_none() {
            self.moveTo(x, y);
        }
        self.put(verb::QUAD, &[x, y, x2, y2]);
        self.point = Some([x2, y2]);
    }

    fn arc(&mut self, cx: f64, cy: f64, r: f64, startAngle: f64, endAngle: f64, anticlockwise: bool) {
        self.ellipse(cx, cy, r, r, 0.0, startAngle, endAngle, anticlockwise);
    }

    fn ellipse(
        &mut self, cx: f64, cy: f64, rx: f64, ry: f64, rotation: f64, startAngle: f64, endAngle: f64, anticlockwise: bool,
    ) {
        if !finite(&[cx, cy, rx, ry, rotation, startAngle, endAngle]) {
            return;
        }
        let (rx, ry) = (rx.abs(), ry.abs());
        let sweep = arc_sweep(startAngle, endAngle, anticlockwise);
        let (sin_r, cos_r) = rotation.sin_cos();
        let on_ellipse = |x: f64, y: f64| {
            [cx + rx * x * cos_r - ry * y * sin_r, cy + rx * x * sin_r + ry * y * cos_r]
        };

        let (mut sin0, mut cos0) = startAngle.sin_cos();
        let from = on_ellipse(cos0, sin0);
        // Canvas adds a line to the start of the arc.
        if self.point != Some(from) {
            self.lineTo(from[0], from[1]);
        }
        if sweep == 0.0 {
            return;
        }

        // At most 45° each: such a curve is off the circle by 4 millionths of its radius.
        let count = (sweep.abs() / (PI / 4.0) - 1e-9).ceil().max(1.0);
        let step = sweep / count;
        let k = 4.0 / 3.0 * (step / 4.0).tan();
        for i in 1..=count as usize {
            let (sin1, cos1) = (startAngle + step * i as f64).sin_cos();
            let c1 = on_ellipse(cos0 - k * sin0, sin0 + k * cos0);
            let c2 = on_ellipse(cos1 + k * sin1, sin1 - k * cos1);
            let to = on_ellipse(cos1, sin1);
            self.put(verb::CUBIC, &[c1[0], c1[1], c2[0], c2[1], to[0], to[1]]);
            (sin0, cos0) = (sin1, cos1);
        }
        self.point = Some(on_ellipse(cos0, sin0));
    }

    fn rect(&mut self, x: f64, y: f64, width: f64, height: f64) {
        if finite(&[x, y, width, height]) {
            self.moveTo(x, y);
            self.put(verb::LINE, &[x + width, y]);
            self.put(verb::LINE, &[x + width, y + height]);
            self.put(verb::LINE, &[x, y + height]);
            self.closePath();
        }
    }

    fn closePath(&mut self) {
        if self.point.is_some() {
            self.words.push(verb::CLOSE);
            self.point = Some(self.start);
        }
    }
}

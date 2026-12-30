// Ported from zrender/src/tool/transformPath.ts — keep in sync with upstream

use crate::core::matrix::MatrixArray;
use crate::core::vector::applyTransform as v2ApplyTransform;
use crate::core::{PathProxy, CMD};

pub fn transformPath(path: &mut PathProxy, m: &MatrixArray) {
    let len = path.len();
    let data = &mut path.data;
    let mut i = 0;
    while i < len {
        let cmd = data[i];
        i += 1;
        let mut nPoint = 0;

        if cmd == CMD::M || cmd == CMD::L {
            nPoint = 1;
        } else if cmd == CMD::C {
            nPoint = 3;
        } else if cmd == CMD::Q {
            nPoint = 2;
        } else if cmd == CMD::A {
            let sx = (m[0] * m[0] + m[1] * m[1]).sqrt();
            let sy = (m[2] * m[2] + m[3] * m[3]).sqrt();
            let angle = (-m[1] / sy).atan2(m[0] / sx);
            // cx
            data[i] = data[i] * sx + m[4];
            // cy
            data[i + 1] = data[i + 1] * sy + m[5];
            // Scale rx and ry
            // FIXME Assume psi is 0 here
            data[i + 2] *= sx;
            data[i + 3] *= sy;
            // Start angle
            data[i + 4] += angle;
            // end angle
            data[i + 5] += angle;
            // FIXME psi
            i += 8;
        } else if cmd == CMD::R {
            // x0, y0
            let p0 = v2ApplyTransform([data[i], data[i + 1]], m);
            // x1, y1
            let p1 = v2ApplyTransform([p0[0] + data[i + 2], p0[1] + data[i + 3]], m);
            data[i..i + 4].copy_from_slice(&[p0[0], p0[1], p1[0], p1[1]]);
            i += 4;
        }

        for _ in 0..nPoint {
            let p = v2ApplyTransform([data[i], data[i + 1]], m);
            // Write back
            data[i..i + 2].copy_from_slice(&p);
            i += 2;
        }
    }

    path.increaseVersion();
}

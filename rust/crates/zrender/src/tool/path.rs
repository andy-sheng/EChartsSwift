// Ported from zrender/src/tool/path.ts — keep in sync with upstream

use std::any::Any;
use std::f64::consts::PI;

use jsvalue::{Object, Str, Value};

use super::transformPath;
use crate::core::jsMath::round as mathRound;
use crate::core::matrix::MatrixArray;
use crate::core::vector::VectorArray;
use crate::core::{PathProxy, CMD};
use crate::graphic::shape::{BuildOptions, Shape};
use crate::graphic::Path;
use crate::{El, Element};

fn vMag(v: VectorArray) -> f64 {
    (v[0] * v[0] + v[1] * v[1]).sqrt()
}
fn vRatio(u: VectorArray, v: VectorArray) -> f64 {
    (u[0] * v[0] + u[1] * v[1]) / (vMag(u) * vMag(v))
}
fn vAngle(u: VectorArray, v: VectorArray) -> f64 {
    (if u[0] * v[1] < u[1] * v[0] { -1.0 } else { 1.0 }) * vRatio(u, v).acos()
}

fn processArc(
    x1: f64, y1: f64, x2: f64, y2: f64, fa: f64, fs: f64,
    mut rx: f64, mut ry: f64, psiDeg: f64, cmd: f64, path: &mut PathProxy,
) {
    // https://www.w3.org/TR/SVG11/implnote.html#ArcImplementationNotes
    let psi = psiDeg * (PI / 180.0);
    let xp = psi.cos() * (x1 - x2) / 2.0 + psi.sin() * (y1 - y2) / 2.0;
    let yp = -psi.sin() * (x1 - x2) / 2.0 + psi.cos() * (y1 - y2) / 2.0;

    let lambda = (xp * xp) / (rx * rx) + (yp * yp) / (ry * ry);

    if lambda > 1.0 {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
    }

    let mut f = (if fa == fs { -1.0 } else { 1.0 })
        * (((rx * rx) * (ry * ry) - (rx * rx) * (yp * yp) - (ry * ry) * (xp * xp))
            / ((rx * rx) * (yp * yp) + (ry * ry) * (xp * xp)))
            .sqrt();
    if f.is_nan() {
        f = 0.0;
    }

    let cxp = f * rx * yp / ry;
    let cyp = f * -ry * xp / rx;

    let cx = (x1 + x2) / 2.0 + psi.cos() * cxp - psi.sin() * cyp;
    let cy = (y1 + y2) / 2.0 + psi.sin() * cxp + psi.cos() * cyp;

    let theta = vAngle([1.0, 0.0], [(xp - cxp) / rx, (yp - cyp) / ry]);
    let u = [(xp - cxp) / rx, (yp - cyp) / ry];
    let v = [(-xp - cxp) / rx, (-yp - cyp) / ry];
    let mut dTheta = vAngle(u, v);

    if vRatio(u, v) <= -1.0 {
        dTheta = PI;
    }
    if vRatio(u, v) >= 1.0 {
        dTheta = 0.0;
    }

    if dTheta < 0.0 {
        let n = mathRound(dTheta / PI * 1e6) / 1e6;
        // Convert to positive
        dTheta = PI * 2.0 + (n % 2.0) * PI;
    }

    path.addData(&[cmd, cx, cy, rx, ry, theta, dTheta, psi, fs]);
}

/// upstream: `/([mlvhzcqtsa])([^mlvhzcqtsa]*)/ig`
fn commands(data: &str) -> impl Iterator<Item = &str> {
    let isCommand = |c: char| matches!(c.to_ascii_lowercase(), 'm' | 'l' | 'v' | 'h' | 'z' | 'c' | 'q' | 't' | 's' | 'a');
    let starts: Vec<usize> = data.char_indices().filter(|(_, c)| isCommand(*c)).map(|(i, _)| i).collect();
    let ends: Vec<usize> = starts.iter().skip(1).copied().chain([data.len()]).collect();
    starts.into_iter().zip(ends).map(|(start, end)| &data[start..end])
}

/// Consider case:
/// (1) delimiter can be comma or space, where continuous commas
/// or spaces should be seen as one comma.
/// (2) value can be like:
/// '2e-4', 'l.5.9' (ignore 0), 'M-10-10', 'l-2.43e-1,34.9983',
/// 'l-.5E1,54', '121-23-44-11' (no delimiter)
///
/// upstream: `/-?([0-9]*\.)?[0-9]+([eE]-?[0-9]+)?/g`
pub(super) fn numbers(text: &str) -> Vec<f64> {
    let bytes = text.as_bytes();
    let digits = |from: usize| bytes[from..].iter().take_while(|b| b.is_ascii_digit()).count();
    let minus = |at: usize| usize::from(bytes.get(at) == Some(&b'-'));
    let mut result = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let start = i + minus(i);
        let whole = digits(start);
        let mut end = start + whole;
        if bytes.get(end) == Some(&b'.') {
            let fraction = digits(end + 1);
            if fraction > 0 {
                end += 1 + fraction;
            }
        }
        if end == start {
            i += 1;
            continue;
        }
        if matches!(bytes.get(end), Some(b'e' | b'E')) {
            let exponent = end + 1 + minus(end + 1);
            if digits(exponent.min(bytes.len())) > 0 {
                end = exponent + digits(exponent);
            }
        }
        result.push(text[i..end].parse().unwrap_or(f64::NAN));
        i = end;
    }
    result
}

pub fn createPathProxyFromString(data: &str) -> PathProxy {
    let mut path = PathProxy::new();

    // init context point
    let mut cpx = 0.0;
    let mut cpy = 0.0;
    let mut subpathX = cpx;
    let mut subpathY = cpy;
    let mut prevCmd = None;

    for cmdText in commands(data) {
        let mut cmdStr = cmdText.as_bytes()[0];
        let mut cmd = None;

        let p = numbers(&cmdText[1..]);
        let mut off = 0;
        while off < p.len() {
            let mut next = || {
                off += 1;
                p.get(off - 1).copied().unwrap_or(f64::NAN)
            };
            // The control point that mirrors the last one of the previous command
            let mirrored = |ofCmd: f64, path: &PathProxy| {
                if prevCmd == Some(ofCmd) {
                    let len = path.len();
                    [cpx + cpx - path.data[len - 4], cpy + cpy - path.data[len - 3]]
                } else {
                    [cpx, cpy]
                }
            };
            // A lower case command is relative to the present point.
            let [ox, oy] = if cmdStr.is_ascii_lowercase() { [cpx, cpy] } else { [0.0, 0.0] };
            // convert l, H, h, V, and v to L
            match cmdStr.to_ascii_lowercase() {
                b'l' => {
                    cpx = ox + next();
                    cpy = oy + next();
                    cmd = Some(CMD::L);
                    path.addData(&[CMD::L, cpx, cpy]);
                }
                b'm' => {
                    cpx = ox + next();
                    cpy = oy + next();
                    cmd = Some(CMD::M);
                    path.addData(&[CMD::M, cpx, cpy]);
                    subpathX = cpx;
                    subpathY = cpy;
                    cmdStr = if cmdStr == b'm' { b'l' } else { b'L' };
                }
                b'h' => {
                    cpx = ox + next();
                    cmd = Some(CMD::L);
                    path.addData(&[CMD::L, cpx, cpy]);
                }
                b'v' => {
                    cpy = oy + next();
                    cmd = Some(CMD::L);
                    path.addData(&[CMD::L, cpx, cpy]);
                }
                b'c' => {
                    let [x1, y1, x2, y2] = [next() + ox, next() + oy, next() + ox, next() + oy];
                    cpx = next() + ox;
                    cpy = next() + oy;
                    cmd = Some(CMD::C);
                    path.addData(&[CMD::C, x1, y1, x2, y2, cpx, cpy]);
                }
                b's' => {
                    let [ctlPtx, ctlPty] = mirrored(CMD::C, &path);
                    let [x1, y1] = [ox + next(), oy + next()];
                    cpx = ox + next();
                    cpy = oy + next();
                    cmd = Some(CMD::C);
                    path.addData(&[CMD::C, ctlPtx, ctlPty, x1, y1, cpx, cpy]);
                }
                b'q' => {
                    let [x1, y1] = [ox + next(), oy + next()];
                    cpx = ox + next();
                    cpy = oy + next();
                    cmd = Some(CMD::Q);
                    path.addData(&[CMD::Q, x1, y1, cpx, cpy]);
                }
                b't' => {
                    let [ctlPtx, ctlPty] = mirrored(CMD::Q, &path);
                    cpx = ox + next();
                    cpy = oy + next();
                    cmd = Some(CMD::Q);
                    path.addData(&[CMD::Q, ctlPtx, ctlPty, cpx, cpy]);
                }
                b'a' => {
                    let [rx, ry, psi, fa, fs] = [next(), next(), next(), next(), next()];
                    let [x1, y1] = [cpx, cpy];
                    cpx = ox + next();
                    cpy = oy + next();
                    cmd = Some(CMD::A);
                    processArc(x1, y1, cpx, cpy, fa, fs, rx, ry, psi, CMD::A, &mut path);
                }
                // A `z` with a number. upstream never ends in this case.
                _ => break,
            }
        }

        if cmdStr == b'z' || cmdStr == b'Z' {
            cmd = Some(CMD::Z);
            path.addData(&[CMD::Z]);
            // z may be in the middle of the path.
            cpx = subpathX;
            cpy = subpathY;
        }

        prevCmd = cmd;
    }

    path
}

/// The shape of a path that is not described by numbers with a name.
///
/// upstream: a `Path` whose `buildPath` appends the path data
#[derive(Clone)]
pub struct SVGPathShape {
    pub pathProxy: PathProxy,
    /// The members that a custom series gives such a shape. They are only stored and animated, nothing is drawn with them.
    pub props: Object,
}

impl Shape for SVGPathShape {
    fn type_name(&self) -> &'static str {
        "path"
    }
    fn buildPath(&self, ctx: &mut PathProxy, _: &BuildOptions) {
        ctx.appendPath(&self.pathProxy);
    }
    fn get(&self, key: &str) -> Option<Value> {
        self.props.get(key).cloned()
    }
    fn set(&mut self, key: &str, value: &Value) -> bool {
        let isKnown = self.keys().contains(&key);
        if isKnown {
            self.props.set(Str::new(key), value.clone());
        }
        isKnown
    }
    fn keys(&self) -> &'static [&'static str] {
        &["pathData", "d", "layout", "x", "y", "width", "height"]
    }
    fn clone_shape(&self) -> Box<dyn Shape> {
        Box::new(self.clone())
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// upstream: `toStatic()` at the end of `createPathProxyFromString` stores the data of more than 11 numbers in a
/// `Float32Array`, and `transformPath` writes into it. The port keeps `PathProxy` data as `f64` (toStatic is omitted, see
/// PathProxy.rs), so apply that precision loss after both: a `path://` icon with large source coordinates then comes out
/// the same after it is resized to its icon rectangle.
fn toStatic(pathProxy: &mut PathProxy) {
    let len = pathProxy.len();
    if len > 11 {
        for value in &mut pathProxy.data[..len] {
            *value = *value as f32 as f64;
        }
    }
}

/// Create a Path object from path string data
/// http://www.w3.org/TR/SVG/paths.html#PathData
pub fn createFromString(str: &str) -> El {
    let mut pathProxy = createPathProxyFromString(str);
    toStatic(&mut pathProxy);
    // PENDING
    Path::new(SVGPathShape { pathProxy, props: Object::new() })
}

/// upstream: `el.applyTransform(m)`, which only a path from `createFromString` has. False if it is another one.
pub fn applyTransform(el: &Element, m: &MatrixArray) -> bool {
    match el.shapeMut::<SVGPathShape>() {
        Some(mut shape) => {
            transformPath(&mut shape.pathProxy, m);
            toStatic(&mut shape.pathProxy);
        }
        None => return false,
    }
    el.dirtyShape();
    true
}

/// Create a Path class from path string data: what creates a path each time it is called.
pub fn extendFromString(str: &str) -> impl Fn() -> El {
    let path = createFromString(str);
    move || Path::fromShape(path.asPath().expect("a path").shape.borrow().clone())
}

/// Merge multiple paths
// TODO Apply transform
// TODO stroke dash
pub fn mergePath(pathEls: &[El]) -> El {
    let mut pathProxy = PathProxy::new();
    for pathEl in pathEls {
        pathProxy.appendPath(&pathEl.getUpdatedPathProxy());
    }
    Path::new(SVGPathShape { pathProxy, props: Object::new() })
}

/// Clone a path.
///
/// `toLocal`: Convert global transform to local.
///
/// The option `bakeTransform` is not here. Nothing uses it, and upstream throws with it, because the new path has no
/// `PathProxy` yet that could be transformed.
pub fn clonePath(sourcePath: &Element, toLocal: bool) -> El {
    let shape = sourcePath.cloneShape();
    let path =
        Path::ofType("path", shape.unwrap_or_else(|| Box::new(SVGPathShape { pathProxy: PathProxy::new(), props: Object::new() })));
    path.setStyle(&sourcePath.style.borrow());

    // TODO Copy getLocalTransform, updateTransform since they can be changed.
    if toLocal {
        if let Some(m) = sourcePath.getComputedTransform() {
            path.tfMut().setLocalTransform(&m);
        }
    } else {
        path.tfMut().copyTransform(&sourcePath.tf());
    }

    // These methods may be overridden
    path._copyMorphBuildPath(sourcePath);

    path.z.set(sourcePath.z.get());
    path.z2.set(sourcePath.z2.get());
    path.zlevel.set(sourcePath.zlevel.get());

    path
}

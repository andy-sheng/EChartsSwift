// Ported from echarts/src/chart/heatmap/HeatmapLayer.ts — keep in sync with upstream
//!
//! Upstream draws on a canvas and changes its pixels. Here the pixels are computed. The canvas only needs its alpha
//! channel until the colors are set, so that is all that is kept until then. The blur is a real Gaussian one, which
//! browsers only come close to, so the outer rim of a point is a little larger here.

use std::rc::Rc;

use jsvalue::Value;
use zrender::core::jsMath::{max as mathMax, min as mathMin};
use zrender::graphic::PixelImage;
use zrender::tool::color::Rgba;

use crate::visual::VisualMapping::ColorMapper;

const GRADIENT_LEVELS: f64 = 256.0;

/// The largest brush. Browsers do not create a canvas that is much larger, and draw nothing then.
const MAX_BRUSH_SIZE: f64 = 8192.0;

/// upstream: `Record<ColorState, ColorFunc>`
pub struct ColorFuncs {
    pub inRange: ColorMapper,
    pub outOfRange: ColorMapper,
}

/// The alpha channel of the canvas with the brush
struct Brush {
    /// Width and height
    d: usize,
    alpha: Vec<f64>,
}

pub struct HeatmapLayer {
    pub blurSize: f64,
    pub pointSize: f64,

    pub maxOpacity: f64,
    pub minOpacity: f64,
}

impl Default for HeatmapLayer {
    fn default() -> HeatmapLayer {
        HeatmapLayer { blurSize: 30.0, pointSize: 20.0, maxOpacity: 1.0, minOpacity: 0.0 }
    }
}

/// The value that a `Uint8ClampedArray` stores
fn clampedByte(value: f64) -> u8 {
    // A cast is 0 for NaN and stops at the ends of the range.
    value.round_ties_even() as u8
}

impl HeatmapLayer {
    /// Renders Heatmap and returns the rendered canvas
    /// @param data array of data, each has x, y, value
    /// @param width canvas width
    /// @param height canvas height
    pub fn update(
        &self, data: &[[f64; 3]], width: f64, height: f64, normalize: impl Fn(f64) -> f64, colorFunc: &ColorFuncs,
        mut isInRange: impl FnMut(f64) -> bool,
    ) -> Rc<PixelImage> {
        let brush = self._getBrush();
        let gradientInRange = getGradient(&colorFunc.inRange);
        let gradientOutOfRange = getGradient(&colorFunc.outOfRange);
        let r = self.pointSize + self.blurSize;

        // The size of a canvas is an integer.
        let [width, height] = [width, height].map(|size| size.max(0.0) as usize);
        let mut alphas = vec![0_u8; width * height];
        let mut globalAlpha = 1.0;
        for &[x, y, value] in data {
            // calculate alpha using value
            let alpha = normalize(value);

            // draw with the circle brush with alpha
            // A canvas ignores any other `globalAlpha`.
            if (0.0..=1.0).contains(&alpha) {
                globalAlpha = alpha;
            }
            if let Some(brush) = &brush {
                drawBrush(&mut alphas, [width, height], brush, [x - r, y - r], globalAlpha);
            }
        }

        // colorize the canvas using alpha value and set with gradient
        let minOpacity = self.minOpacity;
        let maxOpacity = self.maxOpacity;
        let diffOpacity = maxOpacity - minOpacity;

        let mut colorize = |alpha: u8| -> u32 {
            let alpha = alpha as f64 / 256.0;
            let gradientOffset = (alpha * (GRADIENT_LEVELS - 1.0)).floor() as usize;
            // Simple optimize to ignore the empty data
            if alpha > 0.0 {
                let gradient = if isInRange(alpha) { &gradientInRange } else { &gradientOutOfRange };
                // Any alpha > 0 will be mapped to [minOpacity, maxOpacity]
                let alpha = alpha * diffOpacity + minOpacity;
                let [red, green, blue, opacity] = gradient[gradientOffset];
                u32::from_be_bytes([clampedByte(opacity as f64 * alpha * 256.0), red, green, blue])
            } else {
                0
            }
        };
        let pixels = alphas.iter().map(|&alpha| colorize(alpha)).collect();

        Rc::new(PixelImage { width, height, pixels })
    }

    /// get canvas of a black circle brush used for canvas to draw later
    ///
    /// upstream: a circle with the radius `pointSize` and a shadow, of which only the shadow is on the canvas. That is
    /// the circle after a Gaussian blur, whose standard deviation is half of `shadowBlur`.
    fn _getBrush(&self) -> Option<Brush> {
        // set brush size
        let r = self.pointSize + self.blurSize;
        let size = r * 2.0;
        // Also false for NaN
        if !(1.0..=MAX_BRUSH_SIZE).contains(&size) {
            return None;
        }
        let d = size as usize;

        // How much of a pixel is in the circle, with a border that is one pixel wide
        let circle = |x: usize, y: usize| {
            let distance = (x as f64 + 0.5 - r).hypot(y as f64 + 0.5 - r);
            mathMin(mathMax(self.pointSize + 0.5 - distance, 0.0), 1.0)
        };
        let mut alpha: Vec<f64> = (0..d * d).map(|i| circle(i % d, i / d)).collect();

        let deviation = self.blurSize / 2.0;
        if deviation > 0.0 {
            // The blur in both directions is one after the other.
            let reach = (deviation * 3.0).ceil() as usize;
            let mut kernel: Vec<f64> =
                (0..=reach).map(|i| (-((i * i) as f64) / (2.0 * deviation * deviation)).exp()).collect();
            let sum = kernel[0] + 2.0 * kernel[1..].iter().sum::<f64>();
            kernel.iter_mut().for_each(|weight| *weight /= sum);

            // Blurs the rows and swaps rows with columns.
            let blurRows = |alpha: &[f64]| {
                let mut result = vec![0.0; d * d];
                for (y, row) in alpha.chunks(d).enumerate() {
                    for x in 0..d {
                        let from = x.saturating_sub(reach);
                        let to = (x + reach).min(d - 1);
                        result[x * d + y] =
                            row[from..=to].iter().zip(from..).map(|(alpha, i)| alpha * kernel[i.abs_diff(x)]).sum();
                    }
                }
                result
            };
            alpha = blurRows(&blurRows(&alpha));
        }

        Some(Brush { d, alpha })
    }
}

/// `ctx.drawImage(brush, x, y)` with `globalAlpha`. The brush is interpolated between the pixels.
fn drawBrush(alphas: &mut [u8], [width, height]: [usize; 2], brush: &Brush, [x, y]: [f64; 2], globalAlpha: f64) {
    let d = brush.d as f64;
    // Also false for NaN
    let isInside = x > -d - 1.0 && y > -d - 1.0 && x < width as f64 && y < height as f64;
    if !isInside || globalAlpha <= 0.0 {
        return;
    }
    // The pixel that has the top left of the brush, and how much of the next one it covers
    let (left, top) = (x.floor(), y.floor());
    let (rightPart, bottomPart) = (x - left, y - top);
    let at = |bx: i64, by: i64| {
        let isOnBrush = (0..brush.d as i64).contains(&bx) && (0..brush.d as i64).contains(&by);
        if isOnBrush { brush.alpha[by as usize * brush.d + bx as usize] } else { 0.0 }
    };
    let range = |start: f64, end: usize| (start.max(0.0) as usize)..((start + d + 1.0).min(end as f64).max(0.0) as usize);
    for py in range(top, height) {
        let by = py as i64 - top as i64;
        for px in range(left, width) {
            let bx = px as i64 - left as i64;
            let source = (at(bx, by) * (1.0 - rightPart) + at(bx - 1, by) * rightPart) * (1.0 - bottomPart)
                + (at(bx, by - 1) * (1.0 - rightPart) + at(bx - 1, by - 1) * rightPart) * bottomPart;
            // A canvas has 8 bits per channel, so what is less than that does not add up.
            let source = (source * globalAlpha * 255.0).round();
            let alpha = &mut alphas[py * width + px];
            *alpha = (source + *alpha as f64 * (255.0 - source) / 255.0).round() as u8;
        }
    }
}

/// get gradient color map
///
/// upstream: `_getGradient`
fn getGradient(colorFunc: &ColorMapper) -> Vec<[u8; 4]> {
    let mut color = Rgba::default();
    (0..256)
        .map(|i| {
            colorFunc.callRGBA(&Value::Num(i as f64 / 255.0), true, &mut color);
            // Like upstream this makes the opacity of the color 0 or 1.
            color.map(clampedByte)
        })
        .collect()
}

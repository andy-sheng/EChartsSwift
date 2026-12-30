// Ported from echarts/src/component/helper/sliderMove.ts — keep in sync with upstream

use crate::util::number::addSafe;

/// upstream: `handleIndex: 'all' | 0 | 1`
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SliderHandleIndex {
    Handle(usize),
    All,
}

/// Calculate slider move result.
/// Usage:
/// (1) If both handle0 and handle1 are needed to be moved, set minSpan the same as
/// maxSpan and the same as `Math.abs(handleEnd[1] - handleEnds[0])`.
/// (2) If handle0 is forbidden to cross handle1, set minSpan as `0`.
///
/// [CAVEAT]
///  This method is inefficient due to the use of `addSafe`.
///
/// @param delta Move length.
/// @param handleEnds handleEnds[0] can be bigger then handleEnds[1].
///              handleEnds will be modified in this method.
/// @param extent handleEnds is restricted by extent.
///              extent[0] should less or equals than extent[1].
/// @param handleIndex Can be 'all', means that both move the two handleEnds.
/// @param minSpan The range of dataZoom can not be smaller than that.
///              If not set, handle0 and cross handle1. If set as a non-negative
///              number (including `0`), handles will push each other when reaching
///              the minSpan.
/// @param maxSpan The range of dataZoom can not be larger than that.
pub fn sliderMove(
    delta: f64, handleEnds: &mut [f64; 2], extent: [f64; 2], handleIndex: SliderHandleIndex, minSpan: Option<f64>,
    maxSpan: Option<f64>,
) {
    let delta = if delta.is_nan() { 0.0 } else { delta };

    // Consider `7.1e-9 - 7e-9` get `1.0000000000000007e-10`, so use `addSafe`
    // to remove rounding error whenever possible.
    let extentSpan = addSafe(extent[1], -extent[0]);

    // Notice maxSpan and minSpan can be null/undefined.
    let mut minSpan = minSpan.map(|minSpan| restrict(minSpan, [0.0, extentSpan]));
    let mut maxSpan = maxSpan.map(|maxSpan| maxSpan.max(minSpan.unwrap_or(0.0)));

    let handleIndex = match handleIndex {
        SliderHandleIndex::All => {
            let mut handleSpan = addSafe(handleEnds[1], -handleEnds[0]).abs();
            handleSpan = restrict(handleSpan, [0.0, extentSpan]);
            let span = restrict(handleSpan, [minSpan.unwrap_or(f64::NEG_INFINITY), maxSpan.unwrap_or(f64::INFINITY)]);
            minSpan = Some(span);
            maxSpan = Some(span);
            0
        }
        SliderHandleIndex::Handle(handleIndex) => handleIndex,
    };

    handleEnds[0] = restrict(handleEnds[0], extent);
    handleEnds[1] = restrict(handleEnds[1], extent);

    let originalDistSign = getSpanSign(handleEnds, handleIndex);

    handleEnds[handleIndex] += delta;

    // Restrict in extent.
    let extentMinSpan = minSpan.unwrap_or(0.0);
    let mut realExtent = extent;
    if originalDistSign.sign < 0.0 {
        realExtent[0] = addSafe(realExtent[0], extentMinSpan);
    } else {
        realExtent[1] = addSafe(realExtent[1], -extentMinSpan);
    }
    handleEnds[handleIndex] = restrict(handleEnds[handleIndex], realExtent);

    // Expand span.
    let currDistSign = getSpanSign(handleEnds, handleIndex);
    if let Some(minSpan) = minSpan {
        if currDistSign.sign != originalDistSign.sign || currDistSign.span < minSpan {
            // If minSpan exists, 'cross' is forbidden.
            handleEnds[1 - handleIndex] = addSafe(handleEnds[handleIndex], originalDistSign.sign * minSpan);
        }
    }

    // Shrink span.
    let currDistSign = getSpanSign(handleEnds, handleIndex);
    if let Some(maxSpan) = maxSpan {
        if currDistSign.span > maxSpan {
            handleEnds[1 - handleIndex] = addSafe(handleEnds[handleIndex], currDistSign.sign * maxSpan);
        }
    }
}

struct SpanSign {
    span: f64,
    sign: f64,
}

fn getSpanSign(handleEnds: &[f64; 2], handleIndex: usize) -> SpanSign {
    let dist = handleEnds[handleIndex] - handleEnds[1 - handleIndex];
    // If `handleEnds[0] === handleEnds[1]`, always believe that handleEnd[0]
    // is at left of handleEnds[1] for non-cross case.
    let sign = if dist > 0.0 {
        -1.0
    } else if dist < 0.0 {
        1.0
    } else if handleIndex == 1 {
        -1.0
    } else {
        1.0
    };
    SpanSign { span: dist.abs(), sign }
}

fn restrict(value: f64, extend: [f64; 2]) -> f64 {
    let max = if extend[1].is_nan() { f64::INFINITY } else { extend[1] };
    let min = if extend[0].is_nan() { f64::NEG_INFINITY } else { extend[0] };
    zrender::core::jsMath::min(max, zrender::core::jsMath::max(min, value))
}

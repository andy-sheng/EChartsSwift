// Ported from echarts/src/scale/minorTicks.ts — keep in sync with upstream

use super::helper::getIntervalPrecision;
use super::{Scale, ScaleGetTicksOpt};
use crate::util::number::round;

pub fn getMinorTicks(scale: &Scale, splitNumber: f64) -> Vec<Vec<f64>> {
    let ticks = scale.getTicks(ScaleGetTicksOpt { expandToNicedExtent: true });
    // NOTE: In log-scale, do not support minor ticks when breaks exist.
    //  because currently log-scale minor ticks is calculated based on raw values
    //  rather than log-transformed value, due to an odd effect when breaks exist.
    let extent = scale.getExtent();

    let group = |pair: &[super::ScaleTick]| {
        let [prevTick, nextTick] = [pair[0].value, pair[1].value];
        let interval = nextTick - prevTick;
        let minorInterval = interval / splitNumber;
        let minorIntervalPrecision = getIntervalPrecision(minorInterval);

        let mut minorTicksGroup = Vec::new();
        let mut count = 0.0;
        while count < splitNumber - 1.0 {
            let minorTick = round(prevTick + (count + 1.0) * minorInterval, minorIntervalPrecision);

            // For the first and last interval. The count may be less than splitNumber.
            if minorTick > extent[0] && minorTick < extent[1] {
                minorTicksGroup.push(minorTick);
            }
            count += 1.0;
        }
        minorTicksGroup
    };
    ticks.windows(2).map(group).collect()
}

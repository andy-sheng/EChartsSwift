//! `Math` of JavaScript where it differs from `f64`. Hand-written, not a translation.

/// `Math.min`: NaN if one of them is NaN. `f64::min` ignores it.
pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}

/// `Math.max`: NaN if one of them is NaN.
pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

/// `Math.round`: halves go up, also for negative numbers.
pub fn round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `Math.pow`: a power of ten with an integer is exact.
pub fn pow(base: f64, exponent: f64) -> f64 {
    if base == 10.0 && exponent.fract() == 0.0 && exponent.abs() < 400.0 {
        // Not `powi`, which multiplies and is off by the last bit for some.
        return format!("1e{exponent}").parse().unwrap_or(f64::NAN);
    }
    base.powf(exponent)
}

/// `Array.prototype.sort`: the order of V8 also for a comparator that contradicts itself, like one that returns NaN or
/// `a > b`. (`sort_by` panics on some of them.) From 64 items on the order is only the same for a consistent one.
pub fn sort<T>(arr: &mut Vec<T>, mut compare: impl FnMut(&T, &T) -> f64) {
    const MIN_MERGE: usize = 64;
    let len = arr.len();
    let runLength = if len < MIN_MERGE { len } else { MIN_MERGE / 2 };
    let mut low = 0;
    while low < len {
        let high = (low + runLength).min(len);
        let start = low + countAndMakeRun(&mut arr[low..high], &mut compare);
        for start in start..high {
            // binaryInsertionSort
            let [mut left, mut right] = [low, start];
            while left < right {
                let mid = left + (right - left) / 2;
                if compare(&arr[start], &arr[mid]) < 0.0 {
                    right = mid;
                } else {
                    left = mid + 1;
                }
            }
            arr[left..=start].rotate_right(1);
        }
        low = high;
    }

    let mut width = runLength;
    while width < len {
        let mut merged = Vec::with_capacity(len);
        let mut rest = std::mem::take(arr).into_iter().peekable();
        while rest.peek().is_some() {
            let mut left = rest.by_ref().take(width).collect::<Vec<_>>().into_iter().peekable();
            let mut right = rest.by_ref().take(width).collect::<Vec<_>>().into_iter().peekable();
            while let (Some(a), Some(b)) = (left.peek(), right.peek()) {
                merged.extend(if compare(b, a) < 0.0 { right.next() } else { left.next() });
            }
            merged.extend(left);
            merged.extend(right);
        }
        *arr = merged;
        width *= 2;
    }
}

/// The length of the run at the start, which is ascending afterwards
fn countAndMakeRun<T>(arr: &mut [T], compare: &mut impl FnMut(&T, &T) -> f64) -> usize {
    if arr.len() < 2 {
        return arr.len();
    }
    let isDescending = compare(&arr[1], &arr[0]) < 0.0;
    let mut runLength = 2;
    while runLength < arr.len() && (compare(&arr[runLength], &arr[runLength - 1]) < 0.0) == isDescending {
        runLength += 1;
    }
    if isDescending {
        arr[..runLength].reverse();
    }
    runLength
}

/// The order of two numbers for a sort. NaN comes last, and not at a random place as in JavaScript.
pub fn compare(a: f64, b: f64) -> std::cmp::Ordering {
    if a == b { std::cmp::Ordering::Equal } else { a.total_cmp(&b) }
}

#[cfg(test)]
mod tests {
    /// The hashes of the sorted indices are from Node.
    #[test]
    fn sortsLikeV8() {
        let mut seed = 7u64;
        let expected: [(usize, [u64; 5]); 7] = [
            (2, [6758, 6728, 6728, 6758, 6758]),
            (3, [210460, 209500, 208570, 210460, 210460]),
            (7, [276127, 284713, 290494, 276127, 276127]),
            (20, [125565, 563962, 458118, 125565, 703634]),
            (63, [88862, 950071, 131051, 88862, 293711]),
            (64, [835597, 688726, 62632, 835597, 162250]),
            (200, [688146, 983041, 314536, 688146, 848483]),
        ];
        for (len, hashes) in expected {
            let values: Vec<f64> = (0..len)
                .map(|_| {
                    seed = seed * 48271 % 2147483647;
                    (seed % 50) as f64
                })
                .collect();
            let compare: [fn(f64, f64) -> f64; 5] = [
                |a, b| a - b,
                |a, b| b - a,
                |a, b| if a > b { 1.0 } else { 0.0 },
                |a, b| if a < b { -1.0 } else { 0.0 },
                |a, b| if a % 7.0 == 0.0 { f64::NAN } else { a - b },
            ];
            for (i, compare) in compare.iter().enumerate() {
                let mut indices: Vec<usize> = (0..len).collect();
                super::sort(&mut indices, |a, b| compare(values[*a], values[*b]));
                let hash = indices.iter().fold(7, |hash, index| (hash * 31 + *index as u64) % 1000003);
                // The comparators 2 and 4 contradict themselves.
                if len < 64 || i != 2 && i != 4 {
                    assert_eq!(hash, hashes[i], "{len} items, comparator {i}");
                }
                indices.sort_unstable();
                assert!(indices.into_iter().eq(0..len));
            }
        }
    }
}

// Ported from zrender/src/animation/easing.ts — keep in sync with upstream
//! 缓动代码来自 https://github.com/sole/tween.js/blob/master/src/Tween.js
//! see <http://sole.github.io/tween.js/examples/03_graphs.html>, exported from src/animation/easing.js

use super::createCubicEasingFunc;
use std::f64::consts::PI;
use std::rc::Rc;

pub type EasingFunc = Rc<dyn Fn(f64) -> f64>;

/// The name of an easing below, a `cubic-bezier(...)`, or a function.
#[derive(Clone)]
pub enum AnimationEasing {
    Name(Rc<str>),
    Func(EasingFunc),
}

impl From<&str> for AnimationEasing {
    fn from(name: &str) -> AnimationEasing {
        AnimationEasing::Name(name.into())
    }
}

impl AnimationEasing {
    /// None if there is no easing of that name. The animation is linear then.
    pub fn func(&self) -> Option<EasingFunc> {
        match self {
            AnimationEasing::Func(f) => Some(f.clone()),
            AnimationEasing::Name(name) => get(name).map(|f| Rc::new(f) as EasingFunc).or_else(|| createCubicEasingFunc(name)),
        }
    }
}

/// upstream: `easingFuncs[name]`
pub fn get(name: &str) -> Option<fn(f64) -> f64> {
    Some(match name {
        "linear" => |k| k,
        "quadraticIn" => |k| k * k,
        "quadraticOut" => |k| k * (2.0 - k),
        "quadraticInOut" => |k| inOut(k, |k| k * k, |k| -(k * (k - 2.0) - 1.0), 1.0),
        // 三次方的缓动（t^3）
        "cubicIn" => |k| k * k * k,
        "cubicOut" => |k| (k - 1.0) * (k - 1.0) * (k - 1.0) + 1.0,
        "cubicInOut" => |k| inOut(k, |k| k * k * k, |k| k * k * k + 2.0, 2.0),
        // 四次方的缓动（t^4）
        "quarticIn" => |k| k * k * k * k,
        "quarticOut" => |k| {
            let k = k - 1.0;
            1.0 - (k * k * k * k)
        },
        "quarticInOut" => |k| inOut(k, |k| k * k * k * k, |k| -(k * k * k * k - 2.0), 2.0),
        // 五次方的缓动（t^5）
        "quinticIn" => |k| k * k * k * k * k,
        "quinticOut" => |k| {
            let k = k - 1.0;
            k * k * k * k * k + 1.0
        },
        "quinticInOut" => |k| inOut(k, |k| k * k * k * k * k, |k| k * k * k * k * k + 2.0, 2.0),
        // 正弦曲线的缓动（sin(t)）
        "sinusoidalIn" => |k| 1.0 - (k * PI / 2.0).cos(),
        "sinusoidalOut" => |k| (k * PI / 2.0).sin(),
        "sinusoidalInOut" => |k| 0.5 * (1.0 - (PI * k).cos()),
        // 指数曲线的缓动（2^t）
        "exponentialIn" => |k| if k == 0.0 { 0.0 } else { 1024f64.powf(k - 1.0) },
        "exponentialOut" => |k| if k == 1.0 { 1.0 } else { 1.0 - 2f64.powf(-10.0 * k) },
        "exponentialInOut" => |k| {
            if k == 0.0 || k == 1.0 {
                return k;
            }
            inOut(k, |k| 1024f64.powf(k - 1.0), |k| -(2f64.powf(-10.0 * k)) + 2.0, 1.0)
        },
        // 圆形曲线的缓动（sqrt(1-t^2)）
        "circularIn" => |k| 1.0 - (1.0 - k * k).sqrt(),
        "circularOut" => |k| (1.0 - (k - 1.0) * (k - 1.0)).sqrt(),
        "circularInOut" => |k| inOut(k, |k| -((1.0 - k * k).sqrt() - 1.0), |k| (1.0 - k * k).sqrt() + 1.0, 2.0),
        // 创建类似于弹簧在停止前来回振荡的动画
        "elasticIn" => |k| if k == 0.0 || k == 1.0 { k } else { -elastic(k - 1.0, 10.0) },
        "elasticOut" => |k| if k == 0.0 || k == 1.0 { k } else { elastic(k, -10.0) + 1.0 },
        "elasticInOut" => |k| {
            if k == 0.0 || k == 1.0 {
                return k;
            }
            let k = k * 2.0;
            if k < 1.0 { -0.5 * elastic(k - 1.0, 10.0) } else { elastic(k - 1.0, -10.0) * 0.5 + 1.0 }
        },
        // 在某一动画开始沿指示的路径进行动画处理前稍稍收回该动画的移动
        "backIn" => |k| k * k * ((BACK + 1.0) * k - BACK),
        "backOut" => |k| {
            let k = k - 1.0;
            k * k * ((BACK + 1.0) * k + BACK) + 1.0
        },
        "backInOut" => |k| {
            const s: f64 = BACK * 1.525;
            inOut(k, |k| k * k * ((s + 1.0) * k - s), |k| k * k * ((s + 1.0) * k + s) + 2.0, 2.0)
        },
        // 创建弹跳效果
        "bounceIn" => bounceIn,
        "bounceOut" => bounceOut,
        "bounceInOut" => |k| {
            if k < 0.5 { bounceIn(k * 2.0) * 0.5 } else { bounceOut(k * 2.0 - 1.0) * 0.5 + 0.5 }
        },
        _ => return None,
    })
}

const BACK: f64 = 1.70158;

/// `first` for the first half and `second` for the other one, which gets `k * 2 - shift`.
fn inOut(k: f64, first: fn(f64) -> f64, second: fn(f64) -> f64, shift: f64) -> f64 {
    let k = k * 2.0;
    0.5 * if k < 1.0 { first(k) } else { second(k - shift) }
}

fn elastic(k: f64, exponent: f64) -> f64 {
    let p = 0.4;
    let s = p / 4.0;
    2f64.powf(exponent * k) * ((k - s) * (2.0 * PI) / p).sin()
}

fn bounceIn(k: f64) -> f64 {
    1.0 - bounceOut(1.0 - k)
}

fn bounceOut(mut k: f64) -> f64 {
    if k < (1.0 / 2.75) {
        7.5625 * k * k
    } else if k < (2.0 / 2.75) {
        k -= 1.5 / 2.75;
        7.5625 * k * k + 0.75
    } else if k < (2.5 / 2.75) {
        k -= 2.25 / 2.75;
        7.5625 * k * k + 0.9375
    } else {
        k -= 2.625 / 2.75;
        7.5625 * k * k + 0.984375
    }
}

// Ported from zrender/src/animation/Animator.ts — keep in sync with upstream

use super::{Animation, AnimationEasing, Clip, ClipProps, EasingFunc};
use crate::tool::color::{self, Rgba};
use jsvalue::{num_to_string, Object, Str, Value};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

/// The object whose members are animated: an element, its style or its shape.
pub trait AnimationTarget {
    fn getProp(&self, key: &str) -> Value;
    fn setProp(&self, key: &str, value: Value);
    /// The animator continues on the present style or shape of the element. Without it, an animator whose style has been
    /// replaced changes nothing any more.
    ///
    /// upstream: `changeTarget(el[animator.targetName])`
    fn updateTarget(&self) {}
}

#[derive(Debug, Clone, PartialEq)]
struct ParsedColorStop {
    color: Rgba,
    offset: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct ParsedGradientObject {
    colorStops: Vec<ParsedColorStop>,
    x: f64,
    y: f64,
    global: Value,
    /// x2 and y2 of a linear gradient, r and 0 of a radial one
    rest: [f64; 2],
}

/// upstream: the constants `VALUE_TYPE_*`
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(non_camel_case_types)]
enum ValueType {
    NUMBER,
    ARRAY_1D,
    ARRAY_2D,
    COLOR,
    LINEAR_GRADIENT,
    RADIAL_GRADIENT,
    // Other value type that can only use discrete animation.
    UNKOWN,
}

/// The value of a keyframe, ready to compute with.
#[derive(Debug, Clone, PartialEq)]
enum Parsed {
    Number(f64),
    Array1D(Vec<f64>),
    Array2D(Vec<Vec<f64>>),
    Color(Rgba),
    Gradient(ParsedGradientObject),
    Unknown,
}

fn interpolateNumber(p0: f64, p1: f64, percent: f64) -> f64 {
    (p1 - p0) * percent + p0
}

fn interpolate1DArray(p0: &[f64], p1: &[f64], percent: f64) -> Vec<f64> {
    // TODO Handling different length TypedArray
    p0.iter().zip(p1).map(|(a, b)| interpolateNumber(*a, *b, percent)).collect()
}

fn interpolateColor(p0: &Rgba, p1: &Rgba, percent: f64) -> Rgba {
    std::array::from_fn(|i| interpolateNumber(p0[i], p1[i], percent))
}

fn add1DArray(p0: &[f64], p1: &[f64], sign: f64) -> Vec<f64> {
    p0.iter().zip(p1).map(|(a, b)| a + b * sign).collect()
}

/// `a + b * sign`. None if the values have not the same type.
fn add(a: &Parsed, b: &Parsed, sign: f64) -> Option<Parsed> {
    Some(match (a, b) {
        (Parsed::Number(a), Parsed::Number(b)) => Parsed::Number(a + b * sign),
        (Parsed::Color(a), Parsed::Color(b)) => Parsed::Color(std::array::from_fn(|i| a[i] + b[i] * sign)),
        (Parsed::Array1D(a), Parsed::Array1D(b)) => Parsed::Array1D(add1DArray(a, b, sign)),
        (Parsed::Array2D(a), Parsed::Array2D(b)) => {
            Parsed::Array2D(a.iter().zip(b).map(|(a, b)| add1DArray(a, b, sign)).collect())
        }
        _ => return None,
    })
}

fn fillColorStops(val0: &mut Vec<ParsedColorStop>, val1: &mut Vec<ParsedColorStop>) {
    let len = val0.len().max(val1.len());
    let shorterArr = if val0.len() > val1.len() { val1 } else { val0 };
    let last = shorterArr.last().cloned().unwrap_or(ParsedColorStop { color: [0.0; 4], offset: 0.0 });
    // Use last color stop to fill the shorter array
    shorterArr.resize(len, last);
}

// arr0 is source array, arr1 is target array.
// Do some preprocess to avoid error happened when interpolating from arr0 to arr1
fn fillArray(val0: &mut Parsed, val1: &Parsed) {
    fn fill<T: Clone>(arr0: &mut Vec<T>, arr1: &[T]) {
        // Cut the previous
        arr0.truncate(arr1.len());
        // Fill the previous
        arr0.extend_from_slice(&arr1[arr0.len()..]);
    }
    // Handling NaN value
    fn fillNaN(arr0: &mut [f64], arr1: &[f64]) {
        for (a, b) in arr0.iter_mut().zip(arr1) {
            if a.is_nan() {
                *a = *b;
            }
        }
    }
    match (val0, val1) {
        (Parsed::Array1D(arr0), Parsed::Array1D(arr1)) => {
            fill(arr0, arr1);
            fillNaN(arr0, arr1);
        }
        (Parsed::Array2D(arr0), Parsed::Array2D(arr1)) => {
            fill(arr0, arr1);
            for (a, b) in arr0.iter_mut().zip(arr1) {
                fillNaN(a, b);
            }
        }
        _ => {}
    }
}

fn rgba2String(rgba: &Rgba) -> String {
    let byte = |v: f64| num_to_string(if v.is_nan() { 0.0 } else { v.floor() });
    format!("rgba({},{},{},{})", byte(rgba[0]), byte(rgba[1]), byte(rgba[2]), num_to_string(rgba[3]))
}

/// upstream writes into the present array, so what it has behind the new values stays.
fn writeInto(present: &Value, mut values: Vec<Value>) -> Value {
    if let Some(rest) = present.as_array().and_then(|present| present.get(values.len()..)) {
        values.extend_from_slice(rest);
    }
    values.into()
}

fn numbersInto(present: &Value, values: &[f64]) -> Value {
    writeInto(present, values.iter().map(|v| Value::Num(*v)).collect())
}

fn parseGradient(rawValue: &Value, valType: ValueType) -> ParsedGradientObject {
    let number = |key: &str| rawValue.get(key).to_number();
    let colorStops = rawValue.get("colorStops").as_array().unwrap_or(&[]).iter();
    ParsedGradientObject {
        colorStops: colorStops
            .map(|stop| ParsedColorStop {
                // upstream fails with a color that it does not understand.
                color: stop.get("color").as_str().and_then(color::parse).unwrap_or([0.0, 0.0, 0.0, 1.0]),
                offset: stop.get("offset").to_number(),
            })
            .collect(),
        x: number("x"),
        y: number("y"),
        global: rawValue.get("global").clone(),
        rest: if valType == ValueType::LINEAR_GRADIENT { [number("x2"), number("y2")] } else { [number("r"), 0.0] },
    }
}

/// The type of a value, the value to compute with, and whether it can only be animated in one step.
fn parseValue(rawValue: &Value) -> (ValueType, Parsed, bool) {
    // Handling values only if it's possible to be interpolated.
    match rawValue {
        Value::Array(array) => match array.first() {
            Some(Value::Array(first)) => {
                let discrete = !matches!(first.first(), Some(Value::Num(_)));
                let row = |v: &Value| v.as_array().unwrap_or(&[]).iter().map(Value::to_number).collect();
                (ValueType::ARRAY_2D, Parsed::Array2D(array.iter().map(row).collect()), discrete)
            }
            first => {
                // Not a number array.
                let discrete = !matches!(first, Some(Value::Num(_)));
                (ValueType::ARRAY_1D, Parsed::Array1D(array.iter().map(Value::to_number).collect()), discrete)
            }
        },
        // A typed array
        Value::Native(_) => match rawValue.native::<Vec<f64>>() {
            Some(array) => (ValueType::ARRAY_1D, Parsed::Array1D(array.to_vec()), array.is_empty()),
            None => (ValueType::UNKOWN, Parsed::Unknown, false),
        },
        Value::Num(n) if !n.is_nan() => (ValueType::NUMBER, Parsed::Number(*n), false),
        Value::Str(s) => {
            let number = jsvalue::str_to_number(s);
            if !number.is_nan() {
                // Can be string number like '2'. upstream does not convert it, and gets '02' when it starts from one.
                (ValueType::NUMBER, Parsed::Number(number), false)
            } else if let Some(color) = color::parse(s) {
                (ValueType::COLOR, Parsed::Color(color), false)
            } else {
                (ValueType::UNKOWN, Parsed::Unknown, false)
            }
        }
        Value::Object(_) if !rawValue.get("colorStops").is_nullish() => {
            // TODO Color to gradient or gradient to color.
            let valType = match rawValue.get("type").as_str() {
                Some("linear") => ValueType::LINEAR_GRADIENT,
                Some("radial") => ValueType::RADIAL_GRADIENT,
                _ => return (ValueType::UNKOWN, Parsed::Unknown, false),
            };
            (valType, Parsed::Gradient(parseGradient(rawValue, valType)), false)
        }
        _ => (ValueType::UNKOWN, Parsed::Unknown, false),
    }
}

struct Keyframe {
    time: f64,
    value: Parsed,
    percent: f64,
    // Raw value for discrete animation.
    rawValue: Value,
    easingFunc: Option<EasingFunc>,
    additiveValue: Option<Parsed>,
}

pub struct Track {
    propName: Str,
    keyframes: RefCell<Vec<Keyframe>>,
    valType: Cell<ValueType>,
    discrete: Cell<bool>,
    _finished: Cell<bool>,
    _additiveTrack: RefCell<Option<Rc<Track>>>,

    // Info for run
    /// Last frame
    _lastFr: Cell<usize>,
    /// Percent of last frame.
    _lastFrP: Cell<f64>,
}

impl Track {
    fn new(propName: Str) -> Track {
        Track {
            propName,
            keyframes: RefCell::default(),
            valType: Cell::new(ValueType::UNKOWN),
            discrete: Cell::new(false),
            _finished: Cell::new(false),
            _additiveTrack: RefCell::new(None),
            _lastFr: Cell::new(0),
            _lastFrP: Cell::new(0.0),
        }
    }

    pub fn isFinished(&self) -> bool {
        self._finished.get()
    }

    pub fn setFinished(&self) {
        self._finished.set(true);
        // Also set additive track to finished.
        // Make sure the final value stopped on the latest track
        if let Some(track) = &*self._additiveTrack.borrow() {
            track.setFinished();
        }
    }

    pub fn needsAnimate(&self) -> bool {
        !self.keyframes.borrow().is_empty()
    }

    fn addKeyframe(&self, time: f64, rawValue: Value, easing: Option<&AnimationEasing>) {
        let mut keyframes = self.keyframes.borrow_mut();
        let (valType, value, mut discrete) = parseValue(&rawValue);

        if keyframes.is_empty() {
            // Inference type from the first keyframe.
            self.valType.set(valType);
        }
        // Not same value type or can't be interpolated.
        else if valType != self.valType.get() || valType == ValueType::UNKOWN {
            discrete = true;
        }

        self.discrete.set(self.discrete.get() || discrete);

        // Not check if value equal here.
        keyframes.push(Keyframe {
            time,
            value,
            percent: 0.0,
            rawValue,
            easingFunc: easing.and_then(AnimationEasing::func),
            additiveValue: None,
        });
    }

    fn prepare(&self, maxTime: f64, additiveTrack: Option<Rc<Track>>) {
        let valType = self.valType.get();
        let isDiscrete = self.discrete.get();
        {
            let mut kfs = self.keyframes.borrow_mut();
            // Sort keyframe as ascending
            kfs.sort_by(|a, b| a.time.total_cmp(&b.time));

            for kf in kfs.iter_mut() {
                kf.percent = kf.time / maxTime;
            }
            if let (false, Some((lastKf, others))) = (isDiscrete, kfs.split_last_mut()) {
                for kf in others {
                    if let (Parsed::Gradient(value), Parsed::Gradient(last)) = (&mut kf.value, &mut lastKf.value) {
                        fillColorStops(&mut value.colorStops, &mut last.colorStops);
                    } else {
                        // Align array with target frame.
                        fillArray(&mut kf.value, &lastKf.value);
                    }
                }
            }
        }

        // Only apply additive animaiton on INTERPOLABLE SAME TYPE values.
        let Some(additiveTrack) = additiveTrack else { return };
        if !isDiscrete
            // TODO support gradient
            && valType != ValueType::RADIAL_GRADIENT
            && valType != ValueType::LINEAR_GRADIENT
            // If two track both will be animated and have same value format.
            && self.needsAnimate()
            && additiveTrack.needsAnimate()
            && valType == additiveTrack.valType.get()
            && !additiveTrack.isFinished()
        {
            *self._additiveTrack.borrow_mut() = Some(additiveTrack);

            let mut kfs = self.keyframes.borrow_mut();
            let startValue = kfs[0].value.clone();
            // Calculate difference
            for kf in kfs.iter_mut() {
                kf.additiveValue = add(&kf.value, &startValue, -1.0);
            }
        }
    }

    fn step(&self, target: &dyn AnimationTarget, percent: f64) {
        if self.isFinished() {
            // Track may be set to finished.
            return;
        }

        let additiveFinished = self._additiveTrack.borrow().as_ref().is_some_and(|t| t.isFinished());
        if additiveFinished {
            // Remove additive track if it's finished.
            *self._additiveTrack.borrow_mut() = None;
        }
        let isAdditive = self._additiveTrack.borrow().is_some();

        let keyframes = self.keyframes.borrow();
        let kfsNum = keyframes.len();
        // Find the range keyframes
        // kf1-----kf2---------current--------kf3
        // find kf2 and kf3 and do interpolation
        let (frame, nextFrame);
        let mut frameIdx = 0;
        if kfsNum == 0 {
            return;
        } else if kfsNum == 1 {
            frame = &keyframes[0];
            nextFrame = frame;
        } else {
            let lastFrame = self._lastFr.get();
            // In the easing function like elasticOut, percent may less than 0
            let found = if percent < 0.0 {
                Some(0)
            } else if percent < self._lastFrP.get() {
                // Start from next key
                // PENDING start from lastFrame ?
                let start = (lastFrame + 1).min(kfsNum - 1);
                keyframes[..=start].iter().rposition(|kf| kf.percent <= percent)
            } else {
                let start = lastFrame.min(kfsNum);
                let next = keyframes[start..].iter().position(|kf| kf.percent > percent);
                next.map_or(kfsNum, |i| start + i).checked_sub(1)
            };
            // Defensive coding.
            let Some(found) = found else { return };
            frameIdx = found.min(kfsNum - 2);

            nextFrame = &keyframes[frameIdx + 1];
            frame = &keyframes[frameIdx];
        }

        self._lastFr.set(frameIdx);
        self._lastFrP.set(percent);

        let interval = nextFrame.percent - frame.percent;
        let mut w = if interval == 0.0 { 1.0 } else { ((percent - frame.percent) / interval).min(1.0) };

        // Apply different easing of each keyframe.
        // Use easing specified in target frame.
        if let Some(easingFunc) = &nextFrame.easingFunc {
            w = easingFunc(w);
        }

        let propName = &*self.propName;
        if self.discrete.get() {
            // use raw value without parse in discrete animation.
            target.setProp(propName, if w < 1.0 { frame.rawValue.clone() } else { nextFrame.rawValue.clone() });
            return;
        }

        let valueOf = |kf: &Keyframe| match (&kf.additiveValue, isAdditive) {
            (Some(value), true) => value.clone(),
            _ => kf.value.clone(),
        };
        let mut value = match (valueOf(frame), valueOf(nextFrame)) {
            (Parsed::Number(a), Parsed::Number(b)) => Parsed::Number(interpolateNumber(a, b, w)),
            (Parsed::Color(a), Parsed::Color(b)) => Parsed::Color(interpolateColor(&a, &b, w)),
            (Parsed::Array1D(a), Parsed::Array1D(b)) => Parsed::Array1D(interpolate1DArray(&a, &b, w)),
            // TODO differnt length on each item?
            (Parsed::Array2D(a), Parsed::Array2D(b)) => {
                Parsed::Array2D(a.iter().zip(&b).map(|(a, b)| interpolate1DArray(a, b, w)).collect())
            }
            (Parsed::Gradient(a), Parsed::Gradient(b)) => Parsed::Gradient(ParsedGradientObject {
                x: interpolateNumber(a.x, b.x, w),
                y: interpolateNumber(a.y, b.y, w),
                // TODO performance
                colorStops: a
                    .colorStops
                    .iter()
                    .zip(&b.colorStops)
                    .map(|(stop, nextStop)| ParsedColorStop {
                        offset: interpolateNumber(stop.offset, nextStop.offset, w),
                        color: interpolateColor(&stop.color, &nextStop.color, w),
                    })
                    .collect(),
                global: b.global,
                rest: [interpolateNumber(a.rest[0], b.rest[0], w), interpolateNumber(a.rest[1], b.rest[1], w)],
            }),
            _ => return,
        };

        let needsPresent = isAdditive || matches!(value, Parsed::Array1D(_) | Parsed::Array2D(_));
        let present = if needsPresent { target.getProp(propName) } else { Value::Undefined };
        // Add additive to target
        if isAdditive {
            // Add a difference value based on the change of previous frame.
            if let Some(sum) = add(&parseValue(&present).1, &value, 1.0) {
                value = sum;
            }
        }

        target.setProp(propName, self.toRaw(&value, &present));
    }

    fn toRaw(&self, value: &Parsed, present: &Value) -> Value {
        match value {
            Parsed::Number(n) => Value::Num(*n),
            Parsed::Color(rgba) => rgba2String(rgba).into(),
            Parsed::Array1D(a) => match present {
                Value::Native(_) => Value::Native(Rc::new(a.clone())),
                _ => numbersInto(present, a),
            },
            Parsed::Array2D(a) => {
                let rows = a.iter().enumerate().map(|(i, row)| numbersInto(present.at(i), row));
                writeInto(present, rows.collect())
            }
            Parsed::Gradient(g) => {
                let isLinearGradient = self.valType.get() == ValueType::LINEAR_GRADIENT;
                let stops = g.colorStops.iter().map(|stop| {
                    let members = [("offset", Value::Num(stop.offset)), ("color", rgba2String(&stop.color).into())];
                    Value::from(Object::from_iter(members))
                });
                let mut object = Object::from_iter([
                    ("type", Value::from(if isLinearGradient { "linear" } else { "radial" })),
                    ("x", g.x.into()),
                    ("y", g.y.into()),
                    ("colorStops", stops.collect::<Vec<_>>().into()),
                    ("global", g.global.clone()),
                ]);
                if isLinearGradient {
                    // Linear
                    object.set("x2", g.rest[0]);
                    object.set("y2", g.rest[1]);
                } else {
                    // Radial
                    object.set("r", g.rest[0]);
                }
                object.into()
            }
            Parsed::Unknown => Value::Undefined,
        }
    }
}

type Callback = Rc<dyn Fn()>;
type OnframeCallback = Rc<dyn Fn(f64)>;

pub struct Animator {
    animation: RefCell<Weak<Animation>>,

    /// Empty for the element itself, or `style` or `shape`.
    /// "" for the members of an element in `animateTo`, but `None` for those in `animate`, so that `animateTo` does not
    /// stop such an animator.
    pub targetName: RefCell<Option<Str>>,
    pub scope: RefCell<Option<Str>>,
    pub __fromStateTransition: RefCell<Option<Str>>,

    _tracks: RefCell<Vec<Rc<Track>>>,
    _target: Rc<dyn AnimationTarget>,

    _loop: bool,
    _delay: Cell<f64>,
    _maxTime: Cell<f64>,

    /// If force run regardless of empty tracks when duration is set.
    _force: Cell<bool>,

    /// If animator is paused
    _paused: Cell<bool>,
    // 0: Not started
    // 1: Invoked started
    // 2: Has been run for at least one frame.
    _started: Cell<u8>,

    /// If allow discrete animation
    _allowDiscrete: bool,

    _additiveAnimators: RefCell<Option<Vec<Rc<Animator>>>>,

    _doneCbs: RefCell<Vec<Callback>>,
    _onframeCbs: RefCell<Vec<OnframeCallback>>,
    _abortedCbs: RefCell<Vec<Callback>>,

    _clip: RefCell<Option<Rc<Clip>>>,
    _self: Weak<Animator>,
}

impl Animator {
    /// `allowDiscreteAnimation`: If doing discrete animation on the values can't be interpolated.
    /// `additiveTo` has no effect on a looped animation.
    pub fn new(
        target: Rc<dyn AnimationTarget>, loop_: bool, allowDiscreteAnimation: bool,
        additiveTo: Option<Vec<Rc<Animator>>>,
    ) -> Rc<Animator> {
        Rc::new_cyclic(|this| Animator {
            animation: RefCell::default(),
            targetName: RefCell::default(),
            scope: RefCell::new(None),
            __fromStateTransition: RefCell::new(None),
            _tracks: RefCell::default(),
            _target: target,
            _loop: loop_,
            _delay: Cell::new(0.0),
            _maxTime: Cell::new(0.0),
            _force: Cell::new(false),
            _paused: Cell::new(false),
            _started: Cell::new(0),
            _allowDiscrete: allowDiscreteAnimation,
            _additiveAnimators: RefCell::new(additiveTo.filter(|_| !loop_)),
            _doneCbs: RefCell::default(),
            _onframeCbs: RefCell::default(),
            _abortedCbs: RefCell::default(),
            _clip: RefCell::new(None),
            _self: this.clone(),
        })
    }

    pub(super) fn setAnimation(&self, animation: Option<&Rc<Animation>>) {
        *self.animation.borrow_mut() = animation.map_or_else(Weak::new, Rc::downgrade);
    }

    pub fn getMaxTime(&self) -> f64 {
        self._maxTime.get()
    }

    pub fn getDelay(&self) -> f64 {
        self._delay.get()
    }

    pub fn getLoop(&self) -> bool {
        self._loop
    }

    pub fn getTarget(&self) -> &Rc<dyn AnimationTarget> {
        &self._target
    }

    /// Set Animation keyframe
    ///
    /// `time`: time of keyframe in ms. `props`: key-value props of keyframe.
    pub fn when(&self, time: f64, props: &Object, easing: Option<&AnimationEasing>) -> &Self {
        let keys: Vec<Str> = props.keys().cloned().collect();
        self.whenWithKeys(time, props, &keys, easing)
    }

    // Fast path for add keyframes of aniamteTo
    pub fn whenWithKeys(
        &self, time: f64, props: &Object, propNames: &[Str], easing: Option<&AnimationEasing>,
    ) -> &Self {
        for propName in propNames {
            let track = match self.getTrack(propName) {
                Some(track) => track,
                None => {
                    let track = Rc::new(Track::new(propName.clone()));
                    let initialValue = match self._getAdditiveTrack(propName) {
                        // Use the last state of additived animator.
                        // TODO: upstream takes a gradient that is already parsed, too.
                        Some(additive) => {
                            let kfs = additive.keyframes.borrow();
                            kfs.last().map_or(Value::Undefined, |kf| match &kf.value {
                                // Convert to rgba string
                                Parsed::Color(rgba) if additive.valType.get() == ValueType::COLOR => {
                                    rgba2String(rgba).into()
                                }
                                Parsed::Color(rgba) => rgba.to_vec().into(),
                                _ => kf.rawValue.clone(),
                            })
                        }
                        None => self._target.getProp(propName),
                    };
                    // Invalid value
                    if initialValue.is_nullish() {
                        // zrLog('Invalid property ' + propName);
                        continue;
                    }
                    // If time is <= 0
                    //  Then props is given initialize value
                    //  Note: initial percent can be negative, which means the initial value is before the animation start.
                    // Else
                    //  Initialize value from current prop value
                    if time > 0.0 {
                        track.addKeyframe(0.0, initialValue, easing);
                    }
                    self._tracks.borrow_mut().push(track.clone());
                    track
                }
            };
            track.addKeyframe(time, props.get(propName).cloned().unwrap_or_default(), easing);
        }
        self._maxTime.set(self._maxTime.get().max(time));
        self
    }

    pub fn pause(&self) {
        if let Some(clip) = &*self._clip.borrow() {
            clip.pause();
        }
        self._paused.set(true);
    }

    pub fn resume(&self) {
        if let Some(clip) = &*self._clip.borrow() {
            clip.resume();
        }
        self._paused.set(false);
    }

    pub fn isPaused(&self) -> bool {
        self._paused.get()
    }

    /// Set duration of animator.
    /// Will run this duration regardless the track max time or if trackes exits.
    pub fn duration(&self, duration: f64) -> &Self {
        self._maxTime.set(duration);
        self._force.set(true);
        self
    }

    fn _doneCallback(&self) {
        self._setTracksFinished();
        // Clear clip
        *self._clip.borrow_mut() = None;

        let doneList = self._doneCbs.borrow().clone();
        for done in doneList {
            done();
        }
    }

    fn _abortedCallback(&self) {
        self._setTracksFinished();

        let clip = self._clip.borrow_mut().take();
        let animation = self.animation.borrow().upgrade();
        if let (Some(animation), Some(clip)) = (animation, clip) {
            animation.removeClip(&clip);
        }

        let abortedList = self._abortedCbs.borrow().clone();
        for aborted in abortedList {
            aborted();
        }
    }

    fn _setTracksFinished(&self) {
        for track in self._tracks.borrow().iter() {
            track.setFinished();
        }
    }

    fn _getAdditiveTrack(&self, trackName: &str) -> Option<Rc<Track>> {
        // Use the track of latest animator.
        self._additiveAnimators.borrow().as_ref()?.iter().rev().find_map(|a| a.getTrack(trackName))
    }

    /// Start the animation
    pub fn start(&self, easing: Option<&AnimationEasing>) -> &Self {
        if self._started.get() > 0 {
            return self;
        }
        self._started.set(1);

        let mut tracks = Vec::new();
        let maxTime = self._maxTime.get();
        let all = self._tracks.borrow().clone();
        for track in all {
            track.prepare(maxTime, self._getAdditiveTrack(&track.propName));
            if track.needsAnimate() {
                // Set value directly if discrete animation is not allowed.
                if !self._allowDiscrete && track.discrete.get() {
                    let last = track.keyframes.borrow().last().map(|kf| kf.rawValue.clone());
                    // Set final value.
                    if let Some(rawValue) = last {
                        // use raw value without parse.
                        self._target.setProp(&track.propName, rawValue);
                    }
                    track.setFinished();
                } else {
                    tracks.push(track);
                }
            }
        }
        // Add during callback on the last clip
        if !tracks.is_empty() || self._force.get() {
            // The clip belongs to the animator, so it must not keep it alive.
            let this = self._self.clone();
            let destroyed = self._self.clone();
            let clip = Clip::new(ClipProps {
                life: maxTime,
                loop_: self._loop,
                delay: self._delay.get(),
                onframe: Box::new(move |percent| {
                    let Some(this) = this.upgrade() else { return false };
                    this._onframe(&tracks, percent);
                    true
                }),
                ondestroy: Box::new(move || {
                    if let Some(this) = destroyed.upgrade() {
                        this._doneCallback();
                    }
                }),
                ..ClipProps::default()
            });
            *self._clip.borrow_mut() = Some(clip.clone());

            let animation = self.animation.borrow().upgrade();
            if let Some(animation) = animation {
                animation.addClip(&clip);
            }

            if let Some(easing) = easing {
                clip.setEasing(easing);
            }
        } else {
            // This optimization will help the case that in the upper application
            // the view may be refreshed frequently, where animation will be
            // called repeatly but nothing changed.
            self._doneCallback();
        }

        self
    }

    fn _onframe(&self, tracks: &[Rc<Track>], percent: f64) {
        self._started.set(2);
        // Remove additived animator if it's finished.
        // For the purpose of memory effeciency.
        let additivesFinished =
            self._additiveAnimators.borrow().as_ref().is_some_and(|a| a.iter().all(|a| a.getClip().is_none()));
        if additivesFinished {
            *self._additiveAnimators.borrow_mut() = None;
        }

        for track in tracks {
            track.step(&*self._target, percent);
        }

        let onframeList = self._onframeCbs.borrow().clone();
        for onframe in onframeList {
            onframe(percent);
        }
    }

    /// Stop animation
    ///
    /// `forwardToLast`: If move to last frame before stop
    pub fn stop(&self, forwardToLast: bool) {
        let Some(clip) = self.getClip() else { return };
        if forwardToLast {
            // Move to last frame before stop
            clip.frame(1.0);
        }

        self._abortedCallback();
    }

    /// Set when animation delay starts
    ///
    /// `time`: 单位ms
    pub fn delay(&self, time: f64) -> &Self {
        self._delay.set(time);
        self
    }

    /// 添加动画每一帧的回调函数
    pub fn during(&self, cb: impl Fn(f64) + 'static) -> &Self {
        self._onframeCbs.borrow_mut().push(Rc::new(cb));
        self
    }

    /// Add callback for animation end
    pub fn done(&self, cb: impl Fn() + 'static) -> &Self {
        self._doneCbs.borrow_mut().push(Rc::new(cb));
        self
    }

    pub fn aborted(&self, cb: impl Fn() + 'static) -> &Self {
        self._abortedCbs.borrow_mut().push(Rc::new(cb));
        self
    }

    pub fn getClip(&self) -> Option<Rc<Clip>> {
        self._clip.borrow().clone()
    }

    pub fn getTrack(&self, propName: &str) -> Option<Rc<Track>> {
        self._tracks.borrow().iter().find(|t| t.propName == propName).cloned()
    }

    /// Return true if animator is not available anymore.
    pub fn stopTracks(&self, propNames: &[Str], forwardToLast: bool) -> bool {
        if propNames.is_empty() || self.getClip().is_none() {
            return true;
        }

        for propName in propNames {
            let Some(track) = self.getTrack(propName).filter(|t| !t.isFinished()) else { continue };
            if forwardToLast {
                track.step(&*self._target, 1.0);
            }
            // If the track has not been run for at least one frame.
            // The property may be stayed at the final state. when setToFinal is set true.
            // For example:
            // Animate x from 0 to 100, then animate to 150 immediately.
            // We want the x is translated from 0 to 150, not 100 to 150.
            else if self._started.get() == 1 {
                track.step(&*self._target, 0.0);
            }
            // Set track to finished
            track.setFinished();
        }
        let allAborted = self._tracks.borrow().iter().all(|t| t.isFinished());
        // Remove clip if all tracks has been aborted.
        if allAborted {
            self._abortedCallback();
        }

        allAborted
    }

    /// Save values of final state to target.
    /// It is mainly used in state mangement. When state is switching during animation.
    /// We need to save final state of animation to the normal state. Not interpolated value.
    ///
    /// `firstOrLast`: If save first frame or last frame
    pub fn saveTo(&self, target: &mut Object, trackKeys: Option<&[&str]>, firstOrLast: bool) {
        for track in self._tracks.borrow().iter() {
            if track.isFinished() || trackKeys.is_some_and(|keys| !keys.contains(&&*track.propName)) {
                // Ignore finished track.
                continue;
            }
            let kfs = track.keyframes.borrow();
            if let Some(kf) = if firstOrLast { kfs.first() } else { kfs.last() } {
                // Use raw value without parse.
                target.set(track.propName.clone(), kf.rawValue.clone());
            }
        }
    }

    // Change final value after animator has been started.
    // NOTE: Be careful to use it.
    pub fn __changeFinalValue(&self, finalProps: &Object) {
        for (propName, value) in finalProps.iter() {
            let Some(track) = self.getTrack(propName) else { continue };
            if track.keyframes.borrow().len() <= 1 {
                continue;
            }
            // Remove the original last kf and add again.
            let lastKf = track.keyframes.borrow_mut().pop();
            if let Some(lastKf) = lastKf {
                track.addKeyframe(lastKf.time, value.clone(), None);
                // Prepare again.
                let additiveTrack = track._additiveTrack.borrow().clone();
                track.prepare(self._maxTime.get(), additiveTrack);
            }
        }
    }
}

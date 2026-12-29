//! The values that cross the border. Hand-written, not a translation.
//!
//! The core sends values in a binary form, because a custom series calls the host for each item, and JSON would take most
//! of the time. JSON has also no `NaN`, `Infinity`, `undefined` and functions. The host can send the same form, or JSON
//! text, which never begins with one of the tags.
//!
//! The header describes the form for the hosts, whose codecs are `Sources/ECharts/ValueCoding.swift` and
//! `android/echarts-android/…/ValueCoding.kt`. Change all of them together.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use echarts::component::graphic::eventOfHandler;
use jsvalue::{Object, Str, Value};
use zrender::core::platform;
use zrender::ElementEvent;

use crate::functions::{export, host_function, turn, Crossing, Owner};

const UNDEFINED: u8 = 0x80;
const NULL: u8 = 0x81;
const FALSE: u8 = 0x82;
const TRUE: u8 = 0x83;
const NUMBER: u8 = 0x84;
const STRING: u8 = 0x85;
const ARRAY: u8 = 0x86;
const OBJECT: u8 = 0x87;
/// An array that has only numbers
const NUMBERS: u8 = 0x88;
const TYPED_ARRAY: u8 = 0x89;
const FUNCTION_OF_CORE: u8 = 0x8a;
const FUNCTION_OF_HOST: u8 = 0x8b;
/// An object that the host has to remember until the turn is over, because the core only sends `OBJECT_AGAIN` next time
const OBJECT_TO_KEEP: u8 = 0x8c;
const OBJECT_AGAIN: u8 = 0x8d;
/// An object that belongs to the host, which makes an empty one when it sees the number for the first time in a turn
const STORE: u8 = 0x8e;

/// `ech_value` of the header
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EchValue {
    pub bytes: *const u8,
    pub length: usize,
}

impl EchValue {
    pub const NONE: EchValue = EchValue { bytes: std::ptr::null(), length: 0 };

    pub(crate) fn of(bytes: &[u8]) -> EchValue {
        EchValue { bytes: bytes.as_ptr(), length: bytes.len() }
    }

    /// The value that the host sends. `None` if there is none, or if it cannot be read, which is logged.
    ///
    /// # Safety
    /// `bytes` is null or points to `length` bytes.
    pub(crate) unsafe fn read(self, owner: Owner) -> Option<Value> {
        if self.bytes.is_null() || self.length == 0 {
            return None;
        }
        // SAFETY: promised by the host
        let value = decode(unsafe { std::slice::from_raw_parts(self.bytes, self.length) }, owner);
        if let Err(error) = &value {
            platform::log(&format!("A value of the host cannot be read: {error}"));
        }
        value.ok()
    }
}

/// The result of a function of the interface. It is valid until the next one on this thread.
pub(crate) fn returned(bytes: Vec<u8>) -> EchValue {
    thread_local!(static RESULT: RefCell<Vec<u8>> = RefCell::default());
    if bytes.is_empty() {
        return EchValue::NONE;
    }
    RESULT.with_borrow_mut(|result| {
        *result = bytes;
        EchValue::of(result)
    })
}

// ------------------------------------------------------------------ From the core to the host

/// The objects that the host remembers for the rest of the turn. An object that has functions, like the `api` of a
/// `renderItem`, is often an argument of many calls.
#[derive(Default)]
struct Sent {
    turn: u32,
    /// By address. The object stays here too, so that the address belongs to it, and nobody can change it.
    objects: HashMap<*const (), (u32, Value)>,
    /// The last objects without functions that are also somewhere else in the core. One that comes again, like the
    /// `coordSys` of a `renderItem`, moves to `objects`. The item of a series, which comes once, does not stay for long.
    once: [Option<Rc<Object>>; 4],
    next_once: usize,
}

impl Sent {
    /// Begins again if there is another turn.
    fn present(&mut self) -> &mut Sent {
        if self.turn != turn() {
            *self = Sent { turn: turn(), ..Sent::default() };
        }
        self
    }

    /// Whether this object without functions is worth remembering
    fn comes_again(&mut self, object: &Rc<Object>) -> bool {
        if Rc::strong_count(object) < 2 || object.len() < 2 {
            return false;
        }
        if self.objects.contains_key(&Rc::as_ptr(object).cast()) {
            return true;
        }
        let known = self.once.iter().flatten().any(|other| Rc::ptr_eq(other, object));
        if !known {
            self.once[self.next_once] = Some(object.clone());
            self.next_once = (self.next_once + 1) % self.once.len();
        }
        known
    }
}

thread_local!(static SENT: RefCell<Sent> = RefCell::default());

struct Encoder {
    out: Vec<u8>,
    /// Whether the host can call the functions of the core that are in the value
    functions: bool,
}

/// The arguments of a function of the host, and what a function of the core returns to it
pub fn encode(value: &Value) -> Vec<u8> {
    let mut encoder = Encoder { out: Vec::with_capacity(256), functions: true };
    encoder.value(value);
    encoder.out
}

pub fn encode_arguments(arguments: &[Value]) -> Vec<u8> {
    let mut encoder = Encoder { out: Vec::with_capacity(512), functions: true };
    encoder.array(arguments);
    encoder.out
}

/// A value that the host keeps after the call, like the option. Without the functions of the core, which it could not call.
pub fn encode_data(value: &Value) -> Vec<u8> {
    let mut encoder = Encoder { out: Vec::new(), functions: false };
    encoder.value(value);
    encoder.out
}

impl Encoder {
    fn count(&mut self, count: usize) {
        self.out.extend_from_slice(&(count as u32).to_le_bytes());
    }

    fn number(&mut self, number: f64) {
        self.out.extend_from_slice(&number.to_le_bytes());
    }

    fn tagged(&mut self, tag: u8, number: f64) {
        self.out.push(tag);
        self.number(number);
    }

    fn string(&mut self, string: &str) {
        self.count(string.len());
        self.out.extend_from_slice(string.as_bytes());
    }

    fn value(&mut self, value: &Value) {
        match value {
            Value::Undefined => self.out.push(UNDEFINED),
            Value::Null => self.out.push(NULL),
            Value::Bool(false) => self.out.push(FALSE),
            Value::Bool(true) => self.out.push(TRUE),
            Value::Num(number) => self.tagged(NUMBER, *number),
            Value::Str(string) => {
                self.out.push(STRING);
                self.string(string);
            }
            Value::Array(items) => self.array(items),
            Value::Object(object) => match self.functions && Self::is_to_keep(object) {
                true => self.object_to_keep(value, object),
                false => {
                    self.out.push(OBJECT);
                    self.members(object);
                }
            },
            Value::Func(function) => match export(function, self.functions) {
                Some(Crossing::Core(number)) => self.tagged(FUNCTION_OF_CORE, number),
                Some(Crossing::Host(id)) => self.tagged(FUNCTION_OF_HOST, id),
                None => self.out.push(UNDEFINED),
            },
            Value::Native(native) => {
                if let Some(numbers) = value.native::<Vec<f64>>() {
                    self.numbers(TYPED_ARRAY, numbers.iter().copied());
                } else if let Some(event) = value.native::<ElementEvent>() {
                    self.value(&eventOfHandler(&event));
                } else if value.native::<RefCell<Object>>().is_some() {
                    self.store(Rc::as_ptr(native).cast(), value);
                } else {
                    // Another object of the core, like a `ZRender`
                    self.out.push(UNDEFINED);
                }
            }
        }
    }

    fn array(&mut self, items: &[Value]) {
        if !items.is_empty() && items.iter().all(|item| matches!(item, Value::Num(_))) {
            return self.numbers(NUMBERS, items.iter().map(|item| item.to_number()));
        }
        self.out.push(ARRAY);
        self.count(items.len());
        items.iter().for_each(|item| self.value(item));
    }

    fn numbers(&mut self, tag: u8, numbers: impl ExactSizeIterator<Item = f64>) {
        self.out.push(tag);
        self.count(numbers.len());
        self.out.reserve(numbers.len() * 8);
        numbers.for_each(|number| self.number(number));
    }

    /// The members that are not undefined
    fn members(&mut self, object: &Object) {
        let at = self.out.len();
        self.count(object.len());
        let mut left_out = 0;
        for (key, item) in object.iter() {
            let start = self.out.len();
            self.string(key);
            let value = self.out.len();
            self.value(item);
            if self.out[value] == UNDEFINED {
                self.out.truncate(start);
                left_out += 1;
            }
        }
        if left_out > 0 {
            let count = (object.len() - left_out) as u32;
            self.out[at..at + 4].copy_from_slice(&count.to_le_bytes());
        }
    }

    /// The number of the object in this turn, and whether the host has seen it
    fn number_of(address: *const (), value: &Value) -> (u32, bool) {
        SENT.with_borrow_mut(|sent| {
            let sent = sent.present();
            let next = sent.objects.len() as u32;
            match sent.objects.get(&address) {
                Some((number, _)) => (*number, true),
                None => {
                    sent.objects.insert(address, (next, value.clone()));
                    (next, false)
                }
            }
        })
    }

    fn is_to_keep(object: &Rc<Object>) -> bool {
        object.iter().any(|(_, item)| item.as_func().is_some())
            || SENT.with_borrow_mut(|sent| sent.present().comes_again(object))
    }

    fn object_to_keep(&mut self, value: &Value, object: &Rc<Object>) {
        let (number, is_known) = Self::number_of(Rc::as_ptr(object).cast(), value);
        self.out.push(if is_known { OBJECT_AGAIN } else { OBJECT_TO_KEEP });
        self.count(turn() as usize);
        self.count(number as usize);
        if !is_known {
            self.members(object);
        }
    }

    fn store(&mut self, address: *const (), value: &Value) {
        if !self.functions {
            return self.out.push(UNDEFINED);
        }
        let (number, _) = Self::number_of(address, value);
        self.out.push(STORE);
        self.count(turn() as usize);
        self.count(number as usize);
    }
}

/// The turn is over, and the host will not hear of these objects again.
pub fn forget_sent() {
    let sent = SENT.with_borrow_mut(std::mem::take);
    drop(sent);
}

// ------------------------------------------------------------------ From the host to the core

/// Reads the binary form or JSON text. The functions in it belong to `owner`.
pub fn decode(bytes: &[u8], owner: Owner) -> Result<Value, String> {
    if bytes.first().is_some_and(|first| *first >= UNDEFINED) {
        let mut decoder = Decoder { bytes, at: 0, owner };
        let value = decoder.value()?;
        return match decoder.at == bytes.len() {
            true => Ok(value),
            false => Err(format!("{} of {} bytes are left", bytes.len() - decoder.at, bytes.len())),
        };
    }
    let text = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
    let value = jsvalue::parse(text).map_err(|error| format!("Not JSON: {error}"))?;
    Ok(revive(&value, owner))
}

/// In JSON text a function is `{"$callback": id}`, and a typed array `{"$typed": [1, 2, …]}`, where `null` is `NaN`.
fn revive(value: &Value, owner: Owner) -> Value {
    match value {
        Value::Object(object) => {
            if let Some(numbers) = object.get("$typed").and_then(Value::as_array) {
                return typed_array(numbers.iter().map(|n| n.as_f64().unwrap_or(f64::NAN)).collect());
            }
            if let Some(id) = object.get("$callback").and_then(Value::as_f64) {
                return host_function(id, owner);
            }
            let mut copy = Object::new();
            for (key, item) in object.iter() {
                copy.set(key.clone(), revive(item, owner));
            }
            copy.into()
        }
        Value::Array(items) => items.iter().map(|item| revive(item, owner)).collect::<Vec<Value>>().into(),
        other => other.clone(),
    }
}

/// The typed array of an option or of `appendData`
pub fn typed_array(numbers: Vec<f64>) -> Value {
    Value::Native(Rc::new(numbers))
}

struct Decoder<'a> {
    bytes: &'a [u8],
    at: usize,
    owner: Owner,
}

impl<'a> Decoder<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(length).filter(|end| *end <= self.bytes.len());
        let end = end.ok_or_else(|| format!("{length} bytes are missing at {} of {}", self.at, self.bytes.len()))?;
        let taken = &self.bytes[self.at..end];
        self.at = end;
        Ok(taken)
    }

    fn count(&mut self) -> Result<usize, String> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
    }

    fn numbers(&mut self) -> Result<impl ExactSizeIterator<Item = f64> + 'a, String> {
        let length = self.count()?.saturating_mul(8);
        let read = |b: &[u8]| f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
        Ok(self.take(length)?.chunks_exact(8).map(read))
    }

    fn number(&mut self) -> Result<f64, String> {
        let b = self.take(8)?;
        Ok(f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
    }

    fn string(&mut self) -> Result<Str, String> {
        let length = self.count()?;
        let bytes = self.take(length)?;
        Ok(Str::new(std::str::from_utf8(bytes).map_err(|error| error.to_string())?))
    }

    fn value(&mut self) -> Result<Value, String> {
        let at = self.at;
        Ok(match self.take(1)?[0] {
            UNDEFINED => Value::Undefined,
            NULL => Value::Null,
            FALSE => Value::Bool(false),
            TRUE => Value::Bool(true),
            NUMBER => Value::Num(self.number()?),
            STRING => self.string()?.into(),
            ARRAY => {
                let count = self.count()?;
                // (A broken count must not reserve gigabytes.)
                let mut items = Vec::with_capacity(count.min(self.bytes.len() - self.at));
                for _ in 0..count {
                    items.push(self.value()?);
                }
                items.into()
            }
            NUMBERS => self.numbers()?.map(Value::Num).collect::<Vec<_>>().into(),
            TYPED_ARRAY => typed_array(self.numbers()?.collect()),
            OBJECT => {
                let mut object = Object::new();
                for _ in 0..self.count()? {
                    let key = self.string()?;
                    object.set(key, self.value()?);
                }
                object.into()
            }
            FUNCTION_OF_HOST => {
                let id = self.number()?;
                host_function(id, self.owner)
            }
            tag => return Err(format!("the tag {tag:#x} at {at} is unknown")),
        })
    }
}

#[cfg(test)]
mod tests {
    use jsvalue::obj;

    use super::*;

    #[test]
    fn what_the_core_sends_can_come_back() {
        let value: Value = obj! {
            nothing: Value::Undefined, null: Value::Null, no: false, yes: true, text: "ä€😀",
            numbers: vec![1.0, f64::NAN, f64::INFINITY, -0.0], mixed: vec![Value::Undefined, 1.5.into(), "".into()],
            empty: Vec::<Value>::new(), object: obj! { a: obj! {} }, typed: typed_array(vec![f64::NEG_INFINITY, 2.0]),
        }
        .into();
        let back = decode(&encode(&value), 0).unwrap();
        // (`NaN` is not equal to itself.)
        assert_eq!(format!("{back:?}"), format!("{value:?}").replacen("\"nothing\": Undefined, ", "", 1));
        assert!(back.get("numbers").at(1).to_number().is_nan());
        assert!(back.get("numbers").at(3).to_number().is_sign_negative());
        assert_eq!(*back.get("typed").native::<Vec<f64>>().unwrap(), [f64::NEG_INFINITY, 2.0]);
        assert!(!back.as_object().unwrap().contains_key("nothing"));
    }

    #[test]
    fn an_object_that_comes_again_is_sent_once() {
        crate::functions::enter();
        let shared: Value = obj! { x: 1, y: 2 }.into();
        let tag = |value: &Value| encode(value)[0];
        let tags = [tag(&shared), tag(&shared), tag(&shared), tag(&obj! { x: 1, y: 2 }.into())];
        assert_eq!(tags, [OBJECT, OBJECT, OBJECT, OBJECT], "nobody else has it");
        let _other = shared.clone();
        assert_eq!([tag(&shared), tag(&shared), tag(&shared)], [OBJECT, OBJECT_TO_KEEP, OBJECT_AGAIN]);
        let items: Vec<Value> = (0..10).map(|i| obj! { x: i, y: 2 }.into()).collect();
        for item in items.clone().iter().chain(&items) {
            assert_eq!(tag(item), OBJECT, "too long ago");
        }
        assert_eq!(encode_data(&shared)[0], OBJECT, "for later");
        crate::functions::leave();
        assert_eq!(tag(&shared), OBJECT, "the host has forgotten it");
    }

    #[test]
    fn json_text_is_a_value_too() {
        let value = decode(br#" {"a": [1, null], "b": {"$typed": [1, null]}}"#, 0).unwrap();
        assert_eq!(value.get("a"), &vec![Value::from(1), Value::Null].into());
        assert!(value.get("b").native::<Vec<f64>>().unwrap()[1].is_nan());
        assert!(decode(b"{", 0).unwrap_err().starts_with("Not JSON"));
        assert!(decode(b"", 0).is_err());
    }

    #[test]
    fn broken_bytes_are_an_error() {
        let bytes = encode(&obj! { a: vec![Value::from(1.0), "text".into()], b: vec![1.0, 2.0] }.into());
        for length in 1..bytes.len() {
            assert!(decode(&bytes[..length], 0).is_err(), "{length} of {} bytes", bytes.len());
        }
        assert!(decode(&[ARRAY, 0xff, 0xff, 0xff, 0xff], 0).is_err());
        assert!(decode(&[NUMBERS, 0xff, 0xff, 0xff, 0xff, 0], 0).is_err());
        assert!(decode(&[0xff], 0).is_err());
        assert!(decode(&[NULL, NULL], 0).is_err());
        assert!(decode(&[STRING, 1, 0, 0, 0, 0xff], 0).is_err());
    }
}

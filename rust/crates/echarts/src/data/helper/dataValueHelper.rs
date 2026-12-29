// Ported from echarts/src/data/helper/dataValueHelper.ts — keep in sync with upstream

use std::cmp::Ordering;

use jsvalue::Value;
use zrender::tool::color::parseFloat;

use crate::util::number::{numericToNumber, parseDate};
use crate::util::types::DimensionType;

// --------- START: Parsers --------

/// Convert raw the value in to inner value in List.
///
/// [Performance sensitive]
///
/// [Caution]: this is the key logic of user value parser.
/// For backward compatibility, do not modify it until you have to!
pub fn parseDataValue(
    value: &Value,
    // Default type: 'number'. There is no 'unknown' type. That is, a string
    // will be parsed to NaN if do not set `type` as 'ordinal'. It has been
    // the logic in `List.ts` for long time. Follow the same way if you need
    // to get same result as List did from a raw value.
    dimType: Option<DimensionType>,
) -> Value {
    if dimType == Some(DimensionType::Ordinal) {
        // If given value is a category string
        return value.clone();
    }

    match value {
        Value::Num(n) => (*n).into(),
        // If dimType is not ordinal and value is null or undefined or NaN or '-',
        // parse to NaN.
        _ if value.is_nullish() || value.is("") => f64::NAN.into(),
        _ if dimType == Some(DimensionType::Time) && !value.is("-") => parseDate(value).0.into(),
        // number-like string (like ' 123 ') can be converted to a number.
        // where null/undefined or other string will be converted to NaN.
        // If string (like '-'), using '+' parse to NaN
        // If object, also parse to NaN
        _ => value.to_number().into(),
    }
}

pub type RawValueParser = fn(&Value) -> Value;

/// @param type 'number' | 'time' | 'trim'
pub fn getRawValueParser(type_: &str) -> Option<RawValueParser> {
    Some(match type_ {
        // Do not use `numericToNumber` here. We have `numericToNumber` by default.
        // Here the number parser can have loose rule:
        // enable to cut suffix: "120px" => 120, "14%" => 14.
        "number" => |val| parseFloat(&val.to_js_string()).into(),
        // return timestamp.
        "time" => |val| parseDate(val).0.into(),
        "trim" => |val| match val {
            Value::Str(val) => Value::str(val.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')),
            val => val.clone(),
        },
        _ => return None,
    })
}

// --------- END: Parsers ---------

// --------- START: Data transformattion filters ---------
// (comprehensive and performance insensitive)

pub trait FilterComparator {
    fn evaluate(&self, val: &Value) -> bool;
}

struct FilterOrderComparator {
    _rvalFloat: f64,
    _opFn: fn(&f64, &f64) -> bool,
}

impl FilterOrderComparator {
    fn new(opFn: fn(&f64, &f64) -> bool, rval: &Value) -> Result<FilterOrderComparator, String> {
        match rval {
            Value::Num(rval) => Ok(FilterOrderComparator { _opFn: opFn, _rvalFloat: *rval }),
            _ => Err("rvalue of \"<\", \">\", \"<=\", \">=\" can only be number in filter.".into()),
        }
    }
}

impl FilterComparator for FilterOrderComparator {
    // Performance sensitive.
    fn evaluate(&self, lval: &Value) -> bool {
        (self._opFn)(&numericToNumber(lval), &self._rvalFloat)
    }
}

pub struct SortOrderComparator {
    _incomparable: f64,
    _resultLT: Ordering,
}

impl SortOrderComparator {
    /// @param order by default: 'asc'
    /// @param incomparable by default: Always on the tail.
    ///        That is, if 'asc' => 'max', if 'desc' => 'min'
    ///        See the definition of "incomparable" in \[SORT_COMPARISON_RULE].
    pub fn new(order: &str, incomparable: Option<&str>) -> SortOrderComparator {
        let isDesc = order == "desc";
        let incomparable = incomparable.unwrap_or(if isDesc { "min" } else { "max" });
        SortOrderComparator {
            _resultLT: if isDesc { Ordering::Greater } else { Ordering::Less },
            _incomparable: if incomparable == "min" { -f64::INFINITY } else { f64::INFINITY },
        }
    }

    // See [SORT_COMPARISON_RULE].
    // Performance sensitive.
    pub fn evaluate(&self, lval: &Value, rval: &Value) -> Ordering {
        let mut lvalFloat = numericToNumber(lval);
        let mut rvalFloat = numericToNumber(rval);
        let lvalNotNumeric = lvalFloat.is_nan();
        let rvalNotNumeric = rvalFloat.is_nan();

        if lvalNotNumeric {
            lvalFloat = self._incomparable;
        }
        if rvalNotNumeric {
            rvalFloat = self._incomparable;
        }
        let compared = match (lval, rval) {
            (Value::Str(lval), Value::Str(rval)) if lvalNotNumeric && rvalNotNumeric => lval.cmp(rval),
            (Value::Str(_), _) if lvalNotNumeric && rvalNotNumeric => 0.0_f64.total_cmp(&rvalFloat),
            (_, Value::Str(_)) if lvalNotNumeric && rvalNotNumeric => lvalFloat.total_cmp(&0.0),
            _ => lvalFloat.partial_cmp(&rvalFloat).unwrap_or(Ordering::Equal),
        };

        match compared {
            Ordering::Less => self._resultLT,
            Ordering::Greater => self._resultLT.reverse(),
            Ordering::Equal => Ordering::Equal,
        }
    }
}

struct FilterEqualityComparator {
    _isEQ: bool,
    _rval: Value,
    _rvalFloat: f64,
}

impl FilterEqualityComparator {
    fn new(isEq: bool, rval: &Value) -> FilterEqualityComparator {
        FilterEqualityComparator { _rval: rval.clone(), _isEQ: isEq, _rvalFloat: numericToNumber(rval) }
    }
}

impl FilterComparator for FilterEqualityComparator {
    // Performance sensitive.
    fn evaluate(&self, lval: &Value) -> bool {
        let mut eqResult = lval.strict_eq(&self._rval);
        if !eqResult {
            let isNumber = |val: &Value| matches!(val, Value::Num(_));
            if isNumber(lval) != isNumber(&self._rval) {
                eqResult = numericToNumber(lval) == self._rvalFloat;
            }
        }
        if self._isEQ { eqResult } else { !eqResult }
    }
}

// [FILTER_COMPARISON_RULE]
// `lt`|`lte`|`gt`|`gte`:
// + rval must be a number. And lval will be converted to number (`numericToNumber`) to compare.
// `eq`:
// + If same type, compare with `===`.
// + If there is one number, convert to number (`numericToNumber`) to compare.
// + Else return `false`.
// `ne`:
// + Not `eq`.
//
//
// [SORT_COMPARISON_RULE]
// All the values are grouped into three categories:
// + "numeric" (number and numeric string)
// + "non-numeric-string" (string that excluding numeric string)
// + "others"
// "numeric" vs "numeric": values are ordered by number order.
// "non-numeric-string" vs "non-numeric-string": values are ordered by ES spec (#sec-abstract-relational-comparison).
// "others" vs "others": do not change order (always return 0).
// "numeric" vs "non-numeric-string": "non-numeric-string" is treated as "incomparable".
// "number" vs "others": "others" is treated as "incomparable".
// "non-numeric-string" vs "others": "others" is treated as "incomparable".
// "incomparable" will be seen as -Infinity or Infinity (depends on the settings).
// MEMO:
//   Non-numeric string sort makes sense when we need to put the items with the same tag together.
//   But if we support string sort, we still need to avoid the misleading like `'2' > '12'`,
//   So we treat "numeric-string" sorted by number order rather than string comparison.
//
//
// [CHECK_LIST_OF_THE_RULE_DESIGN]
// + Do not support string comparison until required. And also need to
//   avoid the misleading of "2" > "12".
// + Should avoid the misleading case:
//   `" 22 " gte "22"` is `true` but `" 22 " eq "22"` is `false`.
// + JS bad case should be avoided: null <= 0, [] <= 0, ' ' <= 0, ...
// + Only "numeric" can be converted to comparable number, otherwise converted to NaN.
//   See `util/number.ts#numericToNumber`.

/// @return If `op` is not `RelationalOperator`, return null. An error if the operator can not have this value.
pub fn createFilterComparator(op: &str, rval: &Value) -> Result<Option<Box<dyn FilterComparator>>, String> {
    let opFn: fn(&f64, &f64) -> bool = match op {
        "eq" | "ne" => return Ok(Some(Box::new(FilterEqualityComparator::new(op == "eq", rval)))),
        "lt" => f64::lt,
        "lte" => f64::le,
        "gt" => f64::gt,
        "gte" => f64::ge,
        _ => return Ok(None),
    };
    Ok(Some(Box::new(FilterOrderComparator::new(opFn, rval)?)))
}

// --------- END: Data transformattion filters ---------

// --------- START: Data store sanitization filters ---------
// (simple and performance sensitive)

/// g: greater than, ge: greater equal, l: less than, le: less equal
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DataSanitizationFilter {
    pub g: f64,
    pub ge: f64,
    pub l: f64,
    pub le: f64,
}

impl Default for DataSanitizationFilter {
    fn default() -> Self {
        DataSanitizationFilter { g: -f64::INFINITY, ge: -f64::INFINITY, l: f64::INFINITY, le: f64::INFINITY }
    }
}

impl DataSanitizationFilter {
    pub fn passes(&self, value: f64) -> bool {
        value > self.g && value >= self.ge && value < self.l && value <= self.le
    }
}

// --------- END: Data store sanitization filters ---------

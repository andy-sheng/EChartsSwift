// Ported from echarts/src/data/helper/dataValueHelper.ts — keep in sync with upstream
// TODO: the raw value parsers and the filter and sort comparators are only used by the dataset transforms.

use jsvalue::Value;

use crate::util::number::parseDate;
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

pub struct SortOrderComparator {
    _incomparable: f64,
    _resultLT: f64,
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
            _resultLT: if isDesc { 1.0 } else { -1.0 },
            _incomparable: if incomparable == "min" { -f64::INFINITY } else { f64::INFINITY },
        }
    }

    // See [SORT_COMPARISON_RULE].
    // Performance sensitive.
    pub fn evaluate(&self, lval: &Value, rval: &Value) -> std::cmp::Ordering {
        let mut lvalFloat = crate::util::number::numericToNumber(lval);
        let mut rvalFloat = crate::util::number::numericToNumber(rval);
        let lvalNotNumeric = lvalFloat.is_nan();
        let rvalNotNumeric = rvalFloat.is_nan();
        if lvalNotNumeric {
            lvalFloat = self._incomparable;
        }
        if rvalNotNumeric {
            rvalFloat = self._incomparable;
        }
        if lvalNotNumeric && rvalNotNumeric {
            // (Upstream compares the values as strings when both are strings, and as `0` when only one is.)
            if let (Value::Str(lval), Value::Str(rval)) = (lval, rval) {
                let less = if self._resultLT < 0.0 { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater };
                return match lval.cmp(rval) {
                    std::cmp::Ordering::Less => less,
                    std::cmp::Ordering::Greater => less.reverse(),
                    std::cmp::Ordering::Equal => std::cmp::Ordering::Equal,
                };
            }
            if matches!(lval, Value::Str(_)) != matches!(rval, Value::Str(_)) {
                return std::cmp::Ordering::Equal;
            }
        }
        let result = if lvalFloat < rvalFloat {
            self._resultLT
        } else if lvalFloat > rvalFloat {
            -self._resultLT
        } else {
            0.0
        };
        if result < 0.0 {
            std::cmp::Ordering::Less
        } else if result > 0.0 {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    }
}

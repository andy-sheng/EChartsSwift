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

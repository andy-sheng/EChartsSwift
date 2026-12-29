// Ported from echarts/src/util/conditionalExpression.ts — keep in sync with upstream

use jsvalue::Value;

use super::log::makePrintable;
use super::regExp::RegExp;
use crate::data::helper::dataValueHelper::{createFilterComparator, getRawValueParser, FilterComparator, RawValueParser};

// PENDING:
// (1) Support more parser like: `parser: 'trim'`, `parser: 'lowerCase'`, `parser: 'year'`, `parser: 'dayOfWeek'`?
// (2) Support piped parser?
// (3) Support callback parser or callback condition?
// (4) At present do not support string expression yet but only structured expression.

// The structured expression considered:
// (1) Literal simplicity
// (2) Semantic displayed clearly
//
// Semantic supports:
// (1) relational expression
// (2) logical expression
//
// For example:
// ```text
// {
//     and: [{
//         or: [{
//             dimension: 'Year', gt: 2012, lt: 2019
//         }, {
//             dimension: 'Year', '>': 2002, '<=': 2009
//         }]
//     }, {
//         dimension: 'Product', eq: 'Tofu'
//     }]
// }
//
// { dimension: 'Product', eq: 'Tofu' }
//
// {
//     or: [
//         { dimension: 'Product', value: 'Tofu' },
//         { dimension: 'Product', value: 'Biscuit' }
//     ]
// }
//
// {
//     and: [true]
// }
// ```
//
// [PARSER]
// In an relation expression object, we can specify some built-in parsers:
// ```text
// // Trim if string
// {
//     parser: 'trim',
//     eq: 'Flowers'
// }
// // Parse as time and enable arithmetic relation comparison.
// {
//     parser: 'time',
//     lt: '2012-12-12'
// }
// // Normalize number-like string and make '-' to Null.
// {
//     parser: 'time',
//     lt: '2012-12-12'
// }
// // Normalize to number:
// // + number-like string (like '  123  ') can be converted to a number.
// // + where null/undefined or other string will be converted to NaN.
// {
//     parser: 'number',
//     eq: 2011
// }
// // RegExp, include the feature in SQL: `like '%xxx%'`.
// {
//     reg: /^asdf$/
// }
// {
//     reg: '^asdf$' // Serializable reg exp, will be `new RegExp(...)`
// }
// ```
//
//
// [EMPTY_RULE]
// (1) If a relational expression set value as `null`/`undefined` like:
// `{ dimension: 'Product', lt: undefined }`,
// The result will be `false` rather than `true`.
// Consider the case like "filter condition", return all result when null/undefined
// is probably not expected and even dangours.
// (2) If a relational expression has no operator like:
// `{ dimension: 'Product' }`,
// An error will be thrown. Because it is probably a mistake.
// (3) If a logical expression has no children like
// `{ and: undefined }` or `{ and: [] }`,
// An error will be thrown. Because it is probably an mistake.
// (4) If intending have a condition that always `true` or always `false`,
// Use `true` or `flase`.
// The entire condition can be `true`/`false`,
// or also can be `{ and: [true] }`, `{ or: [false] }`

// --------------------------------------------------
// --- Relational Expression --------------------------
// --------------------------------------------------

fn RELATIONAL_EXPRESSION_OP_ALIAS_MAP(keyRaw: &str) -> &str {
    match keyRaw {
        "value" => "eq",

        // PENDING: not good for literal semantic?
        "<" => "lt",
        "<=" => "lte",
        ">" => "gt",
        ">=" => "gte",
        "=" => "eq",
        "!=" => "ne",
        "<>" => "ne",

        // Might be misleading for sake of the difference between '==' and '===',
        // so don't support them.
        // '==': 'eq',
        // '===': 'seq',
        // '!==': 'sne'

        // PENDING: Whether support some common alias "ge", "le", "neq"?
        // ge: 'gte',
        // le: 'lte',
        // neq: 'ne',
        op => op,
    }
}

struct RegExpEvaluator {
    _condVal: RegExp,
}

impl RegExpEvaluator {
    /// Support condVal: RegExp | string. A RegExp is an object with its members `source` and `flags` here.
    fn new(rVal: &Value) -> Result<RegExpEvaluator, String> {
        let condValue = match (rVal, rVal.get("source")) {
            (Value::Str(source), _) => RegExp::new(source, ""),
            (_, Value::Str(source)) => RegExp::new(source, rVal.get("flags").as_str().unwrap_or("")),
            _ => Err(makePrintable(&["Illegal regexp".into(), rVal.clone(), "in".into()])),
        };
        Ok(RegExpEvaluator { _condVal: condValue? })
    }
}

impl FilterComparator for RegExpEvaluator {
    /// (upstream means to test only strings and numbers, but it tests any value.)
    fn evaluate(&self, lVal: &Value) -> bool {
        self._condVal.test(&lVal.to_js_string())
    }
}

// -----------------------------------------------------
// --- Conditional Expression --------------------------
// -----------------------------------------------------

/// `ValueGetterParam` is the result of `prepareGetValue`.
///
/// upstream: `ConstConditionInternal`, `AndConditionInternal`, `OrConditionInternal`, `NotConditionInternal` and
/// `RelationalConditionInternal`
enum ParsedConditionInternal<ValueGetterParam> {
    Const(bool),
    And(Vec<ParsedConditionInternal<ValueGetterParam>>),
    Or(Vec<ParsedConditionInternal<ValueGetterParam>>),
    Not(Box<ParsedConditionInternal<ValueGetterParam>>),
    Relational {
        valueGetterParam: ValueGetterParam,
        valueParser: Option<RawValueParser>,
        subCondList: Vec<Box<dyn FilterComparator>>,
    },
}

impl<ValueGetterParam> ParsedConditionInternal<ValueGetterParam> {
    fn evaluate(&self, getValue: &dyn Fn(&ValueGetterParam) -> Value) -> bool {
        match self {
            ParsedConditionInternal::Const(value) => *value,
            ParsedConditionInternal::And(children) => children.iter().all(|child| child.evaluate(getValue)),
            ParsedConditionInternal::Or(children) => children.iter().any(|child| child.evaluate(getValue)),
            ParsedConditionInternal::Not(child) => !child.evaluate(getValue),
            ParsedConditionInternal::Relational { valueGetterParam, valueParser, subCondList } => {
                let tarValRaw = getValue(valueGetterParam);
                let tarVal = valueParser.map_or(tarValRaw.clone(), |valueParser| valueParser(&tarValRaw));

                // Relational cond follow "and" logic internally.
                subCondList.iter().all(|subCond| subCond.evaluate(&tarVal))
            }
        }
    }
}

/// What a relational expression has besides its operators
pub struct ConditionalGetters<'a, ValueGetterParam> {
    pub prepareGetValue: &'a dyn Fn(&Value) -> Result<ValueGetterParam, String>,
    pub valueGetterAttrMap: &'a [&'a str],
}

type Parsed<ValueGetterParam> = Result<ParsedConditionInternal<ValueGetterParam>, String>;

fn parseOption<P>(exprOption: &Value, getters: &ConditionalGetters<P>) -> Parsed<P> {
    if let Some(value) = exprOption.as_bool() {
        return Ok(ParsedConditionInternal::Const(value));
    }

    if !isObjectNotArray(exprOption) {
        return Err(makePrintable(&["Illegal config. Expect a plain object but actually".into(), exprOption.clone()]));
    }

    if exprOption.get("and").truthy() {
        return parseAndOrOption("and", exprOption, getters);
    } else if exprOption.get("or").truthy() {
        return parseAndOrOption("or", exprOption, getters);
    } else if exprOption.get("not").truthy() {
        return parseNotOption(exprOption, getters);
    }

    parseRelationalOption(exprOption, getters)
}

fn parseAndOrOption<P>(op: &str, exprOption: &Value, getters: &ConditionalGetters<P>) -> Parsed<P> {
    let subOptionArr = exprOption.get(op).as_array().unwrap_or(&[]);
    if subOptionArr.is_empty() {
        let hint = format!("\"and\"/\"or\" condition should only be `{op}: [...]` and must not be empty array.");
        return Err(makePrintable(&[hint.into(), "Illegal condition:".into(), exprOption.clone()]));
    }
    let children: Result<Vec<_>, _> = subOptionArr.iter().map(|subOption| parseOption(subOption, getters)).collect();
    Ok(if op == "and" { ParsedConditionInternal::And(children?) } else { ParsedConditionInternal::Or(children?) })
}

fn parseNotOption<P>(exprOption: &Value, getters: &ConditionalGetters<P>) -> Parsed<P> {
    let subOption = exprOption.get("not");
    if !isObjectNotArray(subOption) {
        let hint = "\"not\" condition should only be `not: {}`.";
        return Err(makePrintable(&[hint.into(), "Illegal condition:".into(), exprOption.clone()]));
    }
    Ok(ParsedConditionInternal::Not(Box::new(parseOption(subOption, getters)?)))
}

fn parseRelationalOption<P>(exprOption: &Value, getters: &ConditionalGetters<P>) -> Parsed<P> {
    let valueGetterParam = (getters.prepareGetValue)(exprOption)?;

    let mut subCondList: Vec<Box<dyn FilterComparator>> = Vec::new();

    let valueParser = exprOption.get("parser").as_str().and_then(getRawValueParser);

    for (keyRaw, condValueRaw) in exprOption.as_object().into_iter().flat_map(|exprOption| exprOption.iter()) {
        if keyRaw == "parser" || getters.valueGetterAttrMap.contains(&&**keyRaw) {
            continue;
        }

        let op = RELATIONAL_EXPRESSION_OP_ALIAS_MAP(keyRaw);
        let condValueParsed = valueParser.map_or(condValueRaw.clone(), |valueParser| valueParser(condValueRaw));
        subCondList.push(match createFilterComparator(op, &condValueParsed)? {
            Some(evaluator) => evaluator,
            None if op == "reg" => Box::new(RegExpEvaluator::new(&condValueParsed)?),
            None => {
                let hint = format!("Illegal relational operation: \"{keyRaw}\" in condition:");
                return Err(makePrintable(&[hint.into(), exprOption.clone()]));
            }
        });
    }

    if subCondList.is_empty() {
        // No relational operator always disabled in case of dangers result.
        let hint = "Relational condition must have at least one operator.";
        return Err(makePrintable(&[hint.into(), "Illegal condition:".into(), exprOption.clone()]));
    }

    Ok(ParsedConditionInternal::Relational { valueGetterParam, valueParser, subCondList })
}

fn isObjectNotArray(val: &Value) -> bool {
    val.is_object()
}

pub struct ConditionalExpressionParsed<ValueGetterParam> {
    _cond: ParsedConditionInternal<ValueGetterParam>,
}

impl<ValueGetterParam> ConditionalExpressionParsed<ValueGetterParam> {
    /// `getValue` gives the value to compare for the result of `prepareGetValue`.
    ///
    /// (upstream: a member of `ConditionalGetters`, which finds the item in the closure)
    pub fn evaluate(&self, getValue: &dyn Fn(&ValueGetterParam) -> Value) -> bool {
        self._cond.evaluate(getValue)
    }
}

/// An error if the expression is not valid
pub fn parseConditionalExpression<ValueGetterParam>(
    exprOption: &Value,
    getters: &ConditionalGetters<ValueGetterParam>,
) -> Result<ConditionalExpressionParsed<ValueGetterParam>, String> {
    Ok(ConditionalExpressionParsed { _cond: parseOption(exprOption, getters)? })
}

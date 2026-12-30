// Ported from echarts/src/component/transform/sortTransform.ts — keep in sync with upstream

use std::cmp::Ordering;

use jsvalue::{obj, Value};
use zrender::core::jsMath;

use crate::data::helper::dataValueHelper::{getRawValueParser, RawValueParser, SortOrderComparator};
use crate::data::helper::transform::ExternalDataTransformParam;
use crate::util::log::makePrintable;
use crate::util::model::normalizeToArray;
use crate::util::types::SourceFormat;

// @usage
//
// ```js
// transform: {
//     type: 'sort',
//     config: { dimension: 'score', order: 'asc' }
// }
// transform: {
//     type: 'sort',
//     config: [
//         { dimension: 1, order: 'asc' },
//         { dimension: 'age', order: 'desc' }
//     ]
// }
// ```

// PENDING: whether support { dimension: 'score', order: 'asc' } ?

const sampleLog: &str = "Valid config is like: { dimension: \"age\", order: \"asc\" } \
    or [{ dimension: \"age\", order: \"asc\"], { dimension: \"date\", order: \"desc\" }]";

struct OrderDef {
    dimIdx: usize,
    parser: Option<RawValueParser>,
    comparator: SortOrderComparator,
}

pub(super) fn sortTransform(params: &ExternalDataTransformParam) -> Result<Value, String> {
    let upstream = params.upstream();

    // Normalize
    let orderExprList = normalizeToArray(&params.config);

    if orderExprList.is_empty() {
        return Err("Empty `config` in sort transform.".into());
    }

    let mut orderDefList = Vec::new();
    for orderExpr in &orderExprList {
        let dimLoose = orderExpr.get("dimension");
        let order = orderExpr.get("order");
        let parserName = orderExpr.get("parser");
        // The meansing of "incomparable": see [SORT_COMPARISON_RULE]
        // in `data/helper/dataValueHelper.ts`
        let incomparable = orderExpr.get("incomparable");

        if dimLoose.is_nullish() {
            return Err(format!("Sort transform config must has \"dimension\" specified.{sampleLog}"));
        }

        let Some(order) = order.as_str().filter(|order| matches!(*order, "asc" | "desc")) else {
            return Err(format!("Sort transform config must has \"order\" specified.{sampleLog}"));
        };

        if incomparable.truthy() && !incomparable.is("min") && !incomparable.is("max") {
            let incomparable = incomparable.to_js_string();
            return Err(format!("incomparable must be \"min\" or \"max\" rather than \"{incomparable}\"."));
        }

        let Some(dimInfo) = upstream.getDimensionInfo(dimLoose) else {
            return Err(makePrintable(&[
                format!("Can not find dimension info via: {}.\n", dimLoose.to_js_string()).into(),
                "Existing dimensions: ".into(),
                upstream.cloneAllDimensionInfo(),
                ".\n".into(),
                "Illegal config:".into(),
                orderExpr.clone(),
                ".\n".into(),
            ]));
        };

        let parser = parserName.as_str().and_then(getRawValueParser);
        if parserName.truthy() && parser.is_none() {
            let hint = format!("Invalid parser name {}.\n", parserName.to_js_string());
            return Err(makePrintable(&[hint.into(), "Illegal config:".into(), orderExpr.clone(), ".\n".into()]));
        }

        let comparator = SortOrderComparator::new(order, incomparable.as_str().filter(|name| !name.is_empty()));
        orderDefList.push(OrderDef { dimIdx: dimInfo.index, parser, comparator });
    }

    // TODO: support it?
    let sourceFormat = upstream.sourceFormat();
    if !matches!(sourceFormat, SourceFormat::ArrayRows | SourceFormat::ObjectRows) {
        return Err(format!("sourceFormat \"{}\" is not supported yet", sourceFormat.as_str()));
    }

    // Other upstream format are all array.
    let mut resultData: Vec<Value> = (0..upstream.count()).map(|i| upstream.getRawDataItem(i)).collect();

    jsMath::sort(&mut resultData, |item0, item1| {
        for orderDef in &orderDefList {
            let mut val0 = upstream.retrieveValueFromItem(item0, orderDef.dimIdx);
            let mut val1 = upstream.retrieveValueFromItem(item1, orderDef.dimIdx);
            if let Some(parser) = orderDef.parser {
                val0 = parser(&val0);
                val1 = parser(&val1);
            }
            match orderDef.comparator.evaluate(&val0, &val1) {
                Ordering::Less => return -1.0,
                Ordering::Greater => return 1.0,
                Ordering::Equal => {}
            }
        }
        0.0
    });

    Ok(obj! { data: resultData }.into())
}

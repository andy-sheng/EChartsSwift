// Ported from echarts/src/component/transform/filterTransform.ts — keep in sync with upstream

use jsvalue::{obj, Value};

use crate::data::helper::transform::ExternalDataTransformParam;
use crate::util::conditionalExpression::{parseConditionalExpression, ConditionalGetters};
use crate::util::log::makePrintable;

// PENDING: enhance to filter by index rather than create new data
pub(super) fn filterTransform(params: &ExternalDataTransformParam) -> Result<Value, String> {
    // [Caveat] Fail-Fast:
    // Do not return the whole dataset unless user config indicates it explicitly.
    // For example, if no condition is specified by mistake, returning an empty result
    // is better than returning the entire raw source for the user to find the mistake.

    let upstream = params.upstream();

    let prepareGetValue = |exprOption: &Value| {
        let dimLoose = exprOption.get("dimension");
        if exprOption.as_object().is_none_or(|exprOption| !exprOption.contains_key("dimension")) {
            let hint = "Relation condition must has prop \"dimension\" specified.";
            return Err(makePrintable(&[hint.into(), "Illegal condition:".into(), exprOption.clone()]));
        }

        upstream.getDimensionInfo(dimLoose).map(|dimInfo| dimInfo.index).ok_or_else(|| {
            makePrintable(&[
                format!("Can not find dimension info via: {}.\n", dimLoose.to_js_string()).into(),
                "Existing dimensions: ".into(),
                upstream.cloneAllDimensionInfo(),
                ".\n".into(),
                "Illegal condition:".into(),
                exprOption.clone(),
                ".\n".into(),
            ])
        })
    };
    let getters = ConditionalGetters { valueGetterAttrMap: &["dimension"], prepareGetValue: &prepareGetValue };
    let condition = parseConditionalExpression(&params.config, &getters)?;

    let mut resultData = Vec::new();
    for i in 0..upstream.count() {
        let rawItem = upstream.getRawDataItem(i);
        if condition.evaluate(&|dimIdx| upstream.retrieveValueFromItem(&rawItem, *dimIdx)) {
            resultData.push(rawItem);
        }
    }

    Ok(obj! { data: resultData }.into())
}

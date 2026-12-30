// Ported from echarts/src/util/ECEventProcessor.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::EventProcessor;
use zrender::El;

use crate::model::{parseClassType, ComponentModel};
use crate::view::View;

pub struct EventInfo {
    pub targetEl: Option<El>,
    pub packedEvent: Value,
    pub model: Option<Rc<ComponentModel>>,
    pub view: Option<Rc<View>>,
}

/// Usage of query:
/// `chart.on('click', query, handler);`
/// The `query` can be:
/// + The component type query string, only `mainType` or `mainType.subType`,
///   like: 'xAxis', 'series', 'xAxis.category' or 'series.line'.
/// + The component query object, like:
///   `{seriesIndex: 2}`, `{seriesName: 'xx'}`, `{seriesId: 'some'}`,
///   `{xAxisIndex: 2}`, `{xAxisName: 'xx'}`, `{xAxisId: 'some'}`.
/// + The data query object, like:
///   `{dataIndex: 123}`, `{dataType: 'link'}`, `{name: 'some'}`.
/// + The other query object (cmponent customized query), like:
///   `{element: 'some'}` (only available in custom series).
///
/// Caveat: If a prop in the `query` object is `null/undefined`, it is the
/// same as there is no such prop in the `query` object.
#[derive(Default)]
pub struct ECEventProcessor {
    // These info required: targetEl, packedEvent, model, view
    pub eventInfo: RefCell<Option<Rc<EventInfo>>>,
}

fn check(query: &Value, prop: &str, host: impl FnOnce() -> Value) -> bool {
    query.get(prop).is_nullish() || host().strict_eq(query.get(prop))
}

impl EventProcessor for ECEventProcessor {
    fn normalizeQuery(&self, query: Value) -> Value {
        let mut cptQuery = Object::new();
        let mut dataQuery = Object::new();
        let mut otherQuery = Object::new();

        // `query` is `mainType` or `mainType.subType` of component.
        if let Some(query) = query.as_str() {
            let (main, sub) = parseClassType(query);
            // `.main` and `.sub` may be ''.
            let orNull = |type_: &str| if type_.is_empty() { Value::Null } else { Value::str(type_) };
            cptQuery.set("mainType", orNull(main));
            cptQuery.set("subType", orNull(sub));
        }
        // `query` is an object, convert to {mainType, index, name, id}.
        else {
            // `xxxIndex`, `xxxName`, `xxxId`, `name`, `dataIndex`, `dataType` is reserved,
            // can not be used in `compomentModel.filterForExposedEvent`.
            for (key, val) in query.as_object().into_iter().flat_map(Object::iter) {
                let mut reserved = false;
                for (propSuffix, prop) in [("Index", "index"), ("Name", "name"), ("Id", "id")] {
                    // Consider `dataIndex`.
                    let mainType = key.strip_suffix(propSuffix).filter(|type_| !type_.is_empty() && *type_ != "data");
                    if let Some(mainType) = mainType {
                        cptQuery.set("mainType", Str::new(mainType));
                        cptQuery.set(prop, val.clone());
                        reserved = true;
                    }
                }
                if matches!(&**key, "name" | "dataIndex" | "dataType") {
                    dataQuery.set(key.clone(), val.clone());
                    reserved = true;
                }
                if !reserved {
                    otherQuery.set(key.clone(), val.clone());
                }
            }
        }

        obj! { cptQuery: cptQuery, dataQuery: dataQuery, otherQuery: otherQuery }.into()
    }

    fn filter(&self, eventType: &str, query: &Value) -> bool {
        // They should be assigned before each trigger call.
        let Some(eventInfo) = self.eventInfo.borrow().clone() else { return true };

        // For event like 'globalout'.
        let (Some(model), Some(view)) = (&eventInfo.model, &eventInfo.view) else { return true };

        let packedEvent = &eventInfo.packedEvent;
        let cptQuery = query.get("cptQuery");
        let dataQuery = query.get("dataQuery");

        check(cptQuery, "mainType", || model.mainType.clone().into())
            && check(cptQuery, "subType", || model.subType.clone().into())
            && check(cptQuery, "index", || model.componentIndex.into())
            && check(cptQuery, "name", || model.name().into())
            && check(cptQuery, "id", || model.id.clone().into())
            && ["name", "dataIndex", "dataType"]
                .iter()
                .all(|prop| check(dataQuery, prop, || packedEvent.get(prop).clone()))
            && view.hooks.filterForExposedEvent(
                view,
                eventType,
                query.get("otherQuery"),
                eventInfo.targetEl.as_ref(),
                packedEvent,
            )
    }

    fn afterTrigger(&self, _eventType: &str) {
        // Make sure the eventInfo won't be used in next trigger.
        self.eventInfo.take();
    }
}

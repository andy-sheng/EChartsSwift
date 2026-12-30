// Ported from echarts/src/core/echarts.ts (the registration of actions) — keep in sync with upstream

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::{Object, Str, Value};

use super::Api;
use crate::model::GlobalModel;

/// The event of an action can be specified by returning it.
pub type ActionHandler = Rc<dyn Fn(&Value, &Rc<GlobalModel>, &Api) -> Option<Object>>;

/// What the actions have returned, the payload → the content of the event
pub type RefineEvent = fn(&[Object], &Value, &Rc<GlobalModel>, &Api) -> Object;

/// [CAVEAT - `refineEvent`]
/// By default an event is what the action returns, or a copy of its payload, and it can be dispatched again as an
/// action in the connected charts. With `refineEvent` users get another event, and the copy is only for `connect`.
pub struct ActionInfo {
    // action type
    pub type_: Str,
    // public event type. If not provided, use `type` by default.
    pub event: Option<&'static str>,
    /// update method: `update` by default, `none`, or a method of the views as `mainType:method`,
    /// `mainType.subType:method` or `:method`
    pub update: &'static str,
    // `action` handler.
    pub action: ActionHandler,
    // `refineEvent` is intended for create a refined event.
    pub refineEvent: Option<RefineEvent>,
    // When `refineEvent` is provided, still publish the auto generated "non-refined event" to users.
    pub publishNonRefinedEvent: bool,
}

impl ActionInfo {
    pub fn new(
        type_: impl Into<Str>,
        action: impl Fn(&Value, &Rc<GlobalModel>, &Api) -> Option<Object> + 'static,
    ) -> ActionInfo {
        ActionInfo {
            type_: type_.into(),
            event: None,
            update: "update",
            action: Rc::new(action),
            refineEvent: None,
            publishNonRefinedEvent: false,
        }
    }

    pub fn event(mut self, event: &'static str) -> ActionInfo {
        self.event = Some(event);
        self
    }

    pub fn update(mut self, update: &'static str) -> ActionInfo {
        self.update = update;
        self
    }

    pub fn refineEvent(mut self, refineEvent: RefineEvent, publishNonRefinedEvent: bool) -> ActionInfo {
        self.refineEvent = Some(refineEvent);
        self.publishNonRefinedEvent = publishNonRefinedEvent;
        self
    }
}

pub(super) struct ActionInfoParsed {
    pub nonRefinedEventType: Str,
    pub refinedEventType: Str,
    pub update: &'static str,
    pub action: ActionHandler,
    pub refineEvent: Option<RefineEvent>,
}

#[derive(Default)]
struct Registry {
    actions: HashMap<Str, Rc<ActionInfoParsed>>,
    /// Map event type to action type for reproducing action from event for `connect`.
    connectionEventRevertMap: Vec<(Str, Str)>,
    /// To remove duplication.
    publicEventTypeMap: Vec<Str>,
}

thread_local! {
    static registry: RefCell<Registry> = RefCell::default();
}

/// Support calling `registerAction` multiple times with the same action
/// type; subsequent calls have no effect.
pub fn registerAction(actionInfo: ActionInfo) {
    let actionType = actionInfo.type_;
    // Event type should be all lowercase
    let publicEventType = Str::from(actionInfo.event.unwrap_or(&actionType).to_lowercase());
    // See comments on {ActionInfo} for the reason.
    let nonRefinedEventType = match actionInfo.refineEvent {
        Some(_) => Str::from(actionType.to_lowercase()),
        None => publicEventType.clone(),
    };

    registry.with_borrow_mut(|all| {
        if all.actions.contains_key(&actionType) {
            return;
        }

        let mut publish = |eventType: &Str| {
            if !all.publicEventTypeMap.contains(eventType) {
                all.publicEventTypeMap.push(eventType.clone());
            }
        };
        publish(&publicEventType);
        if actionInfo.publishNonRefinedEvent {
            publish(&nonRefinedEventType);
        }

        all.connectionEventRevertMap.retain(|(eventType, _)| *eventType != nonRefinedEventType);
        all.connectionEventRevertMap.push((nonRefinedEventType.clone(), actionType.clone()));

        let parsed = ActionInfoParsed {
            nonRefinedEventType,
            refinedEventType: publicEventType,
            update: actionInfo.update,
            action: actionInfo.action,
            refineEvent: actionInfo.refineEvent,
        };
        all.actions.insert(actionType, Rc::new(parsed));
    });
}

pub(super) fn getAction(actionType: &str) -> Option<Rc<ActionInfoParsed>> {
    registry.with_borrow(|all| all.actions.get(actionType).cloned())
}

pub(super) fn publicEventTypes() -> Vec<Str> {
    registry.with_borrow(|all| all.publicEventTypeMap.clone())
}

pub(super) fn connectionEventTypes() -> Vec<(Str, Str)> {
    registry.with_borrow(|all| all.connectionEventRevertMap.clone())
}

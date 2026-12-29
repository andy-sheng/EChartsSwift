// Ported from zrender/src/core/Eventful.ts — keep in sync with upstream
//! Event Mixin

use jsvalue::{Str, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// What `on` returns, to take the handler away again. upstream compares the functions, which Rust cannot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandlerId(u64);

struct EventHandler<E> {
    event: Str,
    id: HandlerId,
    h: Rc<dyn Fn(&E)>,
    query: Value,
    // Do not publish this feature util it is proved that it makes sense.
    callAtLast: bool,
}

impl<E> Clone for EventHandler<E> {
    fn clone(&self) -> Self {
        EventHandler {
            event: self.event.clone(),
            id: self.id,
            h: self.h.clone(),
            query: self.query.clone(),
            callAtLast: self.callAtLast,
        }
    }
}

/// The functions are only used if they are not default.
pub trait EventProcessor {
    fn normalizeQuery(&self, query: Value) -> Value {
        query
    }
    fn filter(&self, _eventType: &str, _query: &Value) -> bool {
        true
    }
    fn afterTrigger(&self, _eventType: &str) {}
}

/// `E` is what the handlers get.
// TODO: `triggerWithContext`, whose context a closure of Rust does not need.
pub struct Eventful<E> {
    /// The handlers of all events. There are only a few.
    _handlers: RefCell<Vec<EventHandler<E>>>,
    _nextId: Cell<u64>,
    _eventProcessor: RefCell<Option<Rc<dyn EventProcessor>>>,
}

impl<E> Default for Eventful<E> {
    fn default() -> Self {
        Eventful { _handlers: RefCell::default(), _nextId: Cell::new(1), _eventProcessor: RefCell::new(None) }
    }
}

impl<E> Eventful<E> {
    pub fn setEventProcessor(&self, eventProcessor: Rc<dyn EventProcessor>) {
        *self._eventProcessor.borrow_mut() = Some(eventProcessor);
    }

    /// Bind event handler.
    pub fn on(&self, event: impl Into<Str>, handler: impl Fn(&E) + 'static) -> HandlerId {
        self.onQuery(event, Value::Undefined, handler)
    }

    /// Bind event handler. `query`: Condition used on event filter.
    pub fn onQuery(&self, event: impl Into<Str>, query: Value, handler: impl Fn(&E) + 'static) -> HandlerId {
        self._on(event.into(), query, Rc::new(handler), false)
    }

    /// Bind an event handler that is called after all others of this event.
    ///
    /// upstream: `handler.zrEventfulCallAtLast = true`
    pub fn onAtLast(&self, event: impl Into<Str>, handler: impl Fn(&E) + 'static) -> HandlerId {
        self._on(event.into(), Value::Undefined, Rc::new(handler), true)
    }

    fn _on(&self, event: Str, mut query: Value, h: Rc<dyn Fn(&E)>, callAtLast: bool) -> HandlerId {
        let eventProcessor = self._eventProcessor.borrow().clone();
        if let (false, Some(processor)) = (query.is_nullish(), eventProcessor) {
            query = processor.normalizeQuery(query);
        }
        let id = HandlerId(self._nextId.replace(self._nextId.get() + 1));
        let mut handlers = self._handlers.borrow_mut();
        let last = handlers.iter().rposition(|h| h.event == event).filter(|last| handlers[*last].callAtLast);
        let index = last.unwrap_or(handlers.len());
        handlers.insert(index, EventHandler { event, id, h, query, callAtLast });
        id
    }

    /// Whether any handler has bound.
    pub fn isSilent(&self, eventName: &str) -> bool {
        !self._handlers.borrow().iter().any(|h| h.event == *eventName)
    }

    /// Unbind a event
    ///
    /// `eventType`: The event type to remove. If not specified, all the event handlers are removed.
    /// `handler`: If not specified, all the handlers of `eventType` are removed.
    pub fn off(&self, eventType: Option<&str>, handler: Option<HandlerId>) {
        self._handlers.borrow_mut().retain(|h| {
            eventType.is_some_and(|event| h.event != *event) || handler.is_some_and(|handler| h.id != handler)
        });
    }

    /// Dispatch a event
    pub fn trigger(&self, eventType: &str, event: &E) {
        // A copy: a handler may add or remove handlers.
        let handlers: Vec<_> = self._handlers.borrow().iter().filter(|h| h.event == *eventType).cloned().collect();
        let eventProcessor = self._eventProcessor.borrow().clone();
        for hItem in handlers {
            if let (Some(processor), false) = (&eventProcessor, hItem.query.is_nullish()) {
                if !processor.filter(eventType, &hItem.query) {
                    continue;
                }
            }
            (hItem.h)(event);
        }
        if let Some(processor) = eventProcessor {
            processor.afterTrigger(eventType);
        }
    }
}

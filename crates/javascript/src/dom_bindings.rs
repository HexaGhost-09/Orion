//! Safe DOM bindings connecting JavaScript `window` and `document` to Orion's [`Document`].

use std::cell::{Ref, RefCell, RefMut};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use boa_engine::object::builtins::JsArray;
use boa_engine::object::ObjectInitializer;
use boa_engine::property::Attribute;
use boa_engine::{
    js_string, Context, JsArgs, JsNativeError, JsObject, JsResult, JsSymbol, JsValue,
    NativeFunction,
};
use dom::{Document, DomEvent, EventRegistry, EventTargetId, Node, NodeId};
use logging::Logger;

use crate::events::{attach_event_target_methods, register_event_constructor};
use crate::scheduler::{TaskScheduler, TimerId};

#[derive(Debug, Clone)]
pub(crate) struct TimerCallback {
    pub(crate) function: JsObject,
    pub(crate) args: Vec<JsValue>,
    pub(crate) repeating: bool,
}

/// Host-defined state bound to a [`crate::JsRuntime`] without exposing Boa types.
#[derive(Debug, Clone)]
pub(crate) struct HostState {
    document: Rc<RefCell<Document>>,
    logger: Logger,
    events: Rc<RefCell<EventRegistry<JsObject>>>,
    event_objects: Rc<RefCell<HashMap<u64, Rc<RefCell<DomEvent>>>>>,
    next_event_id: Rc<RefCell<u64>>,
    event_id_symbol: JsSymbol,
    roots_symbol: JsSymbol,
    element_cache: Rc<RefCell<HashMap<usize, JsObject>>>,
    scheduler: Rc<RefCell<TaskScheduler>>,
    timer_callbacks: Rc<RefCell<HashMap<TimerId, TimerCallback>>>,
}

impl HostState {
    pub(crate) fn new(document: Rc<RefCell<Document>>, logger: Logger) -> Self {
        Self {
            document,
            logger,
            events: Rc::new(RefCell::new(EventRegistry::new())),
            event_objects: Rc::new(RefCell::new(HashMap::new())),
            next_event_id: Rc::new(RefCell::new(1)),
            event_id_symbol: JsSymbol::new(Some(js_string!("orion.eventId")))
                .expect("symbol creation should succeed"),
            roots_symbol: JsSymbol::new(Some(js_string!("orion.gcRoots")))
                .expect("symbol creation should succeed"),
            element_cache: Rc::new(RefCell::new(HashMap::new())),
            scheduler: Rc::new(RefCell::new(TaskScheduler::new())),
            timer_callbacks: Rc::new(RefCell::new(HashMap::new())),
        }
    }

    pub(crate) fn document(&self) -> Ref<'_, Document> {
        self.document.borrow()
    }

    pub(crate) fn document_mut(&self) -> RefMut<'_, Document> {
        self.document.borrow_mut()
    }

    pub(crate) fn logger(&self) -> &Logger {
        &self.logger
    }

    pub(crate) fn events(&self) -> Ref<'_, EventRegistry<JsObject>> {
        self.events.borrow()
    }

    pub(crate) fn events_mut(&self) -> RefMut<'_, EventRegistry<JsObject>> {
        self.events.borrow_mut()
    }

    pub(crate) fn event_id_symbol(&self) -> JsSymbol {
        self.event_id_symbol.clone()
    }

    pub(crate) fn register_event_object(&self, event: Rc<RefCell<DomEvent>>) -> u64 {
        let mut next = self.next_event_id.borrow_mut();
        let id = *next;
        *next += 1;
        self.event_objects.borrow_mut().insert(id, event);
        id
    }

    pub(crate) fn get_event_object(&self, id: u64) -> Option<Rc<RefCell<DomEvent>>> {
        self.event_objects.borrow().get(&id).cloned()
    }

    pub(crate) fn unregister_event_object(&self, id: u64) {
        self.event_objects.borrow_mut().remove(&id);
    }

    pub(crate) fn schedule_timer(
        &self,
        function: JsObject,
        args: Vec<JsValue>,
        delay: Duration,
        repeating: bool,
    ) -> Option<TimerId> {
        let id = if repeating {
            self.scheduler.borrow_mut().schedule_interval(delay)
        } else {
            self.scheduler.borrow_mut().schedule_timeout(delay)
        }?;
        self.timer_callbacks.borrow_mut().insert(
            id,
            TimerCallback {
                function,
                args,
                repeating,
            },
        );
        Some(id)
    }

    pub(crate) fn cancel_timer(&self, id: TimerId) {
        self.scheduler.borrow_mut().cancel(id);
        self.timer_callbacks.borrow_mut().remove(&id);
    }

    pub(crate) fn timer_callback(&self, id: TimerId) -> Option<TimerCallback> {
        self.timer_callbacks.borrow().get(&id).cloned()
    }

    pub(crate) fn remove_timer_callback(&self, id: TimerId) {
        self.timer_callbacks.borrow_mut().remove(&id);
    }

    pub(crate) fn take_ready_timers(&self, limit: usize) -> Vec<TimerId> {
        self.scheduler
            .borrow_mut()
            .take_ready(limit)
            .into_iter()
            .map(|task| task.id)
            .collect()
    }

    pub(crate) fn advance_timer_clock(&self, elapsed: Duration) {
        self.scheduler.borrow_mut().advance_by(elapsed);
    }

    pub(crate) fn pending_timer_count(&self) -> usize {
        self.scheduler.borrow().pending_count()
    }

    pub(crate) fn shutdown_timers(&self) {
        self.scheduler.borrow_mut().shutdown();
        self.timer_callbacks.borrow_mut().clear();
    }
}

pub(crate) fn root_js_object(runtime_id: u64, obj: &JsObject, context: &mut Context) {
    let sym = with_host_state(runtime_id, |host| host.roots_symbol.clone());
    if let Some(sym) = sym {
        if let Ok(roots_val) = context.global_object().get(sym, context) {
            if let Some(roots_obj) = roots_val.as_object() {
                if let Ok(arr) = JsArray::from_object(roots_obj.clone()) {
                    let _ = arr.push(obj.clone(), context);
                }
            }
        }
    }
}

thread_local! {
    static HOST_STATES: RefCell<HashMap<u64, HostState>> = RefCell::new(HashMap::new());
}

pub(crate) fn register_host_state(runtime_id: u64, state: HostState) {
    HOST_STATES.with(|map| {
        map.borrow_mut().insert(runtime_id, state);
    });
}

pub(crate) fn remove_host_state(runtime_id: u64) {
    HOST_STATES.with(|map| {
        map.borrow_mut().remove(&runtime_id);
    });
}

pub(crate) fn with_host_state<R>(runtime_id: u64, f: impl FnOnce(&HostState) -> R) -> Option<R> {
    let state = HOST_STATES.with(|map| map.borrow().get(&runtime_id).cloned());
    state.as_ref().map(f)
}

fn node_id_from_index(doc: &Document, index: usize) -> Option<NodeId> {
    doc.nodes().get(index).map(|n| n.id)
}

pub(crate) fn make_element_object(
    runtime_id: u64,
    node_index: usize,
    context: &mut Context,
) -> JsObject {
    if let Some(cached) = with_host_state(runtime_id, |host| {
        host.element_cache.borrow().get(&node_index).cloned()
    })
    .flatten()
    {
        return cached;
    }

    let tag_getter = NativeFunction::from_copy_closure(move |_this, _args, _ctx| {
        let tag = with_host_state(runtime_id, |host| {
            let doc = host.document();
            let node_id = node_id_from_index(&doc, node_index)?;
            doc.get(node_id)
                .and_then(Node::as_element)
                .map(|el| el.tag_name.to_ascii_uppercase())
        })
        .flatten();
        match tag {
            Some(t) => Ok(js_string!(t).into()),
            None => Ok(JsValue::undefined()),
        }
    })
    .to_js_function(context.realm());

    let id_getter = NativeFunction::from_copy_closure(move |_this, _args, _ctx| {
        let id = with_host_state(runtime_id, |host| {
            let doc = host.document();
            let node_id = node_id_from_index(&doc, node_index)?;
            doc.get(node_id)
                .and_then(Node::as_element)
                .and_then(|el| el.id())
                .map(str::to_owned)
        })
        .flatten()
        .unwrap_or_default();
        Ok(js_string!(id).into())
    })
    .to_js_function(context.realm());

    let text_getter = NativeFunction::from_copy_closure(move |_this, _args, _ctx| {
        let text = with_host_state(runtime_id, |host| {
            let doc = host.document();
            let node_id = node_id_from_index(&doc, node_index)?;
            Some(doc.text_content(node_id))
        })
        .flatten();
        match text {
            Some(t) => Ok(js_string!(t).into()),
            None => Ok(JsValue::null()),
        }
    })
    .to_js_function(context.realm());

    let text_setter = NativeFunction::from_copy_closure(move |_this, args, ctx| {
        let new_text = args
            .get_or_undefined(0)
            .to_string(ctx)?
            .to_std_string_escaped();
        with_host_state(runtime_id, |host| {
            let mut doc = host.document_mut();
            let Some(node_id) = node_id_from_index(&doc, node_index) else {
                return;
            };
            let existing_children: Vec<NodeId> = doc.children(node_id).to_vec();
            for child in existing_children {
                let _ = doc.remove_child(node_id, child);
            }
            if !new_text.is_empty() {
                let text_id = doc.create_text(new_text);
                let _ = doc.append_child(node_id, text_id);
            }
        });
        Ok(JsValue::undefined())
    })
    .to_js_function(context.realm());

    let get_attr_fn = NativeFunction::from_copy_closure(move |_this, args, ctx| {
        let attr_name = args
            .get_or_undefined(0)
            .to_string(ctx)?
            .to_std_string_escaped();
        let value = with_host_state(runtime_id, |host| {
            let doc = host.document();
            let node_id = node_id_from_index(&doc, node_index)?;
            doc.get(node_id)
                .and_then(Node::as_element)
                .and_then(|el| el.get_attribute(&attr_name))
                .map(str::to_owned)
        })
        .flatten();
        match value {
            Some(v) => Ok(js_string!(v).into()),
            None => Ok(JsValue::null()),
        }
    });

    let set_attr_fn = NativeFunction::from_copy_closure(move |_this, args, ctx| {
        if args.len() < 2 {
            return Err(JsNativeError::typ()
                .with_message("Element.setAttribute requires 2 arguments (name, value)")
                .into());
        }
        let attr_name = args
            .get_or_undefined(0)
            .to_string(ctx)?
            .to_std_string_escaped();
        let attr_value = args
            .get_or_undefined(1)
            .to_string(ctx)?
            .to_std_string_escaped();
        with_host_state(runtime_id, |host| {
            let mut doc = host.document_mut();
            let Some(node_id) = node_id_from_index(&doc, node_index) else {
                return;
            };
            if let Some(el) = doc.get_mut(node_id).and_then(|n| n.as_element_mut()) {
                el.set_attribute(attr_name, attr_value);
            }
        });
        Ok(JsValue::undefined())
    });

    let element = ObjectInitializer::new(context)
        .accessor(
            js_string!("tagName"),
            Some(tag_getter),
            None,
            Attribute::CONFIGURABLE,
        )
        .accessor(
            js_string!("id"),
            Some(id_getter),
            None,
            Attribute::CONFIGURABLE,
        )
        .accessor(
            js_string!("textContent"),
            Some(text_getter),
            Some(text_setter),
            Attribute::CONFIGURABLE,
        )
        .function(get_attr_fn, js_string!("getAttribute"), 1)
        .function(set_attr_fn, js_string!("setAttribute"), 2)
        .build();

    if let Some(node_id) = with_host_state(runtime_id, |host| {
        node_id_from_index(&host.document(), node_index)
    })
    .flatten()
    {
        let _ = attach_event_target_methods(
            &element,
            runtime_id,
            EventTargetId::Node(node_id),
            context,
        );
    }

    root_js_object(runtime_id, &element, context);
    with_host_state(runtime_id, |host| {
        host.element_cache
            .borrow_mut()
            .insert(node_index, element.clone());
    });
    element
}

/// Registers `window` and `document` bindings on `context`.
pub(crate) fn register_dom(context: &mut Context, runtime_id: u64) -> JsResult<()> {
    let doc_el_getter = NativeFunction::from_copy_closure(move |_this, _args, ctx| {
        let target =
            with_host_state(runtime_id, |host| host.document().document_element()).flatten();
        match target {
            Some(id) => Ok(make_element_object(runtime_id, id.index(), ctx).into()),
            None => Ok(JsValue::null()),
        }
    })
    .to_js_function(context.realm());

    let body_getter = NativeFunction::from_copy_closure(move |_this, _args, ctx| {
        let target = with_host_state(runtime_id, |host| {
            host.document()
                .get_elements_by_tag_name("body")
                .into_iter()
                .next()
        })
        .flatten();
        match target {
            Some(id) => Ok(make_element_object(runtime_id, id.index(), ctx).into()),
            None => Ok(JsValue::null()),
        }
    })
    .to_js_function(context.realm());

    let get_by_id_fn = NativeFunction::from_copy_closure(move |_this, args, ctx| {
        let id_str = args
            .get_or_undefined(0)
            .to_string(ctx)?
            .to_std_string_escaped();
        let target = with_host_state(runtime_id, |host| {
            host.document().get_element_by_id(&id_str)
        })
        .flatten();
        match target {
            Some(id) => Ok(make_element_object(runtime_id, id.index(), ctx).into()),
            None => Ok(JsValue::null()),
        }
    });

    let query_selector_fn = NativeFunction::from_copy_closure(move |_this, args, ctx| {
        let selector = args
            .get_or_undefined(0)
            .to_string(ctx)?
            .to_std_string_escaped();
        let target =
            with_host_state(runtime_id, |host| host.document().query_selector(&selector)).flatten();
        match target {
            Some(id) => Ok(make_element_object(runtime_id, id.index(), ctx).into()),
            None => Ok(JsValue::null()),
        }
    });

    let query_selector_all_fn = NativeFunction::from_copy_closure(move |_this, args, ctx| {
        let selector = args
            .get_or_undefined(0)
            .to_string(ctx)?
            .to_std_string_escaped();
        let ids = with_host_state(runtime_id, |host| {
            host.document().query_selector_all(&selector)
        })
        .unwrap_or_default();
        let elements: Vec<JsValue> = ids
            .into_iter()
            .map(|id| make_element_object(runtime_id, id.index(), ctx).into())
            .collect();
        Ok(JsArray::from_iter(elements, ctx).into())
    });

    let document = ObjectInitializer::new(context)
        .accessor(
            js_string!("documentElement"),
            Some(doc_el_getter),
            None,
            Attribute::CONFIGURABLE,
        )
        .accessor(
            js_string!("body"),
            Some(body_getter),
            None,
            Attribute::CONFIGURABLE,
        )
        .function(get_by_id_fn, js_string!("getElementById"), 1)
        .function(query_selector_fn, js_string!("querySelector"), 1)
        .function(query_selector_all_fn, js_string!("querySelectorAll"), 1)
        .build();


    let set_timeout_fn = NativeFunction::from_copy_closure(move |_this, args, ctx| {
        let Some(function) = args.get_or_undefined(0).as_object().cloned() else {
            return Err(JsNativeError::typ()
                .with_message("setTimeout callback must be callable")
                .into());
        };
        if !function.is_callable() {
            return Err(JsNativeError::typ()
                .with_message("setTimeout callback must be callable")
                .into());
        }
        let delay = args.get_or_undefined(1).to_number(ctx)?;
        let delay_ms = if delay.is_finite() {
            delay.max(0.0).min(i32::MAX as f64) as u64
        } else {
            0
        };
        let callback_args = (2..args.len())
            .map(|index| args.get_or_undefined(index).clone())
            .collect();
        let id = with_host_state(runtime_id, |host| {
            host.schedule_timer(
                function,
                callback_args,
                Duration::from_millis(delay_ms),
                false,
            )
        })
        .flatten()
        .unwrap_or(0);
        Ok(JsValue::from(id as f64))
    });
    let set_interval_fn = NativeFunction::from_copy_closure(move |_this, args, ctx| {
        let Some(function) = args.get_or_undefined(0).as_object().cloned() else {
            return Err(JsNativeError::typ()
                .with_message("setInterval callback must be callable")
                .into());
        };
        if !function.is_callable() {
            return Err(JsNativeError::typ()
                .with_message("setInterval callback must be callable")
                .into());
        }
        let delay = args.get_or_undefined(1).to_number(ctx)?;
        let delay_ms = if delay.is_finite() {
            delay.max(0.0).min(i32::MAX as f64) as u64
        } else {
            0
        };
        let callback_args = (2..args.len())
            .map(|index| args.get_or_undefined(index).clone())
            .collect();
        let id = with_host_state(runtime_id, |host| {
            host.schedule_timer(
                function,
                callback_args,
                Duration::from_millis(delay_ms),
                true,
            )
        })
        .flatten()
        .unwrap_or(0);
        Ok(JsValue::from(id as f64))
    });
    let clear_timeout_fn = NativeFunction::from_copy_closure(move |_this, args, ctx| {
        let id = args.get_or_undefined(0).to_number(ctx)?;
        if id.is_finite() && id >= 0.0 {
            with_host_state(runtime_id, |host| host.cancel_timer(id as u64));
        }
        Ok(JsValue::undefined())
    });
    let clear_interval_fn = NativeFunction::from_copy_closure(move |_this, args, ctx| {
        let id = args.get_or_undefined(0).to_number(ctx)?;
        if id.is_finite() && id >= 0.0 {
            with_host_state(runtime_id, |host| host.cancel_timer(id as u64));
        }
        Ok(JsValue::undefined())
    });

    let global = context.global_object();
    if let Some(roots_sym) = with_host_state(runtime_id, |host| host.roots_symbol.clone()) {
        let roots = JsArray::new(context);
        global.set(roots_sym, roots, false, context)?;
    }

    let doc_root = with_host_state(runtime_id, |host| host.document().root());
    if let Some(root_id) = doc_root {
        attach_event_target_methods(&document, runtime_id, EventTargetId::Node(root_id), context)?;
    }
    attach_event_target_methods(&global, runtime_id, EventTargetId::Window, context)?;
    register_event_constructor(context, runtime_id)?;

    global.set(js_string!("document"), document, false, context)?;
    global.set(js_string!("window"), global.clone(), false, context)?;
    global.set(
        js_string!("setTimeout"),
        set_timeout_fn.to_js_function(context.realm()),
        false,
        context,
    )?;
    global.set(
        js_string!("clearTimeout"),
        clear_timeout_fn.to_js_function(context.realm()),
        false,
        context,
    )?;
    global.set(
        js_string!("setInterval"),
        set_interval_fn.to_js_function(context.realm()),
        false,
        context,
    )?;
    global.set(
        js_string!("clearInterval"),
        clear_interval_fn.to_js_function(context.realm()),
        false,
        context,
    )?;
    Ok(())
}

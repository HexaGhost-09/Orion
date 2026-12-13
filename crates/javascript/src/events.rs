//! DOM `Event` constructor, `EventTarget` methods, and 3-phase event dispatch.

use std::cell::RefCell;
use std::rc::Rc;

use boa_engine::object::{FunctionObjectBuilder, ObjectInitializer};
use boa_engine::property::Attribute;
use boa_engine::{
    js_string, Context, JsArgs, JsNativeError, JsObject, JsResult, JsValue, NativeFunction,
};
use dom::{propagation_path, DomEvent, EventListenerOptions, EventPhase, EventTargetId};
use logging::{LogLevel, LogRecord};

use crate::dom_bindings::{make_element_object, root_js_object, with_host_state};

fn parse_add_listener_options(val: &JsValue, ctx: &mut Context) -> JsResult<EventListenerOptions> {
    if val.is_undefined() || val.is_null() {
        return Ok(EventListenerOptions::default());
    }
    if let Some(capture) = val.as_boolean() {
        return Ok(EventListenerOptions {
            capture,
            once: false,
        });
    }
    if let Some(obj) = val.as_object() {
        let capture = obj.get(js_string!("capture"), ctx)?.to_boolean();
        let once = obj.get(js_string!("once"), ctx)?.to_boolean();
        return Ok(EventListenerOptions { capture, once });
    }
    Ok(EventListenerOptions {
        capture: val.to_boolean(),
        once: false,
    })
}

fn parse_remove_listener_capture(val: &JsValue, ctx: &mut Context) -> JsResult<bool> {
    if val.is_undefined() || val.is_null() {
        return Ok(false);
    }
    if let Some(capture) = val.as_boolean() {
        return Ok(capture);
    }
    if let Some(obj) = val.as_object() {
        return Ok(obj.get(js_string!("capture"), ctx)?.to_boolean());
    }
    Ok(val.to_boolean())
}

pub(crate) fn target_to_js_value(
    runtime_id: u64,
    target: EventTargetId,
    ctx: &mut Context,
) -> JsValue {
    match target {
        EventTargetId::Window => ctx.global_object().into(),
        EventTargetId::Node(node_id) => {
            let is_root = with_host_state(runtime_id, |host| host.document().root() == node_id)
                .unwrap_or(false);
            if is_root {
                ctx.global_object()
                    .get(js_string!("document"), ctx)
                    .unwrap_or_else(|_| JsValue::null())
            } else {
                make_element_object(runtime_id, node_id.index(), ctx).into()
            }
        }
    }
}

/// Builds a JS `Event` object backed by `event_rc` and registers it in `HostState`.
pub(crate) fn build_js_event(
    runtime_id: u64,
    event_rc: Rc<RefCell<DomEvent>>,
    context: &mut Context,
) -> JsObject {
    let Some((sym, event_id)) = with_host_state(runtime_id, |host| {
        let id = host.register_event_object(event_rc);
        (host.event_id_symbol(), id)
    }) else {
        return ObjectInitializer::new(context).build();
    };

    let type_getter = NativeFunction::from_copy_closure(move |_this, _args, _ctx| {
        let event_type = with_host_state(runtime_id, |host| {
            host.get_event_object(event_id)
                .map(|ev| ev.borrow().event_type.clone())
        })
        .flatten()
        .unwrap_or_default();
        Ok(js_string!(event_type).into())
    })
    .to_js_function(context.realm());

    let bubbles_getter = NativeFunction::from_copy_closure(move |_this, _args, _ctx| {
        let bubbles = with_host_state(runtime_id, |host| {
            host.get_event_object(event_id)
                .map(|ev| ev.borrow().bubbles)
        })
        .flatten()
        .unwrap_or(false);
        Ok(JsValue::from(bubbles))
    })
    .to_js_function(context.realm());

    let cancelable_getter = NativeFunction::from_copy_closure(move |_this, _args, _ctx| {
        let cancelable = with_host_state(runtime_id, |host| {
            host.get_event_object(event_id)
                .map(|ev| ev.borrow().cancelable)
        })
        .flatten()
        .unwrap_or(false);
        Ok(JsValue::from(cancelable))
    })
    .to_js_function(context.realm());

    let default_prevented_getter = NativeFunction::from_copy_closure(move |_this, _args, _ctx| {
        let prevented = with_host_state(runtime_id, |host| {
            host.get_event_object(event_id)
                .map(|ev| ev.borrow().default_prevented)
        })
        .flatten()
        .unwrap_or(false);
        Ok(JsValue::from(prevented))
    })
    .to_js_function(context.realm());

    let phase_getter = NativeFunction::from_copy_closure(move |_this, _args, _ctx| {
        let phase = with_host_state(runtime_id, |host| {
            host.get_event_object(event_id)
                .map(|ev| ev.borrow().event_phase as u8)
        })
        .flatten()
        .unwrap_or(0);
        Ok(JsValue::from(phase))
    })
    .to_js_function(context.realm());

    let target_getter = NativeFunction::from_copy_closure(move |_this, _args, ctx| {
        let target = with_host_state(runtime_id, |host| {
            host.get_event_object(event_id)
                .and_then(|ev| ev.borrow().target)
        })
        .flatten();
        match target {
            Some(t) => Ok(target_to_js_value(runtime_id, t, ctx)),
            None => Ok(JsValue::null()),
        }
    })
    .to_js_function(context.realm());

    let current_target_getter = NativeFunction::from_copy_closure(move |_this, _args, ctx| {
        let current = with_host_state(runtime_id, |host| {
            host.get_event_object(event_id)
                .and_then(|ev| ev.borrow().current_target)
        })
        .flatten();
        match current {
            Some(t) => Ok(target_to_js_value(runtime_id, t, ctx)),
            None => Ok(JsValue::null()),
        }
    })
    .to_js_function(context.realm());

    let prevent_default_fn = NativeFunction::from_copy_closure(move |_this, _args, _ctx| {
        with_host_state(runtime_id, |host| {
            if let Some(ev) = host.get_event_object(event_id) {
                ev.borrow_mut().prevent_default();
            }
        });
        Ok(JsValue::undefined())
    });

    let stop_propagation_fn = NativeFunction::from_copy_closure(move |_this, _args, _ctx| {
        with_host_state(runtime_id, |host| {
            if let Some(ev) = host.get_event_object(event_id) {
                ev.borrow_mut().stop_propagation();
            }
        });
        Ok(JsValue::undefined())
    });

    let stop_immediate_fn = NativeFunction::from_copy_closure(move |_this, _args, _ctx| {
        with_host_state(runtime_id, |host| {
            if let Some(ev) = host.get_event_object(event_id) {
                ev.borrow_mut().stop_immediate_propagation();
            }
        });
        Ok(JsValue::undefined())
    });

    let event_obj = ObjectInitializer::new(context)
        .accessor(
            js_string!("type"),
            Some(type_getter),
            None,
            Attribute::CONFIGURABLE,
        )
        .accessor(
            js_string!("bubbles"),
            Some(bubbles_getter),
            None,
            Attribute::CONFIGURABLE,
        )
        .accessor(
            js_string!("cancelable"),
            Some(cancelable_getter),
            None,
            Attribute::CONFIGURABLE,
        )
        .accessor(
            js_string!("defaultPrevented"),
            Some(default_prevented_getter),
            None,
            Attribute::CONFIGURABLE,
        )
        .accessor(
            js_string!("eventPhase"),
            Some(phase_getter),
            None,
            Attribute::CONFIGURABLE,
        )
        .accessor(
            js_string!("target"),
            Some(target_getter),
            None,
            Attribute::CONFIGURABLE,
        )
        .accessor(
            js_string!("currentTarget"),
            Some(current_target_getter),
            None,
            Attribute::CONFIGURABLE,
        )
        .function(prevent_default_fn, js_string!("preventDefault"), 0)
        .function(stop_propagation_fn, js_string!("stopPropagation"), 0)
        .function(stop_immediate_fn, js_string!("stopImmediatePropagation"), 0)
        .build();

    let _ = event_obj.set(sym, JsValue::from(event_id as f64), false, context);
    event_obj
}

fn extract_dom_event(
    runtime_id: u64,
    event_val: &JsValue,
    ctx: &mut Context,
) -> JsResult<(JsObject, Rc<RefCell<DomEvent>>)> {
    let Some(event_obj) = event_val.as_object() else {
        return Err(JsNativeError::typ()
            .with_message("Failed to execute 'dispatchEvent': parameter 1 is not of type 'Event'.")
            .into());
    };

    let sym = with_host_state(runtime_id, |host| host.event_id_symbol());
    if let Some(sym) = sym {
        if let Ok(id_val) = event_obj.get(sym, ctx) {
            if let Some(id_num) = id_val.as_number() {
                let id = id_num as u64;
                if let Some(event_rc) =
                    with_host_state(runtime_id, |host| host.get_event_object(id)).flatten()
                {
                    return Ok((event_obj.clone(), event_rc));
                }
            }
        }
    }

    Err(JsNativeError::typ()
        .with_message("Failed to execute 'dispatchEvent': parameter 1 is not of type 'Event'.")
        .into())
}

/// Registers the global `Event` constructor on `context`.
pub(crate) fn register_event_constructor(context: &mut Context, runtime_id: u64) -> JsResult<()> {
    let ctor = FunctionObjectBuilder::new(
        context.realm(),
        NativeFunction::from_copy_closure(move |_this, args, ctx| {
            if args.is_empty() {
                return Err(JsNativeError::typ()
                    .with_message("Event constructor requires at least 1 argument (type)")
                    .into());
            }
            let event_type = args
                .get_or_undefined(0)
                .to_string(ctx)?
                .to_std_string_escaped();
            let init = args.get_or_undefined(1);
            let (bubbles, cancelable) = if let Some(init_obj) = init.as_object() {
                let bubbles = init_obj.get(js_string!("bubbles"), ctx)?.to_boolean();
                let cancelable = init_obj.get(js_string!("cancelable"), ctx)?.to_boolean();
                (bubbles, cancelable)
            } else {
                (false, false)
            };
            let event_rc = Rc::new(RefCell::new(DomEvent::new(event_type, bubbles, cancelable)));
            Ok(build_js_event(runtime_id, event_rc, ctx).into())
        }),
    )
    .name(js_string!("Event"))
    .length(1)
    .constructor(true)
    .build();

    context
        .global_object()
        .set(js_string!("Event"), ctor, false, context)?;
    Ok(())
}

/// Attaches `addEventListener`, `removeEventListener`, and `dispatchEvent` to `target_obj`.
pub(crate) fn attach_event_target_methods(
    target_obj: &JsObject,
    runtime_id: u64,
    target_id: EventTargetId,
    context: &mut Context,
) -> JsResult<()> {
    let add_fn = NativeFunction::from_copy_closure(move |_this, args, ctx| {
        if args.len() < 2 {
            return Err(JsNativeError::typ()
                .with_message("addEventListener requires at least 2 arguments (type, callback)")
                .into());
        }
        let event_type = args
            .get_or_undefined(0)
            .to_string(ctx)?
            .to_std_string_escaped();
        let callback_val = args.get_or_undefined(1);
        if callback_val.is_null_or_undefined() {
            return Ok(JsValue::undefined());
        }
        let Some(callback_obj) = callback_val.as_object().filter(|o| o.is_callable()) else {
            return Err(JsNativeError::typ()
                .with_message("Event listener callback must be a function")
                .into());
        };
        let options = parse_add_listener_options(args.get_or_undefined(2), ctx)?;

        root_js_object(runtime_id, &callback_obj, ctx);
        with_host_state(runtime_id, |host| {
            host.events_mut()
                .add_listener(target_id, event_type, callback_obj, options);
        });
        Ok(JsValue::undefined())
    })
    .to_js_function(context.realm());

    let remove_fn = NativeFunction::from_copy_closure(move |_this, args, ctx| {
        if args.len() < 2 {
            return Err(JsNativeError::typ()
                .with_message("removeEventListener requires at least 2 arguments (type, callback)")
                .into());
        }
        let event_type = args
            .get_or_undefined(0)
            .to_string(ctx)?
            .to_std_string_escaped();
        let callback_val = args.get_or_undefined(1);
        let Some(callback_obj) = callback_val.as_object().filter(|o| o.is_callable()) else {
            return Ok(JsValue::undefined());
        };
        let capture = parse_remove_listener_capture(args.get_or_undefined(2), ctx)?;

        with_host_state(runtime_id, |host| {
            host.events_mut()
                .remove_listener(target_id, &event_type, &callback_obj, capture);
        });
        Ok(JsValue::undefined())
    })
    .to_js_function(context.realm());

    let dispatch_fn = NativeFunction::from_copy_closure(move |_this, args, ctx| {
        let (event_obj, event_rc) = extract_dom_event(runtime_id, args.get_or_undefined(0), ctx)?;
        let not_canceled =
            dispatch_event_in_context(runtime_id, target_id, event_rc, &event_obj, ctx);
        Ok(JsValue::from(not_canceled))
    })
    .to_js_function(context.realm());

    target_obj.set(js_string!("addEventListener"), add_fn, false, context)?;
    target_obj.set(js_string!("removeEventListener"), remove_fn, false, context)?;
    target_obj.set(js_string!("dispatchEvent"), dispatch_fn, false, context)?;
    Ok(())
}

fn invoke_phase_listeners(
    runtime_id: u64,
    target_id: EventTargetId,
    phase: EventPhase,
    event_rc: &Rc<RefCell<DomEvent>>,
    event_obj: &JsObject,
    context: &mut Context,
) {
    let event_type = event_rc.borrow().event_type.clone();
    let snapshot = with_host_state(runtime_id, |host| {
        host.events()
            .snapshot_listeners(target_id, &event_type, phase)
    })
    .unwrap_or_default();

    if snapshot.is_empty() {
        return;
    }

    {
        let mut ev = event_rc.borrow_mut();
        ev.event_phase = phase;
        ev.current_target = Some(target_id);
    }

    let current_target_val = target_to_js_value(runtime_id, target_id, context);
    let event_val: JsValue = event_obj.clone().into();

    for (listener_id, callback, once) in snapshot {
        let should_run = with_host_state(runtime_id, |host| {
            let mut events = host.events_mut();
            if !events.is_active(listener_id) {
                return false;
            }
            if once {
                events.remove_by_id(listener_id);
            }
            true
        })
        .unwrap_or(false);

        if !should_run {
            continue;
        }

        if let Err(err) = callback.call(
            &current_target_val,
            std::slice::from_ref(&event_val),
            context,
        ) {
            with_host_state(runtime_id, |host| {
                let _ = host.logger().log_record(&LogRecord::new(
                    LogLevel::Warn,
                    "orion::js::events",
                    format!("uncaught error in `{event_type}` event listener: {err}"),
                ));
            });
        }

        if event_rc.borrow().immediate_propagation_stopped {
            break;
        }
    }
}

/// Dispatches `event_rc` to `target` through capture, target, and bubble phases.
pub(crate) fn dispatch_event_in_context(
    runtime_id: u64,
    target: EventTargetId,
    event_rc: Rc<RefCell<DomEvent>>,
    event_obj: &JsObject,
    context: &mut Context,
) -> bool {
    let path = with_host_state(runtime_id, |host| {
        propagation_path(&host.document(), target)
    })
    .unwrap_or_else(|| vec![target]);

    event_rc.borrow_mut().target = Some(target);

    let ancestor_count = path.len().saturating_sub(1);
    for &ancestor in &path[..ancestor_count] {
        if event_rc.borrow().propagation_stopped {
            break;
        }
        invoke_phase_listeners(
            runtime_id,
            ancestor,
            EventPhase::Capturing,
            &event_rc,
            event_obj,
            context,
        );
    }

    if !event_rc.borrow().propagation_stopped {
        invoke_phase_listeners(
            runtime_id,
            target,
            EventPhase::AtTarget,
            &event_rc,
            event_obj,
            context,
        );
    }

    if event_rc.borrow().bubbles && !event_rc.borrow().propagation_stopped {
        for &ancestor in path[..ancestor_count].iter().rev() {
            if event_rc.borrow().propagation_stopped {
                break;
            }
            invoke_phase_listeners(
                runtime_id,
                ancestor,
                EventPhase::Bubbling,
                &event_rc,
                event_obj,
                context,
            );
        }
    }

    let mut ev = event_rc.borrow_mut();
    ev.event_phase = EventPhase::None;
    ev.current_target = None;
    !ev.default_prevented
}

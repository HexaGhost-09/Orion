//! Safe DOM bindings connecting JavaScript `window` and `document` to Orion's [`Document`].

use std::cell::{Ref, RefCell, RefMut};
use std::collections::HashMap;
use std::rc::Rc;

use boa_engine::object::builtins::JsArray;
use boa_engine::object::ObjectInitializer;
use boa_engine::property::Attribute;
use boa_engine::{
    js_string, Context, JsArgs, JsNativeError, JsObject, JsResult, JsValue, NativeFunction,
};
use dom::{Document, Node, NodeId};
use logging::Logger;

/// Host-defined state bound to a [`crate::JsRuntime`] without exposing Boa types.
#[derive(Debug, Clone)]
pub(crate) struct HostState {
    document: Rc<RefCell<Document>>,
    logger: Logger,
}

impl HostState {
    pub(crate) fn new(document: Rc<RefCell<Document>>, logger: Logger) -> Self {
        Self { document, logger }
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

fn make_element_object(runtime_id: u64, node_index: usize, context: &mut Context) -> JsObject {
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

    ObjectInitializer::new(context)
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
        .build()
}

/// Registers `window` and `document` bindings on `context`.
pub(crate) fn register_dom(context: &mut Context, runtime_id: u64) -> JsResult<()> {
    let doc_el_getter = NativeFunction::from_copy_closure(move |_this, _args, ctx| {
        let target = with_host_state(runtime_id, |host| host.document().document_element())
            .flatten();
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
        let target =
            with_host_state(runtime_id, |host| host.document().get_element_by_id(&id_str))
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
            with_host_state(runtime_id, |host| host.document().query_selector(&selector))
                .flatten();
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

    let global = context.global_object();
    global.set(js_string!("document"), document, false, context)?;
    global.set(js_string!("window"), global.clone(), false, context)?;
    Ok(())
}

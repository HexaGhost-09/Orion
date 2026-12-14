//! Tests for DOM node creation, attributes, tree mutation, traversal, and queries.

use dom::{
    propagation_path, Attribute, Document, DomEvent, EventListenerOptions, EventPhase,
    EventRegistry, EventTargetId, NodeKind,
};

#[test]
fn creates_and_mutates_nodes_with_parent_child_links() {
    let mut doc = Document::new();
    let root = doc.root();

    let doctype = doc.create_doctype("html", "", "");
    let html = doc.create_element("html");
    let body = doc.create_element("body");
    let p = doc.create_element_with_attributes(
        "p",
        vec![
            Attribute::new("id", "intro"),
            Attribute::new("class", "lead highlight"),
        ],
    );
    let text = doc.create_text("Hello, Orion!");
    let comment = doc.create_comment("greeting");

    doc.append_child(root, doctype).unwrap();
    doc.append_child(root, html).unwrap();
    doc.append_child(html, body).unwrap();
    doc.append_child(body, p).unwrap();
    doc.append_child(p, text).unwrap();
    doc.append_child(body, comment).unwrap();

    assert_eq!(doc.doctype().unwrap().name, "html");
    assert_eq!(doc.document_element(), Some(html));
    assert_eq!(doc.parent(p), Some(body));
    assert_eq!(doc.first_child(body), Some(p));
    assert_eq!(doc.last_child(body), Some(comment));
    assert_eq!(doc.next_sibling(p), Some(comment));
    assert_eq!(doc.prev_sibling(comment), Some(p));
    assert_eq!(doc.text_content(body), "Hello, Orion!");
}

#[test]
fn insert_before_and_remove_child_update_links() {
    let mut doc = Document::new();
    let root = doc.root();
    let div = doc.create_element("div");
    let a = doc.create_element("a");
    let b = doc.create_element("b");
    let c = doc.create_element("c");

    doc.append_child(root, div).unwrap();
    doc.append_child(div, a).unwrap();
    doc.append_child(div, c).unwrap();
    doc.insert_before(div, b, c).unwrap();

    assert_eq!(doc.children(div), &[a, b, c]);
    assert_eq!(doc.prev_sibling(b), Some(a));
    assert_eq!(doc.next_sibling(b), Some(c));

    doc.remove_child(div, b).unwrap();
    assert_eq!(doc.children(div), &[a, c]);
    assert_eq!(doc.parent(b), None);
    assert_eq!(doc.next_sibling(a), Some(c));
}

#[test]
fn prevents_cycles_and_invalid_root_mutations() {
    let mut doc = Document::new();
    let root = doc.root();
    let outer = doc.create_element("div");
    let inner = doc.create_element("span");

    doc.append_child(root, outer).unwrap();
    doc.append_child(outer, inner).unwrap();

    assert!(doc.append_child(inner, outer).is_err());
    assert!(doc.append_child(outer, outer).is_err());
    assert!(doc.append_child(outer, root).is_err());
    assert!(doc.remove_node(root).is_err());

    let text = doc.create_text("leaf");
    let element = doc.create_element("p");
    assert!(doc.append_child(text, element).is_err());
}

#[test]
fn traversal_and_queries_work_on_nested_tree() {
    let mut doc = Document::new();
    let root = doc.root();
    let html = doc.create_element("html");
    let body = doc.create_element("body");
    let section = doc.create_element_with_attributes("section", vec![Attribute::new("id", "main")]);
    let p1 = doc.create_element_with_attributes("p", vec![Attribute::new("class", "card primary")]);
    let p2 = doc.create_element_with_attributes("p", vec![Attribute::new("class", "card")]);

    doc.append_child(root, html).unwrap();
    doc.append_child(html, body).unwrap();
    doc.append_child(body, section).unwrap();
    doc.append_child(section, p1).unwrap();
    doc.append_child(section, p2).unwrap();

    let order: Vec<_> = doc
        .descendants(html)
        .filter_map(|id| {
            doc.get(id)
                .and_then(|n| n.as_element())
                .map(|e| e.tag_name.as_str())
        })
        .collect();
    assert_eq!(order, vec!["html", "body", "section", "p", "p"]);

    let ancestors: Vec<_> = doc.ancestors(p1).collect();
    assert_eq!(ancestors, vec![section, body, html, root]);

    assert_eq!(doc.get_element_by_id("main"), Some(section));
    assert_eq!(doc.get_elements_by_tag_name("P"), vec![p1, p2]);
    assert_eq!(doc.get_elements_by_class_name("card"), vec![p1, p2]);
    assert_eq!(doc.query_selector("section#main p.primary"), Some(p1));
    assert_eq!(doc.query_selector_all("body p.card"), vec![p1, p2]);
}

#[test]
fn element_attribute_helpers_handle_case_and_updates() {
    let mut doc = Document::new();
    let el_id = doc.create_element("div");
    let el = doc.get_mut(el_id).unwrap().as_element_mut().unwrap();

    el.set_attribute("data-role", "banner");
    assert_eq!(el.get_attribute("DATA-ROLE"), Some("banner"));
    assert!(el.has_attribute("data-role"));

    el.set_attribute("data-role", "navigation");
    assert_eq!(el.get_attribute("data-role"), Some("navigation"));
    assert_eq!(el.attributes.len(), 1);

    assert_eq!(
        el.remove_attribute("data-role"),
        Some("navigation".to_owned())
    );
    assert!(!el.has_attribute("data-role"));
    assert!(matches!(doc.get(el_id).unwrap().kind, NodeKind::Element(_)));
}

#[test]
fn propagation_path_and_event_registry_behave_correctly() {
    let mut doc = Document::new();
    let root = doc.root();
    let html = doc.create_element("html");
    let body = doc.create_element("body");
    let btn = doc.create_element("button");
    doc.append_child(root, html).unwrap();
    doc.append_child(html, body).unwrap();
    doc.append_child(body, btn).unwrap();

    assert_eq!(
        propagation_path(&doc, EventTargetId::Node(btn)),
        vec![
            EventTargetId::Window,
            EventTargetId::Node(root),
            EventTargetId::Node(html),
            EventTargetId::Node(body),
            EventTargetId::Node(btn),
        ]
    );
    assert_eq!(
        propagation_path(&doc, EventTargetId::Window),
        vec![EventTargetId::Window]
    );

    let mut reg = EventRegistry::new();
    let target = EventTargetId::Node(btn);
    assert!(reg.add_listener(target, "click", 1u32, EventListenerOptions::default()));
    // Duplicate (same callback and capture=false) is ignored
    assert!(!reg.add_listener(target, "click", 1u32, EventListenerOptions::default()));
    // Different capture flag is distinct
    assert!(reg.add_listener(
        target,
        "click",
        1u32,
        EventListenerOptions {
            capture: true,
            once: false,
        }
    ));
    assert_eq!(reg.listener_count(target, "click"), 2);

    assert!(reg.remove_listener(target, "click", &1u32, false));
    assert_eq!(reg.listener_count(target, "click"), 1);

    let mut ev = DomEvent::new("click", true, false);
    ev.prevent_default();
    assert!(!ev.default_prevented);

    let mut cancelable_ev = DomEvent::new("click", true, true);
    cancelable_ev.prevent_default();
    assert!(cancelable_ev.default_prevented);
    cancelable_ev.stop_immediate_propagation();
    assert!(cancelable_ev.propagation_stopped);
    assert!(cancelable_ev.immediate_propagation_stopped);
    assert_eq!(EventPhase::Capturing as u8, 1);
}

#[test]
fn prepend_and_replace_child_preserve_tree_invariants() {
    let mut doc = Document::new();
    let root = doc.root();
    let parent = doc.create_element("div");
    let first = doc.create_element("first");
    let second = doc.create_element("second");
    let replacement = doc.create_element("replacement");

    doc.append_child(root, parent).unwrap();
    doc.append_child(parent, second).unwrap();
    doc.prepend_child(parent, first).unwrap();
    assert_eq!(doc.children(parent), &[first, second]);

    assert_eq!(
        doc.replace_child(parent, replacement, first).unwrap(),
        first
    );
    assert_eq!(doc.children(parent), &[replacement, second]);
    assert_eq!(doc.parent(first), None);
    assert_eq!(doc.parent(replacement), Some(parent));
}

#[test]
fn deep_clone_is_detached_and_preserves_subtree_data() {
    let mut doc = Document::new();
    let root = doc.root();
    let section =
        doc.create_element_with_attributes("section", vec![Attribute::new("id", "source")]);
    let paragraph = doc.create_element("p");
    let text = doc.create_text("Orion DOM");
    doc.append_child(root, section).unwrap();
    doc.append_child(section, paragraph).unwrap();
    doc.append_child(paragraph, text).unwrap();

    let shallow = doc.clone_node(section, false).unwrap();
    let deep = doc.clone_node(section, true).unwrap();

    assert_eq!(doc.parent(shallow), None);
    assert!(doc.children(shallow).is_empty());
    assert_eq!(doc.parent(deep), None);
    assert_eq!(doc.text_content(deep), "Orion DOM");
    assert_eq!(
        doc.get(deep)
            .unwrap()
            .as_element()
            .unwrap()
            .get_attribute("id"),
        Some("source")
    );
    assert_ne!(doc.first_child(deep), Some(paragraph));
}

#[test]
fn normalize_merges_adjacent_text_and_removes_empty_nodes_recursively() {
    let mut doc = Document::new();
    let root = doc.root();
    let div = doc.create_element("div");
    let a = doc.create_text("Hello");
    let empty = doc.create_text("");
    let b = doc.create_text(", ");
    let span = doc.create_element("span");
    let c = doc.create_text("Orion");
    let d = doc.create_text("!");

    doc.append_child(root, div).unwrap();
    doc.append_child(div, a).unwrap();
    doc.append_child(div, empty).unwrap();
    doc.append_child(div, b).unwrap();
    doc.append_child(div, span).unwrap();
    doc.append_child(span, c).unwrap();
    doc.append_child(span, d).unwrap();

    doc.normalize(div).unwrap();

    assert_eq!(doc.children(div), &[a, span]);
    assert_eq!(doc.text_content(div), "Hello, Orion!");
    assert_eq!(doc.children(span), &[c]);
    assert_eq!(doc.get(c).unwrap().kind.as_text(), Some("Orion!"));
    assert_eq!(doc.parent(empty), None);
    assert_eq!(doc.parent(b), None);
    assert_eq!(doc.parent(d), None);
}

#[test]
fn replace_child_rejects_invalid_reference_without_mutating_tree() {
    let mut doc = Document::new();
    let root = doc.root();
    let parent = doc.create_element("div");
    let child = doc.create_element("span");
    let detached = doc.create_element("p");
    doc.append_child(root, parent).unwrap();
    doc.append_child(parent, child).unwrap();

    assert!(doc.replace_child(parent, detached, doc.root()).is_err());
    assert_eq!(doc.children(parent), &[child]);
    assert_eq!(doc.parent(detached), None);
}

#[test]
fn insert_before_validates_reference_even_when_nodes_are_identical() {
    let mut doc = Document::new();
    let parent = doc.create_element("div");
    let other_parent = doc.create_element("section");
    let child = doc.create_element("span");
    doc.append_child(doc.root(), parent).unwrap();
    doc.append_child(doc.root(), other_parent).unwrap();
    doc.append_child(parent, child).unwrap();

    assert!(doc.insert_before(parent, child, child).is_ok());
    assert!(doc.insert_before(other_parent, child, child).is_err());
    assert_eq!(doc.children(parent), &[child]);
    assert!(doc.children(other_parent).is_empty());
}

#[test]
fn moving_siblings_and_cross_parent_nodes_keeps_links_consistent() {
    let mut doc = Document::new();
    let root = doc.root();
    let left = doc.create_element("left");
    let right = doc.create_element("right");
    let a = doc.create_element("a");
    let b = doc.create_element("b");
    let c = doc.create_element("c");

    doc.append_child(root, left).unwrap();
    doc.append_child(root, right).unwrap();
    doc.append_child(left, a).unwrap();
    doc.append_child(left, b).unwrap();
    doc.append_child(left, c).unwrap();

    doc.insert_before(left, c, a).unwrap();
    assert_eq!(doc.children(left), &[c, a, b]);
    assert_eq!(doc.parent(c), Some(left));

    doc.append_child(right, a).unwrap();
    assert_eq!(doc.children(left), &[c, b]);
    assert_eq!(doc.children(right), &[a]);
    assert_eq!(doc.parent(a), Some(right));
    assert_eq!(doc.next_sibling(c), Some(b));
    assert_eq!(doc.prev_sibling(a), None);
}

#[test]
fn failed_mutations_leave_the_original_tree_unchanged() {
    let mut doc = Document::new();
    let root = doc.root();
    let parent = doc.create_element("div");
    let child = doc.create_element("span");
    let descendant = doc.create_element("em");
    doc.append_child(root, parent).unwrap();
    doc.append_child(parent, child).unwrap();
    doc.append_child(child, descendant).unwrap();

    assert!(doc.append_child(descendant, parent).is_err());
    assert!(doc.insert_before(parent, descendant, root).is_err());
    assert_eq!(doc.children(root), &[parent]);
    assert_eq!(doc.children(parent), &[child]);
    assert_eq!(doc.children(child), &[descendant]);
    assert_eq!(doc.parent(parent), Some(root));
}

#[test]
fn contains_and_is_connected_follow_tree_relationships() {
    let mut doc = Document::new();
    let root = doc.root();
    let html = doc.create_element("html");
    let body = doc.create_element("body");
    let detached = doc.create_element("aside");
    let nested = doc.create_element("span");

    doc.append_child(root, html).unwrap();
    doc.append_child(html, body).unwrap();
    doc.append_child(detached, nested).unwrap();

    assert!(doc.contains(root, root));
    assert!(doc.contains(html, body));
    assert!(doc.contains(detached, nested));
    assert!(!doc.contains(body, html));
    assert!(!doc.contains(root, detached));
    assert!(!doc.contains(NodeId::from(usize::MAX), nested));

    assert!(doc.is_connected(root));
    assert!(doc.is_connected(html));
    assert!(doc.is_connected(body));
    assert!(!doc.is_connected(detached));
    assert!(!doc.is_connected(nested));

    doc.append_child(body, detached).unwrap();
    assert!(doc.is_connected(detached));
    assert!(doc.is_connected(nested));
}

#[test]
fn attribute_selectors_support_presence_and_value_operators() {
    let mut doc = Document::new();
    let root = doc.root();
    let element = doc.create_element_with_attributes(
        "input",
        vec![
            Attribute::new("type", "text"),
            Attribute::new("data-tags", "alpha beta gamma"),
            Attribute::new("lang", "en-US"),
            Attribute::new("title", "Orion Browser"),
        ],
    );
    doc.append_child(root, element).unwrap();

    assert_eq!(doc.query_selector("input[type]"), Some(element));
    assert_eq!(doc.query_selector("[type=text]"), Some(element));
    assert_eq!(doc.query_selector("[data-tags~=beta]"), Some(element));
    assert_eq!(doc.query_selector("[lang|=en]"), Some(element));
    assert_eq!(doc.query_selector("[title^=Orion]"), Some(element));
    assert_eq!(doc.query_selector("[title$=Browser]"), Some(element));
    assert_eq!(doc.query_selector("[title*='ion Bro']"), Some(element));
    assert_eq!(doc.query_selector("[type=TEXT i]"), Some(element));
    assert_eq!(doc.query_selector("[missing]"), None);
}

#[test]
fn attribute_selector_values_can_contain_spaces() {
    let mut doc = Document::new();
    let element = doc
        .create_element_with_attributes("div", vec![Attribute::new("aria-label", "main content")]);
    doc.append_child(doc.root(), element).unwrap();

    assert_eq!(
        doc.query_selector("[aria-label='main content']"),
        Some(element)
    );
}

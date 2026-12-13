//! DOM selector matching for parsed CSS selectors.

use css::{
    Combinator, ComplexSelector, CompoundSelector, SelectorList, SimpleSelector, Specificity,
};
use dom::{Document, ElementData, Node, NodeId};

/// Returns `true` if `el` matches every simple selector in `compound`.
#[must_use]
pub fn matches_compound(el: &ElementData, compound: &CompoundSelector) -> bool {
    compound.parts.iter().all(|part| match part {
        SimpleSelector::Universal => true,
        SimpleSelector::Type(tag) => el.tag_name.eq_ignore_ascii_case(tag),
        SimpleSelector::Class(class) => el.has_class(class),
        SimpleSelector::Id(id) => el.id() == Some(id.as_str()),
    })
}

/// Returns `true` if `node_id` in `doc` matches `selector`.
#[must_use]
pub fn matches_selector(doc: &Document, node_id: NodeId, selector: &ComplexSelector) -> bool {
    let Some(el) = doc.get(node_id).and_then(Node::as_element) else {
        return false;
    };

    if selector.rest.is_empty() {
        return matches_compound(el, &selector.head);
    }

    let Some((_, last_compound)) = selector.rest.last() else {
        return false;
    };
    if !matches_compound(el, last_compound) {
        return false;
    }

    match_chain_backward(doc, node_id, &selector.head, &selector.rest)
}

fn match_chain_backward(
    doc: &Document,
    current_node: NodeId,
    head: &CompoundSelector,
    rest: &[(Combinator, CompoundSelector)],
) -> bool {
    let Some((&(combinator, _), prefix)) = rest.split_last() else {
        return true;
    };

    let target_compound = match prefix.last() {
        Some((_, comp)) => comp,
        None => head,
    };

    match combinator {
        Combinator::Child => {
            let Some(parent_id) = doc.parent(current_node) else {
                return false;
            };
            let Some(parent_el) = doc.get(parent_id).and_then(Node::as_element) else {
                return false;
            };
            if !matches_compound(parent_el, target_compound) {
                return false;
            }
            if prefix.is_empty() {
                true
            } else {
                match_chain_backward(doc, parent_id, head, prefix)
            }
        }
        Combinator::Descendant => {
            for ancestor_id in doc.ancestors(current_node) {
                let Some(ancestor_el) = doc.get(ancestor_id).and_then(Node::as_element) else {
                    continue;
                };
                if matches_compound(ancestor_el, target_compound)
                    && (prefix.is_empty() || match_chain_backward(doc, ancestor_id, head, prefix))
                {
                    return true;
                }
            }
            false
        }
    }
}

/// If any selector in `list` matches `node_id`, returns the highest matching [`Specificity`].
#[must_use]
pub fn matches_selector_list(
    doc: &Document,
    node_id: NodeId,
    list: &SelectorList,
) -> Option<Specificity> {
    list.selectors
        .iter()
        .filter(|sel| matches_selector(doc, node_id, sel))
        .map(ComplexSelector::specificity)
        .max()
}

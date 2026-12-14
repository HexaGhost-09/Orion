//! Arena-backed DOM [`Document`] implementation with tree mutation, traversal,
//! and basic selector queries.

use error::{ErrorKind, OrionError, Result};

use crate::node::{Attribute, DocumentTypeData, ElementData, Node, NodeId, NodeKind};
use crate::traversal::{AncestorsIter, DescendantsIter};

/// Arena-backed DOM document.
///
/// Node `0` is always the root [`NodeKind::Document`]. Nodes created via
/// [`Document::create_element`], [`Document::create_text`],
/// [`Document::create_comment`], or [`Document::create_doctype`] start detached
/// (`parent == None`) until inserted into the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    nodes: Vec<Node>,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    /// Creates a new empty [`Document`] containing only the root document node.
    #[must_use]
    pub fn new() -> Self {
        Self {
            nodes: vec![Node {
                id: NodeId(0),
                kind: NodeKind::Document,
                parent: None,
                children: Vec::new(),
            }],
        }
    }

    /// Returns the [`NodeId`] of the root [`NodeKind::Document`] node.
    #[must_use]
    pub const fn root(&self) -> NodeId {
        NodeId(0)
    }

    /// Returns a reference to the [`Node`] identified by `id`, if it exists.
    #[must_use]
    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(id.0)
    }

    /// Returns a mutable reference to the [`Node`] identified by `id`, if it exists.
    #[must_use]
    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.nodes.get_mut(id.0)
    }

    /// Returns a slice of all nodes allocated in this document's arena.
    #[must_use]
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    fn alloc_node(&mut self, kind: NodeKind) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(Node {
            id,
            kind,
            parent: None,
            children: Vec::new(),
        });
        id
    }

    /// Creates a detached element node with the given tag name.
    #[must_use]
    pub fn create_element(&mut self, tag_name: impl Into<String>) -> NodeId {
        self.alloc_node(NodeKind::Element(ElementData::new(tag_name)))
    }

    /// Creates a detached element node with the given tag name and attributes.
    #[must_use]
    pub fn create_element_with_attributes(
        &mut self,
        tag_name: impl Into<String>,
        attributes: Vec<Attribute>,
    ) -> NodeId {
        self.alloc_node(NodeKind::Element(ElementData::with_attributes(
            tag_name, attributes,
        )))
    }

    /// Creates a detached text node.
    #[must_use]
    pub fn create_text(&mut self, data: impl Into<String>) -> NodeId {
        self.alloc_node(NodeKind::Text(data.into()))
    }

    /// Creates a detached comment node.
    #[must_use]
    pub fn create_comment(&mut self, data: impl Into<String>) -> NodeId {
        self.alloc_node(NodeKind::Comment(data.into()))
    }

    /// Creates a detached document-type node.
    #[must_use]
    pub fn create_doctype(
        &mut self,
        name: impl Into<String>,
        public_id: impl Into<String>,
        system_id: impl Into<String>,
    ) -> NodeId {
        self.alloc_node(NodeKind::DocumentType(DocumentTypeData::new(
            name, public_id, system_id,
        )))
    }

    fn validate_parent_child(&self, parent: NodeId, child: NodeId) -> Result<()> {
        let Some(parent_node) = self.get(parent) else {
            return Err(OrionError::new(
                ErrorKind::Internal,
                "ORION_DOM_INVALID_PARENT",
                format!("parent node {} does not exist", parent.index()),
            ));
        };

        if self.get(child).is_none() {
            return Err(OrionError::new(
                ErrorKind::Internal,
                "ORION_DOM_INVALID_CHILD",
                format!("child node {} does not exist", child.index()),
            ));
        }

        if child == self.root() {
            return Err(OrionError::new(
                ErrorKind::Internal,
                "ORION_DOM_ROOT_AS_CHILD",
                "cannot insert the root Document node as a child",
            ));
        }

        if !matches!(parent_node.kind, NodeKind::Document | NodeKind::Element(_)) {
            return Err(OrionError::new(
                ErrorKind::Internal,
                "ORION_DOM_INVALID_PARENT_KIND",
                "only Document and Element nodes can have children",
            ));
        }

        if parent == child || self.ancestors(parent).any(|ancestor| ancestor == child) {
            return Err(OrionError::new(
                ErrorKind::Internal,
                "ORION_DOM_HIERARCHY_CYCLE",
                "cannot insert an ancestor node into its own descendant",
            ));
        }

        Ok(())
    }

    fn detach_from_parent(&mut self, child: NodeId) {
        if let Some(old_parent) = self.nodes[child.0].parent.take() {
            self.nodes[old_parent.0]
                .children
                .retain(|&existing| existing != child);
        }
    }

    /// Appends `child` as the last child of `parent`, detaching it from any
    /// previous parent first.
    pub fn append_child(&mut self, parent: NodeId, child: NodeId) -> Result<()> {
        self.validate_parent_child(parent, child)?;
        self.detach_from_parent(child);
        self.nodes[child.0].parent = Some(parent);
        self.nodes[parent.0].children.push(child);
        Ok(())
    }

    /// Inserts `new_child` immediately before `reference_child` under `parent`.
    pub fn insert_before(
        &mut self,
        parent: NodeId,
        new_child: NodeId,
        reference_child: NodeId,
    ) -> Result<()> {
        self.validate_parent_child(parent, new_child)?;
        let ref_pos = self.nodes[parent.0]
            .children
            .iter()
            .position(|&c| c == reference_child)
            .ok_or_else(|| {
                OrionError::new(
                    ErrorKind::Internal,
                    "ORION_DOM_NOT_FOUND",
                    "reference_child is not a child of parent",
                )
            })?;

        self.detach_from_parent(new_child);
        let insert_idx = self.nodes[parent.0]
            .children
            .iter()
            .position(|&c| c == reference_child)
            .unwrap_or(ref_pos);
        self.nodes[new_child.0].parent = Some(parent);
        self.nodes[parent.0].children.insert(insert_idx, new_child);
        Ok(())
    }

    /// Removes `child` from `parent` and leaves it detached in the arena.
    pub fn remove_child(&mut self, parent: NodeId, child: NodeId) -> Result<NodeId> {
        let Some(parent_node) = self.get(parent) else {
            return Err(OrionError::new(
                ErrorKind::Internal,
                "ORION_DOM_INVALID_PARENT",
                format!("parent node {} does not exist", parent.index()),
            ));
        };

        let Some(pos) = parent_node.children.iter().position(|&c| c == child) else {
            return Err(OrionError::new(
                ErrorKind::Internal,
                "ORION_DOM_NOT_FOUND",
                "child is not a child of parent",
            ));
        };

        self.nodes[parent.0].children.remove(pos);
        self.nodes[child.0].parent = None;
        Ok(child)
    }

    /// Detaches `node` from its parent, if it has one.
    pub fn remove_node(&mut self, node: NodeId) -> Result<()> {
        if node == self.root() {
            return Err(OrionError::new(
                ErrorKind::Internal,
                "ORION_DOM_CANNOT_REMOVE_ROOT",
                "cannot remove the root Document node",
            ));
        }
        if self.get(node).is_none() {
            return Err(OrionError::new(
                ErrorKind::Internal,
                "ORION_DOM_NOT_FOUND",
                format!("node {} does not exist", node.index()),
            ));
        }
        self.detach_from_parent(node);
        Ok(())
    }

    /// Inserts `child` as the first child of `parent`.
    pub fn prepend_child(&mut self, parent: NodeId, child: NodeId) -> Result<()> {
        if let Some(first) = self.first_child(parent) {
            self.insert_before(parent, child, first)
        } else {
            self.append_child(parent, child)
        }
    }

    /// Replaces `old_child` with `new_child` and returns the detached old node.
    pub fn replace_child(
        &mut self,
        parent: NodeId,
        new_child: NodeId,
        old_child: NodeId,
    ) -> Result<NodeId> {
        self.validate_parent_child(parent, new_child)?;
        let old_index = self.nodes[parent.0]
            .children
            .iter()
            .position(|&child| child == old_child)
            .ok_or_else(|| {
                OrionError::new(
                    ErrorKind::Internal,
                    "ORION_DOM_NOT_FOUND",
                    "old_child is not a child of parent",
                )
            })?;

        if new_child == old_child {
            return Ok(old_child);
        }

        self.detach_from_parent(new_child);
        let index = self.nodes[parent.0]
            .children
            .iter()
            .position(|&child| child == old_child)
            .unwrap_or(old_index);
        self.nodes[parent.0].children[index] = new_child;
        self.nodes[new_child.0].parent = Some(parent);
        self.nodes[old_child.0].parent = None;
        Ok(old_child)
    }

    /// Creates a detached copy of `node`; descendants are copied when `deep` is true.
    pub fn clone_node(&mut self, node: NodeId, deep: bool) -> Result<NodeId> {
        let source = self.get(node).ok_or_else(|| {
            OrionError::new(
                ErrorKind::Internal,
                "ORION_DOM_NOT_FOUND",
                format!("node {} does not exist", node.index()),
            )
        })?;
        let kind = source.kind.clone();
        let children = if deep {
            source.children.clone()
        } else {
            Vec::new()
        };
        let clone = self.alloc_node(kind);

        for child in children {
            let child_clone = self.clone_node(child, true)?;
            self.append_child(clone, child_clone)?;
        }
        Ok(clone)
    }

    /// Merges adjacent text nodes and removes empty text nodes below `root`.
    ///
    /// This is the DOM `Node.normalize()` operation. The root node itself is retained.
    pub fn normalize(&mut self, root: NodeId) -> Result<()> {
        if self.get(root).is_none() {
            return Err(OrionError::new(
                ErrorKind::Internal,
                "ORION_DOM_NOT_FOUND",
                format!("node {} does not exist", root.index()),
            ));
        }

        let children = self.children(root).to_vec();
        let mut previous_text: Option<NodeId> = None;
        for child in children {
            let is_text = self.get(child).is_some_and(|node| node.kind.is_text());
            if is_text {
                let value = self
                    .get(child)
                    .and_then(|node| node.kind.as_text())
                    .unwrap_or("");
                if value.is_empty() {
                    self.remove_child(root, child)?;
                    continue;
                }
                if let Some(previous) = previous_text {
                    let value = value.to_owned();
                    if let Some(text) = self
                        .get_mut(previous)
                        .and_then(|node| node.kind.as_text_mut())
                    {
                        text.push_str(&value);
                    }
                    self.remove_child(root, child)?;
                } else {
                    previous_text = Some(child);
                }
            } else {
                previous_text = None;
                self.normalize(child)?;
            }
        }
        Ok(())
    }

    /// Returns the parent [`NodeId`] of `id`, if any.
    #[must_use]
    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.get(id).and_then(|node| node.parent)
    }

    /// Returns the ordered slice of child [`NodeId`]s for `id`.
    #[must_use]
    pub fn children(&self, id: NodeId) -> &[NodeId] {
        self.get(id).map_or(&[], |node| node.children.as_slice())
    }

    /// Returns the first child of `id`, if any.
    #[must_use]
    pub fn first_child(&self, id: NodeId) -> Option<NodeId> {
        self.children(id).first().copied()
    }

    /// Returns the last child of `id`, if any.
    #[must_use]
    pub fn last_child(&self, id: NodeId) -> Option<NodeId> {
        self.children(id).last().copied()
    }

    /// Returns the immediately preceding sibling of `id`, if any.
    #[must_use]
    pub fn prev_sibling(&self, id: NodeId) -> Option<NodeId> {
        let parent = self.parent(id)?;
        let siblings = self.children(parent);
        let pos = siblings.iter().position(|&c| c == id)?;
        pos.checked_sub(1).map(|idx| siblings[idx])
    }

    /// Returns the immediately following sibling of `id`, if any.
    #[must_use]
    pub fn next_sibling(&self, id: NodeId) -> Option<NodeId> {
        let parent = self.parent(id)?;
        let siblings = self.children(parent);
        let pos = siblings.iter().position(|&c| c == id)?;
        siblings.get(pos + 1).copied()
    }

    /// Returns a depth-first pre-order iterator over `root` and all its descendants.
    #[must_use]
    pub fn descendants(&self, root: NodeId) -> DescendantsIter<'_> {
        DescendantsIter::new(self, root)
    }

    /// Returns an iterator walking upward through `id`'s ancestors.
    #[must_use]
    pub fn ancestors(&self, id: NodeId) -> AncestorsIter<'_> {
        AncestorsIter::new(self, id)
    }

    /// Returns whether `ancestor` is an inclusive ancestor of `node`.
    ///
    /// A node contains itself. Detached nodes can contain their own descendants.
    #[must_use]
    pub fn contains(&self, ancestor: NodeId, node: NodeId) -> bool {
        if self.get(ancestor).is_none() || self.get(node).is_none() {
            return false;
        }
        node == ancestor || self.ancestors(node).any(|parent| parent == ancestor)
    }

    /// Returns whether `node` is connected to this document's root.
    #[must_use]
    pub fn is_connected(&self, node: NodeId) -> bool {
        self.get(node).is_some() && (node == self.root() || self.ancestors(node).any(|id| id == self.root()))
    }

    /// Computes the DOM `textContent` string for `id`.
    #[must_use]
    pub fn text_content(&self, id: NodeId) -> String {
        let Some(node) = self.get(id) else {
            return String::new();
        };
        match &node.kind {
            NodeKind::Text(data) | NodeKind::Comment(data) => data.clone(),
            NodeKind::DocumentType(_) => String::new(),
            NodeKind::Document | NodeKind::Element(_) => {
                let mut out = String::new();
                for desc in self.descendants(id) {
                    if let Some(NodeKind::Text(data)) = self.get(desc).map(|n| &n.kind) {
                        out.push_str(data);
                    }
                }
                out
            }
        }
    }

    /// Returns the document's `<!DOCTYPE ...>` metadata, if present.
    #[must_use]
    pub fn doctype(&self) -> Option<&DocumentTypeData> {
        self.children(self.root())
            .iter()
            .filter_map(|&id| self.get(id))
            .find_map(|node| node.kind.as_doctype())
    }

    /// Returns the root element of the document (typically `<html>`), if present.
    #[must_use]
    pub fn document_element(&self) -> Option<NodeId> {
        self.children(self.root())
            .iter()
            .copied()
            .find(|&id| self.get(id).is_some_and(|n| n.kind.is_element()))
    }

    /// Finds the first element in tree order whose `id` attribute equals `id`.
    #[must_use]
    pub fn get_element_by_id(&self, id: &str) -> Option<NodeId> {
        if id.is_empty() {
            return None;
        }
        self.descendants(self.root()).find(|&node_id| {
            self.get(node_id)
                .and_then(Node::as_element)
                .and_then(ElementData::id)
                == Some(id)
        })
    }

    /// Returns all elements in tree order matching `tag_name` (ASCII case-insensitive,
    /// or `"*"` for all elements).
    #[must_use]
    pub fn get_elements_by_tag_name(&self, tag_name: &str) -> Vec<NodeId> {
        let match_all = tag_name == "*";
        self.descendants(self.root())
            .filter(|&node_id| {
                self.get(node_id)
                    .and_then(Node::as_element)
                    .is_some_and(|el| match_all || el.tag_name.eq_ignore_ascii_case(tag_name))
            })
            .collect()
    }

    /// Returns all elements in tree order whose `class` attribute contains `class_name`.
    #[must_use]
    pub fn get_elements_by_class_name(&self, class_name: &str) -> Vec<NodeId> {
        if class_name.is_empty() {
            return Vec::new();
        }
        self.descendants(self.root())
            .filter(|&node_id| {
                self.get(node_id)
                    .and_then(Node::as_element)
                    .is_some_and(|el| el.has_class(class_name))
            })
            .collect()
    }

    /// Returns the first element matching a basic selector (`tag`, `#id`, `.class`,
    /// `tag.class`, `tag#id`, or space-separated descendant combinators).
    #[must_use]
    pub fn query_selector(&self, selector: &str) -> Option<NodeId> {
        self.query_selector_all(selector).into_iter().next()
    }

    /// Returns all elements in tree order matching a basic selector (`tag`, `#id`,
    /// `.class`, `tag.class`, `tag#id`, or space-separated descendant combinators).
    #[must_use]
    pub fn query_selector_all(&self, selector: &str) -> Vec<NodeId> {
        let parts = split_selector_chain(selector);
        if parts.is_empty() {
            return Vec::new();
        }

        let mut results = Vec::new();
        for node_id in self.descendants(self.root()) {
            let Some(el) = self.get(node_id).and_then(Node::as_element) else {
                continue;
            };
            let Some(last) = parts.last() else {
                continue;
            };
            if !matches_compound_selector(el, last) {
                continue;
            }

            if parts.len() == 1 || self.matches_ancestor_chain(node_id, &parts[..parts.len() - 1]) {
                results.push(node_id);
            }
        }
        results
    }

    fn matches_ancestor_chain(&self, node_id: NodeId, remaining: &[&str]) -> bool {
        let Some((&target, rest)) = remaining.split_last() else {
            return true;
        };

        for ancestor in self.ancestors(node_id) {
            if let Some(el) = self.get(ancestor).and_then(Node::as_element) {
                if matches_compound_selector(el, target)
                    && self.matches_ancestor_chain(ancestor, rest)
                {
                    return true;
                }
            }
        }
        false
    }
}

fn split_selector_chain(selector: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = None;
    let mut bracket_depth = 0usize;
    let mut quote = None;
    for (index, ch) in selector.char_indices() {
        match ch {
            '\'' | '"' if bracket_depth > 0 => {
                if quote == Some(ch) {
                    quote = None;
                } else if quote.is_none() {
                    quote = Some(ch);
                }
            }
            '[' if quote.is_none() => bracket_depth += 1,
            ']' if quote.is_none() => bracket_depth = bracket_depth.saturating_sub(1),
            ch if ch.is_ascii_whitespace() && bracket_depth == 0 && quote.is_none() => {
                if let Some(begin) = start.take() {
                    parts.push(&selector[begin..index]);
                }
            }
            _ => {}
        }
        if !ch.is_ascii_whitespace() && start.is_none() {
            start = Some(index);
        }
    }
    if let Some(begin) = start {
        parts.push(&selector[begin..]);
    }
    parts
}

fn matches_compound_selector(el: &ElementData, selector: &str) -> bool {
    if selector.is_empty() {
        return false;
    }
    if selector == "*" {
        return true;
    }

    let mut rest = selector;
    if !rest.starts_with(['#', '.', '[', '*']) {
        let end = rest.find(['#', '.', '[']).unwrap_or(rest.len());
        if !el.tag_name.eq_ignore_ascii_case(&rest[..end]) {
            return false;
        }
        rest = &rest[end..];
    } else if let Some(after_universal) = rest.strip_prefix('*') {
        rest = after_universal;
    }

    while !rest.is_empty() {
        if let Some(after_hash) = rest.strip_prefix('#') {
            let end = after_hash.find(['#', '.', '[']).unwrap_or(after_hash.len());
            let id = &after_hash[..end];
            if id.is_empty() || el.id() != Some(id) {
                return false;
            }
            rest = &after_hash[end..];
        } else if let Some(after_dot) = rest.strip_prefix('.') {
            let end = after_dot.find(['#', '.', '[']).unwrap_or(after_dot.len());
            let class = &after_dot[..end];
            if class.is_empty() || !el.has_class(class) {
                return false;
            }
            rest = &after_dot[end..];
        } else if let Some(after_open) = rest.strip_prefix('[') {
            let Some(end) = after_open.find(']') else {
                return false;
            };
            if !matches_attribute_selector(el, &after_open[..end]) {
                return false;
            }
            rest = &after_open[end + 1..];
        } else {
            return false;
        }
    }

    true
}

fn matches_attribute_selector(el: &ElementData, selector: &str) -> bool {
    let selector = selector.trim();
    if selector.is_empty() {
        return false;
    }

    let operators = ["~=", "|=", "^=", "$=", "*=", "="];
    let Some((index, operator)) = operators
        .iter()
        .filter_map(|operator| selector.find(operator).map(|index| (index, *operator)))
        .min_by_key(|(index, _)| *index)
    else {
        return el.has_attribute(selector);
    };

    let name = selector[..index].trim();
    let expression = selector[index + operator.len()..].trim();
    if name.is_empty() || expression.is_empty() {
        return false;
    }

    let (raw_value, case_insensitive) = if let Some(value) = expression.strip_suffix(" i") {
        (value.trim(), true)
    } else if let Some(value) = expression.strip_suffix(" s") {
        (value.trim(), false)
    } else {
        (expression, false)
    };
    let value = if raw_value.len() >= 2
        && ((raw_value.starts_with('"') && raw_value.ends_with('"'))
            || (raw_value.starts_with('\'') && raw_value.ends_with('\'')))
    {
        &raw_value[1..raw_value.len() - 1]
    } else {
        raw_value
    };
    let Some(actual) = el.get_attribute(name) else {
        return false;
    };
    let (actual, value) = if case_insensitive {
        (actual.to_ascii_lowercase(), value.to_ascii_lowercase())
    } else {
        (actual.to_owned(), value.to_owned())
    };

    match operator {
        "=" => actual == value,
        "~=" => actual.split_ascii_whitespace().any(|token| token == value),
        "|=" => {
            actual == value
                || actual
                    .strip_prefix(&value)
                    .is_some_and(|rest| rest.starts_with('-'))
        }
        "^=" => !value.is_empty() && actual.starts_with(&value),
        "$=" => !value.is_empty() && actual.ends_with(&value),
        "*=" => !value.is_empty() && actual.contains(&value),
        _ => false,
    }
}

//! Iterators for traversing DOM trees.

use crate::document::Document;
use crate::node::NodeId;

/// Depth-first pre-order iterator over a subtree rooted at a given [`NodeId`].
///
/// The root node itself is yielded first, followed by its descendants in tree
/// order.
#[derive(Debug)]
pub struct DescendantsIter<'a> {
    document: &'a Document,
    stack: Vec<NodeId>,
}

impl<'a> DescendantsIter<'a> {
    pub(crate) fn new(document: &'a Document, root: NodeId) -> Self {
        let stack = if document.get(root).is_some() {
            vec![root]
        } else {
            Vec::new()
        };
        Self { document, stack }
    }
}

impl Iterator for DescendantsIter<'_> {
    type Item = NodeId;

    fn next(&mut self) -> Option<Self::Item> {
        let current = self.stack.pop()?;
        if let Some(node) = self.document.get(current) {
            for &child in node.children.iter().rev() {
                self.stack.push(child);
            }
        }
        Some(current)
    }
}

/// Iterator walking upward from a node's parent to the document root.
#[derive(Debug)]
pub struct AncestorsIter<'a> {
    document: &'a Document,
    current: Option<NodeId>,
}

impl<'a> AncestorsIter<'a> {
    pub(crate) fn new(document: &'a Document, start: NodeId) -> Self {
        let current = document.parent(start);
        Self { document, current }
    }
}

impl Iterator for AncestorsIter<'_> {
    type Item = NodeId;

    fn next(&mut self) -> Option<Self::Item> {
        let id = self.current?;
        self.current = self.document.parent(id);
        Some(id)
    }
}

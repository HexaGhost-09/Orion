//! Independent layout tree structures separated from DOM nodes.

use dom::NodeId;
use style::ComputedStyle;

use crate::box_model::{Dimensions, Viewport};
use crate::text::TextLine;

/// Arena identifier for a [`LayoutBox`] in a [`LayoutTree`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LayoutNodeId(pub(crate) usize);

impl LayoutNodeId {
    /// Returns the zero-based arena index of this layout box.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0
    }
}

/// Formatting context kind used by a layout box.
///
/// Only [`BlockFlow`](FormattingContext::BlockFlow) and
/// [`InlineFlow`](FormattingContext::InlineFlow) are currently implemented.
/// Flexbox, Grid, Positioning, Tables, and Multicolumn layout are planned for
/// future milestones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FormattingContext {
    /// Normal block formatting context.
    BlockFlow,
    /// Normal inline formatting context.
    InlineFlow,
}

/// Kind of box represented by a [`LayoutBox`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoxKind {
    /// Block-level box (`display: block`).
    BlockNode,
    /// Inline-level box (`display: inline`).
    InlineNode,
    /// Inline-block box (`display: inline-block`).
    InlineBlockNode,
    /// Compiler-synthesized anonymous block wrapping inline siblings next to blocks.
    AnonymousBlock,
    /// Leaf text run produced from a DOM text node.
    TextRun(String),
}

impl BoxKind {
    /// Returns `true` if this box participates in block-level vertical flow.
    #[must_use]
    pub const fn is_block_level(&self) -> bool {
        matches!(self, Self::BlockNode | Self::AnonymousBlock)
    }

    /// Returns `true` if this box participates in inline-level horizontal flow.
    #[must_use]
    pub const fn is_inline_level(&self) -> bool {
        matches!(
            self,
            Self::InlineNode | Self::InlineBlockNode | Self::TextRun(_)
        )
    }
}

/// A single box in the [`LayoutTree`], independent of [`dom::Node`].
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutBox {
    /// Stable identifier within the [`LayoutTree`].
    pub id: LayoutNodeId,
    /// Originating DOM node, or `None` for anonymous wrapper boxes.
    pub dom_node: Option<NodeId>,
    /// Box classification.
    pub kind: BoxKind,
    /// Computed style snapshot used during layout.
    pub style: ComputedStyle,
    /// Calculated box-model geometry.
    pub dimensions: Dimensions,
    /// Laid-out text lines (non-empty for [`BoxKind::TextRun`] or inline text).
    pub lines: Vec<TextLine>,
    /// Whether child/text content exceeded the box's horizontal bounds.
    pub overflow_x: bool,
    /// Whether child/text content exceeded the box's vertical bounds.
    pub overflow_y: bool,
    /// Ordered child layout boxes.
    pub children: Vec<LayoutNodeId>,
}

/// Laid-out tree of [`LayoutBox`]es for a given [`Viewport`].
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutTree {
    pub(crate) boxes: Vec<LayoutBox>,
    pub(crate) root: Option<LayoutNodeId>,
    pub(crate) viewport: Viewport,
}

impl LayoutTree {
    /// Returns the [`Viewport`] used to compute this layout tree.
    #[must_use]
    pub const fn viewport(&self) -> Viewport {
        self.viewport
    }

    /// Returns the root [`LayoutNodeId`], if the document had a visible root element.
    #[must_use]
    pub const fn root(&self) -> Option<LayoutNodeId> {
        self.root
    }

    /// Returns a reference to the [`LayoutBox`] for `id`.
    #[must_use]
    pub fn get(&self, id: LayoutNodeId) -> Option<&LayoutBox> {
        self.boxes.get(id.0)
    }

    /// Returns all [`LayoutBox`]es in allocation order.
    #[must_use]
    pub fn boxes(&self) -> &[LayoutBox] {
        &self.boxes
    }

    /// Finds the [`LayoutBox`] associated with a given DOM [`NodeId`], if visible.
    #[must_use]
    pub fn find_by_dom_node(&self, dom_id: NodeId) -> Option<&LayoutBox> {
        self.boxes
            .iter()
            .find(|b| b.dom_node == Some(dom_id))
    }
}

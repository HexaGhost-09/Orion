//! Block and inline layout engine for Orion.
//!
//! Transforms a styled DOM ([`dom::Document`] + [`style::StyleMap`]) into an
//! independent [`LayoutTree`] with resolved box-model [`Dimensions`], positions,
//! and basic text line layout.
//!
//! ## Supported Layout Features
//! - Block formatting context and normal vertical flow
//! - Inline formatting context with word wrapping and `text-align`
//! - Anonymous block box generation for mixed block/inline children
//! - Configurable [`Viewport`] dimensions
//! - `width`, `height`, `margin` (including `auto` horizontal centering), `padding`, and `border`
//! - Basic horizontal and vertical overflow flags (`overflow_x`, `overflow_y`)
//!
//! ## Currently Unsupported (Planned for Future Milestones)
//! - Flexbox (`display: flex`) and CSS Grid (`display: grid`)
//! - Positioning (`relative`, `absolute`, `fixed`, `sticky`, `z-index`)
//! - CSS Tables (`display: table`, `table-row`, `table-cell`)
//! - Multicolumn layout (`column-count`, `column-width`)
//! - Vertical margin collapsing and floats

pub mod box_model;
pub mod engine;
pub mod text;
pub mod tree;

pub use box_model::{Dimensions, EdgeSizes, Rect, Viewport};
pub use engine::layout_document;
pub use text::{
    layout_text_lines, line_height, measure_text_width, TextLine, GLYPH_ADVANCE_FACTOR,
    LINE_HEIGHT_FACTOR,
};
pub use tree::{BoxKind, FormattingContext, LayoutBox, LayoutNodeId, LayoutTree};

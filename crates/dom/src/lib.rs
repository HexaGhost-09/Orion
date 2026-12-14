//! Document Object Model (DOM) arena, node types, traversal, and basic queries.
//!
//! Provides [`Document`], [`Node`], [`NodeKind`], [`ElementData`],
//! [`DocumentTypeData`], [`Attribute`], tree mutation operations, depth-first
//! and ancestor iterators, and basic selector queries.

pub mod document;
pub mod event;
pub mod node;
pub mod serialize;
pub mod traversal;

pub use document::Document;
pub use event::{
    propagation_path, DomEvent, EventListenerOptions, EventPhase, EventRegistry, EventTargetId,
    ListenerId,
};
pub use node::{Attribute, DocumentTypeData, ElementData, Node, NodeId, NodeKind};
pub use serialize::{serialize, serialize_document};
pub use traversal::{AncestorsIter, DescendantsIter};

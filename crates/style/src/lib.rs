//! CSS selector matching, specificity, cascade, inheritance, and computed styles.
//!
//! This crate is intentionally separate from [`css`] (which handles syntax and
//! parsing) and operates on [`dom::Document`] trees.

pub mod cascade;
pub mod computed;
pub mod matching;

pub use cascade::{compute_styles, Origin, StyleMap, StylesheetSet};
pub use computed::{ComputedBorder, ComputedSize, ComputedStyle, INITIAL_FONT_SIZE_PX};
pub use matching::{matches_compound, matches_selector, matches_selector_list};

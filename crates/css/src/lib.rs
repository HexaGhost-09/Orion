//! CSS tokenizer, selector parser, typed property values, and stylesheet parser.
//!
//! ## Supported CSS Subset
//! - Stylesheets, style rules, comments (`/* ... */`), and invalid-declaration/rule recovery.
//! - Selectors: universal (`*`), type (`div`), class (`.card`), ID (`#main`),
//!   compound selectors, descendant (` `) and child (`>`) combinators, and selector lists.
//! - Properties: `display`, `color`, `background-color`, `width`, `height`,
//!   `margin`, `padding`, `border`, `font-size`, `font-family`, `font-weight`,
//!   and `text-align` (including `inherit`, `initial`, and `!important`).
//!
//! ## Currently Unsupported
//! - Pseudo-classes (`:hover`, `:nth-child()`), pseudo-elements (`::before`), and attribute selectors.
//! - At-rules (`@media`, `@import`, `@font-face`, `@keyframes`).
//! - CSS custom properties (`--var` / `var()`), `calc()`, and `hsl()`/`oklch()` colors.
//! - Longhand `margin-*` / `padding-*` / `border-*` sub-properties.

pub mod parser;
pub mod selector;
pub mod tokenizer;
pub mod value;

pub use parser::{
    parse_declarations, parse_stylesheet, parse_stylesheet_with_errors, CssParseError,
    CssParseResult, Declaration, StyleRule, Stylesheet,
};
pub use selector::{
    parse_selector_list, Combinator, ComplexSelector, CompoundSelector, SelectorList,
    SimpleSelector, Specificity,
};
pub use tokenizer::{tokenize, CssToken};
pub use value::{
    BorderStyle, BorderValue, Color, CssValue, Display, Edges, FontFamily, FontSize, FontWeight,
    GenericFont, Length, LengthUnit, Property, PropertyValue, Size, TextAlign,
};

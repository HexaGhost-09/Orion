//! HTML tokenizer, character-reference decoder, and tree builder for Orion.
//!
//! References the WHATWG HTML Living Standard (§13.2 Parsing HTML documents).
//!
//! ## Implemented Behaviors
//! - State-machine tokenization (`Data`, `Rcdata`, `Rawtext`, `ScriptData`,
//!   tag/attribute states, comments, bogus comments, and `DOCTYPE`).
//! - Named and numeric character reference decoding (`&amp;`, `&lt;`, `&quot;`,
//!   `&#123;`, `&#x1F600;`, Windows-1252 C1 mapping, and `U+FFFD` replacement).
//! - Deduplicated attribute parsing (double-quoted, single-quoted, unquoted,
//!   and boolean attributes).
//! - Tree construction with insertion modes (`Initial`, `BeforeHtml`,
//!   `BeforeHead`, `InHead`, `Text`, `AfterHead`, `InBody`, `AfterBody`,
//!   `AfterAfterBody`), void elements, implicit `html`/`head`/`body`/`p`
//!   recovery, and text-node coalescing.
//!
//! ## Currently Unsupported
//! - Adoption agency algorithm for misnested formatting elements (`<b><i></b></i>`).
//! - Foster parenting and full HTML table/select/template insertion modes.
//! - Foreign content namespaces (SVG and MathML).
//! - Incremental streaming across chunked network buffers and `document.write()`.
//! - Full 2,000+ entry WHATWG named-entity table (currently covers common entities).

pub mod entities;
pub mod tokenizer;
pub mod tree_builder;

pub use tokenizer::{ParseError, Token, Tokenizer, TokenizerState, tokenize};
pub use tree_builder::{
    ParseResult, parse_document, parse_document_with_errors, parse_fragment,
};

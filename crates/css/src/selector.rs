//! CSS selector AST, specificity calculation, and selector list parser.

use std::cmp::Ordering;

use crate::tokenizer::CssToken;

/// CSS selector specificity `(id, class, type)` per Selectors Level 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Specificity {
    /// Count of ID selectors (`#id`).
    pub id: u32,
    /// Count of class selectors (`.class`).
    pub class: u32,
    /// Count of type selectors (`div`, `p`). Universal `*` contributes `0`.
    pub type_sel: u32,
}

impl Specificity {
    /// Zero specificity `(0, 0, 0)`.
    pub const ZERO: Self = Self {
        id: 0,
        class: 0,
        type_sel: 0,
    };

    /// Creates a new [`Specificity`].
    #[must_use]
    pub const fn new(id: u32, class: u32, type_sel: u32) -> Self {
        Self {
            id,
            class,
            type_sel,
        }
    }

    /// Returns the component-wise sum of two specificities.
    #[must_use]
    pub const fn add(self, other: Self) -> Self {
        Self {
            id: self.id + other.id,
            class: self.class + other.class,
            type_sel: self.type_sel + other.type_sel,
        }
    }
}

impl Ord for Specificity {
    fn cmp(&self, other: &Self) -> Ordering {
        self.id
            .cmp(&other.id)
            .then_with(|| self.class.cmp(&other.class))
            .then_with(|| self.type_sel.cmp(&other.type_sel))
    }
}

impl PartialOrd for Specificity {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// A single simple selector component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimpleSelector {
    /// `*`
    Universal,
    /// Element tag name (ASCII-lowercased).
    Type(String),
    /// `.class`
    Class(String),
    /// `#id`
    Id(String),
}

impl SimpleSelector {
    /// Returns the [`Specificity`] contributed by this simple selector.
    #[must_use]
    pub const fn specificity(&self) -> Specificity {
        match self {
            Self::Universal => Specificity::ZERO,
            Self::Type(_) => Specificity::new(0, 0, 1),
            Self::Class(_) => Specificity::new(0, 1, 0),
            Self::Id(_) => Specificity::new(1, 0, 0),
        }
    }
}

/// Sequence of simple selectors matching a single element (for example `div#main.card`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompoundSelector {
    /// Ordered simple selectors in this compound.
    pub parts: Vec<SimpleSelector>,
}

impl CompoundSelector {
    /// Returns the total [`Specificity`] of this compound selector.
    #[must_use]
    pub fn specificity(&self) -> Specificity {
        self.parts
            .iter()
            .fold(Specificity::ZERO, |acc, part| acc.add(part.specificity()))
    }
}

/// Combinator between two [`CompoundSelector`]s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Combinator {
    /// Whitespace (`A B`): `B` is any descendant of `A`.
    Descendant,
    /// `>` (`A > B`): `B` is a direct child of `A`.
    Child,
}

/// A complex selector composed of compound selectors joined by combinators.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComplexSelector {
    /// Leftmost compound selector.
    pub head: CompoundSelector,
    /// Subsequent `(combinator, compound)` pairs in left-to-right order.
    pub rest: Vec<(Combinator, CompoundSelector)>,
}

impl ComplexSelector {
    /// Returns the total [`Specificity`] of this complex selector.
    #[must_use]
    pub fn specificity(&self) -> Specificity {
        self.rest
            .iter()
            .fold(self.head.specificity(), |acc, (_, comp)| {
                acc.add(comp.specificity())
            })
    }
}

/// Comma-separated list of complex selectors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectorList {
    /// Parsed complex selectors in source order.
    pub selectors: Vec<ComplexSelector>,
}

/// Parses a slice of [`CssToken`]s (representing a rule prelude before `{`) into a [`SelectorList`].
#[must_use]
pub fn parse_selector_list(tokens: &[CssToken]) -> Option<SelectorList> {
    let mut selectors = Vec::new();
    for group in tokens.split(|t| matches!(t, CssToken::Comma)) {
        let complex = parse_complex_selector(group)?;
        selectors.push(complex);
    }
    if selectors.is_empty() {
        None
    } else {
        Some(SelectorList { selectors })
    }
}

fn parse_complex_selector(tokens: &[CssToken]) -> Option<ComplexSelector> {
    let trimmed = trim_whitespace(tokens);
    if trimmed.is_empty() {
        return None;
    }

    let mut pos = 0;
    let head = parse_compound(trimmed, &mut pos)?;
    let mut rest = Vec::new();

    while pos < trimmed.len() {
        let mut saw_whitespace = false;
        while matches!(trimmed.get(pos), Some(CssToken::Whitespace)) {
            saw_whitespace = true;
            pos += 1;
        }
        if pos >= trimmed.len() {
            break;
        }

        let combinator = if matches!(trimmed.get(pos), Some(CssToken::Delim('>'))) {
            pos += 1;
            while matches!(trimmed.get(pos), Some(CssToken::Whitespace)) {
                pos += 1;
            }
            Combinator::Child
        } else if saw_whitespace {
            Combinator::Descendant
        } else {
            return None;
        };

        let next_compound = parse_compound(trimmed, &mut pos)?;
        rest.push((combinator, next_compound));
    }

    Some(ComplexSelector { head, rest })
}

fn parse_compound(tokens: &[CssToken], pos: &mut usize) -> Option<CompoundSelector> {
    let mut parts = Vec::new();

    while let Some(tok) = tokens.get(*pos) {
        match tok {
            CssToken::Delim('*') => {
                if !parts.is_empty() {
                    return None;
                }
                parts.push(SimpleSelector::Universal);
                *pos += 1;
            }
            CssToken::Ident(name) => {
                if !parts.is_empty() {
                    return None;
                }
                parts.push(SimpleSelector::Type(name.to_ascii_lowercase()));
                *pos += 1;
            }
            CssToken::Hash(id) => {
                parts.push(SimpleSelector::Id(id.clone()));
                *pos += 1;
            }
            CssToken::Delim('.') => {
                *pos += 1;
                match tokens.get(*pos) {
                    Some(CssToken::Ident(class_name)) => {
                        parts.push(SimpleSelector::Class(class_name.clone()));
                        *pos += 1;
                    }
                    _ => return None,
                }
            }
            CssToken::Whitespace | CssToken::Delim('>') => break,
            _ => return None,
        }
    }

    if parts.is_empty() {
        None
    } else {
        Some(CompoundSelector { parts })
    }
}

fn trim_whitespace(tokens: &[CssToken]) -> &[CssToken] {
    let start = tokens
        .iter()
        .position(|t| !matches!(t, CssToken::Whitespace))
        .unwrap_or(tokens.len());
    let end = tokens
        .iter()
        .rposition(|t| !matches!(t, CssToken::Whitespace))
        .map_or(start, |idx| idx + 1);
    &tokens[start..end]
}

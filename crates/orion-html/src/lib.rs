//! Tiny HTML-like tokenizer prototype; not standards compliant.

use orion_dom::{Document, NodeKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    StartTag(String),
    EndTag(String),
    Text(String),
}

/// Prototype tokenizer. Attributes, comments, entities, raw-text states,
/// malformed-input recovery and the WHATWG tokenizer state machine are TODO.
#[must_use]
pub fn tokenize(input: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut rest = input;

    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("</") {
            if let Some(end) = after.find('>') {
                tokens.push(Token::EndTag(after[..end].trim().to_ascii_lowercase()));
                rest = &after[end + 1..];
                continue;
            }
        } else if let Some(after) = rest.strip_prefix('<') {
            if let Some(end) = after.find('>') {
                let name = after[..end].split_whitespace().next().unwrap_or_default();
                let name = name.trim_end_matches('/');
                if !name.is_empty() {
                    tokens.push(Token::StartTag(name.to_ascii_lowercase()));
                }
                rest = &after[end + 1..];
                continue;
            }
        }

        let next = rest.find('<').unwrap_or(rest.len());
        if next > 0 {
            tokens.push(Token::Text(rest[..next].to_owned()));
            rest = &rest[next..];
        } else {
            tokens.push(Token::Text("<".into()));
            rest = &rest[1..];
        }
    }

    tokens
}

/// Builds a rudimentary tree from the prototype token stream.
#[must_use]
pub fn parse_fragment(input: &str) -> Document {
    let mut document = Document::new();
    let mut stack = vec![document.root()];

    for token in tokenize(input) {
        match token {
            Token::StartTag(name) => {
                if let Some(parent) = stack.last().copied() {
                    if let Some(id) = document.append_child(parent, NodeKind::Element { name }) {
                        stack.push(id);
                    }
                }
            }
            Token::EndTag(name) => {
                if stack.len() > 1 {
                    let matches = stack
                        .last()
                        .and_then(|id| document.get(*id))
                        .is_some_and(|node| {
                            matches!(&node.kind, NodeKind::Element { name: open } if open == &name)
                        });

                    if matches {
                        stack.pop();
                    }
                }
            }
            Token::Text(data) => {
                if let Some(parent) = stack.last().copied() {
                    let _ = document.append_child(parent, NodeKind::Text { data });
                }
            }
        }
    }

    document
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_basic_markup() {
        assert_eq!(
            tokenize("<p>Hello</p>"),
            vec![
                Token::StartTag("p".into()),
                Token::Text("Hello".into()),
                Token::EndTag("p".into()),
            ]
        );
    }

    #[test]
    fn parses_basic_fragment() {
        assert_eq!(parse_fragment("<p>Hello</p>").nodes().len(), 3);
    }
}

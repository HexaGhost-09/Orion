//! CSS tokenizer supporting comments, whitespace, identifiers, numbers,
//! dimensions, percentages, hash tokens, strings, functions, and delimiters.

/// Token emitted by [`tokenize`].
#[derive(Debug, Clone, PartialEq)]
pub enum CssToken {
    /// Coalesced whitespace run.
    Whitespace,
    /// Identifier token (for example `block`, `font-size`).
    Ident(String),
    /// Function name followed immediately by `(` (for example `rgb`).
    Function(String),
    /// Hash token without leading `#` (for example `main`, `ff00aa`).
    Hash(String),
    /// Quoted string literal without outer quotes.
    String(String),
    /// Bare numeric value.
    Number(f32),
    /// Numeric value followed by `%`.
    Percentage(f32),
    /// Numeric value followed by a unit identifier (for example `16px`, `1.5em`).
    Dimension {
        /// Numeric magnitude.
        value: f32,
        /// Lowercased unit suffix.
        unit: String,
    },
    /// `:`
    Colon,
    /// `;`
    Semicolon,
    /// `,`
    Comma,
    /// `{`
    LeftBrace,
    /// `}`
    RightBrace,
    /// `(`
    LeftParen,
    /// `)`
    RightParen,
    /// Any other single character delimiter (`*`, `.`, `>`, `!`, etc.).
    Delim(char),
}

/// Tokenizes a CSS input string into a sequence of [`CssToken`]s.
///
/// CSS comments (`/* ... */`) are stripped during tokenization.
#[must_use]
pub fn tokenize(input: &str) -> Vec<CssToken> {
    let mut tokens = Vec::new();
    let bytes = input.as_bytes();
    let mut pos = 0;

    while pos < bytes.len() {
        // Strip comments /* ... */
        if input[pos..].starts_with("/*") {
            pos += 2;
            if let Some(end) = input[pos..].find("*/") {
                pos += end + 2;
            } else {
                pos = bytes.len();
            }
            continue;
        }

        let Some(ch) = input[pos..].chars().next() else {
            break;
        };

        if is_css_whitespace(ch) {
            while pos < bytes.len() {
                let Some(next_ch) = input[pos..].chars().next() else {
                    break;
                };
                if is_css_whitespace(next_ch) {
                    pos += next_ch.len_utf8();
                } else {
                    break;
                }
            }
            if !matches!(tokens.last(), Some(CssToken::Whitespace)) {
                tokens.push(CssToken::Whitespace);
            }
            continue;
        }

        match ch {
            ':' => {
                tokens.push(CssToken::Colon);
                pos += 1;
            }
            ';' => {
                tokens.push(CssToken::Semicolon);
                pos += 1;
            }
            ',' => {
                tokens.push(CssToken::Comma);
                pos += 1;
            }
            '{' => {
                tokens.push(CssToken::LeftBrace);
                pos += 1;
            }
            '}' => {
                tokens.push(CssToken::RightBrace);
                pos += 1;
            }
            '(' => {
                tokens.push(CssToken::LeftParen);
                pos += 1;
            }
            ')' => {
                tokens.push(CssToken::RightParen);
                pos += 1;
            }
            '"' | '\'' => {
                let (s, next_pos) = read_string(input, pos, ch);
                tokens.push(CssToken::String(s));
                pos = next_pos;
            }
            '#' => {
                pos += 1;
                let start = pos;
                while pos < bytes.len() {
                    let Some(c) = input[pos..].chars().next() else {
                        break;
                    };
                    if is_ident_char(c) {
                        pos += c.len_utf8();
                    } else {
                        break;
                    }
                }
                if pos > start {
                    tokens.push(CssToken::Hash(input[start..pos].to_owned()));
                } else {
                    tokens.push(CssToken::Delim('#'));
                }
            }
            c if is_number_start(input, pos) => {
                let (num, next_pos) = read_number(input, pos);
                pos = next_pos;
                if input[pos..].starts_with('%') {
                    pos += 1;
                    tokens.push(CssToken::Percentage(num));
                } else if pos < bytes.len() && is_ident_start(input, pos) {
                    let (unit, after_unit) = read_ident(input, pos);
                    pos = after_unit;
                    tokens.push(CssToken::Dimension {
                        value: num,
                        unit: unit.to_ascii_lowercase(),
                    });
                } else {
                    tokens.push(CssToken::Number(num));
                }
            }
            c if is_ident_start(input, pos) => {
                let (ident, next_pos) = read_ident(input, pos);
                pos = next_pos;
                if input[pos..].starts_with('(') {
                    pos += 1;
                    tokens.push(CssToken::Function(ident.to_ascii_lowercase()));
                } else {
                    tokens.push(CssToken::Ident(ident));
                }
            }
            other => {
                tokens.push(CssToken::Delim(other));
                pos += other.len_utf8();
            }
        }
    }

    tokens
}

const fn is_css_whitespace(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\n' | '\r' | '\x0C')
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || !ch.is_ascii()
}

fn is_ident_start(input: &str, pos: usize) -> bool {
    let rem = &input[pos..];
    let Some(first) = rem.chars().next() else {
        return false;
    };
    if first.is_ascii_alphabetic() || first == '_' || !first.is_ascii() {
        return true;
    }
    if first == '-' {
        let after = &rem[1..];
        return after.chars().next().is_some_and(|second| {
            second.is_ascii_alphabetic() || second == '_' || second == '-' || !second.is_ascii()
        });
    }
    false
}

fn is_number_start(input: &str, pos: usize) -> bool {
    let rem = &input[pos..];
    let bytes = rem.as_bytes();
    match bytes.first() {
        Some(b'0'..=b'9') => true,
        Some(b'.') => bytes.get(1).is_some_and(u8::is_ascii_digit),
        Some(b'+' | b'-') => match bytes.get(1) {
            Some(b'0'..=b'9') => true,
            Some(b'.') => bytes.get(2).is_some_and(u8::is_ascii_digit),
            _ => false,
        },
        _ => false,
    }
}

fn read_ident(input: &str, mut pos: usize) -> (String, usize) {
    let start = pos;
    while pos < input.len() {
        let Some(c) = input[pos..].chars().next() else {
            break;
        };
        if is_ident_char(c) {
            pos += c.len_utf8();
        } else {
            break;
        }
    }
    (input[start..pos].to_owned(), pos)
}

fn read_number(input: &str, mut pos: usize) -> (f32, usize) {
    let start = pos;
    if input[pos..].starts_with(['+', '-']) {
        pos += 1;
    }
    while pos < input.len() && input.as_bytes()[pos].is_ascii_digit() {
        pos += 1;
    }
    if input[pos..].starts_with('.')
        && input
            .as_bytes()
            .get(pos + 1)
            .is_some_and(u8::is_ascii_digit)
    {
        pos += 1;
        while pos < input.len() && input.as_bytes()[pos].is_ascii_digit() {
            pos += 1;
        }
    }
    let parsed = input[start..pos].parse::<f32>().unwrap_or(0.0);
    (parsed, pos)
}

fn read_string(input: &str, mut pos: usize, quote: char) -> (String, usize) {
    pos += quote.len_utf8();
    let mut out = String::new();
    while pos < input.len() {
        let Some(ch) = input[pos..].chars().next() else {
            break;
        };
        pos += ch.len_utf8();
        if ch == quote {
            break;
        }
        if ch == '\\' {
            if let Some(escaped) = input[pos..].chars().next() {
                pos += escaped.len_utf8();
                out.push(escaped);
            }
            continue;
        }
        if ch == '\n' {
            // Unescaped newline terminates a bad CSS string.
            break;
        }
        out.push(ch);
    }
    (out, pos)
}

//! WHATWG-inspired HTML state-machine tokenizer (§13.2.5).

use dom::Attribute;

use crate::entities::decode_character_reference;

/// Diagnostic error recorded during HTML tokenization or tree construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Byte offset in the input HTML where the error was observed.
    pub offset: usize,
    /// Human-readable description of the specification deviation.
    pub message: String,
}

impl ParseError {
    /// Creates a new [`ParseError`].
    #[must_use]
    pub fn new(offset: usize, message: impl Into<String>) -> Self {
        Self {
            offset,
            message: message.into(),
        }
    }
}

/// Token emitted by the HTML [`Tokenizer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// `<!DOCTYPE ...>` declaration.
    Doctype {
        /// Document type name, if present.
        name: Option<String>,
        /// Public identifier, if present.
        public_id: Option<String>,
        /// System identifier, if present.
        system_id: Option<String>,
        /// Whether the DOCTYPE forces quirks mode.
        force_quirks: bool,
    },
    /// Opening tag (`<tag ...>` or `<tag .../>`).
    StartTag {
        /// ASCII-lowercased tag name.
        name: String,
        /// Deduplicated tag attributes in source order.
        attributes: Vec<Attribute>,
        /// Whether a trailing `/` was present.
        self_closing: bool,
    },
    /// Closing tag (`</tag>`).
    EndTag {
        /// ASCII-lowercased tag name.
        name: String,
    },
    /// Comment (`<!-- ... -->` or bogus comment).
    Comment(String),
    /// Coalesced text run.
    Text(String),
    /// End of input stream.
    Eof,
}

/// Tokenizer state machine states (subset of WHATWG HTML §13.2.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenizerState {
    /// Normal character data.
    Data,
    /// Character data inside `<title>` or `<textarea>` (decodes entities).
    Rcdata,
    /// Raw text inside `<style>` (no entity decoding).
    Rawtext,
    /// Script data inside `<script>`.
    ScriptData,
    /// Immediately after `<` in `Data` state.
    TagOpen,
    /// Immediately after `</`.
    EndTagOpen,
    /// Reading tag name.
    TagName,
    /// Expecting `/` or `>` after `/` in a tag.
    SelfClosingStartTag,
    /// Expecting an attribute name or `>` / `/`.
    BeforeAttributeName,
    /// Reading an attribute name.
    AttributeName,
    /// After attribute name, expecting `=`, another attribute, or `>`.
    AfterAttributeName,
    /// After `=`, expecting quoted or unquoted attribute value.
    BeforeAttributeValue,
    /// Double-quoted attribute value.
    AttributeValueDoubleQuoted,
    /// Single-quoted attribute value.
    AttributeValueSingleQuoted,
    /// Unquoted attribute value.
    AttributeValueUnquoted,
    /// Immediately after closing quote of an attribute value.
    AfterAttributeValueQuoted,
    /// After `<!`.
    MarkupDeclarationOpen,
    /// After `<!--`.
    CommentStart,
    /// After `<!---`.
    CommentStartDash,
    /// Inside comment body.
    Comment,
    /// After `-` inside comment.
    CommentEndDash,
    /// After `--` inside comment.
    CommentEnd,
    /// After `--!` inside comment.
    CommentEndBang,
    /// Fallback for malformed `<!...>` declarations.
    BogusComment,
    /// Inside `<!DOCTYPE`.
    Doctype,
    /// Before DOCTYPE name.
    BeforeDoctypeName,
    /// Reading DOCTYPE name.
    DoctypeName,
    /// After DOCTYPE name.
    AfterDoctypeName,
    /// After `PUBLIC` keyword.
    AfterDoctypePublicKeyword,
    /// Before quoted public identifier.
    BeforeDoctypePublicIdentifier,
    /// Inside double-quoted public identifier.
    DoctypePublicIdentifierDoubleQuoted,
    /// Inside single-quoted public identifier.
    DoctypePublicIdentifierSingleQuoted,
    /// After closing quote of public identifier.
    AfterDoctypePublicIdentifier,
    /// Between public and system identifiers.
    BetweenDoctypePublicAndSystemIdentifiers,
    /// After `SYSTEM` keyword.
    AfterDoctypeSystemKeyword,
    /// Before quoted system identifier.
    BeforeDoctypeSystemIdentifier,
    /// Inside double-quoted system identifier.
    DoctypeSystemIdentifierDoubleQuoted,
    /// Inside single-quoted system identifier.
    DoctypeSystemIdentifierSingleQuoted,
    /// After closing quote of system identifier.
    AfterDoctypeSystemIdentifier,
    /// Ignoring rest of malformed DOCTYPE until `>`.
    BogusDoctype,
}

#[derive(Debug, Clone)]
enum PendingTag {
    Start {
        name: String,
        attributes: Vec<Attribute>,
        self_closing: bool,
    },
    End {
        name: String,
    },
}

#[derive(Debug, Clone)]
struct PendingAttribute {
    name: String,
    value: String,
}

#[derive(Debug, Clone)]
struct PendingDoctype {
    name: Option<String>,
    public_id: Option<String>,
    system_id: Option<String>,
    force_quirks: bool,
}

/// Tokenizes an HTML string into a vector of [`Token`]s (excluding `Eof`).
#[must_use]
pub fn tokenize(input: &str) -> Vec<Token> {
    let mut tokenizer = Tokenizer::new(input);
    let mut tokens = Vec::new();
    loop {
        let token = tokenizer.next_token();
        if matches!(token, Token::Eof) {
            break;
        }
        tokens.push(token);
    }
    tokens
}

/// Streaming HTML state-machine tokenizer.
#[derive(Debug)]
pub struct Tokenizer<'a> {
    input: &'a str,
    pos: usize,
    state: TokenizerState,
    text_buf: String,
    last_start_tag: Option<String>,
    current_tag: Option<PendingTag>,
    current_attr: Option<PendingAttribute>,
    current_comment: String,
    current_doctype: Option<PendingDoctype>,
    errors: Vec<ParseError>,
    eof_emitted: bool,
}

impl<'a> Tokenizer<'a> {
    /// Creates a new [`Tokenizer`] positioned at the start of `input`.
    #[must_use]
    pub const fn new(input: &'a str) -> Self {
        Self {
            input,
            pos: 0,
            state: TokenizerState::Data,
            text_buf: String::new(),
            last_start_tag: None,
            current_tag: None,
            current_attr: None,
            current_comment: String::new(),
            current_doctype: None,
            errors: Vec::new(),
            eof_emitted: false,
        }
    }

    /// Switches the tokenizer state (used by tree construction for RCDATA/RAWTEXT/script).
    pub fn set_state(&mut self, state: TokenizerState) {
        self.state = state;
    }

    /// Returns accumulated parse errors observed during tokenization.
    #[must_use]
    pub fn errors(&self) -> &[ParseError] {
        &self.errors
    }

    /// Consumes and returns accumulated parse errors.
    pub fn take_errors(&mut self) -> Vec<ParseError> {
        std::mem::take(&mut self.errors)
    }

    fn peek(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    fn next_char(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn remaining(&self) -> &'a str {
        &self.input[self.pos..]
    }

    fn starts_with_ignore_ascii_case(&self, prefix: &str) -> bool {
        let rem = self.remaining();
        rem.get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
    }

    fn record_error(&mut self, msg: impl Into<String>) {
        self.errors.push(ParseError::new(self.pos, msg));
    }

    fn flush_text(&mut self) -> Option<Token> {
        if self.text_buf.is_empty() {
            None
        } else {
            Some(Token::Text(std::mem::take(&mut self.text_buf)))
        }
    }

    fn start_attribute(&mut self, ch: char) {
        self.finish_attribute();
        self.current_attr = Some(PendingAttribute {
            name: ch.to_ascii_lowercase().to_string(),
            value: String::new(),
        });
    }

    fn finish_attribute(&mut self) {
        let Some(attr) = self.current_attr.take() else {
            return;
        };
        if let Some(PendingTag::Start { attributes, .. }) = &mut self.current_tag {
            if attributes.iter().any(|existing| existing.name == attr.name) {
                self.record_error(format!("duplicate attribute `{}`", attr.name));
            } else {
                attributes.push(Attribute::new(attr.name, attr.value));
            }
        } else if let Some(PendingTag::End { .. }) = &self.current_tag {
            self.record_error("attributes are not allowed on end tags");
        }
    }

    fn emit_current_tag(&mut self) -> Token {
        self.finish_attribute();
        match self.current_tag.take() {
            Some(PendingTag::Start {
                name,
                attributes,
                self_closing,
            }) => {
                self.last_start_tag = Some(name.clone());
                Token::StartTag {
                    name,
                    attributes,
                    self_closing,
                }
            }
            Some(PendingTag::End { name }) => Token::EndTag { name },
            None => Token::Eof,
        }
    }

    fn emit_current_doctype(&mut self) -> Token {
        match self.current_doctype.take() {
            Some(dt) => Token::Doctype {
                name: dt.name,
                public_id: dt.public_id,
                system_id: dt.system_id,
                force_quirks: dt.force_quirks,
            },
            None => Token::Doctype {
                name: None,
                public_id: None,
                system_id: None,
                force_quirks: true,
            },
        }
    }

    fn matches_last_start_tag(&self, end_tag_name: &str) -> bool {
        self.last_start_tag
            .as_deref()
            .is_some_and(|last| last.eq_ignore_ascii_case(end_tag_name))
    }

    /// Advances the tokenizer and returns the next [`Token`].
    pub fn next_token(&mut self) -> Token {
        loop {
            match self.state {
                TokenizerState::Data => match self.next_char() {
                    Some('&') => {
                        if let Some((decoded, consumed)) =
                            decode_character_reference(self.remaining(), false)
                        {
                            self.pos += consumed;
                            self.text_buf.push_str(&decoded);
                        } else {
                            self.text_buf.push('&');
                        }
                    }
                    Some('<') => {
                        self.state = TokenizerState::TagOpen;
                        if let Some(tok) = self.flush_text() {
                            return tok;
                        }
                    }
                    Some('\0') => {
                        self.record_error("unexpected null character in data state");
                        self.text_buf.push('\u{FFFD}');
                    }
                    Some(ch) => self.text_buf.push(ch),
                    None => {
                        if let Some(tok) = self.flush_text() {
                            return tok;
                        }
                        self.eof_emitted = true;
                        return Token::Eof;
                    }
                },

                TokenizerState::Rcdata => match self.next_char() {
                    Some('&') => {
                        if let Some((decoded, consumed)) =
                            decode_character_reference(self.remaining(), false)
                        {
                            self.pos += consumed;
                            self.text_buf.push_str(&decoded);
                        } else {
                            self.text_buf.push('&');
                        }
                    }
                    Some('<') => {
                        if let Some(end_name) = self.try_consume_matching_raw_end_tag() {
                            let pending = self.flush_text();
                            self.state = TokenizerState::Data;
                            if let Some(tok) = pending {
                                // Re-queue end tag by rewinding? Instead, store pending tag and
                                // emit text first; next call will emit the end tag if we rewind.
                                // Simpler: rewind before `<` and switch to EndTagOpen only if
                                // matching; let's handle cleanly below.
                                let _ = end_name;
                                return tok;
                            }
                            return Token::EndTag { name: end_name };
                        }
                        self.text_buf.push('<');
                    }
                    Some('\0') => {
                        self.record_error("unexpected null character in RCDATA");
                        self.text_buf.push('\u{FFFD}');
                    }
                    Some(ch) => self.text_buf.push(ch),
                    None => {
                        if let Some(tok) = self.flush_text() {
                            return tok;
                        }
                        return Token::Eof;
                    }
                },

                TokenizerState::Rawtext | TokenizerState::ScriptData => match self.next_char() {
                    Some('<') => {
                        if let Some(end_name) = self.try_consume_matching_raw_end_tag() {
                            let pending = self.flush_text();
                            self.state = TokenizerState::Data;
                            if let Some(tok) = pending {
                                return tok;
                            }
                            return Token::EndTag { name: end_name };
                        }
                        self.text_buf.push('<');
                    }
                    Some('\0') => {
                        self.record_error("unexpected null character in rawtext/script");
                        self.text_buf.push('\u{FFFD}');
                    }
                    Some(ch) => self.text_buf.push(ch),
                    None => {
                        if let Some(tok) = self.flush_text() {
                            return tok;
                        }
                        return Token::Eof;
                    }
                },

                TokenizerState::TagOpen => match self.next_char() {
                    Some('!') => self.state = TokenizerState::MarkupDeclarationOpen,
                    Some('/') => self.state = TokenizerState::EndTagOpen,
                    Some(ch) if ch.is_ascii_alphabetic() => {
                        self.current_tag = Some(PendingTag::Start {
                            name: ch.to_ascii_lowercase().to_string(),
                            attributes: Vec::new(),
                            self_closing: false,
                        });
                        self.state = TokenizerState::TagName;
                    }
                    Some('?') => {
                        self.record_error("unexpected question mark instead of tag name");
                        self.current_comment.clear();
                        self.current_comment.push('?');
                        self.state = TokenizerState::BogusComment;
                    }
                    Some(ch) => {
                        self.record_error("invalid first character of tag name");
                        self.text_buf.push('<');
                        self.text_buf.push(ch);
                        self.state = TokenizerState::Data;
                    }
                    None => {
                        self.record_error("eof before tag name");
                        self.text_buf.push('<');
                        self.state = TokenizerState::Data;
                    }
                },

                TokenizerState::EndTagOpen => match self.next_char() {
                    Some(ch) if ch.is_ascii_alphabetic() => {
                        self.current_tag = Some(PendingTag::End {
                            name: ch.to_ascii_lowercase().to_string(),
                        });
                        self.state = TokenizerState::TagName;
                    }
                    Some('>') => {
                        self.record_error("missing end tag name");
                        self.state = TokenizerState::Data;
                    }
                    Some(ch) => {
                        self.record_error("invalid first character of end tag name");
                        self.current_comment.clear();
                        self.pos -= ch.len_utf8();
                        self.state = TokenizerState::BogusComment;
                    }
                    None => {
                        self.record_error("eof before end tag name");
                        self.text_buf.push_str("</");
                        self.state = TokenizerState::Data;
                    }
                },

                TokenizerState::TagName => match self.next_char() {
                    Some(ch) if is_html_whitespace(ch) => {
                        self.state = TokenizerState::BeforeAttributeName;
                    }
                    Some('/') => self.state = TokenizerState::SelfClosingStartTag,
                    Some('>') => {
                        self.state = TokenizerState::Data;
                        return self.emit_current_tag();
                    }
                    Some('\0') => {
                        self.record_error("unexpected null character in tag name");
                        self.push_tag_name_char('\u{FFFD}');
                    }
                    Some(ch) => self.push_tag_name_char(ch.to_ascii_lowercase()),
                    None => {
                        self.record_error("eof in tag");
                        self.current_tag = None;
                        return Token::Eof;
                    }
                },

                TokenizerState::SelfClosingStartTag => match self.next_char() {
                    Some('>') => {
                        if let Some(PendingTag::Start { self_closing, .. }) = &mut self.current_tag
                        {
                            *self_closing = true;
                        } else {
                            self.record_error("end tag cannot be self-closing");
                        }
                        self.state = TokenizerState::Data;
                        return self.emit_current_tag();
                    }
                    Some(ch) => {
                        self.record_error("unexpected solidus in tag");
                        self.pos -= ch.len_utf8();
                        self.state = TokenizerState::BeforeAttributeName;
                    }
                    None => {
                        self.record_error("eof in tag");
                        self.current_tag = None;
                        return Token::Eof;
                    }
                },

                TokenizerState::BeforeAttributeName => match self.next_char() {
                    Some(ch) if is_html_whitespace(ch) => {}
                    Some('/') => self.state = TokenizerState::SelfClosingStartTag,
                    Some('>') => {
                        self.state = TokenizerState::Data;
                        return self.emit_current_tag();
                    }
                    Some('=') => {
                        self.record_error("unexpected equals sign before attribute name");
                        self.start_attribute('=');
                        self.state = TokenizerState::AttributeName;
                    }
                    Some('\0') => {
                        self.record_error("unexpected null character in attribute name");
                        self.start_attribute('\u{FFFD}');
                        self.state = TokenizerState::AttributeName;
                    }
                    Some(ch) => {
                        self.start_attribute(ch);
                        self.state = TokenizerState::AttributeName;
                    }
                    None => {
                        self.record_error("eof in tag");
                        self.current_tag = None;
                        return Token::Eof;
                    }
                },

                TokenizerState::AttributeName => match self.next_char() {
                    Some(ch) if is_html_whitespace(ch) => {
                        self.state = TokenizerState::AfterAttributeName;
                    }
                    Some('/') => self.state = TokenizerState::SelfClosingStartTag,
                    Some('=') => self.state = TokenizerState::BeforeAttributeValue,
                    Some('>') => {
                        self.state = TokenizerState::Data;
                        return self.emit_current_tag();
                    }
                    Some('\0') => {
                        self.record_error("unexpected null character in attribute name");
                        if let Some(attr) = &mut self.current_attr {
                            attr.name.push('\u{FFFD}');
                        }
                    }
                    Some(ch) => {
                        if let Some(attr) = &mut self.current_attr {
                            attr.name.push(ch.to_ascii_lowercase());
                        }
                    }
                    None => {
                        self.record_error("eof in tag");
                        self.current_attr = None;
                        self.current_tag = None;
                        return Token::Eof;
                    }
                },

                TokenizerState::AfterAttributeName => match self.next_char() {
                    Some(ch) if is_html_whitespace(ch) => {}
                    Some('/') => self.state = TokenizerState::SelfClosingStartTag,
                    Some('=') => self.state = TokenizerState::BeforeAttributeValue,
                    Some('>') => {
                        self.state = TokenizerState::Data;
                        return self.emit_current_tag();
                    }
                    Some('\0') => {
                        self.record_error("unexpected null character in attribute name");
                        self.start_attribute('\u{FFFD}');
                        self.state = TokenizerState::AttributeName;
                    }
                    Some(ch) => {
                        self.start_attribute(ch);
                        self.state = TokenizerState::AttributeName;
                    }
                    None => {
                        self.record_error("eof in tag");
                        self.current_attr = None;
                        self.current_tag = None;
                        return Token::Eof;
                    }
                },

                TokenizerState::BeforeAttributeValue => match self.next_char() {
                    Some(ch) if is_html_whitespace(ch) => {}
                    Some('"') => self.state = TokenizerState::AttributeValueDoubleQuoted,
                    Some('\'') => self.state = TokenizerState::AttributeValueSingleQuoted,
                    Some('>') => {
                        self.record_error("missing attribute value");
                        self.state = TokenizerState::Data;
                        return self.emit_current_tag();
                    }
                    Some(ch) => {
                        self.pos -= ch.len_utf8();
                        self.state = TokenizerState::AttributeValueUnquoted;
                    }
                    None => {
                        self.record_error("eof in tag");
                        self.current_attr = None;
                        self.current_tag = None;
                        return Token::Eof;
                    }
                },

                TokenizerState::AttributeValueDoubleQuoted => match self.next_char() {
                    Some('"') => self.state = TokenizerState::AfterAttributeValueQuoted,
                    Some('&') => {
                        if let Some((decoded, consumed)) =
                            decode_character_reference(self.remaining(), true)
                        {
                            self.pos += consumed;
                            if let Some(attr) = &mut self.current_attr {
                                attr.value.push_str(&decoded);
                            }
                        } else if let Some(attr) = &mut self.current_attr {
                            attr.value.push('&');
                        }
                    }
                    Some('\0') => {
                        self.record_error("unexpected null character in attribute value");
                        if let Some(attr) = &mut self.current_attr {
                            attr.value.push('\u{FFFD}');
                        }
                    }
                    Some(ch) => {
                        if let Some(attr) = &mut self.current_attr {
                            attr.value.push(ch);
                        }
                    }
                    None => {
                        self.record_error("eof in attribute value");
                        self.current_attr = None;
                        self.current_tag = None;
                        return Token::Eof;
                    }
                },

                TokenizerState::AttributeValueSingleQuoted => match self.next_char() {
                    Some('\'') => self.state = TokenizerState::AfterAttributeValueQuoted,
                    Some('&') => {
                        if let Some((decoded, consumed)) =
                            decode_character_reference(self.remaining(), true)
                        {
                            self.pos += consumed;
                            if let Some(attr) = &mut self.current_attr {
                                attr.value.push_str(&decoded);
                            }
                        } else if let Some(attr) = &mut self.current_attr {
                            attr.value.push('&');
                        }
                    }
                    Some('\0') => {
                        self.record_error("unexpected null character in attribute value");
                        if let Some(attr) = &mut self.current_attr {
                            attr.value.push('\u{FFFD}');
                        }
                    }
                    Some(ch) => {
                        if let Some(attr) = &mut self.current_attr {
                            attr.value.push(ch);
                        }
                    }
                    None => {
                        self.record_error("eof in attribute value");
                        self.current_attr = None;
                        self.current_tag = None;
                        return Token::Eof;
                    }
                },

                TokenizerState::AttributeValueUnquoted => match self.next_char() {
                    Some(ch) if is_html_whitespace(ch) => {
                        self.state = TokenizerState::BeforeAttributeName;
                    }
                    Some('&') => {
                        if let Some((decoded, consumed)) =
                            decode_character_reference(self.remaining(), true)
                        {
                            self.pos += consumed;
                            if let Some(attr) = &mut self.current_attr {
                                attr.value.push_str(&decoded);
                            }
                        } else if let Some(attr) = &mut self.current_attr {
                            attr.value.push('&');
                        }
                    }
                    Some('>') => {
                        self.state = TokenizerState::Data;
                        return self.emit_current_tag();
                    }
                    Some('\0') => {
                        self.record_error("unexpected null character in attribute value");
                        if let Some(attr) = &mut self.current_attr {
                            attr.value.push('\u{FFFD}');
                        }
                    }
                    Some(ch) => {
                        if let Some(attr) = &mut self.current_attr {
                            attr.value.push(ch);
                        }
                    }
                    None => {
                        self.record_error("eof in attribute value");
                        self.current_attr = None;
                        self.current_tag = None;
                        return Token::Eof;
                    }
                },

                TokenizerState::AfterAttributeValueQuoted => match self.next_char() {
                    Some(ch) if is_html_whitespace(ch) => {
                        self.state = TokenizerState::BeforeAttributeName;
                    }
                    Some('/') => self.state = TokenizerState::SelfClosingStartTag,
                    Some('>') => {
                        self.state = TokenizerState::Data;
                        return self.emit_current_tag();
                    }
                    Some(ch) => {
                        self.record_error("missing whitespace between attributes");
                        self.pos -= ch.len_utf8();
                        self.state = TokenizerState::BeforeAttributeName;
                    }
                    None => {
                        self.record_error("eof in tag");
                        self.current_attr = None;
                        self.current_tag = None;
                        return Token::Eof;
                    }
                },

                TokenizerState::MarkupDeclarationOpen => {
                    if self.remaining().starts_with("--") {
                        self.pos += 2;
                        self.current_comment.clear();
                        self.state = TokenizerState::CommentStart;
                    } else if self.starts_with_ignore_ascii_case("DOCTYPE") {
                        self.pos += "DOCTYPE".len();
                        self.state = TokenizerState::Doctype;
                    } else {
                        self.record_error("incorrectly opened comment");
                        self.current_comment.clear();
                        self.state = TokenizerState::BogusComment;
                    }
                }

                TokenizerState::CommentStart => match self.next_char() {
                    Some('-') => self.state = TokenizerState::CommentStartDash,
                    Some('>') => {
                        self.record_error("abrupt closing of empty comment");
                        self.state = TokenizerState::Data;
                        return Token::Comment(std::mem::take(&mut self.current_comment));
                    }
                    Some(ch) => {
                        self.pos -= ch.len_utf8();
                        self.state = TokenizerState::Comment;
                    }
                    None => {
                        self.record_error("eof in comment");
                        self.state = TokenizerState::Data;
                        return Token::Comment(std::mem::take(&mut self.current_comment));
                    }
                },

                TokenizerState::CommentStartDash => match self.next_char() {
                    Some('-') => self.state = TokenizerState::CommentEnd,
                    Some('>') => {
                        self.record_error("abrupt closing of empty comment");
                        self.state = TokenizerState::Data;
                        return Token::Comment(std::mem::take(&mut self.current_comment));
                    }
                    Some(ch) => {
                        self.current_comment.push('-');
                        self.pos -= ch.len_utf8();
                        self.state = TokenizerState::Comment;
                    }
                    None => {
                        self.record_error("eof in comment");
                        self.state = TokenizerState::Data;
                        return Token::Comment(std::mem::take(&mut self.current_comment));
                    }
                },

                TokenizerState::Comment => match self.next_char() {
                    Some('-') => self.state = TokenizerState::CommentEndDash,
                    Some('\0') => {
                        self.record_error("unexpected null character in comment");
                        self.current_comment.push('\u{FFFD}');
                    }
                    Some(ch) => self.current_comment.push(ch),
                    None => {
                        self.record_error("eof in comment");
                        self.state = TokenizerState::Data;
                        return Token::Comment(std::mem::take(&mut self.current_comment));
                    }
                },

                TokenizerState::CommentEndDash => match self.next_char() {
                    Some('-') => self.state = TokenizerState::CommentEnd,
                    Some(ch) => {
                        self.current_comment.push('-');
                        self.pos -= ch.len_utf8();
                        self.state = TokenizerState::Comment;
                    }
                    None => {
                        self.record_error("eof in comment");
                        self.state = TokenizerState::Data;
                        return Token::Comment(std::mem::take(&mut self.current_comment));
                    }
                },

                TokenizerState::CommentEnd => match self.next_char() {
                    Some('>') => {
                        self.state = TokenizerState::Data;
                        return Token::Comment(std::mem::take(&mut self.current_comment));
                    }
                    Some('!') => self.state = TokenizerState::CommentEndBang,
                    Some('-') => self.current_comment.push('-'),
                    Some(ch) => {
                        self.current_comment.push_str("--");
                        self.pos -= ch.len_utf8();
                        self.state = TokenizerState::Comment;
                    }
                    None => {
                        self.record_error("eof in comment");
                        self.state = TokenizerState::Data;
                        return Token::Comment(std::mem::take(&mut self.current_comment));
                    }
                },

                TokenizerState::CommentEndBang => match self.next_char() {
                    Some('-') => {
                        self.current_comment.push_str("--!");
                        self.state = TokenizerState::CommentEndDash;
                    }
                    Some('>') => {
                        self.record_error("incorrectly closed comment");
                        self.state = TokenizerState::Data;
                        return Token::Comment(std::mem::take(&mut self.current_comment));
                    }
                    Some(ch) => {
                        self.current_comment.push_str("--!");
                        self.pos -= ch.len_utf8();
                        self.state = TokenizerState::Comment;
                    }
                    None => {
                        self.record_error("eof in comment");
                        self.state = TokenizerState::Data;
                        return Token::Comment(std::mem::take(&mut self.current_comment));
                    }
                },

                TokenizerState::BogusComment => match self.next_char() {
                    Some('>') => {
                        self.state = TokenizerState::Data;
                        return Token::Comment(std::mem::take(&mut self.current_comment));
                    }
                    Some('\0') => self.current_comment.push('\u{FFFD}'),
                    Some(ch) => self.current_comment.push(ch),
                    None => {
                        self.state = TokenizerState::Data;
                        return Token::Comment(std::mem::take(&mut self.current_comment));
                    }
                },

                TokenizerState::Doctype => match self.next_char() {
                    Some(ch) if is_html_whitespace(ch) => {
                        self.state = TokenizerState::BeforeDoctypeName;
                    }
                    Some('>') => {
                        self.pos -= 1;
                        self.state = TokenizerState::BeforeDoctypeName;
                    }
                    Some(ch) => {
                        self.record_error("missing whitespace before DOCTYPE name");
                        self.pos -= ch.len_utf8();
                        self.state = TokenizerState::BeforeDoctypeName;
                    }
                    None => {
                        self.record_error("eof in DOCTYPE");
                        self.current_doctype = Some(PendingDoctype {
                            name: None,
                            public_id: None,
                            system_id: None,
                            force_quirks: true,
                        });
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                },

                TokenizerState::BeforeDoctypeName => match self.next_char() {
                    Some(ch) if is_html_whitespace(ch) => {}
                    Some('>') => {
                        self.record_error("missing DOCTYPE name");
                        self.current_doctype = Some(PendingDoctype {
                            name: None,
                            public_id: None,
                            system_id: None,
                            force_quirks: true,
                        });
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                    Some('\0') => {
                        self.record_error("unexpected null character in DOCTYPE name");
                        self.current_doctype = Some(PendingDoctype {
                            name: Some("\u{FFFD}".to_owned()),
                            public_id: None,
                            system_id: None,
                            force_quirks: false,
                        });
                        self.state = TokenizerState::DoctypeName;
                    }
                    Some(ch) => {
                        self.current_doctype = Some(PendingDoctype {
                            name: Some(ch.to_ascii_lowercase().to_string()),
                            public_id: None,
                            system_id: None,
                            force_quirks: false,
                        });
                        self.state = TokenizerState::DoctypeName;
                    }
                    None => {
                        self.record_error("eof in DOCTYPE");
                        self.current_doctype = Some(PendingDoctype {
                            name: None,
                            public_id: None,
                            system_id: None,
                            force_quirks: true,
                        });
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                },

                TokenizerState::DoctypeName => match self.next_char() {
                    Some(ch) if is_html_whitespace(ch) => {
                        self.state = TokenizerState::AfterDoctypeName;
                    }
                    Some('>') => {
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                    Some('\0') => {
                        self.record_error("unexpected null character in DOCTYPE name");
                        if let Some(dt) = &mut self.current_doctype {
                            dt.name.get_or_insert_with(String::new).push('\u{FFFD}');
                        }
                    }
                    Some(ch) => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.name
                                .get_or_insert_with(String::new)
                                .push(ch.to_ascii_lowercase());
                        }
                    }
                    None => {
                        self.record_error("eof in DOCTYPE");
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                },

                TokenizerState::AfterDoctypeName => {
                    if self.starts_with_ignore_ascii_case("PUBLIC") {
                        self.pos += "PUBLIC".len();
                        self.state = TokenizerState::AfterDoctypePublicKeyword;
                    } else if self.starts_with_ignore_ascii_case("SYSTEM") {
                        self.pos += "SYSTEM".len();
                        self.state = TokenizerState::AfterDoctypeSystemKeyword;
                    } else {
                        match self.next_char() {
                            Some(ch) if is_html_whitespace(ch) => {}
                            Some('>') => {
                                self.state = TokenizerState::Data;
                                return self.emit_current_doctype();
                            }
                            Some(_) => {
                                self.record_error("invalid character sequence after DOCTYPE name");
                                if let Some(dt) = &mut self.current_doctype {
                                    dt.force_quirks = true;
                                }
                                self.state = TokenizerState::BogusDoctype;
                            }
                            None => {
                                self.record_error("eof in DOCTYPE");
                                if let Some(dt) = &mut self.current_doctype {
                                    dt.force_quirks = true;
                                }
                                self.state = TokenizerState::Data;
                                return self.emit_current_doctype();
                            }
                        }
                    }
                }

                TokenizerState::AfterDoctypePublicKeyword => match self.next_char() {
                    Some(ch) if is_html_whitespace(ch) => {
                        self.state = TokenizerState::BeforeDoctypePublicIdentifier;
                    }
                    Some('"') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.public_id = Some(String::new());
                        }
                        self.state = TokenizerState::DoctypePublicIdentifierDoubleQuoted;
                    }
                    Some('\'') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.public_id = Some(String::new());
                        }
                        self.state = TokenizerState::DoctypePublicIdentifierSingleQuoted;
                    }
                    Some('>') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                    _ => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::BogusDoctype;
                    }
                },

                TokenizerState::BeforeDoctypePublicIdentifier => match self.next_char() {
                    Some(ch) if is_html_whitespace(ch) => {}
                    Some('"') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.public_id = Some(String::new());
                        }
                        self.state = TokenizerState::DoctypePublicIdentifierDoubleQuoted;
                    }
                    Some('\'') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.public_id = Some(String::new());
                        }
                        self.state = TokenizerState::DoctypePublicIdentifierSingleQuoted;
                    }
                    Some('>') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                    _ => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::BogusDoctype;
                    }
                },

                TokenizerState::DoctypePublicIdentifierDoubleQuoted => match self.next_char() {
                    Some('"') => self.state = TokenizerState::AfterDoctypePublicIdentifier,
                    Some('>') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                    Some('\0') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.public_id
                                .get_or_insert_with(String::new)
                                .push('\u{FFFD}');
                        }
                    }
                    Some(ch) => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.public_id.get_or_insert_with(String::new).push(ch);
                        }
                    }
                    None => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                },

                TokenizerState::DoctypePublicIdentifierSingleQuoted => match self.next_char() {
                    Some('\'') => self.state = TokenizerState::AfterDoctypePublicIdentifier,
                    Some('>') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                    Some('\0') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.public_id
                                .get_or_insert_with(String::new)
                                .push('\u{FFFD}');
                        }
                    }
                    Some(ch) => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.public_id.get_or_insert_with(String::new).push(ch);
                        }
                    }
                    None => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                },

                TokenizerState::AfterDoctypePublicIdentifier => match self.next_char() {
                    Some(ch) if is_html_whitespace(ch) => {
                        self.state = TokenizerState::BetweenDoctypePublicAndSystemIdentifiers;
                    }
                    Some('>') => {
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                    Some('"') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.system_id = Some(String::new());
                        }
                        self.state = TokenizerState::DoctypeSystemIdentifierDoubleQuoted;
                    }
                    Some('\'') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.system_id = Some(String::new());
                        }
                        self.state = TokenizerState::DoctypeSystemIdentifierSingleQuoted;
                    }
                    _ => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::BogusDoctype;
                    }
                },

                TokenizerState::BetweenDoctypePublicAndSystemIdentifiers => {
                    match self.next_char() {
                        Some(ch) if is_html_whitespace(ch) => {}
                        Some('>') => {
                            self.state = TokenizerState::Data;
                            return self.emit_current_doctype();
                        }
                        Some('"') => {
                            if let Some(dt) = &mut self.current_doctype {
                                dt.system_id = Some(String::new());
                            }
                            self.state = TokenizerState::DoctypeSystemIdentifierDoubleQuoted;
                        }
                        Some('\'') => {
                            if let Some(dt) = &mut self.current_doctype {
                                dt.system_id = Some(String::new());
                            }
                            self.state = TokenizerState::DoctypeSystemIdentifierSingleQuoted;
                        }
                        _ => {
                            if let Some(dt) = &mut self.current_doctype {
                                dt.force_quirks = true;
                            }
                            self.state = TokenizerState::BogusDoctype;
                        }
                    }
                }

                TokenizerState::AfterDoctypeSystemKeyword => match self.next_char() {
                    Some(ch) if is_html_whitespace(ch) => {
                        self.state = TokenizerState::BeforeDoctypeSystemIdentifier;
                    }
                    Some('"') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.system_id = Some(String::new());
                        }
                        self.state = TokenizerState::DoctypeSystemIdentifierDoubleQuoted;
                    }
                    Some('\'') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.system_id = Some(String::new());
                        }
                        self.state = TokenizerState::DoctypeSystemIdentifierSingleQuoted;
                    }
                    Some('>') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                    _ => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::BogusDoctype;
                    }
                },

                TokenizerState::BeforeDoctypeSystemIdentifier => match self.next_char() {
                    Some(ch) if is_html_whitespace(ch) => {}
                    Some('"') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.system_id = Some(String::new());
                        }
                        self.state = TokenizerState::DoctypeSystemIdentifierDoubleQuoted;
                    }
                    Some('\'') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.system_id = Some(String::new());
                        }
                        self.state = TokenizerState::DoctypeSystemIdentifierSingleQuoted;
                    }
                    Some('>') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                    _ => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::BogusDoctype;
                    }
                },

                TokenizerState::DoctypeSystemIdentifierDoubleQuoted => match self.next_char() {
                    Some('"') => self.state = TokenizerState::AfterDoctypeSystemIdentifier,
                    Some('>') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                    Some('\0') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.system_id
                                .get_or_insert_with(String::new)
                                .push('\u{FFFD}');
                        }
                    }
                    Some(ch) => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.system_id.get_or_insert_with(String::new).push(ch);
                        }
                    }
                    None => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                },

                TokenizerState::DoctypeSystemIdentifierSingleQuoted => match self.next_char() {
                    Some('\'') => self.state = TokenizerState::AfterDoctypeSystemIdentifier,
                    Some('>') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                    Some('\0') => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.system_id
                                .get_or_insert_with(String::new)
                                .push('\u{FFFD}');
                        }
                    }
                    Some(ch) => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.system_id.get_or_insert_with(String::new).push(ch);
                        }
                    }
                    None => {
                        if let Some(dt) = &mut self.current_doctype {
                            dt.force_quirks = true;
                        }
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                },

                TokenizerState::AfterDoctypeSystemIdentifier => match self.next_char() {
                    Some(ch) if is_html_whitespace(ch) => {}
                    Some('>') => {
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                    _ => self.state = TokenizerState::BogusDoctype,
                },

                TokenizerState::BogusDoctype => match self.next_char() {
                    Some('>') => {
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                    Some(_) => {}
                    None => {
                        self.state = TokenizerState::Data;
                        return self.emit_current_doctype();
                    }
                },
            }
        }
    }

    fn push_tag_name_char(&mut self, ch: char) {
        match &mut self.current_tag {
            Some(PendingTag::Start { name, .. }) | Some(PendingTag::End { name }) => {
                name.push(ch);
            }
            None => {}
        }
    }

    /// Checks whether the bytes starting at `self.pos` (right after `<`) form an
    /// appropriate end tag matching `last_start_tag`. If so, consumes up to `>`
    /// (Wait: if `text_buf` is non-empty, we rewind before `<` so the next
    /// `next_token()` call emits the `EndTag` after `text_buf` is flushed!).
    fn try_consume_matching_raw_end_tag(&mut self) -> Option<String> {
        let rem = self.remaining();
        let after_slash = rem.strip_prefix('/')?;
        let name_len = after_slash
            .bytes()
            .position(|b| !b.is_ascii_alphabetic())
            .unwrap_or(after_slash.len());

        if name_len == 0 {
            return None;
        }
        let candidate = &after_slash[..name_len];
        if !self.matches_last_start_tag(candidate) {
            return None;
        }

        let after_name = &after_slash[name_len..];
        let mut idx = 0;
        for (byte_idx, ch) in after_name.char_indices() {
            if is_html_whitespace(ch) || ch == '/' {
                continue;
            }
            if ch == '>' {
                idx = byte_idx + 1;
                if self.text_buf.is_empty() {
                    self.pos += 1 + name_len + idx;
                    return Some(candidate.to_ascii_lowercase());
                }
                // Rewind before `<` so the caller flushes text first, then
                // enters `Data` -> `TagOpen` -> `EndTagOpen` on the next call.
                self.pos -= 1;
                return Some(candidate.to_ascii_lowercase());
            }
            return None;
        }
        None
    }
}

const fn is_html_whitespace(ch: char) -> bool {
    matches!(ch, '\t' | '\n' | '\x0C' | ' ' | '\r')
}

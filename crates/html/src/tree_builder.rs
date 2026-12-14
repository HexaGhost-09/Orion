//! WHATWG-inspired HTML tree construction (§13.2.6).

use dom::{Attribute, Document, NodeId};

use crate::tokenizer::{ParseError, Token, Tokenizer, TokenizerState};

/// Result of parsing an HTML document, including any specification-deviation
/// [`ParseError`] diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseResult {
    /// Constructed DOM [`Document`].
    pub document: Document,
    /// Non-fatal parse errors encountered during tokenization or tree construction.
    pub errors: Vec<ParseError>,
}

/// Parses a complete HTML document, performing implicit element and malformed
/// markup recovery according to the HTML Living Standard.
#[must_use]
pub fn parse_document(input: &str) -> Document {
    parse_document_with_errors(input).document
}

/// Parses a complete HTML document and returns both the [`Document`] and any
/// [`ParseError`] diagnostics.
#[must_use]
pub fn parse_document_with_errors(input: &str) -> ParseResult {
    let mut builder = TreeBuilder::new(false);
    builder.run(input);
    builder.finish()
}

/// Parses an HTML fragment directly under the document root without synthesizing
/// implicit `<html>`, `<head>`, or `<body>` wrappers.
#[must_use]
pub fn parse_fragment(input: &str) -> Document {
    let mut builder = TreeBuilder::new(true);
    builder.run(input);
    builder.finish().document
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InsertionMode {
    Initial,
    BeforeHtml,
    BeforeHead,
    InHead,
    AfterHead,
    InBody,
    Text,
    AfterBody,
    AfterAfterBody,
}

struct TreeBuilder {
    document: Document,
    mode: InsertionMode,
    original_mode: InsertionMode,
    open_elements: Vec<NodeId>,
    head_element: Option<NodeId>,
    html_element: Option<NodeId>,
    body_element: Option<NodeId>,
    errors: Vec<ParseError>,
    fragment_mode: bool,
}

impl TreeBuilder {
    fn new(fragment_mode: bool) -> Self {
        let document = Document::new();
        let root = document.root();
        let (mode, open_elements) = if fragment_mode {
            (InsertionMode::InBody, vec![root])
        } else {
            (InsertionMode::Initial, Vec::new())
        };

        Self {
            document,
            mode,
            original_mode: InsertionMode::Initial,
            open_elements,
            head_element: None,
            html_element: None,
            body_element: None,
            errors: Vec::new(),
            fragment_mode,
        }
    }

    fn run(&mut self, input: &str) {
        let mut tokenizer = Tokenizer::new(input);
        loop {
            let token = tokenizer.next_token();
            let is_eof = matches!(token, Token::Eof);
            self.process_token(token, &mut tokenizer);
            if is_eof {
                break;
            }
        }
        let mut tok_errors = tokenizer.take_errors();
        tok_errors.append(&mut self.errors);
        self.errors = tok_errors;
    }

    fn finish(self) -> ParseResult {
        ParseResult {
            document: self.document,
            errors: self.errors,
        }
    }

    fn current_node(&self) -> NodeId {
        self.open_elements
            .last()
            .copied()
            .unwrap_or_else(|| self.document.root())
    }

    fn current_tag_name(&self) -> Option<&str> {
        self.open_elements
            .last()
            .and_then(|&id| self.document.get(id))
            .and_then(|node| node.as_element())
            .map(|el| el.tag_name.as_str())
    }

    fn insert_element(&mut self, name: &str, attributes: Vec<Attribute>) -> NodeId {
        let parent = self.current_node();
        let id = self
            .document
            .create_element_with_attributes(name, attributes);
        let _ = self.document.append_child(parent, id);
        id
    }

    fn insert_element_and_push(&mut self, name: &str, attributes: Vec<Attribute>) -> NodeId {
        let id = self.insert_element(name, attributes);
        self.open_elements.push(id);
        id
    }

    fn insert_text(&mut self, data: &str) {
        if data.is_empty() {
            return;
        }
        let parent = self.current_node();
        if let Some(last_id) = self.document.last_child(parent) {
            if let Some(node) = self.document.get_mut(last_id) {
                if let Some(existing) = node.kind.as_text_mut() {
                    existing.push_str(data);
                    return;
                }
            }
        }
        let text_id = self.document.create_text(data);
        let _ = self.document.append_child(parent, text_id);
    }

    fn insert_comment_at(&mut self, parent: NodeId, data: String) {
        let id = self.document.create_comment(data);
        let _ = self.document.append_child(parent, id);
    }

    fn merge_missing_attributes(&mut self, target: NodeId, attrs: Vec<Attribute>) {
        if let Some(el) = self
            .document
            .get_mut(target)
            .and_then(|node| node.as_element_mut())
        {
            for attr in attrs {
                if !el.has_attribute(&attr.name) {
                    el.set_attribute(attr.name, attr.value);
                }
            }
        }
    }

    fn has_open_element(&self, name: &str) -> bool {
        self.open_elements.iter().rev().any(|&id| {
            self.document
                .get(id)
                .and_then(|n| n.as_element())
                .is_some_and(|el| el.tag_name == name)
        })
    }

    fn has_open_p_in_scope(&self) -> bool {
        for &id in self.open_elements.iter().rev() {
            if let Some(el) = self.document.get(id).and_then(|n| n.as_element()) {
                if el.tag_name == "p" {
                    return true;
                }
                if matches!(
                    el.tag_name.as_str(),
                    "html" | "body" | "table" | "section" | "article" | "div"
                ) {
                    return false;
                }
            }
        }
        false
    }

    fn close_element_by_name(&mut self, name: &str) {
        let Some(pos) = self.open_elements.iter().rposition(|&id| {
            self.document
                .get(id)
                .and_then(|n| n.as_element())
                .is_some_and(|el| el.tag_name == name)
        }) else {
            self.errors.push(ParseError::new(
                0,
                format!("stray end tag `</{name}>` with no matching open element"),
            ));
            return;
        };

        // Never pop root html/body implicitly via arbitrary end tag.
        if let Some(el) = self
            .document
            .get(self.open_elements[pos])
            .and_then(|n| n.as_element())
        {
            if matches!(el.tag_name.as_str(), "html" | "body") && !self.fragment_mode {
                return;
            }
        }

        if pos + 1 < self.open_elements.len() {
            self.errors.push(ParseError::new(
                0,
                format!("end tag `</{name}>` implicitly closed unclosed inner elements"),
            ));
        }
        self.open_elements.truncate(pos);
    }

    fn enter_raw_text_mode(
        &mut self,
        name: &str,
        attributes: Vec<Attribute>,
        tok_state: TokenizerState,
        tokenizer: &mut Tokenizer<'_>,
    ) {
        self.insert_element_and_push(name, attributes);
        self.original_mode = self.mode;
        self.mode = InsertionMode::Text;
        tokenizer.set_state(tok_state);
    }

    fn process_token(&mut self, token: Token, tokenizer: &mut Tokenizer<'_>) {
        let mut current_token = Some(token);

        while let Some(tok) = current_token.take() {
            match self.mode {
                InsertionMode::Initial => match tok {
                    Token::Text(ref t) if is_all_html_whitespace(t) => {}
                    Token::Comment(data) => self.insert_comment_at(self.document.root(), data),
                    Token::Doctype {
                        name,
                        public_id,
                        system_id,
                        ..
                    } => {
                        let dt = self.document.create_doctype(
                            name.unwrap_or_default(),
                            public_id.unwrap_or_default(),
                            system_id.unwrap_or_default(),
                        );
                        let _ = self.document.append_child(self.document.root(), dt);
                        self.mode = InsertionMode::BeforeHtml;
                    }
                    other => {
                        self.errors
                            .push(ParseError::new(0, "document missing <!DOCTYPE html>"));
                        self.mode = InsertionMode::BeforeHtml;
                        current_token = Some(other);
                    }
                },

                InsertionMode::BeforeHtml => match tok {
                    Token::Text(ref t) if is_all_html_whitespace(t) => {}
                    Token::Comment(data) => self.insert_comment_at(self.document.root(), data),
                    Token::Doctype { .. } => {
                        self.errors
                            .push(ParseError::new(0, "unexpected DOCTYPE in BeforeHtml"));
                    }
                    Token::StartTag {
                        ref name,
                        ref attributes,
                        ..
                    } if name == "html" => {
                        let id = self.insert_element_and_push("html", attributes.clone());
                        self.html_element = Some(id);
                        self.mode = InsertionMode::BeforeHead;
                    }
                    Token::EndTag { ref name }
                        if !matches!(name.as_str(), "head" | "body" | "html" | "br") =>
                    {
                        self.errors.push(ParseError::new(
                            0,
                            format!("unexpected end tag `</{name}>` before <html>"),
                        ));
                    }
                    other => {
                        let id = self.insert_element_and_push("html", Vec::new());
                        self.html_element = Some(id);
                        self.mode = InsertionMode::BeforeHead;
                        if !matches!(other, Token::Eof) {
                            current_token = Some(other);
                        } else {
                            current_token = Some(Token::Eof);
                        }
                    }
                },

                InsertionMode::BeforeHead => match tok {
                    Token::Text(ref t) if is_all_html_whitespace(t) => {}
                    Token::Comment(data) => self.insert_comment_at(self.current_node(), data),
                    Token::Doctype { .. } => {
                        self.errors
                            .push(ParseError::new(0, "unexpected DOCTYPE in BeforeHead"));
                    }
                    Token::StartTag {
                        ref name,
                        ref attributes,
                        ..
                    } if name == "html" => {
                        if let Some(html_id) = self.html_element {
                            self.merge_missing_attributes(html_id, attributes.clone());
                        }
                    }
                    Token::StartTag {
                        ref name,
                        ref attributes,
                        ..
                    } if name == "head" => {
                        let id = self.insert_element_and_push("head", attributes.clone());
                        self.head_element = Some(id);
                        self.mode = InsertionMode::InHead;
                    }
                    Token::EndTag { ref name }
                        if !matches!(name.as_str(), "head" | "body" | "html" | "br") =>
                    {
                        self.errors.push(ParseError::new(
                            0,
                            format!("unexpected end tag `</{name}>` before <head>"),
                        ));
                    }
                    other => {
                        let id = self.insert_element_and_push("head", Vec::new());
                        self.head_element = Some(id);
                        self.mode = InsertionMode::InHead;
                        current_token = Some(other);
                    }
                },

                InsertionMode::InHead => match tok {
                    Token::Text(ref t) if is_all_html_whitespace(t) => {
                        self.insert_text(t);
                    }
                    Token::Comment(data) => self.insert_comment_at(self.current_node(), data),
                    Token::Doctype { .. } => {
                        self.errors
                            .push(ParseError::new(0, "unexpected DOCTYPE in <head>"));
                    }
                    Token::StartTag {
                        ref name,
                        ref attributes,
                        ..
                    } if name == "html" => {
                        if let Some(html_id) = self.html_element {
                            self.merge_missing_attributes(html_id, attributes.clone());
                        }
                    }
                    Token::StartTag {
                        ref name,
                        attributes,
                        ..
                    } if matches!(name.as_str(), "base" | "link" | "meta") => {
                        self.insert_element(name, attributes);
                    }
                    Token::StartTag {
                        ref name,
                        attributes,
                        ..
                    } if name == "title" => {
                        self.enter_raw_text_mode(
                            name,
                            attributes,
                            TokenizerState::Rcdata,
                            tokenizer,
                        );
                    }
                    Token::StartTag {
                        ref name,
                        attributes,
                        ..
                    } if matches!(name.as_str(), "style" | "noscript") => {
                        self.enter_raw_text_mode(
                            name,
                            attributes,
                            TokenizerState::Rawtext,
                            tokenizer,
                        );
                    }
                    Token::StartTag {
                        ref name,
                        attributes,
                        ..
                    } if name == "script" => {
                        self.enter_raw_text_mode(
                            name,
                            attributes,
                            TokenizerState::ScriptData,
                            tokenizer,
                        );
                    }
                    Token::EndTag { ref name } if name == "head" => {
                        self.open_elements.pop();
                        self.mode = InsertionMode::AfterHead;
                    }
                    Token::StartTag { ref name, .. } if name == "head" => {
                        self.errors
                            .push(ParseError::new(0, "unexpected nested <head>"));
                    }
                    Token::EndTag { ref name }
                        if !matches!(name.as_str(), "body" | "html" | "br") =>
                    {
                        self.errors.push(ParseError::new(
                            0,
                            format!("unexpected end tag `</{name}>` in <head>"),
                        ));
                    }
                    other => {
                        self.open_elements.pop();
                        self.mode = InsertionMode::AfterHead;
                        current_token = Some(other);
                    }
                },

                InsertionMode::Text => match tok {
                    Token::Text(data) => self.insert_text(&data),
                    Token::EndTag { .. } => {
                        self.open_elements.pop();
                        self.mode = self.original_mode;
                    }
                    other => {
                        self.errors
                            .push(ParseError::new(0, "unexpected EOF inside raw text element"));
                        self.open_elements.pop();
                        self.mode = self.original_mode;
                        if !matches!(other, Token::Eof) {
                            current_token = Some(other);
                        } else {
                            current_token = Some(Token::Eof);
                        }
                    }
                },

                InsertionMode::AfterHead => match tok {
                    Token::Text(ref t) if is_all_html_whitespace(t) => {
                        self.insert_text(t);
                    }
                    Token::Comment(data) => self.insert_comment_at(self.current_node(), data),
                    Token::Doctype { .. } => {
                        self.errors
                            .push(ParseError::new(0, "unexpected DOCTYPE after <head>"));
                    }
                    Token::StartTag {
                        ref name,
                        ref attributes,
                        ..
                    } if name == "html" => {
                        if let Some(html_id) = self.html_element {
                            self.merge_missing_attributes(html_id, attributes.clone());
                        }
                    }
                    Token::StartTag {
                        ref name,
                        attributes,
                        ..
                    } if name == "body" => {
                        let id = self.insert_element_and_push("body", attributes);
                        self.body_element = Some(id);
                        self.mode = InsertionMode::InBody;
                    }
                    Token::EndTag { ref name }
                        if !matches!(name.as_str(), "body" | "html" | "br") =>
                    {
                        self.errors.push(ParseError::new(
                            0,
                            format!("unexpected end tag `</{name}>` after <head>"),
                        ));
                    }
                    other => {
                        let id = self.insert_element_and_push("body", Vec::new());
                        self.body_element = Some(id);
                        self.mode = InsertionMode::InBody;
                        current_token = Some(other);
                    }
                },

                InsertionMode::InBody => match tok {
                    Token::Text(data) => self.insert_text(&data),
                    Token::Comment(data) => self.insert_comment_at(self.current_node(), data),
                    Token::Doctype { .. } => {
                        self.errors
                            .push(ParseError::new(0, "unexpected DOCTYPE in body"));
                    }
                    Token::StartTag {
                        name,
                        attributes,
                        self_closing,
                    } => {
                        if name == "html" && !self.fragment_mode {
                            self.errors
                                .push(ParseError::new(0, "unexpected <html> inside body"));
                            if let Some(html_id) = self.html_element {
                                self.merge_missing_attributes(html_id, attributes);
                            }
                        } else if name == "body" && !self.fragment_mode {
                            self.errors
                                .push(ParseError::new(0, "unexpected <body> inside body"));
                            if let Some(body_id) = self.body_element {
                                self.merge_missing_attributes(body_id, attributes);
                            }
                        } else if name == "option" {
                            if self.has_open_element("option") {
                                self.close_element_by_name("option");
                            }
                            self.insert_element_and_push("option", attributes);
                        } else if name == "optgroup" {
                            if self.has_open_element("option") {
                                self.close_element_by_name("option");
                            }
                            if self.has_open_element("optgroup") {
                                self.close_element_by_name("optgroup");
                            }
                            self.insert_element_and_push("optgroup", attributes);
                        } else if name == "tr" {
                            if self.has_open_element("td") {
                                self.close_element_by_name("td");
                            }
                            if self.has_open_element("th") {
                                self.close_element_by_name("th");
                            }
                            if self.has_open_element("tr") {
                                self.close_element_by_name("tr");
                            }
                            if self.current_tag_name() == Some("table") {
                                self.insert_element_and_push("tbody", Vec::new());
                            }
                            self.insert_element_and_push("tr", attributes);
                        } else if matches!(name.as_str(), "td" | "th") {
                            if self.has_open_element("td") {
                                self.close_element_by_name("td");
                            }
                            if self.has_open_element("th") {
                                self.close_element_by_name("th");
                            }
                            match self.current_tag_name() {
                                Some("table") => {
                                    self.insert_element_and_push("tbody", Vec::new());
                                    self.insert_element_and_push("tr", Vec::new());
                                }
                                Some("tbody" | "thead" | "tfoot") => {
                                    self.insert_element_and_push("tr", Vec::new());
                                }
                                Some("tr") => {}
                                _ => {}
                            }
                            self.insert_element_and_push(&name, attributes);
                        } else if matches!(name.as_str(), "tbody" | "thead" | "tfoot") {
                            if matches!(self.current_tag_name(), Some("tbody" | "thead" | "tfoot"))
                            {
                                let current =
                                    self.current_tag_name().unwrap_or_default().to_owned();
                                self.close_element_by_name(&current);
                            }
                            self.insert_element_and_push(&name, attributes);
                        } else if is_void_element(&name) {
                            self.insert_element(&name, attributes);
                        } else if matches!(name.as_str(), "title" | "textarea") {
                            self.enter_raw_text_mode(
                                &name,
                                attributes,
                                TokenizerState::Rcdata,
                                tokenizer,
                            );
                        } else if name == "style" {
                            self.enter_raw_text_mode(
                                &name,
                                attributes,
                                TokenizerState::Rawtext,
                                tokenizer,
                            );
                        } else if name == "script" {
                            self.enter_raw_text_mode(
                                &name,
                                attributes,
                                TokenizerState::ScriptData,
                                tokenizer,
                            );
                        } else {
                            if closes_open_p(&name) && self.has_open_p_in_scope() {
                                self.close_element_by_name("p");
                            }
                            if is_heading_element(&name)
                                && self.current_tag_name().is_some_and(is_heading_element)
                            {
                                self.errors.push(ParseError::new(
                                    0,
                                    "nested heading element implicitly closed previous heading",
                                ));
                                self.open_elements.pop();
                            }
                            if name == "li" && self.has_open_element("li") {
                                self.close_element_by_name("li");
                            }
                            if self_closing {
                                self.errors.push(ParseError::new(
                                    0,
                                    format!("non-void HTML element `<{name}/>` cannot self-close"),
                                ));
                            }
                            self.insert_element_and_push(&name, attributes);
                        }
                    }
                    Token::EndTag { name } => {
                        if name == "body" && !self.fragment_mode {
                            if self.body_element.is_some() {
                                self.mode = InsertionMode::AfterBody;
                            }
                        } else if name == "html" && !self.fragment_mode {
                            if self.body_element.is_some() {
                                self.mode = InsertionMode::AfterBody;
                                current_token = Some(Token::EndTag { name });
                            }
                        } else if name == "br" {
                            self.errors
                                .push(ParseError::new(0, "unexpected </br> treated as <br>"));
                            self.insert_element("br", Vec::new());
                        } else {
                            self.close_element_by_name(&name);
                        }
                    }
                    Token::Eof => break,
                },

                InsertionMode::AfterBody => match tok {
                    Token::Text(ref t) if is_all_html_whitespace(t) => {
                        if let Some(body_id) = self.body_element {
                            let text_id = self.document.create_text(t.clone());
                            let _ = self.document.append_child(body_id, text_id);
                        }
                    }
                    Token::Comment(data) => {
                        let target = self.html_element.unwrap_or_else(|| self.document.root());
                        self.insert_comment_at(target, data);
                    }
                    Token::EndTag { ref name } if name == "html" => {
                        self.mode = InsertionMode::AfterAfterBody;
                    }
                    Token::Eof => break,
                    other => {
                        self.errors
                            .push(ParseError::new(0, "unexpected token after </body>"));
                        self.mode = InsertionMode::InBody;
                        current_token = Some(other);
                    }
                },

                InsertionMode::AfterAfterBody => match tok {
                    Token::Comment(data) => self.insert_comment_at(self.document.root(), data),
                    Token::Text(ref t) if is_all_html_whitespace(t) => {}
                    Token::Eof => break,
                    other => {
                        self.errors
                            .push(ParseError::new(0, "unexpected token after </html>"));
                        self.mode = InsertionMode::InBody;
                        current_token = Some(other);
                    }
                },
            }
        }
    }
}

fn is_all_html_whitespace(s: &str) -> bool {
    s.chars()
        .all(|ch| matches!(ch, '\t' | '\n' | '\x0C' | ' ' | '\r'))
}

/// WHATWG HTML §13.1.2 void elements that never have children or end tags.
fn is_void_element(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "source"
            | "track"
            | "wbr"
    )
}

fn is_heading_element(tag: &str) -> bool {
    matches!(tag, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

fn closes_open_p(tag: &str) -> bool {
    matches!(
        tag,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "div"
            | "dl"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hr"
            | "main"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "table"
            | "ul"
    )
}

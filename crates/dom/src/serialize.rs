//! HTML serialization for the Orion DOM.
//!
//! This module provides deterministic serialization for the DOM node types
//! currently represented by Orion. It is intentionally an HTML serializer,
//! not an XML serializer.

use crate::{Document, NodeId, NodeKind};

/// Serializes a node and its descendants as HTML.
///
/// The document node serializes its children. Text and attribute values are
/// escaped, comments are preserved, and HTML void elements omit end tags.
#[must_use]
pub fn serialize(document: &Document, node_id: NodeId) -> String {
    let mut output = String::new();
    serialize_into(document, node_id, &mut output);
    output
}

/// Serializes all children of the document root.
#[must_use]
pub fn serialize_document(document: &Document) -> String {
    serialize(document, document.root())
}

fn serialize_into(document: &Document, node_id: NodeId, output: &mut String) {
    let Some(node) = document.get(node_id) else {
        return;
    };

    match &node.kind {
        NodeKind::Document => {
            for child in document.children(node_id) {
                serialize_into(document, *child, output);
            }
        }
        NodeKind::DocumentType(doctype) => {
            output.push_str("<!DOCTYPE ");
            output.push_str(&doctype.name);
            if !doctype.public_id.is_empty() {
                output.push_str(" PUBLIC \"");
                output.push_str(&doctype.public_id);
                output.push('"');
                if !doctype.system_id.is_empty() {
                    output.push_str(" \"");
                    output.push_str(&doctype.system_id);
                    output.push('"');
                }
            } else if !doctype.system_id.is_empty() {
                output.push_str(" SYSTEM \"");
                output.push_str(&doctype.system_id);
                output.push('"');
            }
            output.push('>');
        }
        NodeKind::Text(value) => escape_text(value, output),
        NodeKind::Comment(value) => {
            output.push_str("<!--");
            output.push_str(&value.replace("--", "- -"));
            output.push_str("-->");
        }
        NodeKind::Element(element) => {
            output.push('<');
            output.push_str(&element.tag_name);
            for attribute in &element.attributes {
                output.push(' ');
                output.push_str(&attribute.name);
                output.push_str("=\"");
                escape_attribute(&attribute.value, output);
                output.push('"');
            }
            output.push('>');

            if is_void_element(&element.tag_name) {
                return;
            }

            for child in document.children(node_id) {
                serialize_into(document, *child, output);
            }

            output.push_str("</");
            output.push_str(&element.tag_name);
            output.push('>');
        }
    }
}

fn escape_text(value: &str, output: &mut String) {
    for ch in value.chars() {
        match ch {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            _ => output.push(ch),
        }
    }
}

fn escape_attribute(value: &str, output: &mut String) {
    for ch in value.chars() {
        match ch {
            '&' => output.push_str("&amp;"),
            '"' => output.push_str("&quot;"),
            _ => output.push(ch),
        }
    }
}

fn is_void_element(name: &str) -> bool {
    matches!(
        name,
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
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

#[cfg(test)]
mod tests {
    use super::{serialize, serialize_document};
    use crate::Document;

    #[test]
    fn serializes_document_tree_and_escapes_text_and_attributes() {
        let mut document = Document::new();
        let html = document.create_element("html");
        let body = document.create_element("body");
        let paragraph = document.create_element("p");
        let text = document.create_text("A < B & C");
        document.append_child(document.root(), html).unwrap();
        document.append_child(html, body).unwrap();
        document.append_child(body, paragraph).unwrap();
        document.append_child(paragraph, text).unwrap();
        document
            .get_mut(paragraph)
            .unwrap()
            .as_element_mut()
            .unwrap()
            .set_attribute("title", "A \"quote\" & more");

        assert_eq!(
            serialize_document(&document),
            "<html><body><p title=\"A &quot;quote&quot; &amp; more\">A &lt; B &amp; C</p></body></html>"
        );
    }

    #[test]
    fn void_elements_do_not_receive_end_tags() {
        let mut document = Document::new();
        let image = document.create_element("img");
        document.append_child(document.root(), image).unwrap();
        assert_eq!(serialize(&document, image), "<img>");
    }

    #[test]
    fn serializes_comments_and_doctype() {
        let mut document = Document::new();
        let doctype = document.create_doctype("html", "", "");
        let comment = document.create_comment("hello");
        document.append_child(document.root(), doctype).unwrap();
        document.append_child(document.root(), comment).unwrap();
        assert_eq!(serialize_document(&document), "<!DOCTYPE html><!--hello-->");
    }
}

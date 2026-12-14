//! Comprehensive tests for Orion's HTML tokenizer, entity decoder, and tree builder.

use dom::{NodeId, NodeKind};
use html::{parse_document, parse_document_with_errors, parse_fragment, tokenize, Token};

fn tag_name(doc: &dom::Document, id: NodeId) -> Option<&str> {
    doc.get(id)
        .and_then(|n| n.as_element())
        .map(|el| el.tag_name.as_str())
}

#[test]
fn parses_simple_html_document_with_doctype() {
    let html =
        "<!DOCTYPE html><html><head><title>Orion</title></head><body><p>Hello</p></body></html>";
    let result = parse_document_with_errors(html);
    assert!(
        result.errors.is_empty(),
        "unexpected errors: {:?}",
        result.errors
    );

    let doc = result.document;
    assert_eq!(doc.doctype().unwrap().name, "html");
    let root_el = doc.document_element().unwrap();
    assert_eq!(tag_name(&doc, root_el), Some("html"));

    let title_id = doc.query_selector("head title").unwrap();
    assert_eq!(doc.text_content(title_id), "Orion");

    let p_id = doc.query_selector("body p").unwrap();
    assert_eq!(doc.text_content(p_id), "Hello");
}

#[test]
fn parses_nested_elements_and_preserves_dom_traversal() {
    let html = "<!doctype html><html><body><main id=\"app\"><section class=\"card\"><h2>Title</h2><p>Body</p></section></main></body></html>";
    let doc = parse_document(html);

    let main_id = doc.get_element_by_id("app").unwrap();
    let tags: Vec<&str> = doc
        .descendants(main_id)
        .filter_map(|id| tag_name(&doc, id))
        .collect();
    assert_eq!(tags, vec!["main", "section", "h2", "p"]);

    let h2 = doc.query_selector("section.card h2").unwrap();
    let p = doc.next_sibling(h2).unwrap();
    assert_eq!(tag_name(&doc, p), Some("p"));
    assert_eq!(doc.prev_sibling(p), Some(h2));
}

#[test]
fn parses_quoted_unquoted_boolean_and_duplicate_attributes() {
    let html = "<div id=\"box\" data-kind='panel' tabindex=0 disabled ID=\"ignored\"></div>";
    let doc = parse_fragment(html);
    let div_id = doc.document_element().unwrap();
    let el = doc.get(div_id).unwrap().as_element().unwrap();

    assert_eq!(el.get_attribute("id"), Some("box"));
    assert_eq!(el.get_attribute("data-kind"), Some("panel"));
    assert_eq!(el.get_attribute("tabindex"), Some("0"));
    assert_eq!(el.get_attribute("disabled"), Some(""));
    assert_eq!(el.attributes.len(), 4);
}

#[test]
fn parses_comments_and_bogus_comments() {
    let html =
        "<!DOCTYPE html><!-- top --><html><body><!-- inside --><p>Text</p><?bogus?></body></html>";
    let doc = parse_document(html);

    let comments: Vec<&str> = doc
        .nodes()
        .iter()
        .filter_map(|n| n.kind.as_comment())
        .collect();
    assert_eq!(comments, vec![" top ", " inside ", "?bogus?"]);
}

#[test]
fn handles_void_elements_without_swallowing_siblings() {
    let html = "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><link rel=\"icon\" href=\"/a.ico\"></head><body><p>One<br>Two</p><hr><img src=\"x.png\" alt=\"pic\"><input type=\"text\" disabled><span>After</span></body></html>";
    let doc = parse_document(html);

    assert!(doc.query_selector("head meta").is_some());
    assert!(doc.query_selector("head link").is_some());
    assert_eq!(doc.children(doc.query_selector("img").unwrap()).len(), 0);
    assert_eq!(doc.children(doc.query_selector("input").unwrap()).len(), 0);
    assert_eq!(
        doc.text_content(doc.query_selector("body span").unwrap()),
        "After"
    );
}

#[test]
fn recovers_from_malformed_markup_and_implicit_elements() {
    // Missing DOCTYPE, <html>, <head>, <body>; unclosed <p> before <div>; stray </section>; </br>
    let html = "<p>First<div>Second</section></br><span>Third";
    let result = parse_document_with_errors(html);
    assert!(!result.errors.is_empty());

    let doc = result.document;
    assert_eq!(
        tag_name(&doc, doc.document_element().unwrap()),
        Some("html")
    );
    assert!(doc.query_selector("body").is_some());

    let p = doc.query_selector("p").unwrap();
    let div = doc.query_selector("div").unwrap();
    assert_eq!(doc.text_content(p), "First");
    // <div> must not be nested inside <p>
    assert_ne!(doc.parent(div), Some(p));
    assert!(doc.query_selector("br").is_some());
    assert_eq!(
        doc.text_content(doc.query_selector("span").unwrap()),
        "Third"
    );
}

#[test]
fn decodes_unicode_and_html_entities() {
    let html = "<p title=\"A &amp; B &copy; 2026 &amp=1\">Hello &lt;Orion&gt; &mdash; &#65; &#x1F600; &#128; &#0; 日本語 🚀</p>";
    let doc = parse_fragment(html);
    let p = doc.document_element().unwrap();
    let el = doc.get(p).unwrap().as_element().unwrap();

    // Per WHATWG §13.2.5.73, `&amp=1` inside an attribute is NOT decoded as `&`
    assert_eq!(el.get_attribute("title"), Some("A & B © 2026 &amp=1"));
    assert_eq!(
        doc.text_content(p),
        "Hello <Orion> — A 😀 € \u{FFFD} 日本語 🚀"
    );
}

#[test]
fn handles_raw_text_in_script_style_and_title() {
    let html = "<!DOCTYPE html><html><head><title>1 &lt; 2</title><style>a > b { color: red; }</style><script>if (a < b && c > d) {}</script></head><body><p>Ok</p></body></html>";
    let doc = parse_document(html);

    assert_eq!(
        doc.text_content(doc.query_selector("title").unwrap()),
        "1 < 2"
    );
    assert_eq!(
        doc.text_content(doc.query_selector("style").unwrap()),
        "a > b { color: red; }"
    );
    assert_eq!(
        doc.text_content(doc.query_selector("script").unwrap()),
        "if (a < b && c > d) {}"
    );
}

#[test]
fn handles_empty_and_edge_case_inputs() {
    let empty_doc = parse_document("");
    assert!(empty_doc.query_selector("html body").is_some());

    let unclosed_comment = parse_fragment("<!-- never closed");
    assert_eq!(
        unclosed_comment
            .nodes()
            .iter()
            .filter_map(|n| n.kind.as_comment())
            .collect::<Vec<_>>(),
        vec![" never closed"]
    );

    let tokens = tokenize("<div/>text</>");
    assert!(matches!(
        tokens[0],
        Token::StartTag {
            self_closing: true,
            ..
        }
    ));
    assert!(matches!(tokens[1], Token::Text(ref t) if t == "text"));
    assert!(matches!(
        unclosed_comment.nodes()[1].kind,
        NodeKind::Comment(_)
    ));
}

#[test]
fn inserts_implicit_table_sections_and_rows() {
    let doc = parse_fragment(
        "<main><table><tr><td>A</td><td>B</td></tr><tr><th>C</th></tr></table></main>",
    );

    let table = doc.query_selector("table").unwrap();
    let tbody = doc.query_selector("table tbody").unwrap();
    let rows = doc.query_selector_all("table tbody tr");
    assert_eq!(rows.len(), 2);
    assert_eq!(doc.query_selector_all("table td").len(), 2);
    assert_eq!(doc.query_selector_all("table th").len(), 1);
    assert_eq!(doc.text_content(table), "ABC");
    assert_eq!(doc.parent(rows[0]), Some(tbody));
    assert_eq!(doc.parent(rows[1]), Some(tbody));
}

#[test]
fn closes_previous_table_row_before_starting_the_next() {
    let doc =
        parse_fragment("<main><table><tbody><tr><td>First<tr><td>Second</tbody></table></main>");
    let rows = doc.query_selector_all("tbody tr");

    assert_eq!(rows.len(), 2);
    assert_eq!(doc.text_content(rows[0]), "First");
    assert_eq!(doc.text_content(rows[1]), "Second");
}

#[test]
fn closes_previous_option_when_a_new_option_starts() {
    let doc = parse_fragment("<main><select><option>One<option>Two</select></main>");
    let options = doc.query_selector_all("select option");

    assert_eq!(options.len(), 2);
    assert_eq!(doc.text_content(options[0]), "One");
    assert_eq!(doc.text_content(options[1]), "Two");
}

#[test]
fn closes_option_and_previous_group_when_optgroup_starts() {
    let doc = parse_fragment(
        "<main><select><optgroup label='A'><option>One<optgroup label='B'><option>Two</select></main>",
    );
    let groups = doc.query_selector_all("select optgroup");

    assert_eq!(groups.len(), 2);
    assert_eq!(doc.text_content(groups[0]), "One");
    assert_eq!(doc.text_content(groups[1]), "Two");
}

#[test]
fn closes_previous_list_item_even_when_it_contains_nested_elements() {
    let doc = parse_fragment("<ul><li><div>First</div><li><span>Second</span></ul>");
    let items = doc.query_selector_all("ul li");
    assert_eq!(items.len(), 2);
    assert_eq!(doc.text_content(items[0]), "First");
    assert_eq!(doc.text_content(items[1]), "Second");
    assert_eq!(doc.parent(items[0]), doc.parent(items[1]));
}

//! Comprehensive tests for Orion's block and inline layout engine.

use css::parse_stylesheet;
use html::parse_document;
use layout::{layout_document, BoxKind, Viewport};
use style::{compute_styles, StylesheetSet};

fn layout_html(html: &str, css: &str, viewport: Viewport) -> (dom::Document, layout::LayoutTree) {
    let doc = parse_document(html);
    let mut sheets = StylesheetSet::with_default_html_ua();
    if !css.is_empty() {
        sheets.add_author(parse_stylesheet(css));
    }
    let styles = compute_styles(&doc, &sheets);
    let tree = layout_document(&doc, &styles, viewport);
    (doc, tree)
}

#[test]
fn calculates_nested_block_width_height_margin_padding_and_border() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <body>
                <div id="outer">
                    <div id="inner"></div>
                </div>
            </body>
        </html>
    "#;
    let css = r#"
        #outer {
            width: 400px;
            padding: 20px;
            border: 5px solid black;
            margin: 10px;
        }
        #inner {
            width: 50%;
            height: 60px;
            margin: 10px auto;
            padding: 5px;
            border: 2px solid red;
        }
    "#;

    let (doc, tree) = layout_html(html, css, Viewport::new(800.0, 600.0));
    let outer = tree
        .find_by_dom_node(doc.get_element_by_id("outer").unwrap())
        .unwrap();
    let inner = tree
        .find_by_dom_node(doc.get_element_by_id("inner").unwrap())
        .unwrap();

    // Outer content starts at x = 10 (margin) + 5 (border) + 20 (padding) = 35
    assert_eq!(outer.dimensions.content.x, 35.0);
    assert_eq!(outer.dimensions.content.y, 35.0);
    assert_eq!(outer.dimensions.content.width, 400.0);

    // Inner width is 50% of 400px = 200px; total border-box = 200 + 2*(5+2) = 214px
    // Remaining = 400 - 214 = 186px => auto left/right margin = 93px each
    assert_eq!(inner.dimensions.content.width, 200.0);
    assert_eq!(inner.dimensions.content.height, 60.0);
    assert_eq!(inner.dimensions.margin.left, 93.0);
    assert_eq!(inner.dimensions.margin.right, 93.0);
    assert_eq!(inner.dimensions.content.x, 35.0 + 93.0 + 2.0 + 5.0);
    assert_eq!(inner.dimensions.content.y, 35.0 + 10.0 + 2.0 + 5.0);

    // Inner margin box height = 60 + 2*5 + 2*2 + 2*10 = 94px
    assert_eq!(inner.dimensions.margin_box().height, 94.0);
    assert_eq!(outer.dimensions.content.height, 94.0);
}

#[test]
fn stacks_multiple_block_siblings_in_normal_flow() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <body>
                <div id="a"></div>
                <div id="b"></div>
                <div id="hidden"></div>
                <div id="c"></div>
            </body>
        </html>
    "#;
    let css = r#"
        #a { height: 40px; margin: 10px 0; }
        #b { height: 50px; }
        #hidden { display: none; height: 100px; }
        #c { height: 30px; }
    "#;

    let (doc, tree) = layout_html(html, css, Viewport::new(500.0, 500.0));
    let a = tree
        .find_by_dom_node(doc.get_element_by_id("a").unwrap())
        .unwrap();
    let b = tree
        .find_by_dom_node(doc.get_element_by_id("b").unwrap())
        .unwrap();
    let c = tree
        .find_by_dom_node(doc.get_element_by_id("c").unwrap())
        .unwrap();

    assert!(tree
        .find_by_dom_node(doc.get_element_by_id("hidden").unwrap())
        .is_none());
    assert_eq!(a.dimensions.content.y, 10.0);
    assert_eq!(b.dimensions.content.y, 60.0); // 10 + 40 + 10
    assert_eq!(c.dimensions.content.y, 110.0); // 60 + 50
}

#[test]
fn lays_out_inline_text_with_wrapping_and_anonymous_blocks() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <body>
                <div id="wrap">
                    Hello world from Orion layout engine
                    <div id="block"></div>
                </div>
            </body>
        </html>
    "#;
    let css = r#"
        #wrap { width: 100px; font-size: 10px; }
        #block { height: 20px; }
    "#;

    let (doc, tree) = layout_html(html, css, Viewport::new(800.0, 600.0));
    let wrap = tree
        .find_by_dom_node(doc.get_element_by_id("wrap").unwrap())
        .unwrap();

    // Mixed inline text + block child => anonymous block wrapper + block child
    assert_eq!(wrap.children.len(), 2);
    let anon = tree.get(wrap.children[0]).unwrap();
    assert_eq!(anon.kind, BoxKind::AnonymousBlock);

    let text_box = tree.get(anon.children[0]).unwrap();
    assert!(
        text_box.lines.len() >= 2,
        "expected wrapped lines, got {:?}",
        text_box.lines
    );
    assert!(anon.dimensions.content.height > 12.0);
}

#[test]
fn handles_empty_and_deeply_nested_elements_safely() {
    let mut html = String::from("<!DOCTYPE html><html><body>");
    for _ in 0..100 {
        html.push_str("<div>");
    }
    html.push_str("<div id=\"leaf\"></div>");
    for _ in 0..100 {
        html.push_str("</div>");
    }
    html.push_str("</body></html>");

    let (doc, tree) = layout_html(&html, "", Viewport::new(640.0, 480.0));
    let leaf = tree
        .find_by_dom_node(doc.get_element_by_id("leaf").unwrap())
        .unwrap();
    assert_eq!(leaf.dimensions.content.width, 640.0);
    assert_eq!(leaf.dimensions.content.height, 0.0);
}

#[test]
fn detects_horizontal_and_vertical_overflow() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <body>
                <div id="box">
                    <div id="wide"></div>
                </div>
            </body>
        </html>
    "#;
    let css = r#"
        #box { width: 100px; height: 50px; }
        #wide { width: 200px; height: 120px; }
    "#;

    let (doc, tree) = layout_html(html, css, Viewport::new(800.0, 600.0));
    let bx = tree
        .find_by_dom_node(doc.get_element_by_id("box").unwrap())
        .unwrap();
    assert!(bx.overflow_x);
    assert!(bx.overflow_y);
}

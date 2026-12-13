//! Tests for selector matching, specificity ordering, cascade, inheritance,
//! initial values, and computed styles.

use css::{parse_stylesheet, BorderStyle, Color, Display, FontWeight, TextAlign};
use html::parse_document;
use style::{compute_styles, ComputedSize, StylesheetSet};

#[test]
fn applies_specificity_and_source_order_cascade() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <body>
                <div id="hero" class="box highlight">
                    <p class="lead">Hello</p>
                </div>
            </body>
        </html>
    "#;
    let doc = parse_document(html);

    let css = r#"
        #hero { color: red; background-color: black; }
        div.box.highlight { color: blue; background-color: white; }
        .box { background-color: gray; }
        div#hero { color: green; }
    "#;

    let mut sheets = StylesheetSet::with_default_html_ua();
    sheets.add_author(parse_stylesheet(css));
    let styles = compute_styles(&doc, &sheets);

    let hero = doc.get_element_by_id("hero").unwrap();
    let hero_style = styles.get(hero).unwrap();

    // `div#hero` (1, 0, 1) beats `#hero` (1, 0, 0) and `div.box.highlight` (0, 2, 1)
    assert_eq!(hero_style.color, Color::rgb(0, 128, 0));
    // `#hero` (1, 0, 0) beats `div.box.highlight` (0, 2, 1)
    assert_eq!(hero_style.background_color, Color::BLACK);
    // From UA stylesheet
    assert_eq!(hero_style.display, Display::Block);
}

#[test]
fn inherits_typography_and_color_while_resetting_box_properties() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <body>
                <section id="parent">
                    <span id="child">Text</span>
                </section>
            </body>
        </html>
    "#;
    let doc = parse_document(html);

    let css = r#"
        #parent {
            color: #336699;
            font-size: 20px;
            font-weight: 700;
            text-align: center;
            padding: 12px;
            background-color: yellow;
        }
        #child {
            padding: 0.5em;
        }
    "#;

    let mut sheets = StylesheetSet::with_default_html_ua();
    sheets.add_author(parse_stylesheet(css));
    let styles = compute_styles(&doc, &sheets);

    let child = doc.get_element_by_id("child").unwrap();
    let child_style = styles.get(child).unwrap();

    // Inherited properties
    assert_eq!(child_style.color, Color::rgb(0x33, 0x66, 0x99));
    assert_eq!(child_style.font_size_px, 20.0);
    assert_eq!(child_style.font_weight, FontWeight(700));
    assert_eq!(child_style.text_align, TextAlign::Center);

    // Non-inherited properties reset to initial
    assert_eq!(child_style.display, Display::Inline);
    assert_eq!(child_style.background_color, Color::TRANSPARENT);

    // `0.5em` on child resolves against inherited `20px` font-size => `10px`
    assert_eq!(child_style.padding.top, ComputedSize::Px(10.0));
}

#[test]
fn supports_important_inline_styles_and_style_elements() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <head>
                <style>
                    html { font-size: 10px; }
                    body > p.note {
                        color: blue !important;
                        border: 2px solid;
                        width: 3rem;
                    }
                </style>
            </head>
            <body>
                <p id="target" class="note" style="color: red; margin: 4px 8px;">Hi</p>
            </body>
        </html>
    "#;
    let doc = parse_document(html);

    let mut sheets = StylesheetSet::with_default_html_ua();
    sheets.collect_from_document(&doc);
    let styles = compute_styles(&doc, &sheets);

    let target = doc.get_element_by_id("target").unwrap();
    let style = styles.get(target).unwrap();

    // `!important` rule beats non-important inline style
    assert_eq!(style.color, Color::rgb(0, 0, 255));
    // Border without explicit color uses element's resolved `color`
    assert_eq!(style.border.width_px, 2.0);
    assert_eq!(style.border.style, BorderStyle::Solid);
    assert_eq!(style.border.color, Color::rgb(0, 0, 255));
    // `3rem` resolves against root `<html>` font-size `10px` => `30px`
    assert_eq!(style.width, ComputedSize::Px(30.0));
    // Inline margin shorthand
    assert_eq!(style.margin.top, ComputedSize::Px(4.0));
    assert_eq!(style.margin.right, ComputedSize::Px(8.0));
}

#[test]
fn child_combinator_does_not_match_deeper_descendants() {
    let html = "<!DOCTYPE html><html><body><div id=\"a\"><section><p id=\"deep\">x</p></section></div></body></html>";
    let doc = parse_document(html);

    let mut sheets = StylesheetSet::new();
    sheets.add_author(parse_stylesheet("div > p { color: red; }"));
    let styles = compute_styles(&doc, &sheets);

    let deep = doc.get_element_by_id("deep").unwrap();
    assert_eq!(styles.get(deep).unwrap().color, Color::BLACK);
}

#[test]
fn border_without_color_uses_final_cascaded_color() {
    let html = "<!DOCTYPE html><html><body><p id=\"box\" class=\"card\">hi</p></body></html>";
    let doc = parse_document(html);

    let mut sheets = StylesheetSet::new();
    sheets.add_author(parse_stylesheet(
        "p { border: 1px solid; color: red; } #box { color: green; }",
    ));
    let styles = compute_styles(&doc, &sheets);

    let box_el = doc.get_element_by_id("box").unwrap();
    let style = styles.get(box_el).unwrap();
    assert_eq!(style.color, Color::rgb(0, 128, 0));
    assert_eq!(style.border.color, Color::rgb(0, 128, 0));
}

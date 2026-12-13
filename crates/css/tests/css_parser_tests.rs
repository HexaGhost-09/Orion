//! Tests for CSS tokenization, selector parsing, property values, comments,
//! and invalid declaration recovery.

use css::{
    parse_declarations, parse_stylesheet, parse_stylesheet_with_errors, BorderStyle, Color,
    Combinator, CssValue, Display, Edges, FontFamily, FontSize, FontWeight, GenericFont, Length,
    Property, PropertyValue, SimpleSelector, Size, Specificity, TextAlign,
};

#[test]
fn parses_stylesheet_rules_comments_and_selectors() {
    let css = r#"
        /* Global reset */
        * {
            margin: 0;
            padding: 8px 16px;
        }

        main#app > section.card,
        article p.lead {
            display: block;
            color: #112233;
            background-color: rgba(255, 255, 255, 0.5);
            width: 80%;
            height: auto;
            border: 2px solid red;
            font-size: 1.5em;
            font-family: "Segoe UI", sans-serif;
            font-weight: bold;
            text-align: center;
        }
    "#;

    let result = parse_stylesheet_with_errors(css);
    assert!(
        result.errors.is_empty(),
        "unexpected errors: {:?}",
        result.errors
    );
    assert_eq!(result.stylesheet.rules.len(), 2);

    let rule0 = &result.stylesheet.rules[0];
    assert_eq!(rule0.selectors.selectors.len(), 1);
    assert_eq!(
        rule0.selectors.selectors[0].head.parts,
        vec![SimpleSelector::Universal]
    );
    assert_eq!(
        rule0.selectors.selectors[0].specificity(),
        Specificity::ZERO
    );

    let rule1 = &result.stylesheet.rules[1];
    assert_eq!(rule1.selectors.selectors.len(), 2);
    assert_eq!(rule1.selectors.selectors[0].rest[0].0, Combinator::Child);
    assert_eq!(
        rule1.selectors.selectors[0].specificity(),
        Specificity::new(1, 1, 2)
    );
    assert_eq!(
        rule1.selectors.selectors[1].rest[0].0,
        Combinator::Descendant
    );
    assert_eq!(
        rule1.selectors.selectors[1].specificity(),
        Specificity::new(0, 1, 2)
    );

    assert_eq!(rule1.declarations.len(), 10);
    assert_eq!(
        rule1.declarations[0].value,
        PropertyValue::Display(CssValue::Specified(Display::Block))
    );
    assert_eq!(
        rule1.declarations[1].value,
        PropertyValue::Color(CssValue::Specified(Color::rgb(0x11, 0x22, 0x33)))
    );
    assert_eq!(
        rule1.declarations[2].value,
        PropertyValue::BackgroundColor(CssValue::Specified(Color::rgba(255, 255, 255, 128)))
    );
    assert_eq!(
        rule1.declarations[3].value,
        PropertyValue::Width(CssValue::Specified(Size::Percentage(80.0)))
    );
    assert_eq!(
        rule1.declarations[4].value,
        PropertyValue::Height(CssValue::Specified(Size::Auto))
    );
    assert_eq!(
        rule1.declarations[6].value,
        PropertyValue::FontSize(CssValue::Specified(FontSize::Length(Length::em(1.5))))
    );
    assert_eq!(
        rule1.declarations[7].value,
        PropertyValue::FontFamily(CssValue::Specified(vec![
            FontFamily::Named("Segoe UI".to_owned()),
            FontFamily::Generic(GenericFont::SansSerif),
        ]))
    );
    assert_eq!(
        rule1.declarations[8].value,
        PropertyValue::FontWeight(CssValue::Specified(FontWeight::BOLD))
    );
    assert_eq!(
        rule1.declarations[9].value,
        PropertyValue::TextAlign(CssValue::Specified(TextAlign::Center))
    );
}

#[test]
fn recovers_from_invalid_declarations_and_unsupported_at_rules() {
    let css = r#"
        @media screen { div { color: red; } }
        p {
            unknown-prop: 123px;
            color: not-a-color;
            missing-colon;
            display: flex;
            margin: 10px 20px 30px;
            border: 1px dashed #abc;
        }
    "#;

    let result = parse_stylesheet_with_errors(css);
    assert!(!result.errors.is_empty());
    assert_eq!(result.stylesheet.rules.len(), 1);

    let decls = &result.stylesheet.rules[0].declarations;
    assert_eq!(decls.len(), 3);
    assert_eq!(decls[0].property, Property::Display);
    assert_eq!(
        decls[1].value,
        PropertyValue::Margin(CssValue::Specified(Edges {
            top: Size::Length(Length::px(10.0)),
            right: Size::Length(Length::px(20.0)),
            bottom: Size::Length(Length::px(30.0)),
            left: Size::Length(Length::px(20.0)),
        }))
    );
    match &decls[2].value {
        PropertyValue::Border(CssValue::Specified(b)) => {
            assert_eq!(b.width, Length::px(1.0));
            assert_eq!(b.style, BorderStyle::Dashed);
            assert_eq!(b.color, Some(Color::rgb(0xAA, 0xBB, 0xCC)));
        }
        other => panic!("unexpected border value: {other:?}"),
    }
}

#[test]
fn parses_inline_declarations_with_important_and_keywords() {
    let decls = parse_declarations("color: inherit !important; width: initial;");
    assert_eq!(decls.len(), 2);
    assert!(decls[0].important);
    assert_eq!(decls[0].value, PropertyValue::Color(CssValue::Inherit));
    assert!(!decls[1].important);
    assert_eq!(decls[1].value, PropertyValue::Width(CssValue::Initial));
}

#[test]
fn handles_unclosed_comment_and_whitespace_only_stylesheet() {
    assert!(parse_stylesheet("   \n\t /* unclosed").rules.is_empty());
}

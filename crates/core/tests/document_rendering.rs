//! End-to-end integration tests for the Orion document rendering pipeline:
//! HTML -> DOM -> CSS -> Style -> Layout -> Paint DisplayList -> SoftwareBackend.

use std::sync::Arc;

use config::EngineConfig;
use core::{render_html, render_html_with_options, Engine, RenderOptions, Viewport};
use css::Color;
use error::ErrorKind;
use logging::{LogFormat, LogLevel, Logger, MemorySink};
use paint::DisplayCommand;

fn test_engine() -> Engine {
    let sink = Arc::new(MemorySink::new());
    let logger = Logger::new(LogLevel::Debug, LogFormat::Text, sink);
    Engine::builder()
        .config(EngineConfig::default())
        .logger(logger)
        .build()
        .unwrap()
}

#[test]
fn renders_headings_paragraphs_colors_backgrounds_and_box_layout() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <head>
                <style>
                    body {
                        margin: 0px;
                        background-color: #f0f0f0;
                    }
                    h1 {
                        color: #112233;
                        margin: 0px;
                    }
                    #card {
                        width: 160px;
                        height: 60px;
                        padding: 10px;
                        border: 2px solid #0000ff;
                        background-color: #ff0000;
                        margin: 8px 0px 0px 12px;
                    }
                    #card p {
                        color: #ffffff;
                        margin: 0px;
                    }
                </style>
            </head>
            <body>
                <h1>Orion Title</h1>
                <div id="card">
                    <p>Body paragraph</p>
                </div>
            </body>
        </html>
    "#;

    let engine = test_engine();
    let viewport = Viewport::new(320.0, 200.0);
    let rendered = engine.render_html(html, viewport).unwrap();

    // DOM + computed styles
    let h1_id = rendered.document.get_elements_by_tag_name("h1")[0];
    let h1_style = rendered.styles.get(h1_id).unwrap();
    assert_eq!(h1_style.font_size_px, 32.0);
    assert_eq!(h1_style.color, Color::rgb(0x11, 0x22, 0x33));

    let card_id = rendered.document.get_element_by_id("card").unwrap();
    let card_style = rendered.styles.get(card_id).unwrap();
    assert_eq!(card_style.background_color, Color::rgb(255, 0, 0));

    // Layout tree preserves vertical flow: heading above card
    let h1_box = rendered.layout_tree.find_by_dom_node(h1_id).unwrap();
    let card_box = rendered.layout_tree.find_by_dom_node(card_id).unwrap();
    assert!(card_box.dimensions.border_box().y > h1_box.dimensions.border_box().y);
    assert_eq!(card_box.dimensions.margin.left, 12.0);
    assert_eq!(card_box.dimensions.padding.top, 10.0);
    assert_eq!(card_box.dimensions.border.top, 2.0);
    assert_eq!(card_box.dimensions.content.width, 160.0);
    assert_eq!(card_box.dimensions.content.height, 60.0);

    // Display list contains background fills, border draw, and text commands
    assert!(rendered.display_list.commands().iter().any(
        |c| matches!(c, DisplayCommand::FillRect { color, .. } if *color == Color::rgb(255, 0, 0))
    ));
    assert!(rendered.display_list.commands().iter().any(
        |c| matches!(c, DisplayCommand::DrawBorder { color, .. } if *color == Color::rgb(0, 0, 255))
    ));

    // SoftwareBackend pixels: body background, card border, card interior fill
    let card_rect = card_box.dimensions.border_box();
    let bx = card_rect.x as u32;
    let by = card_rect.y as u32;
    assert_eq!(
        rendered.pixels.pixel(0, 0),
        Some(Color::rgb(0xf0, 0xf0, 0xf0))
    );
    assert_eq!(rendered.pixels.pixel(bx, by), Some(Color::rgb(0, 0, 255)));
    assert_eq!(
        rendered.pixels.pixel(bx + 6, by + 6),
        Some(Color::rgb(255, 0, 0))
    );

    // Recorded text draws preserve heading and paragraph text with resolved styles
    assert!(rendered
        .recorded_text
        .iter()
        .any(|t| t.text == "Orion Title"
            && t.color == Color::rgb(0x11, 0x22, 0x33)
            && t.font_size_px == 32.0));
    assert!(rendered
        .recorded_text
        .iter()
        .any(|t| t.text == "Body paragraph" && t.color == Color::rgb(255, 255, 255)));
}

#[test]
fn recovers_gracefully_from_invalid_html_and_unsupported_css() {
    let html = r#"
        <html>
            <head>
                <style>
                    @media screen { p { color: red; } }
                    #box {
                        unknown-property: 42px;
                        width: 160px;
                        height: 40px;
                        background-color: #00aa55;
                    }
                    #box p {
                        color: #223344;
                    }
                </style>
            </head>
            <body>
                <div id="box"><p><b>Resilient text</div>
            </body>
        </html>
    "#;

    let options = RenderOptions {
        viewport: Viewport::new(200.0, 120.0),
        include_default_ua: true,
        extra_stylesheets: vec!["h2 { color: oklch(0.5 0.2 120); }".to_owned()],
    };

    let rendered = render_html_with_options(html, &options).unwrap();
    assert!(!rendered.css_errors.is_empty());

    let box_id = rendered.document.get_element_by_id("box").unwrap();
    let box_rect = rendered
        .layout_tree
        .find_by_dom_node(box_id)
        .unwrap()
        .dimensions
        .border_box();
    assert_eq!(
        rendered
            .pixels
            .pixel(box_rect.x as u32 + 4, box_rect.y as u32 + 4),
        Some(Color::rgb(0x00, 0xaa, 0x55))
    );
    assert!(rendered
        .recorded_text
        .iter()
        .any(|t| t.text == "Resilient text" && t.color == Color::rgb(0x22, 0x33, 0x44)));
}

#[test]
fn engine_rejects_rendering_after_shutdown() {
    let mut engine = test_engine();
    let viewport = Viewport::new(100.0, 100.0);
    assert!(render_html("<p>Hello</p>", viewport).is_ok());

    engine.shutdown().unwrap();
    let err = engine.render_html("<p>Hello</p>", viewport).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Lifecycle);
    assert_eq!(err.code(), "ORION_ENGINE_NOT_RUNNING");
}

#[test]
fn engine_creates_js_runtime_and_rejects_after_shutdown() {
    let mut engine = test_engine();
    let mut js = engine.create_js_runtime().unwrap();
    assert_eq!(
        js.eval("6 * 7").unwrap(),
        core::JsValueSummary::Number(42.0)
    );

    engine.shutdown().unwrap();
    let err = engine.create_js_runtime().unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Lifecycle);
    assert_eq!(err.code(), "ORION_ENGINE_NOT_RUNNING");
}

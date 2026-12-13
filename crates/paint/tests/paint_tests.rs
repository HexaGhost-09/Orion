//! Tests for display list generation, painting order, backgrounds, borders,
//! clipping, viewport dimensions, and SoftwareBackend execution.

use css::{parse_stylesheet, Color};
use html::parse_document;
use layout::{layout_document, Viewport};
use paint::{build_display_list, DisplayCommand, RenderBackend, SoftwareBackend};
use style::{compute_styles, StylesheetSet};

fn render_pipeline(
    html: &str,
    css: &str,
    viewport: Viewport,
) -> (paint::DisplayList, paint::PixelBuffer, SoftwareBackend) {
    let doc = parse_document(html);
    let mut sheets = StylesheetSet::with_default_html_ua();
    if !css.is_empty() {
        sheets.add_author(parse_stylesheet(css));
    }
    let styles = compute_styles(&doc, &sheets);
    let layout_tree = layout_document(&doc, &styles, viewport);
    let display_list = build_display_list(&layout_tree);
    let mut backend = SoftwareBackend::new();
    let buffer = backend.render(&display_list, viewport).unwrap();
    (display_list, buffer, backend)
}

#[test]
fn generates_display_list_in_painting_order() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <body>
                <div id="card">Hello</div>
            </body>
        </html>
    "#;
    let css = r#"
        #card {
            width: 100px;
            height: 40px;
            background-color: #ff0000;
            border: 2px solid #0000ff;
            color: #00ff00;
        }
    "#;

    let (list, buffer, backend) = render_pipeline(html, css, Viewport::new(200.0, 100.0));
    let cmds = list.commands();

    assert!(matches!(
        cmds.first(),
        Some(DisplayCommand::PushClip { .. })
    ));
    assert!(matches!(cmds.last(), Some(DisplayCommand::PopClip)));

    let bg_idx = cmds
        .iter()
        .position(|c| matches!(c, DisplayCommand::FillRect { color, .. } if *color == Color::rgb(255, 0, 0)))
        .unwrap();
    let border_idx = cmds
        .iter()
        .position(|c| matches!(c, DisplayCommand::DrawBorder { color, .. } if *color == Color::rgb(0, 0, 255)))
        .unwrap();
    let text_idx = cmds
        .iter()
        .position(|c| matches!(c, DisplayCommand::DrawText { text, .. } if text == "Hello"))
        .unwrap();

    // CSS painting order: background -> border -> text
    assert!(bg_idx < border_idx);
    assert!(border_idx < text_idx);

    // Border pixel at (0, 0) is blue; interior pixel at (10, 10) is red; canvas at (150, 50) is white
    assert_eq!(buffer.pixel(0, 0), Some(Color::rgb(0, 0, 255)));
    assert_eq!(buffer.pixel(10, 10), Some(Color::rgb(255, 0, 0)));
    assert_eq!(buffer.pixel(150, 50), Some(Color::WHITE));
    assert_eq!(backend.recorded_text().len(), 1);
    assert_eq!(backend.recorded_text()[0].text, "Hello");
}

#[test]
fn clips_overflowing_child_to_parent_bounds() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <body>
                <div id="clip">
                    <div id="child"></div>
                </div>
            </body>
        </html>
    "#;
    let css = r#"
        #clip {
            width: 40px;
            height: 40px;
            background-color: #eeeeee;
        }
        #child {
            width: 80px;
            height: 20px;
            background-color: #ff0000;
        }
    "#;

    let (list, buffer, _) = render_pipeline(html, css, Viewport::new(120.0, 80.0));
    assert!(
        list.commands()
            .iter()
            .filter(|c| matches!(c, DisplayCommand::PushClip { .. }))
            .count()
            >= 2
    );

    // Inside clip (10, 10) is red; outside clip at (60, 10) remains white canvas
    assert_eq!(buffer.pixel(10, 10), Some(Color::rgb(255, 0, 0)));
    assert_eq!(buffer.pixel(60, 10), Some(Color::WHITE));
}

#[test]
fn respects_viewport_dimensions_and_rejects_invalid_viewport() {
    let (_, buffer, _) = render_pipeline(
        "<!DOCTYPE html><html><body></body></html>",
        "",
        Viewport::new(320.0, 240.0),
    );
    assert_eq!(buffer.width, 320);
    assert_eq!(buffer.height, 240);
    assert_eq!(buffer.pixel(319, 239), Some(Color::WHITE));
    assert_eq!(buffer.pixel(320, 240), None);

    let mut backend = SoftwareBackend::new();
    let empty_list = paint::DisplayList::new();
    assert!(backend
        .render(&empty_list, Viewport::new(-10.0, 100.0))
        .is_err());
}

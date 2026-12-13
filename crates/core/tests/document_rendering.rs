//! End-to-end integration tests for the Orion document rendering pipeline:
//! HTML -> DOM -> CSS -> Style -> Layout -> Paint DisplayList -> SoftwareBackend.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;

use config::EngineConfig;
use core::{
    render_html, render_html_with_options, DomEvent, Engine, EventTargetId, JsRuntimeConfig,
    RenderOptions, ResourceLoader, ScriptSecurityPolicy, Viewport,
};
use css::Color;
use dom::Node;
use error::ErrorKind;
use html::parse_document;
use logging::{LogFormat, LogLevel, Logger, MemorySink};
use network::{HttpClient, HttpClientConfig};
use paint::DisplayCommand;
use url::Url;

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
        ..RenderOptions::default()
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

fn spawn_script_server(
    routes: Vec<(&'static str, &'static str, &'static str)>,
) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let expected_requests = routes.len();
    let handle = thread::spawn(move || {
        for _ in 0..expected_requests {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut req_buf = [0u8; 2048];
                let n = stream.read(&mut req_buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&req_buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/");

                let (status, body) = routes
                    .iter()
                    .find(|(route_path, _, _)| *route_path == path)
                    .map(|(_, status, body)| (*status, *body))
                    .unwrap_or(("404 Not Found", "not found"));

                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/javascript; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        }
    });
    (format!("http://127.0.0.1:{}", addr.port()), handle)
}

#[test]
fn inline_javascript_changes_visible_dom_text() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <body>
                <p id="msg">Initial text</p>
                <script>
                    document.getElementById("msg").textContent = "Updated by JS";
                </script>
            </body>
        </html>
    "#;

    let engine = test_engine();
    let rendered = engine
        .render_html(html, Viewport::new(300.0, 120.0))
        .unwrap();

    let msg_id = rendered.document.get_element_by_id("msg").unwrap();
    assert_eq!(rendered.document.text_content(msg_id), "Updated by JS");
    assert!(rendered
        .recorded_text
        .iter()
        .any(|t| t.text == "Updated by JS"));
    assert!(!rendered
        .recorded_text
        .iter()
        .any(|t| t.text == "Initial text"));

    assert_eq!(rendered.script_report.scripts_found, 1);
    assert_eq!(rendered.script_report.scripts_executed, 1);
    assert_eq!(rendered.script_report.scripts_failed, 0);
    assert!(rendered.script_report.errors.is_empty());
}

#[test]
fn javascript_created_attribute_changes_are_preserved() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <body>
                <div id="card" data-state="initial">Card</div>
                <script>
                    const card = document.getElementById("card");
                    card.setAttribute("data-state", "ready");
                    card.setAttribute("data-owner", "orion");
                </script>
            </body>
        </html>
    "#;

    let rendered = render_html(html, Viewport::new(200.0, 100.0)).unwrap();
    let card_id = rendered.document.get_element_by_id("card").unwrap();
    let card_el = rendered
        .document
        .get(card_id)
        .and_then(Node::as_element)
        .unwrap();

    assert_eq!(card_el.get_attribute("data-state"), Some("ready"));
    assert_eq!(card_el.get_attribute("data-owner"), Some("orion"));
    assert_eq!(rendered.script_report.scripts_executed, 1);
}

#[test]
fn javascript_changes_affect_computed_styles_and_layout() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <head>
                <style>
                    body { margin: 0px; }
                    #box {
                        width: 40px;
                        height: 20px;
                        background-color: #ff0000;
                    }
                    #box.expanded {
                        width: 140px;
                        height: 70px;
                        background-color: #00cc44;
                    }
                </style>
            </head>
            <body>
                <div id="box">Box</div>
                <script>
                    document.getElementById("box").setAttribute("class", "expanded");
                </script>
            </body>
        </html>
    "#;

    let rendered = render_html(html, Viewport::new(200.0, 120.0)).unwrap();

    let box_id = rendered.document.get_element_by_id("box").unwrap();
    let box_style = rendered.styles.get(box_id).unwrap();
    assert_eq!(box_style.background_color, Color::rgb(0x00, 0xcc, 0x44));

    let box_layout = rendered.layout_tree.find_by_dom_node(box_id).unwrap();
    assert_eq!(box_layout.dimensions.content.width, 140.0);
    assert_eq!(box_layout.dimensions.content.height, 70.0);

    assert!(rendered.display_list.commands().iter().any(|c| {
        matches!(c, DisplayCommand::FillRect { color, .. } if *color == Color::rgb(0x00, 0xcc, 0x44))
    }));
    assert_eq!(
        rendered.pixels.pixel(100, 50),
        Some(Color::rgb(0x00, 0xcc, 0x44))
    );
}

#[test]
fn multiple_scripts_execute_in_document_order() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <head>
                <script>var order = ["head"];</script>
            </head>
            <body>
                <p id="out">pending</p>
                <script>order.push("body-1");</script>
                <script>
                    order.push("body-2");
                    document.getElementById("out").textContent = order.join(",");
                </script>
            </body>
        </html>
    "#;

    let rendered = render_html(html, Viewport::new(300.0, 120.0)).unwrap();
    let out_id = rendered.document.get_element_by_id("out").unwrap();
    assert_eq!(rendered.document.text_content(out_id), "head,body-1,body-2");
    assert!(rendered
        .recorded_text
        .iter()
        .any(|t| t.text == "head,body-1,body-2"));
    assert_eq!(rendered.script_report.scripts_found, 3);
    assert_eq!(rendered.script_report.scripts_executed, 3);
    assert_eq!(rendered.script_report.scripts_failed, 0);
}

#[test]
fn disabled_javascript_does_not_execute_scripts_and_preserves_rendering() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <head>
                <style>
                    body { margin: 0px; }
                    p { margin: 0px; }
                    #box { width: 160px; height: 40px; background-color: #ff0000; }
                    #box.expanded { width: 180px; height: 80px; background-color: #00ff00; }
                </style>
            </head>
            <body>
                <div id="box"><p id="msg">Static text</p></div>
                <script>
                    document.getElementById("box").setAttribute("class", "expanded");
                    document.getElementById("msg").textContent = "Mutated text";
                </script>
            </body>
        </html>
    "#;

    let options = RenderOptions {
        viewport: Viewport::new(200.0, 120.0),
        enable_javascript: false,
        ..RenderOptions::default()
    };
    let rendered = render_html_with_options(html, &options).unwrap();

    assert_eq!(rendered.script_report.scripts_found, 0);
    assert_eq!(rendered.script_report.scripts_executed, 0);
    assert_eq!(rendered.script_report.scripts_failed, 0);
    assert!(rendered.script_report.errors.is_empty());

    let msg_id = rendered.document.get_element_by_id("msg").unwrap();
    assert_eq!(rendered.document.text_content(msg_id), "Static text");
    assert!(rendered
        .recorded_text
        .iter()
        .any(|t| t.text == "Static text"));
    assert!(!rendered
        .recorded_text
        .iter()
        .any(|t| t.text == "Mutated text"));

    let box_id = rendered.document.get_element_by_id("box").unwrap();
    let box_layout = rendered.layout_tree.find_by_dom_node(box_id).unwrap();
    assert_eq!(box_layout.dimensions.content.width, 160.0);
    assert_eq!(box_layout.dimensions.content.height, 40.0);
    assert_eq!(rendered.pixels.pixel(10, 10), Some(Color::rgb(255, 0, 0)));
    assert_ne!(rendered.pixels.pixel(170, 60), Some(Color::rgb(0, 255, 0)));
}

#[test]
fn external_script_loading_respects_security_policy_and_limits() {
    let (base, handle) = spawn_script_server(vec![
        (
            "/scripts/app.js",
            "200 OK",
            "document.getElementById('status').textContent = 'from-external';",
        ),
        (
            "/scripts/oversized.js",
            "200 OK",
            "document.getElementById('status').textContent = 'should-not-run-because-too-large';",
        ),
        ("/scripts/missing.js", "404 Not Found", "not found"),
    ]);

    let loader = Arc::new(ResourceLoader::new(HttpClient::new(
        HttpClientConfig::default(),
    )));
    let doc_url = Url::parse(&format!("{base}/index.html")).unwrap();

    let html = r#"
        <!DOCTYPE html>
        <html>
            <body>
                <p id="status">pending</p>
                <script src="scripts/app.js"></script>
                <script src="scripts/oversized.js"></script>
                <script src="scripts/missing.js"></script>
                <script src="https://evil.example.net/steal.js"></script>
            </body>
        </html>
    "#;

    // Default policy rejects http:// scripts
    let default_options = RenderOptions {
        viewport: Viewport::new(300.0, 120.0),
        document_url: Some(doc_url.clone()),
        resource_loader: Some(loader.clone()),
        ..RenderOptions::default()
    };
    let blocked_render = render_html_with_options(html, &default_options).unwrap();
    let status_id = blocked_render.document.get_element_by_id("status").unwrap();
    assert_eq!(blocked_render.document.text_content(status_id), "pending");
    assert_eq!(blocked_render.script_report.scripts_found, 4);
    assert_eq!(blocked_render.script_report.scripts_executed, 0);
    assert_eq!(blocked_render.script_report.scripts_failed, 4);

    // Allowing http:// on same origin with a strict size limit executes only app.js
    let allowed_options = RenderOptions {
        viewport: Viewport::new(300.0, 120.0),
        document_url: Some(doc_url),
        script_security_policy: ScriptSecurityPolicy {
            allow_http: true,
            allow_cross_origin: false,
            max_script_bytes: 70,
        },
        resource_loader: Some(loader),
        ..RenderOptions::default()
    };
    let rendered = render_html_with_options(html, &allowed_options).unwrap();
    let status_id = rendered.document.get_element_by_id("status").unwrap();
    assert_eq!(rendered.document.text_content(status_id), "from-external");
    assert!(rendered
        .recorded_text
        .iter()
        .any(|t| t.text == "from-external"));
    assert_eq!(rendered.script_report.scripts_found, 4);
    assert_eq!(rendered.script_report.scripts_executed, 1);
    assert_eq!(rendered.script_report.scripts_failed, 3);
    assert_eq!(rendered.script_report.errors.len(), 3);

    handle.join().unwrap();
}

#[test]
fn script_errors_do_not_prevent_subsequent_scripts_from_executing() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <body>
                <p id="res">initial</p>
                <script>var value = 42;</script>
                <script>function (</script>
                <script>throw new Error("boom");</script>
                <script>while (true) {}</script>
                <script>
                    document.getElementById("res").textContent = "survived:" + value;
                </script>
            </body>
        </html>
    "#;

    let options = RenderOptions {
        viewport: Viewport::new(300.0, 120.0),
        js_config: JsRuntimeConfig {
            loop_iteration_limit: 200,
            ..JsRuntimeConfig::default()
        },
        ..RenderOptions::default()
    };

    let rendered = render_html_with_options(html, &options).unwrap();
    let res_id = rendered.document.get_element_by_id("res").unwrap();
    assert_eq!(rendered.document.text_content(res_id), "survived:42");
    assert!(rendered
        .recorded_text
        .iter()
        .any(|t| t.text == "survived:42"));

    assert_eq!(rendered.script_report.scripts_found, 5);
    assert_eq!(rendered.script_report.scripts_executed, 2);
    assert_eq!(rendered.script_report.scripts_failed, 3);
    assert_eq!(rendered.script_report.errors.len(), 3);
}

#[test]
fn javascript_responds_to_click_event_and_updates_rendered_dom_output() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <head>
                <style>
                    body { margin: 0px; }
                    p { margin: 0px; }
                    #panel { width: 180px; height: 40px; background-color: #224466; }
                    #panel.active { width: 180px; height: 60px; background-color: #11aa44; }
                </style>
            </head>
            <body>
                <div id="panel">
                    <button id="btn">Waiting for click</button>
                </div>
                <script>
                    const panel = document.getElementById("panel");
                    const btn = document.getElementById("btn");
                    btn.addEventListener("click", (e) => {
                        btn.textContent = "Clicked!";
                        panel.setAttribute("class", "active");
                        e.preventDefault();
                    });
                </script>
            </body>
        </html>
    "#;

    let mut engine = test_engine();
    let doc = parse_document(html);
    let btn_id = doc.get_element_by_id("btn").unwrap();
    let panel_id = doc.get_element_by_id("panel").unwrap();

    let mut runtime = engine
        .create_js_runtime_for_document(
            doc,
            JsRuntimeConfig::default(),
            ScriptSecurityPolicy::default(),
        )
        .unwrap();
    runtime.execute_document_scripts(None, None).unwrap();

    let viewport = Viewport::new(240.0, 120.0);
    let before = engine
        .render_document(&runtime.document(), &RenderOptions::with_viewport(viewport))
        .unwrap();
    assert!(before
        .recorded_text
        .iter()
        .any(|t| t.text == "Waiting for click"));
    assert_eq!(
        before.pixels.pixel(10, 10),
        Some(Color::rgb(0x22, 0x44, 0x66))
    );

    let mut click = DomEvent::new("click", true, true);
    let not_canceled = engine
        .dispatch_event(&mut runtime, EventTargetId::Node(btn_id), &mut click)
        .unwrap();
    assert!(!not_canceled);
    assert!(click.default_prevented);

    let after = engine
        .render_document(&runtime.document(), &RenderOptions::with_viewport(viewport))
        .unwrap();
    assert!(after.recorded_text.iter().any(|t| t.text == "Clicked!"));
    assert!(!after
        .recorded_text
        .iter()
        .any(|t| t.text == "Waiting for click"));
    assert_eq!(
        after.pixels.pixel(10, 10),
        Some(Color::rgb(0x11, 0xaa, 0x44))
    );
    assert_eq!(
        after
            .layout_tree
            .find_by_dom_node(panel_id)
            .unwrap()
            .dimensions
            .content
            .height,
        60.0
    );

    engine.shutdown().unwrap();
    let mut after_shutdown = DomEvent::new("click", true, true);
    let err = engine
        .dispatch_event(
            &mut runtime,
            EventTargetId::Node(btn_id),
            &mut after_shutdown,
        )
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Lifecycle);
    assert_eq!(err.code(), "ORION_ENGINE_NOT_RUNNING");
}

//! Integration tests for Orion's Boa-backed JavaScript runtime, console,
//! DOM bindings, script execution ordering, security policy, and isolation.

use std::sync::Arc;

use dom::Node;
use error::ErrorKind;
use html::parse_document;
use javascript::{JsRuntime, JsRuntimeConfig, JsValueSummary, ScriptSecurityPolicy};
use logging::{LogFormat, LogLevel, Logger, MemorySink};
use url::Url;

fn test_logger() -> (Logger, Arc<MemorySink>) {
    let sink = Arc::new(MemorySink::new());
    let logger = Logger::new(LogLevel::Debug, LogFormat::Text, sink.clone());
    (logger, sink)
}

#[test]
fn evaluates_basic_javascript_expressions() {
    let (logger, _) = test_logger();
    let mut rt = JsRuntime::new(logger).unwrap();

    assert_eq!(rt.eval("1 + 2 * 3").unwrap(), JsValueSummary::Number(7.0));
    assert_eq!(
        rt.eval("'Orion' + ' ' + 'JS'").unwrap(),
        JsValueSummary::String("Orion JS".to_owned())
    );
    assert_eq!(rt.eval("10 > 3").unwrap(), JsValueSummary::Boolean(true));
    assert_eq!(rt.eval("null").unwrap(), JsValueSummary::Null);
    assert_eq!(rt.eval("undefined").unwrap(), JsValueSummary::Undefined);
}

#[test]
fn supports_variables_and_functions() {
    let (logger, _) = test_logger();
    let mut rt = JsRuntime::new(logger).unwrap();

    let result = rt
        .eval(
            r#"
            const base = 10;
            function multiply(a, b) {
                return a * b + base;
            }
            multiply(4, 5);
            "#,
        )
        .unwrap();

    assert_eq!(result, JsValueSummary::Number(30.0));
}

#[test]
fn routes_console_output_to_orion_logger() {
    let (logger, sink) = test_logger();
    let mut rt = JsRuntime::new(logger).unwrap();

    rt.eval(
        r#"
        console.log("hello", 42);
        console.info("starting");
        console.warn("careful");
        console.error("broken");
        "#,
    )
    .unwrap();

    let records = sink.records().unwrap();
    assert!(records.iter().any(|r| {
        r.target == "orion::js::console"
            && r.level == LogLevel::Info
            && r.message == "hello 42"
    }));
    assert!(records.iter().any(|r| {
        r.target == "orion::js::console"
            && r.level == LogLevel::Info
            && r.message == "starting"
    }));
    assert!(records.iter().any(|r| {
        r.target == "orion::js::console"
            && r.level == LogLevel::Warn
            && r.message == "careful"
    }));
    assert!(records.iter().any(|r| {
        r.target == "orion::js::console"
            && r.level == LogLevel::Error
            && r.message == "broken"
    }));
}

#[test]
fn looks_up_dom_elements_via_window_and_document() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <body>
                <h1 id="title" class="heading">Welcome</h1>
                <p class="item">First</p>
                <p class="item">Second</p>
            </body>
        </html>
    "#;
    let doc = parse_document(html);
    let (logger, _) = test_logger();
    let mut rt = JsRuntime::with_document(
        doc,
        logger,
        JsRuntimeConfig::default(),
        ScriptSecurityPolicy::default(),
    )
    .unwrap();

    assert_eq!(
        rt.eval("window.document === document").unwrap(),
        JsValueSummary::Boolean(true)
    );
    assert_eq!(
        rt.eval("document.documentElement.tagName").unwrap(),
        JsValueSummary::String("HTML".to_owned())
    );
    assert_eq!(
        rt.eval("document.body.tagName").unwrap(),
        JsValueSummary::String("BODY".to_owned())
    );
    assert_eq!(
        rt.eval("document.getElementById('title').textContent").unwrap(),
        JsValueSummary::String("Welcome".to_owned())
    );
    assert_eq!(
        rt.eval("document.querySelector('p.item').textContent").unwrap(),
        JsValueSummary::String("First".to_owned())
    );
    assert_eq!(
        rt.eval("document.querySelectorAll('p.item').length").unwrap(),
        JsValueSummary::Number(2.0)
    );
    assert_eq!(
        rt.eval("document.getElementById('missing')").unwrap(),
        JsValueSummary::Null
    );
}

#[test]
fn mutates_text_content_on_actual_orion_document() {
    let doc = parse_document("<html><body><p id=\"msg\">Old text</p></body></html>");
    let (logger, _) = test_logger();
    let mut rt = JsRuntime::with_document(
        doc,
        logger,
        JsRuntimeConfig::default(),
        ScriptSecurityPolicy::default(),
    )
    .unwrap();

    rt.eval("document.getElementById('msg').textContent = 'Updated by JS';")
        .unwrap();

    let updated_doc = rt.into_document();
    let msg_id = updated_doc.get_element_by_id("msg").unwrap();
    assert_eq!(updated_doc.text_content(msg_id), "Updated by JS");
}

#[test]
fn reads_and_sets_element_attributes_on_actual_orion_document() {
    let doc = parse_document(
        "<html><body><div id=\"card\" data-state=\"initial\">Card</div></body></html>",
    );
    let (logger, _) = test_logger();
    let mut rt = JsRuntime::with_document(
        doc,
        logger,
        JsRuntimeConfig::default(),
        ScriptSecurityPolicy::default(),
    )
    .unwrap();

    assert_eq!(
        rt.eval("document.getElementById('card').getAttribute('data-state')")
            .unwrap(),
        JsValueSummary::String("initial".to_owned())
    );
    assert_eq!(
        rt.eval("document.getElementById('card').getAttribute('missing')")
            .unwrap(),
        JsValueSummary::Null
    );

    rt.eval("document.getElementById('card').setAttribute('data-state', 'ready');")
        .unwrap();

    let updated_doc = rt.into_document();
    let card_id = updated_doc.get_element_by_id("card").unwrap();
    let card_el = updated_doc.get(card_id).and_then(Node::as_element).unwrap();
    assert_eq!(card_el.get_attribute("data-state"), Some("ready"));
}

#[test]
fn handles_script_errors_and_loop_limits_without_crashing() {
    let (logger, _) = test_logger();
    let config = JsRuntimeConfig {
        loop_iteration_limit: 500,
        ..JsRuntimeConfig::default()
    };
    let mut rt = JsRuntime::with_config(logger, config, ScriptSecurityPolicy::default()).unwrap();

    let syntax_err = rt.eval("function (").unwrap_err();
    assert_eq!(syntax_err.kind(), ErrorKind::Parse);
    assert_eq!(syntax_err.code(), "ORION_JS_EVAL_ERROR");

    let throw_err = rt.eval("throw new Error('boom');").unwrap_err();
    assert_eq!(throw_err.code(), "ORION_JS_EVAL_ERROR");

    let loop_err = rt.eval("while (true) {}").unwrap_err();
    assert_eq!(loop_err.code(), "ORION_JS_EVAL_ERROR");

    // Runtime remains usable after recoverable script errors
    assert_eq!(rt.eval("2 + 2").unwrap(), JsValueSummary::Number(4.0));
}

#[test]
fn executes_multiple_inline_scripts_in_order_and_blocks_disallowed_external_scripts() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <head>
                <script>var order = ["head"];</script>
                <script src="https://evil.example.net/steal.js"></script>
                <script src="http://example.com/insecure.js"></script>
            </head>
            <body>
                <p id="out">pending</p>
                <script>
                    order.push("body");
                    throw new Error("non-fatal");
                </script>
                <script>
                    order.push("after");
                    document.getElementById("out").textContent = order.join(",");
                </script>
            </body>
        </html>
    "#;
    let doc = parse_document(html);
    let (logger, _) = test_logger();
    let mut rt = JsRuntime::with_document(
        doc,
        logger,
        JsRuntimeConfig::default(),
        ScriptSecurityPolicy::default(),
    )
    .unwrap();

    let doc_url = Url::parse("https://example.com/index.html").unwrap();
    let report = rt.execute_document_scripts(Some(&doc_url), None).unwrap();

    assert_eq!(report.scripts_found, 5);
    assert_eq!(report.scripts_executed, 2);
    assert_eq!(report.scripts_failed, 3);
    assert_eq!(report.errors.len(), 3);

    let final_doc = rt.into_document();
    let out_id = final_doc.get_element_by_id("out").unwrap();
    assert_eq!(final_doc.text_content(out_id), "head,body,after");
}

#[test]
fn isolates_separate_runtimes_and_enforces_shutdown() {
    let (logger_a, _) = test_logger();
    let (logger_b, _) = test_logger();

    let mut rt_a = JsRuntime::new(logger_a).unwrap();
    let mut rt_b = JsRuntime::new(logger_b).unwrap();

    rt_a.eval("var secret = 123;").unwrap();
    assert_eq!(
        rt_a.eval("typeof secret").unwrap(),
        JsValueSummary::String("number".to_owned())
    );
    assert_eq!(
        rt_b.eval("typeof secret").unwrap(),
        JsValueSummary::String("undefined".to_owned())
    );

    rt_a.shutdown();
    assert!(!rt_a.is_running());
    let err = rt_a.eval("1 + 1").unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Lifecycle);
    assert_eq!(err.code(), "ORION_JS_NOT_RUNNING");
}

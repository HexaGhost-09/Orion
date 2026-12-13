//! Integration tests for Orion's Boa-backed JavaScript runtime, console,
//! DOM bindings, script execution ordering, security policy, and isolation.

use std::sync::Arc;

use dom::{DomEvent, EventTargetId, Node};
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
        r.target == "orion::js::console" && r.level == LogLevel::Info && r.message == "hello 42"
    }));
    assert!(records.iter().any(|r| {
        r.target == "orion::js::console" && r.level == LogLevel::Info && r.message == "starting"
    }));
    assert!(records.iter().any(|r| {
        r.target == "orion::js::console" && r.level == LogLevel::Warn && r.message == "careful"
    }));
    assert!(records.iter().any(|r| {
        r.target == "orion::js::console" && r.level == LogLevel::Error && r.message == "broken"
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
        rt.eval("document.getElementById('title').textContent")
            .unwrap(),
        JsValueSummary::String("Welcome".to_owned())
    );
    assert_eq!(
        rt.eval("document.querySelector('p.item').textContent")
            .unwrap(),
        JsValueSummary::String("First".to_owned())
    );
    assert_eq!(
        rt.eval("document.querySelectorAll('p.item').length")
            .unwrap(),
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

#[test]
fn event_listeners_capture_bubble_targets_and_propagation_controls() {
    let html = r#"
        <!DOCTYPE html>
        <html>
            <body>
                <div id="outer">
                    <button id="btn">Click</button>
                </div>
                <p id="log"></p>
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

    rt.eval(
        r#"
        const log = [];
        const outer = document.getElementById("outer");
        const btn = document.getElementById("btn");

        window.addEventListener("click", (e) => {
            log.push("win-cap:" + (e.currentTarget === window) + ":" + (e.target === btn));
        }, true);
        document.addEventListener("click", (e) => {
            log.push("doc-cap:" + (e.currentTarget === document));
        }, { capture: true });
        outer.addEventListener("click", (e) => {
            log.push("outer-cap");
        }, true);
        btn.addEventListener("click", (e) => {
            log.push("btn-1");
        });
        btn.addEventListener("click", (e) => {
            log.push("btn-2");
        });
        outer.addEventListener("click", (e) => {
            log.push("outer-bub");
        });
        document.addEventListener("click", (e) => {
            log.push("doc-bub");
        });
        window.addEventListener("click", (e) => {
            log.push("win-bub");
        });

        const ev = new Event("click", { bubbles: true, cancelable: true });
        const notCanceled = btn.dispatchEvent(ev);
        log.push("notCanceled=" + notCanceled);
        document.getElementById("log").textContent = log.join("|");
        "#,
    )
    .unwrap();

    let updated = rt.document();
    let log_id = updated.get_element_by_id("log").unwrap();
    assert_eq!(
        updated.text_content(log_id),
        "win-cap:true:true|doc-cap:true|outer-cap|btn-1|btn-2|outer-bub|doc-bub|win-bub|notCanceled=true"
    );
}

#[test]
fn event_removal_duplicates_once_and_stop_controls() {
    let html = "<html><body><div id=\"box\"><button id=\"btn\">Go</button></div></body></html>";
    let doc = parse_document(html);
    let (logger, _) = test_logger();
    let mut rt = JsRuntime::with_document(
        doc,
        logger,
        JsRuntimeConfig::default(),
        ScriptSecurityPolicy::default(),
    )
    .unwrap();

    let summary = rt
        .eval(
            r#"
            const box = document.getElementById("box");
            const btn = document.getElementById("btn");
            const hits = [];

            function dupFn() { hits.push("dup"); }
            btn.addEventListener("ping", dupFn);
            btn.addEventListener("ping", dupFn); // ignored duplicate
            btn.addEventListener("ping", () => hits.push("once"), { once: true });

            function removable() { hits.push("removed"); }
            btn.addEventListener("ping", removable);
            btn.removeEventListener("ping", removable);

            btn.dispatchEvent(new Event("ping"));
            btn.dispatchEvent(new Event("ping"));

            // Test stopImmediatePropagation & preventDefault
            let secondRan = false;
            let parentRan = false;
            box.addEventListener("action", () => { parentRan = true; });
            btn.addEventListener("action", (e) => {
                e.preventDefault();
                e.stopImmediatePropagation();
                hits.push("imm:" + e.defaultPrevented);
            });
            btn.addEventListener("action", () => { secondRan = true; });

            const act = new Event("action", { bubbles: true, cancelable: true });
            const res = btn.dispatchEvent(act);

            // Non-cancelable event ignores preventDefault
            const nonCancel = new Event("custom", { bubbles: false, cancelable: false });
            btn.addEventListener("custom", (e) => e.preventDefault());
            const nonCancelRes = btn.dispatchEvent(nonCancel);

            hits.join(",") + "|res=" + res + "|second=" + secondRan + "|parent=" + parentRan + "|nonCancel=" + nonCancelRes;
            "#,
        )
        .unwrap();

    assert_eq!(
        summary,
        JsValueSummary::String(
            "dup,once,dup,imm:true|res=false|second=false|parent=false|nonCancel=true".to_owned()
        )
    );
}

#[test]
fn listener_removal_during_dispatch_and_stop_propagation() {
    let html = "<html><body><div id=\"box\"><button id=\"btn\">Go</button></div></body></html>";
    let doc = parse_document(html);
    let (logger, _) = test_logger();
    let mut rt = JsRuntime::with_document(
        doc,
        logger,
        JsRuntimeConfig::default(),
        ScriptSecurityPolicy::default(),
    )
    .unwrap();

    let summary = rt
        .eval(
            r#"
            const box = document.getElementById("box");
            const btn = document.getElementById("btn");
            const trace = [];

            function victim() { trace.push("victim"); }
            btn.addEventListener("go", (e) => {
                trace.push("first");
                btn.removeEventListener("go", victim);
                e.stopPropagation();
            });
            btn.addEventListener("go", victim);
            box.addEventListener("go", () => trace.push("box"));

            btn.dispatchEvent(new Event("go", { bubbles: true }));
            trace.join(",");
            "#,
        )
        .unwrap();

    assert_eq!(summary, JsValueSummary::String("first".to_owned()));
}

#[test]
fn runtime_dispatches_events_after_script_execution_and_rejects_after_shutdown() {
    let html = r#"
        <html>
            <body>
                <button id="btn">0</button>
                <script>
                    let count = 0;
                    document.getElementById("btn").addEventListener("click", (e) => {
                        count += 1;
                        e.currentTarget.textContent = "clicked:" + count;
                    });
                </script>
            </body>
        </html>
    "#;
    let doc = parse_document(html);
    let btn_id = doc.get_element_by_id("btn").unwrap();
    let (logger, _) = test_logger();
    let mut rt = JsRuntime::with_document(
        doc,
        logger,
        JsRuntimeConfig::default(),
        ScriptSecurityPolicy::default(),
    )
    .unwrap();

    rt.execute_document_scripts(None, None).unwrap();

    let mut ev1 = DomEvent::new("click", true, true);
    assert!(rt
        .dispatch_event(EventTargetId::Node(btn_id), &mut ev1)
        .unwrap());
    assert_eq!(rt.document().text_content(btn_id), "clicked:1");

    let mut ev2 = DomEvent::new("click", true, true);
    assert!(rt
        .dispatch_event(EventTargetId::Node(btn_id), &mut ev2)
        .unwrap());
    assert_eq!(rt.document().text_content(btn_id), "clicked:2");

    // Invalid JS dispatchEvent argument throws TypeError
    let invalid = rt
        .eval("document.getElementById('btn').dispatchEvent({})")
        .unwrap_err();
    assert_eq!(invalid.code(), "ORION_JS_EVAL_ERROR");

    // Shutdown prevents subsequent host event dispatch
    rt.shutdown();
    let mut ev3 = DomEvent::new("click", true, true);
    let err = rt
        .dispatch_event(EventTargetId::Node(btn_id), &mut ev3)
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Lifecycle);
    assert_eq!(err.code(), "ORION_JS_NOT_RUNNING");
}

#[test]
fn timeout_runs_with_arguments_and_promise_microtasks_drain() {
    let (logger, _) = test_logger();
    let mut rt = JsRuntime::new(logger).unwrap();
    rt.eval("globalThis.order = []; setTimeout((a, b) => order.push(a + b), 10, 'Or', 'ion'); Promise.resolve().then(() => order.push('micro'));").unwrap();
    assert_eq!(
        rt.eval("order.join(',')").unwrap(),
        JsValueSummary::String("micro".to_owned())
    );
    rt.advance_time(std::time::Duration::from_millis(10));
    assert_eq!(rt.poll_event_loop().unwrap().tasks_executed, 1);
    assert_eq!(
        rt.eval("order.join(',')").unwrap(),
        JsValueSummary::String("micro,Orion".to_owned())
    );
}

#[test]
fn clear_timeout_and_clear_interval_prevent_callbacks() {
    let (logger, _) = test_logger();
    let mut rt = JsRuntime::new(logger).unwrap();
    rt.eval("globalThis.count = 0; const once = setTimeout(() => count++, 1); clearTimeout(once); const every = setInterval(() => count++, 1); clearInterval(every);").unwrap();
    rt.advance_time(std::time::Duration::from_millis(10));
    assert_eq!(rt.poll_event_loop().unwrap().tasks_executed, 0);
    assert_eq!(rt.eval("count").unwrap(), JsValueSummary::Number(0.0));
}

#[test]
fn interval_repeats_and_runtime_shutdown_cancels_pending_work() {
    let (logger, _) = test_logger();
    let mut rt = JsRuntime::new(logger).unwrap();
    rt.eval("globalThis.count = 0; globalThis.interval = setInterval(() => count++, 5);")
        .unwrap();
    rt.advance_time(std::time::Duration::from_millis(5));
    assert_eq!(rt.poll_event_loop().unwrap().tasks_executed, 1);
    rt.advance_time(std::time::Duration::from_millis(5));
    assert_eq!(rt.poll_event_loop().unwrap().tasks_executed, 1);
    assert_eq!(rt.eval("count").unwrap(), JsValueSummary::Number(2.0));
    rt.eval("setTimeout(() => count++, 0);").unwrap();
    rt.shutdown();
    assert!(rt.poll_event_loop().is_err());
}

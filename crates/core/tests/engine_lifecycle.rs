//! Integration tests for Orion engine initialization, configuration,
//! diagnostics, URL/HTML/DOM coordination, and shutdown.

use std::sync::Arc;

use config::EngineConfig;
use core::{Engine, EngineState, SubsystemStatus};
use error::ErrorKind;
use html::parse_fragment;
use logging::{LogFormat, LogLevel, Logger, MemorySink};
use url::Scheme;

#[test]
fn full_engine_lifecycle_and_diagnostics() {
    let sink = Arc::new(MemorySink::new());
    let logger = Logger::new(LogLevel::Debug, LogFormat::Json, sink.clone());
    let config = EngineConfig::builder()
        .product_name("OrionIntegration")
        .user_agent_product("OrionIntegration/0.1")
        .max_documents(4)
        .build()
        .unwrap();

    let mut engine = Engine::builder()
        .config(config)
        .logger(logger)
        .build()
        .unwrap();

    assert_eq!(engine.state(), EngineState::Running);

    let url = engine.parse_url("https://example.com/test?ok=1").unwrap();
    assert_eq!(url.scheme(), &Scheme::Https);
    assert_eq!(url.host(), Some("example.com"));

    let mut doc = engine.create_document().unwrap();
    let root = doc.root();
    let html_el = doc.create_element("html");
    doc.append_child(root, html_el).unwrap();
    assert_eq!(doc.nodes().len(), 2);

    let parsed = parse_fragment("<p>Foundation</p>");
    assert_eq!(parsed.nodes().len(), 3);

    let diag = engine.diagnostics();
    assert_eq!(diag.product_name, "OrionIntegration");
    assert_eq!(diag.state, EngineState::Running);
    assert_eq!(diag.active_documents, 1);
    assert_eq!(diag.max_documents, 4);
    assert!(
        diag.subsystems
            .iter()
            .any(|s| s.name == "platform" && s.status == SubsystemStatus::Running)
    );

    engine.shutdown().unwrap();
    assert_eq!(engine.state(), EngineState::Shutdown);

    let post_shutdown_diag = engine.diagnostics();
    assert!(
        post_shutdown_diag
            .subsystems
            .iter()
            .any(|s| s.name == "platform" && s.status == SubsystemStatus::Stopped)
    );

    let err = engine.parse_url("https://example.com").unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Lifecycle);

    let records = sink.records().unwrap();
    assert!(records.len() >= 2);
}

#[test]
fn key_value_config_drives_engine_initialization() {
    let cfg = EngineConfig::parse_key_value(
        "product_name = OrionFileCfg\nlog_level = warn\nmax_documents = 2\n",
    )
    .unwrap();
    let sink = Arc::new(MemorySink::new());
    let logger = Logger::new(cfg.log_level, cfg.log_format, sink);

    let mut engine = Engine::with_logger(cfg, logger).unwrap();
    assert_eq!(engine.config().product_name, "OrionFileCfg");
    assert!(engine.create_document().is_ok());
    assert!(engine.create_document().is_ok());
    assert_eq!(
        engine.create_document().unwrap_err().code(),
        "ORION_ENGINE_DOCUMENT_LIMIT"
    );
    engine.shutdown().unwrap();
}

//! Top-level Orion engine instance, builder, and lifecycle coordination.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use config::EngineConfig;
use dom::{Document, DomEvent, EventTargetId};
use error::{ErrorKind, OrionError, Result};
use javascript::{JsRuntime, JsRuntimeConfig, ScriptExecutionReport, ScriptSecurityPolicy};
use layout::Viewport;
use logging::{set_global_logger, LogLevel, LogRecord, Logger};
use platform::{initialize_platform, PlatformInfo};
use url::Url;

use crate::diagnostics::{EngineDiagnostics, SubsystemSnapshot};
use crate::lifecycle::EngineState;
use crate::render::{
    render_document_internal, render_html_with_logger, RenderOptions, RenderedDocument,
};
use crate::subsystem::{Subsystem, SubsystemRegistry};

static NEXT_ENGINE_ID: AtomicU64 = AtomicU64::new(1);

/// Unique identifier for an in-process Orion [`Engine`] instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EngineId(u64);

impl EngineId {
    /// Returns the numeric engine identifier.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

struct PlatformSubsystem {
    info: Option<PlatformInfo>,
}

impl Subsystem for PlatformSubsystem {
    fn name(&self) -> &'static str {
        "platform"
    }

    fn initialize(&mut self) -> Result<()> {
        self.info = Some(initialize_platform()?);
        Ok(())
    }

    fn shutdown(&mut self) -> Result<()> {
        self.info = None;
        Ok(())
    }
}

/// Fluent builder for constructing an [`Engine`] instance.
#[derive(Debug, Default)]
pub struct EngineBuilder {
    config: EngineConfig,
    logger: Option<Logger>,
}

impl EngineBuilder {
    /// Overrides the [`EngineConfig`] used to initialize the engine.
    #[must_use]
    pub fn config(mut self, config: EngineConfig) -> Self {
        self.config = config;
        self
    }

    /// Supplies a custom [`Logger`] instead of creating a default stderr logger.
    #[must_use]
    pub fn logger(mut self, logger: Logger) -> Self {
        self.logger = Some(logger);
        self
    }

    /// Validates configuration, initializes subsystems, and returns a running [`Engine`].
    pub fn build(self) -> Result<Engine> {
        match self.logger {
            Some(logger) => Engine::with_logger(self.config, logger),
            None => Engine::new(self.config),
        }
    }
}

/// Initialized Orion engine instance.
///
/// Coordinates configuration, logging, platform abstraction, document creation
/// limits, explicit subsystem lifecycle, and the integrated HTML/JS/CSS/layout/paint
/// rendering pipeline. GPU rendering and glyph rasterization remain future milestones.
#[derive(Debug)]
pub struct Engine {
    id: EngineId,
    config: EngineConfig,
    state: EngineState,
    platform: PlatformInfo,
    logger: Logger,
    subsystems: SubsystemRegistry,
    started_at: Instant,
    active_documents: usize,
}

impl Engine {
    /// Creates a new [`EngineBuilder`].
    #[must_use]
    pub fn builder() -> EngineBuilder {
        EngineBuilder::default()
    }

    /// Validates `config`, configures the global logger, and initializes a new [`Engine`].
    pub fn new(config: EngineConfig) -> Result<Self> {
        let logger = Logger::stderr(config.log_level, config.log_format);
        set_global_logger(logger.clone())?;
        Self::with_logger(config, logger)
    }

    /// Validates `config` and initializes a new [`Engine`] using the provided [`Logger`].
    pub fn with_logger(config: EngineConfig, logger: Logger) -> Result<Self> {
        config.validate()?;

        let id = EngineId(NEXT_ENGINE_ID.fetch_add(1, Ordering::Relaxed));
        let platform = platform::current_platform();

        let mut subsystems = SubsystemRegistry::new();
        subsystems.register(Box::new(PlatformSubsystem { info: None }))?;
        subsystems.initialize_all()?;

        let engine = Self {
            id,
            config,
            state: EngineState::Running,
            platform,
            logger,
            subsystems,
            started_at: Instant::now(),
            active_documents: 0,
        };

        let record = LogRecord::new(LogLevel::Info, "orion::core", "engine initialized")
            .with_field("engine_id", engine.id.get().to_string())
            .with_field("product", engine.config.product_name.clone())
            .with_field("os", engine.platform.os.as_str());
        let _ = engine.logger.log_record(&record);

        Ok(engine)
    }

    /// Returns the unique [`EngineId`] of this instance.
    #[must_use]
    pub const fn id(&self) -> EngineId {
        self.id
    }

    /// Returns the current [`EngineState`].
    #[must_use]
    pub const fn state(&self) -> EngineState {
        self.state
    }

    /// Returns the active [`EngineConfig`].
    #[must_use]
    pub const fn config(&self) -> &EngineConfig {
        &self.config
    }

    /// Returns host [`PlatformInfo`].
    #[must_use]
    pub const fn platform(&self) -> &PlatformInfo {
        &self.platform
    }

    /// Returns the [`Logger`] bound to this engine instance.
    #[must_use]
    pub const fn logger(&self) -> &Logger {
        &self.logger
    }

    /// Returns the number of currently tracked active documents.
    #[must_use]
    pub const fn active_documents(&self) -> usize {
        self.active_documents
    }

    /// Creates a new empty [`Document`] if the engine is running and within `max_documents`.
    pub fn create_document(&mut self) -> Result<Document> {
        self.state.require_running("create_document")?;

        if self.active_documents >= self.config.max_documents {
            return Err(OrionError::new(
                ErrorKind::Lifecycle,
                "ORION_ENGINE_DOCUMENT_LIMIT",
                format!(
                    "document limit reached ({}/{})",
                    self.active_documents, self.config.max_documents
                ),
            ));
        }

        self.active_documents += 1;
        let _ = self.logger.log(
            LogLevel::Debug,
            "orion::core",
            format!(
                "created document (active={}/{})",
                self.active_documents, self.config.max_documents
            ),
        );
        Ok(Document::new())
    }

    /// Decrements the tracked active document count when a document is closed.
    pub fn release_document(&mut self) {
        self.active_documents = self.active_documents.saturating_sub(1);
    }

    /// Parses a URL string while the engine is running.
    pub fn parse_url(&self, input: &str) -> Result<Url> {
        self.state.require_running("parse_url")?;
        Url::parse(input)
    }

    /// Creates a new isolated [`JsRuntime`] bound to an empty document while the engine is running.
    pub fn create_js_runtime(&self) -> Result<JsRuntime> {
        self.create_js_runtime_for_document(
            Document::new(),
            JsRuntimeConfig::default(),
            ScriptSecurityPolicy::default(),
        )
    }

    /// Creates a new isolated [`JsRuntime`] bound to `document` while the engine is running.
    pub fn create_js_runtime_for_document(
        &self,
        document: Document,
        config: JsRuntimeConfig,
        security_policy: ScriptSecurityPolicy,
    ) -> Result<JsRuntime> {
        self.state.require_running("create_js_runtime")?;
        JsRuntime::with_document(document, self.logger.clone(), config, security_policy)
    }

    /// Dispatches a [`DomEvent`] to `target` using an active [`JsRuntime`] while the engine is running.
    pub fn dispatch_event(
        &self,
        runtime: &mut JsRuntime,
        target: EventTargetId,
        event: &mut DomEvent,
    ) -> Result<bool> {
        self.state.require_running("dispatch_event")?;
        runtime.dispatch_event(target, event)
    }

    /// Polls an active JavaScript runtime's event loop without blocking the engine thread.
    pub fn poll_event_loop(&self, runtime: &mut JsRuntime) -> Result<javascript::EventLoopReport> {
        self.state.require_running("poll_event_loop")?;
        runtime.poll_event_loop()
    }

    /// Renders an already-parsed (and potentially script-mutated) [`Document`] without
    /// re-running `<script>` elements, keeping an active [`JsRuntime`] alive across events.
    pub fn render_document(
        &self,
        document: &Document,
        options: &RenderOptions,
    ) -> Result<RenderedDocument> {
        self.state.require_running("render_document")?;
        render_document_internal(
            document.clone(),
            Vec::new(),
            ScriptExecutionReport::default(),
            options,
        )
    }

    /// Renders an HTML document through the integrated DOM, CSS, style, layout,
    /// and software paint pipeline while the engine is running.
    pub fn render_html(&self, html: &str, viewport: Viewport) -> Result<RenderedDocument> {
        self.render_html_with_options(html, &RenderOptions::with_viewport(viewport))
    }

    /// Renders an HTML document with custom [`RenderOptions`] while the engine is running.
    pub fn render_html_with_options(
        &self,
        html: &str,
        options: &RenderOptions,
    ) -> Result<RenderedDocument> {
        self.state.require_running("render_html")?;
        let rendered = render_html_with_logger(html, options, self.logger.clone())?;
        let _ = self.logger.log(
            LogLevel::Debug,
            "orion::core",
            format!(
                "rendered document ({}x{}, {} commands)",
                rendered.pixels.width,
                rendered.pixels.height,
                rendered.display_list.len()
            ),
        );
        Ok(rendered)
    }

    /// Captures a point-in-time [`EngineDiagnostics`] snapshot.
    #[must_use]
    pub fn diagnostics(&self) -> EngineDiagnostics {
        let subsystems = self
            .subsystems
            .statuses()
            .into_iter()
            .map(|(name, status)| SubsystemSnapshot { name, status })
            .collect();

        EngineDiagnostics {
            engine_id: self.id,
            product_name: self.config.product_name.clone(),
            state: self.state,
            uptime_ms: self.started_at.elapsed().as_millis(),
            active_documents: self.active_documents,
            max_documents: self.config.max_documents,
            platform: self.platform.clone(),
            subsystems,
        }
    }

    /// Shuts down all subsystems and transitions the engine to [`EngineState::Shutdown`].
    pub fn shutdown(&mut self) -> Result<()> {
        self.state.require_running("shutdown")?;
        self.state = EngineState::ShuttingDown;

        let shutdown_result = self.subsystems.shutdown_all();
        self.state = EngineState::Shutdown;

        let record = LogRecord::new(LogLevel::Info, "orion::core", "engine shut down")
            .with_field("engine_id", self.id.get().to_string());
        let _ = self.logger.log_record(&record);
        let _ = self.logger.flush();

        shutdown_result
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        if self.state.is_running() {
            let _ = self.shutdown();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use logging::{LogFormat, MemorySink};

    use super::*;

    fn test_engine() -> (Engine, Arc<MemorySink>) {
        let sink = Arc::new(MemorySink::new());
        let logger = Logger::new(LogLevel::Debug, LogFormat::Text, sink.clone());
        let engine = Engine::builder()
            .config(EngineConfig::default())
            .logger(logger)
            .build()
            .unwrap();
        (engine, sink)
    }

    #[test]
    fn engine_instances_have_distinct_ids() {
        let (mut a, _) = test_engine();
        let (mut b, _) = test_engine();
        assert_ne!(a.id(), b.id());
        a.shutdown().unwrap();
        b.shutdown().unwrap();
    }

    #[test]
    fn rejects_invalid_config_on_startup() {
        let sink = Arc::new(MemorySink::new());
        let logger = Logger::new(LogLevel::Info, LogFormat::Text, sink);
        let invalid = EngineConfig {
            product_name: String::new(),
            ..EngineConfig::default()
        };
        let err = Engine::with_logger(invalid, logger).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::Config);
    }

    #[test]
    fn enforces_document_limit_and_release() {
        let sink = Arc::new(MemorySink::new());
        let logger = Logger::new(LogLevel::Info, LogFormat::Text, sink);
        let cfg = EngineConfig::builder().max_documents(1).build().unwrap();
        let mut engine = Engine::with_logger(cfg, logger).unwrap();

        let _doc = engine.create_document().unwrap();
        assert_eq!(engine.active_documents(), 1);

        let err = engine.create_document().unwrap_err();
        assert_eq!(err.code(), "ORION_ENGINE_DOCUMENT_LIMIT");

        engine.release_document();
        assert_eq!(engine.active_documents(), 0);
        assert!(engine.create_document().is_ok());
    }

    #[test]
    fn shutdown_prevents_further_operations_and_double_shutdown() {
        let (mut engine, sink) = test_engine();
        assert_eq!(engine.state(), EngineState::Running);

        engine.shutdown().unwrap();
        assert_eq!(engine.state(), EngineState::Shutdown);

        let doc_err = engine.create_document().unwrap_err();
        assert_eq!(doc_err.code(), "ORION_ENGINE_NOT_RUNNING");

        let double_shutdown = engine.shutdown().unwrap_err();
        assert_eq!(double_shutdown.code(), "ORION_ENGINE_NOT_RUNNING");

        let records = sink.records().unwrap();
        assert!(records.iter().any(|r| r.message == "engine initialized"));
        assert!(records.iter().any(|r| r.message == "engine shut down"));
    }
}

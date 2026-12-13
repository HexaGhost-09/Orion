//! Initial public embedding facade for Orion.
//!
//! Hosts should depend on this crate rather than internal subsystem crates.
//! The API is intentionally small and will be versioned before 1.0.

use config::EngineConfig;
use core_engine::{Engine, EngineDiagnostics, RenderOptions, RenderedDocument};
use error::Result;
use layout::Viewport;
use url::Url;

/// Host-facing engine instance.
#[derive(Debug)]
pub struct OrionEngine {
    engine: Engine,
}

impl OrionEngine {
    /// Creates and initializes an engine using the supplied configuration.
    pub fn new(config: EngineConfig) -> Result<Self> {
        Ok(Self {
            engine: Engine::new(config)?,
        })
    }

    /// Creates an engine using default configuration.
    pub fn with_defaults() -> Result<Self> {
        Self::new(EngineConfig::default())
    }

    /// Returns a diagnostics snapshot for the host application.
    #[must_use]
    pub fn diagnostics(&self) -> EngineDiagnostics {
        self.engine.diagnostics()
    }

    /// Parses and validates a URL using Orion's URL implementation.
    pub fn parse_url(&self, input: &str) -> Result<Url> {
        self.engine.parse_url(input)
    }

    /// Renders HTML using a host-selected viewport.
    pub fn render_html(&self, html: &str, viewport: Viewport) -> Result<RenderedDocument> {
        self.engine.render_html(html, viewport)
    }

    /// Renders HTML with explicit rendering options.
    pub fn render_html_with_options(
        &self,
        html: &str,
        options: &RenderOptions,
    ) -> Result<RenderedDocument> {
        self.engine.render_html_with_options(html, options)
    }

    /// Explicitly shuts down the engine.
    pub fn shutdown(&mut self) -> Result<()> {
        self.engine.shutdown()
    }
}

//! Core lifecycle, subsystem coordination, and diagnostics for Orion.
//!
//! This crate coordinates configuration, logging, platform abstractions, and
//! foundational document/URL primitives without depending on any browser UI.

pub mod diagnostics;
pub mod engine;
pub mod lifecycle;
pub mod render;
pub mod subsystem;

pub use config::EngineConfig;
pub use diagnostics::{EngineDiagnostics, SubsystemSnapshot};
pub use dom::{DomEvent, EventPhase, EventTargetId};
pub use engine::{Engine, EngineBuilder, EngineId};
pub use error::{ErrorKind, OrionError, Result};
pub use javascript::{
    JsRuntime, JsRuntimeConfig, JsValueSummary, ScriptExecutionReport, ScriptSecurityPolicy,
};
pub use layout::Viewport;
pub use lifecycle::EngineState;
pub use logging::{LogFormat, LogLevel, Logger};
pub use network::ResourceLoader;
pub use paint::{DisplayList, PixelBuffer, RecordedTextDraw};
pub use platform::{OperatingSystem, PlatformInfo, PlatformPaths};
pub use render::{render_html, render_html_with_options, RenderOptions, RenderedDocument};
pub use subsystem::{Subsystem, SubsystemRegistry, SubsystemStatus};
pub use url::{Origin, Scheme, Url};

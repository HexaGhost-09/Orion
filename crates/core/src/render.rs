//! End-to-end HTML/JS/CSS/style/layout/paint document rendering pipeline.
//!
//! Coordinates existing Orion subsystems in order:
//! `html::parse_document_with_errors` -> `javascript::JsRuntime` (when enabled) ->
//! `style::StylesheetSet` -> `style::compute_styles` ->
//! `layout::layout_document` -> `paint::build_display_list` ->
//! `paint::SoftwareBackend::render`.
//!
//! ## Currently Unsupported
//! - Hardware GPU rendering (`wgpu` backend planned)
//! - Glyph shaping and rasterization (text draw commands are recorded in
//!   [`RenderedDocument::recorded_text`])
//! - External `<link rel="stylesheet">` network fetching
//! - `async`, `defer`, and ES module `<script>` attributes, event loop, and timers

use std::sync::Arc;

use css::{parse_stylesheet_with_errors, CssParseError};
use dom::Document;
use error::Result;
use html::{parse_document_with_errors, ParseError as HtmlParseError};
use javascript::{JsRuntime, JsRuntimeConfig, ScriptExecutionReport, ScriptSecurityPolicy};
use layout::{layout_document, LayoutTree, Viewport};
use logging::{LogFormat, LogLevel, Logger};
use network::ResourceLoader;
use paint::{
    build_display_list, DisplayList, PixelBuffer, RecordedTextDraw, RenderBackend, SoftwareBackend,
};
use style::{compute_styles, StyleMap, StylesheetSet};
use url::Url;

/// Configuration options for [`render_html_with_options`].
#[derive(Debug, Clone)]
pub struct RenderOptions {
    /// Target viewport dimensions in CSS pixels.
    pub viewport: Viewport,
    /// Whether to preload minimal HTML user-agent defaults.
    pub include_default_ua: bool,
    /// Additional author CSS stylesheets applied after `<style>` elements.
    pub extra_stylesheets: Vec<String>,
    /// Whether to execute `<script>` elements before computing styles and layout.
    pub enable_javascript: bool,
    /// Base URL of the document, used to resolve and origin-check external `<script src>` URLs.
    pub document_url: Option<Url>,
    /// Execution and resource limits for the JavaScript runtime.
    pub js_config: JsRuntimeConfig,
    /// Security policy governing external `<script src>` loading and execution.
    pub script_security_policy: ScriptSecurityPolicy,
    /// Optional resource loader used to fetch external `<script src>` resources.
    pub resource_loader: Option<Arc<ResourceLoader>>,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            viewport: Viewport::new(800.0, 600.0),
            include_default_ua: true,
            extra_stylesheets: Vec::new(),
            enable_javascript: true,
            document_url: None,
            js_config: JsRuntimeConfig::default(),
            script_security_policy: ScriptSecurityPolicy::default(),
            resource_loader: None,
        }
    }
}

impl RenderOptions {
    /// Creates [`RenderOptions`] for a given `viewport` with default HTML UA styles enabled.
    #[must_use]
    pub fn with_viewport(viewport: Viewport) -> Self {
        Self {
            viewport,
            ..Self::default()
        }
    }
}

/// Complete output of rendering an HTML document through the Orion pipeline.
#[derive(Debug, Clone)]
pub struct RenderedDocument {
    /// Parsed DOM tree.
    pub document: Document,
    /// Recoverable HTML tokenization and tree-building diagnostics.
    pub html_errors: Vec<HtmlParseError>,
    /// Recoverable CSS parsing diagnostics from `<style>` and extra stylesheets.
    pub css_errors: Vec<CssParseError>,
    /// Summary of `<script>` discovery, execution, and recoverable errors.
    pub script_report: ScriptExecutionReport,
    /// User-agent and author stylesheets used during cascade.
    pub stylesheets: StylesheetSet,
    /// Resolved computed styles keyed by DOM node ID.
    pub styles: StyleMap,
    /// Resolved box-model layout tree.
    pub layout_tree: LayoutTree,
    /// Generated backend-agnostic display list.
    pub display_list: DisplayList,
    /// Software-rasterized RGBA8 pixel buffer.
    pub pixels: PixelBuffer,
    /// Clipped text draw commands recorded by [`SoftwareBackend`].
    pub recorded_text: Vec<RecordedTextDraw>,
    /// Viewport used for layout and rendering.
    pub viewport: Viewport,
}

/// Renders an HTML string into a [`RenderedDocument`] using default HTML user-agent
/// styles and [`SoftwareBackend`].
pub fn render_html(html: &str, viewport: Viewport) -> Result<RenderedDocument> {
    render_html_with_options(html, &RenderOptions::with_viewport(viewport))
}

/// Renders an HTML string into a [`RenderedDocument`] using custom [`RenderOptions`].
pub fn render_html_with_options(html: &str, options: &RenderOptions) -> Result<RenderedDocument> {
    let logger = Logger::stderr(LogLevel::Warn, LogFormat::Text);
    render_html_with_logger(html, options, logger)
}

pub(crate) fn render_html_with_logger(
    html: &str,
    options: &RenderOptions,
    logger: Logger,
) -> Result<RenderedDocument> {
    let parsed = parse_document_with_errors(html);

    let (document, script_report) = if options.enable_javascript {
        let mut runtime = JsRuntime::with_document(
            parsed.document,
            logger,
            options.js_config,
            options.script_security_policy.clone(),
        )?;
        let report = runtime.execute_document_scripts(
            options.document_url.as_ref(),
            options.resource_loader.as_deref(),
        )?;
        (runtime.into_document(), report)
    } else {
        (parsed.document, ScriptExecutionReport::default())
    };

    render_document_internal(document, parsed.errors, script_report, options)
}

pub(crate) fn render_document_internal(
    document: Document,
    html_errors: Vec<HtmlParseError>,
    script_report: ScriptExecutionReport,
    options: &RenderOptions,
) -> Result<RenderedDocument> {
    let mut stylesheets = if options.include_default_ua {
        StylesheetSet::with_default_html_ua()
    } else {
        StylesheetSet::new()
    };

    let mut css_errors = Vec::new();
    for style_id in document.get_elements_by_tag_name("style") {
        let css_text = document.text_content(style_id);
        if !css_text.trim().is_empty() {
            let parsed_css = parse_stylesheet_with_errors(&css_text);
            css_errors.extend(parsed_css.errors);
            stylesheets.add_author(parsed_css.stylesheet);
        }
    }

    for extra_css in &options.extra_stylesheets {
        if !extra_css.trim().is_empty() {
            let parsed_css = parse_stylesheet_with_errors(extra_css);
            css_errors.extend(parsed_css.errors);
            stylesheets.add_author(parsed_css.stylesheet);
        }
    }

    let styles = compute_styles(&document, &stylesheets);
    let layout_tree = layout_document(&document, &styles, options.viewport);
    let display_list = build_display_list(&layout_tree);

    let mut backend = SoftwareBackend::new();
    let pixels = backend.render(&display_list, options.viewport)?;
    let recorded_text = backend.recorded_text().to_vec();

    Ok(RenderedDocument {
        document,
        html_errors,
        css_errors,
        script_report,
        stylesheets,
        styles,
        layout_tree,
        display_list,
        pixels,
        recorded_text,
        viewport: options.viewport,
    })
}

//! Sandboxed Boa-backed JavaScript runtime wrapper for Orion.

use std::cell::{Ref, RefCell, RefMut};
use std::fmt;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use boa_engine::{Context, JsValue, Source};
use dom::{Document, DomEvent, EventTargetId, Node};
use error::{ErrorKind, OrionError, Result};
use logging::{LogLevel, LogRecord, Logger};
use network::{ResourceKind, ResourceLoader};
use url::Url;

use crate::console::register_console;
use crate::dom_bindings::{
    register_dom, register_host_state, remove_host_state, with_host_state, HostState,
};
use crate::events::{build_js_event, dispatch_event_in_context};
use crate::script_loader::{ScriptExecutionReport, ScriptSecurityPolicy};

/// Maximum timer tasks executed during one non-blocking host poll.
pub const MAX_TASKS_PER_POLL: usize = 1_000;

/// Summary returned by one event-loop poll.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EventLoopReport {
    pub tasks_executed: usize,
    pub tasks_failed: usize,
    pub pending_tasks: usize,
    pub execution_limit_reached: bool,
}

static NEXT_RUNTIME_ID: AtomicU64 = AtomicU64::new(1);

/// Execution and resource limits for a [`JsRuntime`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsRuntimeConfig {
    /// Maximum VM loop iterations before aborting runaway scripts.
    pub loop_iteration_limit: u64,
    /// Maximum call-stack recursion depth.
    pub recursion_limit: usize,
    /// Maximum VM value stack size.
    pub stack_size_limit: usize,
}

impl Default for JsRuntimeConfig {
    fn default() -> Self {
        Self {
            loop_iteration_limit: 1_000_000,
            recursion_limit: 256,
            stack_size_limit: 1024,
        }
    }
}

/// Engine-agnostic summary of an evaluated JavaScript value.
#[derive(Debug, Clone, PartialEq)]
pub enum JsValueSummary {
    /// `undefined`
    Undefined,
    /// `null`
    Null,
    /// `boolean`
    Boolean(bool),
    /// `number`
    Number(f64),
    /// `string`
    String(String),
    /// Object, array, function, or symbol converted via `ToString`.
    Object(String),
}

impl fmt::Display for JsValueSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Undefined => f.write_str("undefined"),
            Self::Null => f.write_str("null"),
            Self::Boolean(b) => write!(f, "{b}"),
            Self::Number(n) => write!(f, "{n}"),
            Self::String(s) => f.write_str(s),
            Self::Object(s) => f.write_str(s),
        }
    }
}

/// Isolated, Boa-backed JavaScript execution runtime bound to an Orion [`Document`].
pub struct JsRuntime {
    runtime_id: u64,
    context: Context,
    document: Rc<RefCell<Document>>,
    logger: Logger,
    config: JsRuntimeConfig,
    security_policy: ScriptSecurityPolicy,
    running: bool,
}

impl fmt::Debug for JsRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JsRuntime")
            .field("running", &self.running)
            .field("config", &self.config)
            .field("security_policy", &self.security_policy)
            .finish_non_exhaustive()
    }
}

impl JsRuntime {
    /// Creates a new [`JsRuntime`] with an empty [`Document`] and default limits.
    pub fn new(logger: Logger) -> Result<Self> {
        Self::with_document(
            Document::new(),
            logger,
            JsRuntimeConfig::default(),
            ScriptSecurityPolicy::default(),
        )
    }

    /// Creates a new [`JsRuntime`] with custom [`JsRuntimeConfig`] and [`ScriptSecurityPolicy`].
    pub fn with_config(
        logger: Logger,
        config: JsRuntimeConfig,
        security_policy: ScriptSecurityPolicy,
    ) -> Result<Self> {
        Self::with_document(Document::new(), logger, config, security_policy)
    }

    /// Creates a new [`JsRuntime`] bound to `document`.
    pub fn with_document(
        document: Document,
        logger: Logger,
        config: JsRuntimeConfig,
        security_policy: ScriptSecurityPolicy,
    ) -> Result<Self> {
        let mut context = Context::default();
        context
            .runtime_limits_mut()
            .set_loop_iteration_limit(config.loop_iteration_limit);
        context
            .runtime_limits_mut()
            .set_recursion_limit(config.recursion_limit);
        context
            .runtime_limits_mut()
            .set_stack_size_limit(config.stack_size_limit);

        let runtime_id = NEXT_RUNTIME_ID.fetch_add(1, Ordering::Relaxed);
        let shared_doc = Rc::new(RefCell::new(document));
        register_host_state(
            runtime_id,
            HostState::new(shared_doc.clone(), logger.clone()),
        );

        register_console(&mut context, runtime_id).map_err(|err| {
            remove_host_state(runtime_id);
            OrionError::new(
                ErrorKind::Internal,
                "ORION_JS_INIT_CONSOLE",
                format!("failed to register JS console API: {err}"),
            )
        })?;
        register_dom(&mut context, runtime_id).map_err(|err| {
            remove_host_state(runtime_id);
            OrionError::new(
                ErrorKind::Internal,
                "ORION_JS_INIT_DOM",
                format!("failed to register JS DOM API: {err}"),
            )
        })?;

        let _ = logger.log_record(&LogRecord::new(
            LogLevel::Debug,
            "orion::js",
            "JavaScript runtime initialized",
        ));

        Ok(Self {
            runtime_id,
            context,
            document: shared_doc,
            logger,
            config,
            security_policy,
            running: true,
        })
    }

    /// Returns `true` if the runtime has not been shut down.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.running
    }

    /// Returns the active [`JsRuntimeConfig`].
    #[must_use]
    pub const fn config(&self) -> &JsRuntimeConfig {
        &self.config
    }

    /// Returns the active [`ScriptSecurityPolicy`].
    #[must_use]
    pub const fn security_policy(&self) -> &ScriptSecurityPolicy {
        &self.security_policy
    }

    /// Borrows the bound [`Document`] immutably.
    #[must_use]
    pub fn document(&self) -> Ref<'_, Document> {
        self.document.borrow()
    }

    /// Borrows the bound [`Document`] mutably.
    #[must_use]
    pub fn document_mut(&self) -> RefMut<'_, Document> {
        self.document.borrow_mut()
    }

    /// Consumes the runtime and returns the underlying [`Document`].
    pub fn into_document(mut self) -> Document {
        self.shutdown();
        let empty = Document::new();
        std::mem::replace(&mut *self.document.borrow_mut(), empty)
    }

    /// Dispatches `event` to `target` in this runtime's JavaScript context.
    ///
    /// Returns `Ok(true)` if `event.preventDefault()` was not called on a cancelable
    /// event, or `Ok(false)` if the event was canceled.
    pub fn dispatch_event(&mut self, target: EventTargetId, event: &mut DomEvent) -> Result<bool> {
        if !self.running {
            return Err(OrionError::new(
                ErrorKind::Lifecycle,
                "ORION_JS_NOT_RUNNING",
                "cannot dispatch event after JavaScript runtime shutdown",
            ));
        }

        let event_rc = Rc::new(RefCell::new(event.clone()));
        let event_obj = build_js_event(self.runtime_id, event_rc.clone(), &mut self.context);
        let sym = with_host_state(self.runtime_id, |host| host.event_id_symbol());

        let not_canceled = dispatch_event_in_context(
            self.runtime_id,
            target,
            event_rc.clone(),
            &event_obj,
            &mut self.context,
        );

        if let Some(sym) = sym {
            if let Ok(id_val) = event_obj.get(sym, &mut self.context) {
                if let Some(id_num) = id_val.as_number() {
                    with_host_state(self.runtime_id, |host| {
                        host.unregister_event_object(id_num as u64);
                    });
                }
            }
        }

        self.drain_microtasks()?;
        *event = event_rc.borrow().clone();
        Ok(not_canceled)
    }

    /// Evaluates a JavaScript source string in this runtime's context.
    pub fn eval(&mut self, source: &str) -> Result<JsValueSummary> {
        self.eval_named("<eval>", source)
    }

    /// Evaluates a named JavaScript source string in this runtime's context.
    pub fn eval_named(&mut self, name: &str, source: &str) -> Result<JsValueSummary> {
        if !self.running {
            return Err(OrionError::new(
                ErrorKind::Lifecycle,
                "ORION_JS_NOT_RUNNING",
                "cannot evaluate script after JavaScript runtime shutdown",
            ));
        }

        let src = Source::from_bytes(source.as_bytes());
        let val = self.context.eval(src).map_err(|err| {
            let msg = err.to_string();
            let _ = self.logger.log_record(
                &LogRecord::new(
                    LogLevel::Warn,
                    "orion::js",
                    format!("script error in {name}: {msg}"),
                )
                .with_field("script", name),
            );
            OrionError::new(
                ErrorKind::Parse,
                "ORION_JS_EVAL_ERROR",
                format!("JavaScript error in `{name}`: {msg}"),
            )
        })?;

        self.drain_microtasks()?;
        self.summarize_value(&val)
    }

    /// Executes `<script>` elements in the bound [`Document`] in tree order.
    ///
    /// Inline `<script>` elements run directly; external `<script src="...">`
    /// elements are validated against [`ScriptSecurityPolicy`] and fetched via
    /// `loader` when provided. Individual script failures are recorded in
    /// [`ScriptExecutionReport::errors`] without crashing the engine.
    pub fn execute_document_scripts(
        &mut self,
        document_url: Option<&Url>,
        loader: Option<&ResourceLoader>,
    ) -> Result<ScriptExecutionReport> {
        if !self.running {
            return Err(OrionError::new(
                ErrorKind::Lifecycle,
                "ORION_JS_NOT_RUNNING",
                "cannot execute document scripts after JavaScript runtime shutdown",
            ));
        }

        #[derive(Clone)]
        enum ScriptSource {
            Inline(String),
            External(String),
        }

        let scripts: Vec<ScriptSource> = {
            let doc = self.document.borrow();
            doc.get_elements_by_tag_name("script")
                .into_iter()
                .filter_map(|id| {
                    let el = doc.get(id).and_then(Node::as_element)?;
                    if let Some(src) = el.get_attribute("src") {
                        Some(ScriptSource::External(src.to_owned()))
                    } else {
                        Some(ScriptSource::Inline(doc.text_content(id)))
                    }
                })
                .collect()
        };

        let mut report = ScriptExecutionReport {
            scripts_found: scripts.len(),
            ..ScriptExecutionReport::default()
        };

        for (idx, script) in scripts.into_iter().enumerate() {
            match script {
                ScriptSource::Inline(code) => {
                    if code.trim().is_empty() {
                        report.scripts_executed += 1;
                        continue;
                    }
                    let label = format!("<inline-script-{idx}>");
                    match self.eval_named(&label, &code) {
                        Ok(_) => report.scripts_executed += 1,
                        Err(err) => {
                            report.scripts_failed += 1;
                            report.errors.push(err.to_string());
                        }
                    }
                }
                ScriptSource::External(raw_src) => {
                    let resolved = match self
                        .security_policy
                        .resolve_and_validate(&raw_src, document_url)
                    {
                        Ok(url) => url,
                        Err(err) => {
                            report.scripts_failed += 1;
                            report.errors.push(err.to_string());
                            continue;
                        }
                    };

                    let Some(res_loader) = loader else {
                        report.scripts_failed += 1;
                        report.errors.push(format!(
                            "no ResourceLoader available to fetch `{}`",
                            resolved.redacted_for_logging()
                        ));
                        continue;
                    };

                    let loaded = match res_loader.load(ResourceKind::Script, &resolved) {
                        Ok(res) => res,
                        Err(err) => {
                            report.scripts_failed += 1;
                            report.errors.push(err.to_string());
                            continue;
                        }
                    };

                    if loaded.bytes.len() > self.security_policy.max_script_bytes {
                        report.scripts_failed += 1;
                        report.errors.push(format!(
                            "external script `{}` exceeds max_script_bytes ({})",
                            resolved.redacted_for_logging(),
                            self.security_policy.max_script_bytes
                        ));
                        continue;
                    }

                    let code = String::from_utf8_lossy(&loaded.bytes);
                    let label = resolved.redacted_for_logging();
                    match self.eval_named(&label, &code) {
                        Ok(_) => report.scripts_executed += 1,
                        Err(err) => {
                            report.scripts_failed += 1;
                            report.errors.push(err.to_string());
                        }
                    }
                }
            }
        }

        Ok(report)
    }

    /// Advances the scheduler clock without sleeping; intended for deterministic tests.
    pub fn advance_time(&mut self, elapsed: Duration) {
        if self.running {
            with_host_state(self.runtime_id, |host| host.advance_timer_clock(elapsed));
        }
    }

    /// Executes eligible timers without blocking the calling/rendering thread.
    pub fn poll_event_loop(&mut self) -> Result<EventLoopReport> {
        if !self.running {
            return Err(OrionError::new(
                ErrorKind::Lifecycle,
                "ORION_JS_NOT_RUNNING",
                "cannot poll event loop after JavaScript runtime shutdown",
            ));
        }
        let mut report = EventLoopReport::default();
        while report.tasks_executed + report.tasks_failed < MAX_TASKS_PER_POLL {
            let ready = with_host_state(self.runtime_id, |host| host.take_ready_timers(1))
                .unwrap_or_default();
            let Some(id) = ready.first().copied() else {
                break;
            };
            let callback =
                with_host_state(self.runtime_id, |host| host.timer_callback(id)).flatten();
            let Some(callback) = callback else {
                continue;
            };
            if !callback.repeating {
                with_host_state(self.runtime_id, |host| host.remove_timer_callback(id));
            }
            match callback
                .function
                .call(&JsValue::undefined(), &callback.args, &mut self.context)
            {
                Ok(_) => report.tasks_executed += 1,
                Err(err) => {
                    report.tasks_failed += 1;
                    let _ = self.logger.log_record(&LogRecord::new(
                        LogLevel::Warn,
                        "orion::js",
                        format!("timer callback failed: {err}"),
                    ));
                }
            }
            if let Err(err) = self.drain_microtasks() {
                report.tasks_failed += 1;
                let _ = self.logger.log_record(&LogRecord::new(
                    LogLevel::Warn,
                    "orion::js",
                    format!("microtask checkpoint failed: {err}"),
                ));
            }
        }
        report.execution_limit_reached =
            report.tasks_executed + report.tasks_failed >= MAX_TASKS_PER_POLL;
        report.pending_tasks =
            with_host_state(self.runtime_id, |host| host.pending_timer_count()).unwrap_or(0);
        Ok(report)
    }

    fn drain_microtasks(&mut self) -> Result<()> {
        self.context.run_jobs().map_err(|err| {
            OrionError::new(
                ErrorKind::Internal,
                "ORION_JS_MICROTASK_ERROR",
                format!("Promise microtask checkpoint failed: {err}"),
            )
        })
    }

    /// Shuts down the JavaScript runtime and prevents further script evaluation.
    pub fn shutdown(&mut self) {
        if self.running {
            self.running = false;
            with_host_state(self.runtime_id, |host| host.shutdown_timers());
            self.context.clear_kept_objects();
            remove_host_state(self.runtime_id);
            let _ = self.logger.log_record(&LogRecord::new(
                LogLevel::Debug,
                "orion::js",
                "JavaScript runtime shut down",
            ));
        }
    }

    fn summarize_value(&mut self, value: &JsValue) -> Result<JsValueSummary> {
        if value.is_undefined() {
            return Ok(JsValueSummary::Undefined);
        }
        if value.is_null() {
            return Ok(JsValueSummary::Null);
        }
        if let Some(b) = value.as_boolean() {
            return Ok(JsValueSummary::Boolean(b));
        }
        if let Some(n) = value.as_number() {
            return Ok(JsValueSummary::Number(n));
        }
        if let Some(s) = value.as_string() {
            return Ok(JsValueSummary::String(s.to_std_string_escaped()));
        }

        let text = value
            .to_string(&mut self.context)
            .map(|s| s.to_std_string_escaped())
            .map_err(|err| {
                OrionError::new(
                    ErrorKind::Internal,
                    "ORION_JS_VALUE_CONVERSION",
                    format!("failed to stringify JS value: {err}"),
                )
            })?;
        Ok(JsValueSummary::Object(text))
    }
}

impl Drop for JsRuntime {
    fn drop(&mut self) {
        self.shutdown();
    }
}

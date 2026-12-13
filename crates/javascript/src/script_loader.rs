//! Script security policy and ordered execution for `<script>` elements.

use error::{ErrorKind, OrionError, Result};
use url::{Origin, Scheme, Url};

/// Security policy governing external `<script src="...">` loading and execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptSecurityPolicy {
    /// Whether scripts from a different origin than `document_url` are allowed.
    pub allow_cross_origin: bool,
    /// Whether `http://` scripts are allowed (when `false`, only `https://` is permitted).
    pub allow_http: bool,
    /// Maximum allowed external script payload size in bytes.
    pub max_script_bytes: usize,
}

impl Default for ScriptSecurityPolicy {
    fn default() -> Self {
        Self {
            allow_cross_origin: false,
            allow_http: false,
            max_script_bytes: 2 * 1024 * 1024,
        }
    }
}

impl ScriptSecurityPolicy {
    /// Resolves `raw_src` against `document_url` and validates it against this policy.
    pub fn resolve_and_validate(
        &self,
        raw_src: &str,
        document_url: Option<&Url>,
    ) -> Result<Url> {
        let trimmed = raw_src.trim();
        if trimmed.is_empty() {
            return Err(OrionError::new(
                ErrorKind::Url,
                "ORION_JS_EMPTY_SCRIPT_SRC",
                "script `src` attribute cannot be empty",
            ));
        }

        let resolved = match document_url {
            Some(base) => base.resolve(trimmed)?,
            None => Url::parse(trimmed)?,
        };

        if !resolved.scheme().is_http_or_https() {
            return Err(OrionError::new(
                ErrorKind::Lifecycle,
                "ORION_JS_BLOCKED_SCRIPT_SCHEME",
                format!(
                    "blocked script with unsupported scheme `{}`",
                    resolved.scheme()
                ),
            ));
        }

        if resolved.scheme() == &Scheme::Http && !self.allow_http {
            return Err(OrionError::new(
                ErrorKind::Lifecycle,
                "ORION_JS_BLOCKED_INSECURE_SCRIPT",
                format!(
                    "blocked insecure http script `{}` under current security policy",
                    resolved.redacted_for_logging()
                ),
            ));
        }

        if !self.allow_cross_origin {
            let Some(doc_url) = document_url else {
                return Err(OrionError::new(
                    ErrorKind::Lifecycle,
                    "ORION_JS_BLOCKED_SCRIPT_ORIGIN",
                    "blocked external script without a document origin",
                ));
            };
            let doc_origin = doc_url.origin();
            let script_origin = resolved.origin();
            if doc_origin == Origin::Opaque || doc_origin != script_origin {
                return Err(OrionError::new(
                    ErrorKind::Lifecycle,
                    "ORION_JS_BLOCKED_CROSS_ORIGIN_SCRIPT",
                    format!(
                        "blocked cross-origin script `{}`",
                        resolved.redacted_for_logging()
                    ),
                ));
            }
        }

        Ok(resolved)
    }
}

/// Summary of executing `<script>` elements found in a [`dom::Document`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScriptExecutionReport {
    /// Number of `<script>` elements discovered in tree order.
    pub scripts_found: usize,
    /// Number of `<script>` elements that executed without error.
    pub scripts_executed: usize,
    /// Number of `<script>` elements blocked or failed (details in [`Self::errors`]).
    pub scripts_failed: usize,
    /// Human-readable error messages for failed or blocked scripts.
    pub errors: Vec<String>,
}

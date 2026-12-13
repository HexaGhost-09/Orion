//! Structured error types and result conventions for Orion.
//!
//! All foundational crates return [`OrionError`] (via [`Result<T>`]) so that
//! subsystem failures carry a machine-readable error code, a subsystem
//! [`ErrorKind`], optional contextual metadata, and an optional underlying
//! source error.

use std::error::Error as StdError;
use std::fmt;
use std::io;

/// Convenience result alias using [`OrionError`].
pub type Result<T> = std::result::Result<T, OrionError>;

/// High-level category of an Orion engine error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    /// Invalid or missing engine configuration.
    Config,
    /// Invalid engine or subsystem lifecycle state transition.
    Lifecycle,
    /// Operating system or platform abstraction failure.
    Platform,
    /// Logging or diagnostic sink failure.
    Logging,
    /// Invalid URL syntax or unsupported URL component.
    Url,
    /// Parsing failure in a document or stylesheet subsystem.
    Parse,
    /// Filesystem or I/O failure.
    Io,
    /// Unexpected internal invariant violation.
    Internal,
}

impl ErrorKind {
    /// Returns a stable uppercase label for this error kind.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Config => "CONFIG",
            Self::Lifecycle => "LIFECYCLE",
            Self::Platform => "PLATFORM",
            Self::Logging => "LOGGING",
            Self::Url => "URL",
            Self::Parse => "PARSE",
            Self::Io => "IO",
            Self::Internal => "INTERNAL",
        }
    }
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Structured error returned across Orion engine boundaries.
#[derive(Debug)]
pub struct OrionError {
    kind: ErrorKind,
    code: &'static str,
    message: String,
    context: Option<String>,
    source: Option<Box<dyn StdError + Send + Sync>>,
}

impl OrionError {
    /// Creates a new [`OrionError`] with the given kind, stable code, and message.
    #[must_use]
    pub fn new(kind: ErrorKind, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            kind,
            code,
            message: message.into(),
            context: None,
            source: None,
        }
    }

    /// Attaches human-readable context describing the operation that failed.
    #[must_use]
    pub fn with_context(mut self, context: impl Into<String>) -> Self {
        self.context = Some(context.into());
        self
    }

    /// Attaches an underlying source error for error-chain inspection.
    #[must_use]
    pub fn with_source<E>(mut self, source: E) -> Self
    where
        E: StdError + Send + Sync + 'static,
    {
        self.source = Some(Box::new(source));
        self
    }

    /// Returns the error category.
    #[must_use]
    pub const fn kind(&self) -> ErrorKind {
        self.kind
    }

    /// Returns the stable machine-readable error code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        self.code
    }

    /// Returns the primary error message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Returns optional contextual information attached to this error.
    #[must_use]
    pub fn context(&self) -> Option<&str> {
        self.context.as_deref()
    }
}

impl fmt::Display for OrionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}:{}] {}", self.kind, self.code, self.message)?;
        if let Some(context) = &self.context {
            write!(f, " ({context})")?;
        }
        Ok(())
    }
}

impl StdError for OrionError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.source
            .as_deref()
            .map(|err| err as &(dyn StdError + 'static))
    }
}

impl From<io::Error> for OrionError {
    fn from(err: io::Error) -> Self {
        Self::new(ErrorKind::Io, "ORION_IO_ERROR", err.to_string()).with_source(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_error_with_and_without_context() {
        let base = OrionError::new(
            ErrorKind::Config,
            "ORION_CONFIG_INVALID",
            "product name cannot be empty",
        );
        assert_eq!(
            base.to_string(),
            "[CONFIG:ORION_CONFIG_INVALID] product name cannot be empty"
        );
        assert_eq!(base.kind(), ErrorKind::Config);
        assert_eq!(base.code(), "ORION_CONFIG_INVALID");
        assert_eq!(base.context(), None);

        let with_ctx = base.with_context("while loading engine configuration");
        assert_eq!(
            with_ctx.to_string(),
            "[CONFIG:ORION_CONFIG_INVALID] product name cannot be empty (while loading engine configuration)"
        );
        assert_eq!(
            with_ctx.context(),
            Some("while loading engine configuration")
        );
    }

    #[test]
    fn preserves_io_error_source() {
        let io_err = io::Error::new(io::ErrorKind::NotFound, "missing file");
        let err = OrionError::from(io_err);
        assert_eq!(err.kind(), ErrorKind::Io);
        assert_eq!(err.code(), "ORION_IO_ERROR");
        assert!(err.source().is_some());
    }
}

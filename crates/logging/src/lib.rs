//! Logging and diagnostic infrastructure for Orion.
//!
//! Provides structured [`LogRecord`] values, severity filtering via
//! [`LogLevel`], text and JSON formatting via [`LogFormat`], pluggable
//! [`LogSink`] implementations ([`StderrSink`] and [`MemorySink`]), and an
//! instance-based [`Logger`] as well as an optional process-wide logger.

use std::fmt;
use std::io::{self, Write};
use std::str::FromStr;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use error::{ErrorKind, OrionError, Result};

/// Log severity ordered from highest priority ([`Error`](LogLevel::Error)) to
/// lowest ([`Trace`](LogLevel::Trace)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LogLevel {
    /// Unrecoverable or operation-failing errors.
    Error = 1,
    /// Unexpected conditions that do not immediately stop execution.
    Warn = 2,
    /// High-level lifecycle and operational milestones.
    Info = 3,
    /// Detailed subsystem state for development diagnostics.
    Debug = 4,
    /// Fine-grained execution tracing.
    Trace = 5,
}

impl LogLevel {
    /// Returns the uppercase string representation of this level.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "ERROR",
            Self::Warn => "WARN",
            Self::Info => "INFO",
            Self::Debug => "DEBUG",
            Self::Trace => "TRACE",
        }
    }
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for LogLevel {
    type Err = OrionError;

    fn from_str(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "error" => Ok(Self::Error),
            "warn" | "warning" => Ok(Self::Warn),
            "info" => Ok(Self::Info),
            "debug" => Ok(Self::Debug),
            "trace" => Ok(Self::Trace),
            other => Err(OrionError::new(
                ErrorKind::Logging,
                "ORION_LOG_INVALID_LEVEL",
                format!("unrecognized log level: {other}"),
            )),
        }
    }
}

/// Output serialization format for log records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LogFormat {
    /// Human-readable single-line text output.
    #[default]
    Text,
    /// Single-line JSON object output.
    Json,
}

impl LogFormat {
    /// Returns the lowercase name of this format.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Json => "json",
        }
    }
}

impl fmt::Display for LogFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for LogFormat {
    type Err = OrionError;

    fn from_str(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "text" => Ok(Self::Text),
            "json" => Ok(Self::Json),
            other => Err(OrionError::new(
                ErrorKind::Logging,
                "ORION_LOG_INVALID_FORMAT",
                format!("unrecognized log format: {other}"),
            )),
        }
    }
}

/// A single structured log entry emitted by an Orion subsystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogRecord {
    /// Unix epoch timestamp in milliseconds.
    pub timestamp_ms: u128,
    /// Severity level of the entry.
    pub level: LogLevel,
    /// Logical subsystem target (for example, `orion::core`).
    pub target: String,
    /// Primary log message.
    pub message: String,
    /// Additional structured key-value pairs.
    pub fields: Vec<(String, String)>,
}

impl LogRecord {
    /// Creates a new [`LogRecord`] stamped with the current system clock.
    #[must_use]
    pub fn new(level: LogLevel, target: impl Into<String>, message: impl Into<String>) -> Self {
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_millis());
        Self {
            timestamp_ms,
            level,
            target: target.into(),
            message: message.into(),
            fields: Vec::new(),
        }
    }

    /// Appends a structured key-value field to this log record.
    #[must_use]
    pub fn with_field(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.fields.push((key.into(), value.into()));
        self
    }

    /// Formats this record using the specified [`LogFormat`].
    #[must_use]
    pub fn format(&self, format: LogFormat) -> String {
        match format {
            LogFormat::Text => self.format_text(),
            LogFormat::Json => self.format_json(),
        }
    }

    fn format_text(&self) -> String {
        let mut out = format!(
            "[{}] {} {}: {}",
            self.timestamp_ms, self.level, self.target, self.message
        );
        if !self.fields.is_empty() {
            out.push_str(" {");
            for (index, (key, value)) in self.fields.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                out.push_str(key);
                out.push('=');
                out.push_str(value);
            }
            out.push('}');
        }
        out
    }

    fn format_json(&self) -> String {
        let mut out = format!(
            "{{\"ts_ms\":{},\"level\":\"{}\",\"target\":\"{}\",\"message\":\"{}\"",
            self.timestamp_ms,
            self.level,
            escape_json(&self.target),
            escape_json(&self.message),
        );
        if !self.fields.is_empty() {
            out.push_str(",\"fields\":{");
            for (index, (key, value)) in self.fields.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push('"');
                out.push_str(&escape_json(key));
                out.push_str("\":\"");
                out.push_str(&escape_json(value));
                out.push('"');
            }
            out.push('}');
        }
        out.push('}');
        out
    }
}

fn escape_json(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            c if c.is_control() => {
                use fmt::Write as _;
                let _ = write!(escaped, "\\u{:04x}", c as u32);
            }
            c => escaped.push(c),
        }
    }
    escaped
}

/// Destination for formatted or structured [`LogRecord`] entries.
pub trait LogSink: Send + Sync {
    /// Writes a single log record to the underlying destination.
    fn write(&self, record: &LogRecord, format: LogFormat) -> Result<()>;

    /// Flushes any buffered output.
    fn flush(&self) -> Result<()>;
}

/// Thread-safe sink writing formatted lines to standard error.
#[derive(Debug, Default)]
pub struct StderrSink;

impl LogSink for StderrSink {
    fn write(&self, record: &LogRecord, format: LogFormat) -> Result<()> {
        let line = record.format(format);
        let stderr = io::stderr();
        let mut handle = stderr.lock();
        writeln!(handle, "{line}").map_err(OrionError::from)
    }

    fn flush(&self) -> Result<()> {
        let stderr = io::stderr();
        let mut handle = stderr.lock();
        handle.flush().map_err(OrionError::from)
    }
}

/// Thread-safe in-memory sink primarily useful for tests and diagnostics capture.
#[derive(Debug, Default)]
pub struct MemorySink {
    records: Mutex<Vec<LogRecord>>,
}

impl MemorySink {
    /// Creates an empty [`MemorySink`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a cloned snapshot of all captured [`LogRecord`] entries.
    pub fn records(&self) -> Result<Vec<LogRecord>> {
        let guard = self.records.lock().map_err(|_| {
            OrionError::new(
                ErrorKind::Logging,
                "ORION_LOG_LOCK_POISONED",
                "memory log sink mutex was poisoned",
            )
        })?;
        Ok(guard.clone())
    }

    /// Clears all captured records.
    pub fn clear(&self) -> Result<()> {
        let mut guard = self.records.lock().map_err(|_| {
            OrionError::new(
                ErrorKind::Logging,
                "ORION_LOG_LOCK_POISONED",
                "memory log sink mutex was poisoned",
            )
        })?;
        guard.clear();
        Ok(())
    }
}

impl LogSink for MemorySink {
    fn write(&self, record: &LogRecord, _format: LogFormat) -> Result<()> {
        let mut guard = self.records.lock().map_err(|_| {
            OrionError::new(
                ErrorKind::Logging,
                "ORION_LOG_LOCK_POISONED",
                "memory log sink mutex was poisoned",
            )
        })?;
        guard.push(record.clone());
        Ok(())
    }

    fn flush(&self) -> Result<()> {
        Ok(())
    }
}

/// Configurable logger that filters records by [`LogLevel`] and forwards them
/// to a [`LogSink`].
#[derive(Clone)]
pub struct Logger {
    level: LogLevel,
    format: LogFormat,
    sink: Arc<dyn LogSink>,
}

impl fmt::Debug for Logger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Logger")
            .field("level", &self.level)
            .field("format", &self.format)
            .finish_non_exhaustive()
    }
}

impl Logger {
    /// Creates a new [`Logger`] with the given level, format, and sink.
    #[must_use]
    pub fn new(level: LogLevel, format: LogFormat, sink: Arc<dyn LogSink>) -> Self {
        Self {
            level,
            format,
            sink,
        }
    }

    /// Creates a [`Logger`] writing to standard error.
    #[must_use]
    pub fn stderr(level: LogLevel, format: LogFormat) -> Self {
        Self::new(level, format, Arc::new(StderrSink))
    }

    /// Returns the configured maximum [`LogLevel`].
    #[must_use]
    pub const fn level(&self) -> LogLevel {
        self.level
    }

    /// Returns the configured [`LogFormat`].
    #[must_use]
    pub const fn format(&self) -> LogFormat {
        self.format
    }

    /// Returns `true` if a record with `level` would be emitted.
    #[must_use]
    pub fn is_enabled(&self, level: LogLevel) -> bool {
        level <= self.level
    }

    /// Emits a [`LogRecord`] if its level is enabled by this logger.
    pub fn log_record(&self, record: &LogRecord) -> Result<()> {
        if !self.is_enabled(record.level) {
            return Ok(());
        }
        self.sink.write(record, self.format)
    }

    /// Convenience helper to emit a log message without extra fields.
    pub fn log(
        &self,
        level: LogLevel,
        target: impl Into<String>,
        message: impl Into<String>,
    ) -> Result<()> {
        if !self.is_enabled(level) {
            return Ok(());
        }
        let record = LogRecord::new(level, target, message);
        self.sink.write(&record, self.format)
    }

    /// Flushes the underlying sink.
    pub fn flush(&self) -> Result<()> {
        self.sink.flush()
    }
}

static GLOBAL_LOGGER: OnceLock<RwLock<Logger>> = OnceLock::new();

fn global_logger_lock() -> &'static RwLock<Logger> {
    GLOBAL_LOGGER.get_or_init(|| RwLock::new(Logger::stderr(LogLevel::Info, LogFormat::Text)))
}

/// Replaces the process-wide logger configuration.
pub fn set_global_logger(logger: Logger) -> Result<()> {
    let mut guard = global_logger_lock().write().map_err(|_| {
        OrionError::new(
            ErrorKind::Logging,
            "ORION_LOG_LOCK_POISONED",
            "global logger lock was poisoned",
        )
    })?;
    *guard = logger;
    Ok(())
}

/// Emits a log message through the process-wide logger.
pub fn log(level: LogLevel, target: impl Into<String>, message: impl Into<String>) -> Result<()> {
    let guard = global_logger_lock().read().map_err(|_| {
        OrionError::new(
            ErrorKind::Logging,
            "ORION_LOG_LOCK_POISONED",
            "global logger lock was poisoned",
        )
    })?;
    guard.log(level, target, message)
}

/// Emits a structured [`LogRecord`] through the process-wide logger.
pub fn log_record(record: &LogRecord) -> Result<()> {
    let guard = global_logger_lock().read().map_err(|_| {
        OrionError::new(
            ErrorKind::Logging,
            "ORION_LOG_LOCK_POISONED",
            "global logger lock was poisoned",
        )
    })?;
    guard.log_record(record)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_log_level_and_format() {
        assert_eq!("INFO".parse::<LogLevel>().unwrap(), LogLevel::Info);
        assert_eq!("warning".parse::<LogLevel>().unwrap(), LogLevel::Warn);
        assert!("verbose".parse::<LogLevel>().is_err());

        assert_eq!("text".parse::<LogFormat>().unwrap(), LogFormat::Text);
        assert_eq!("JSON".parse::<LogFormat>().unwrap(), LogFormat::Json);
        assert!("yaml".parse::<LogFormat>().is_err());
    }

    #[test]
    fn filters_by_level_and_captures_in_memory_sink() {
        let sink = Arc::new(MemorySink::new());
        let logger = Logger::new(LogLevel::Warn, LogFormat::Text, sink.clone());

        logger
            .log(LogLevel::Info, "orion::test", "ignored info")
            .unwrap();
        logger
            .log(LogLevel::Warn, "orion::test", "recorded warning")
            .unwrap();
        logger
            .log(LogLevel::Error, "orion::test", "recorded error")
            .unwrap();

        let records = sink.records().unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].level, LogLevel::Warn);
        assert_eq!(records[1].level, LogLevel::Error);
    }

    #[test]
    fn formats_text_and_json_with_fields() {
        let mut record = LogRecord::new(LogLevel::Info, "orion::core", "engine \"started\"\n");
        record.timestamp_ms = 1_700_000_000_000;
        let record = record.with_field("engine_id", "1");

        let text = record.format(LogFormat::Text);
        assert!(text.contains("[1700000000000] INFO orion::core: engine \"started\""));
        assert!(text.contains("{engine_id=1}"));

        let json = record.format(LogFormat::Json);
        assert!(json.contains("\"ts_ms\":1700000000000"));
        assert!(json.contains("\"level\":\"INFO\""));
        assert!(json.contains("\"message\":\"engine \\\"started\\\"\\n\""));
        assert!(json.contains("\"fields\":{\"engine_id\":\"1\"}"));
    }
}

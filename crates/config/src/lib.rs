//! Configuration management, validation, and environment/file loading for Orion.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use error::{ErrorKind, OrionError, Result};
use logging::{LogFormat, LogLevel};

/// Default maximum number of active documents per engine instance.
pub const DEFAULT_MAX_DOCUMENTS: usize = 64;

/// Configuration supplied by the embedding application or loaded from
/// environment variables / configuration files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineConfig {
    /// Human-readable product name reported in diagnostics.
    pub product_name: String,
    /// Product token used for user-agent identification.
    pub user_agent_product: String,
    /// Minimum severity threshold for engine logs.
    pub log_level: LogLevel,
    /// Serialization format for engine logs.
    pub log_format: LogFormat,
    /// Maximum number of documents that may be created by a single engine instance.
    pub max_documents: usize,
    /// Whether runtime diagnostic snapshots and subsystem metrics are collected.
    pub enable_diagnostics: bool,
    /// Optional override for the engine's writable data directory.
    pub data_dir: Option<PathBuf>,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            product_name: "Orion".to_owned(),
            user_agent_product: "OrionEngine/0.1".to_owned(),
            log_level: LogLevel::Info,
            log_format: LogFormat::Text,
            max_documents: DEFAULT_MAX_DOCUMENTS,
            enable_diagnostics: true,
            data_dir: None,
        }
    }
}

impl EngineConfig {
    /// Creates a fluent [`EngineConfigBuilder`] initialized with [`EngineConfig::default`].
    #[must_use]
    pub fn builder() -> EngineConfigBuilder {
        EngineConfigBuilder::default()
    }

    /// Validates all configuration invariants.
    pub fn validate(&self) -> Result<()> {
        if self.product_name.trim().is_empty() {
            return Err(OrionError::new(
                ErrorKind::Config,
                "ORION_CONFIG_EMPTY_PRODUCT",
                "product_name must not be empty",
            ));
        }

        if self.user_agent_product.trim().is_empty() {
            return Err(OrionError::new(
                ErrorKind::Config,
                "ORION_CONFIG_EMPTY_UA",
                "user_agent_product must not be empty",
            ));
        }

        if self.user_agent_product.chars().any(char::is_whitespace) {
            return Err(OrionError::new(
                ErrorKind::Config,
                "ORION_CONFIG_INVALID_UA",
                "user_agent_product must not contain whitespace",
            ));
        }

        if self.max_documents == 0 {
            return Err(OrionError::new(
                ErrorKind::Config,
                "ORION_CONFIG_INVALID_MAX_DOCS",
                "max_documents must be greater than zero",
            ));
        }

        if let Some(dir) = &self.data_dir {
            if dir.as_os_str().is_empty() {
                return Err(OrionError::new(
                    ErrorKind::Config,
                    "ORION_CONFIG_EMPTY_DATA_DIR",
                    "data_dir must not be empty when specified",
                ));
            }
        }

        Ok(())
    }

    /// Parses a simple `key = value` configuration document and validates it.
    ///
    /// Blank lines and `#` comments are ignored.
    pub fn parse_key_value(input: &str) -> Result<Self> {
        let mut config = Self::default();

        for (idx, raw_line) in input.lines().enumerate() {
            let line_num = idx + 1;
            let without_comment = raw_line.split('#').next().unwrap_or("");
            let trimmed = without_comment.trim();
            if trimmed.is_empty() {
                continue;
            }

            let Some((raw_key, raw_value)) = trimmed.split_once('=') else {
                return Err(OrionError::new(
                    ErrorKind::Config,
                    "ORION_CONFIG_SYNTAX",
                    format!("expected `key = value` on line {line_num}"),
                ));
            };

            let key = raw_key.trim();
            let value = unquote(raw_value.trim());

            match key {
                "product_name" => config.product_name = value.to_owned(),
                "user_agent_product" => config.user_agent_product = value.to_owned(),
                "log_level" => config.log_level = value.parse()?,
                "log_format" => config.log_format = value.parse()?,
                "max_documents" => {
                    config.max_documents = value.parse::<usize>().map_err(|_| {
                        OrionError::new(
                            ErrorKind::Config,
                            "ORION_CONFIG_INVALID_NUMBER",
                            format!("invalid max_documents value `{value}` on line {line_num}"),
                        )
                    })?;
                }
                "enable_diagnostics" => {
                    config.enable_diagnostics = parse_bool(value).ok_or_else(|| {
                        OrionError::new(
                            ErrorKind::Config,
                            "ORION_CONFIG_INVALID_BOOL",
                            format!(
                                "invalid enable_diagnostics value `{value}` on line {line_num}"
                            ),
                        )
                    })?;
                }
                "data_dir" => {
                    config.data_dir = if value.is_empty() {
                        None
                    } else {
                        Some(PathBuf::from(value))
                    };
                }
                unknown => {
                    return Err(OrionError::new(
                        ErrorKind::Config,
                        "ORION_CONFIG_UNKNOWN_KEY",
                        format!("unknown configuration key `{unknown}` on line {line_num}"),
                    ));
                }
            }
        }

        config.validate()?;
        Ok(config)
    }

    /// Loads and validates configuration from a `key = value` file.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let contents = fs::read_to_string(path).map_err(|err| {
            OrionError::from(err).with_context(format!("reading config file {}", path.display()))
        })?;
        Self::parse_key_value(&contents)
    }

    /// Creates a configuration from defaults overlaid with `ORION_*` environment variables.
    pub fn from_env() -> Result<Self> {
        let mut config = Self::default();
        config.apply_env()?;
        Ok(config)
    }

    /// Applies `ORION_*` environment variable overrides and validates the result.
    pub fn apply_env(&mut self) -> Result<()> {
        self.apply_env_with(|key| env::var(key).ok())
    }

    /// Applies environment variable overrides using a custom lookup function.
    ///
    /// Primarily useful for deterministic testing without mutating process globals.
    pub fn apply_env_with<F>(&mut self, mut lookup: F) -> Result<()>
    where
        F: FnMut(&str) -> Option<String>,
    {
        if let Some(val) = lookup("ORION_PRODUCT_NAME") {
            self.product_name = val;
        }
        if let Some(val) = lookup("ORION_USER_AGENT_PRODUCT") {
            self.user_agent_product = val;
        }
        if let Some(val) = lookup("ORION_LOG_LEVEL") {
            self.log_level = val.parse()?;
        }
        if let Some(val) = lookup("ORION_LOG_FORMAT") {
            self.log_format = val.parse()?;
        }
        if let Some(val) = lookup("ORION_MAX_DOCUMENTS") {
            self.max_documents = val.parse::<usize>().map_err(|_| {
                OrionError::new(
                    ErrorKind::Config,
                    "ORION_CONFIG_INVALID_NUMBER",
                    format!("invalid ORION_MAX_DOCUMENTS value `{val}`"),
                )
            })?;
        }
        if let Some(val) = lookup("ORION_DIAGNOSTICS") {
            self.enable_diagnostics = parse_bool(&val).ok_or_else(|| {
                OrionError::new(
                    ErrorKind::Config,
                    "ORION_CONFIG_INVALID_BOOL",
                    format!("invalid ORION_DIAGNOSTICS value `{val}`"),
                )
            })?;
        }
        if let Some(val) = lookup("ORION_DATA_DIR") {
            self.data_dir = if val.trim().is_empty() {
                None
            } else {
                Some(PathBuf::from(val))
            };
        }

        self.validate()
    }
}

/// Fluent builder for [`EngineConfig`].
#[derive(Debug, Clone, Default)]
pub struct EngineConfigBuilder {
    config: EngineConfig,
}

impl EngineConfigBuilder {
    /// Sets [`EngineConfig::product_name`].
    #[must_use]
    pub fn product_name(mut self, name: impl Into<String>) -> Self {
        self.config.product_name = name.into();
        self
    }

    /// Sets [`EngineConfig::user_agent_product`].
    #[must_use]
    pub fn user_agent_product(mut self, ua: impl Into<String>) -> Self {
        self.config.user_agent_product = ua.into();
        self
    }

    /// Sets [`EngineConfig::log_level`].
    #[must_use]
    pub const fn log_level(mut self, level: LogLevel) -> Self {
        self.config.log_level = level;
        self
    }

    /// Sets [`EngineConfig::log_format`].
    #[must_use]
    pub const fn log_format(mut self, format: LogFormat) -> Self {
        self.config.log_format = format;
        self
    }

    /// Sets [`EngineConfig::max_documents`].
    #[must_use]
    pub const fn max_documents(mut self, max_documents: usize) -> Self {
        self.config.max_documents = max_documents;
        self
    }

    /// Sets [`EngineConfig::enable_diagnostics`].
    #[must_use]
    pub const fn enable_diagnostics(mut self, enable: bool) -> Self {
        self.config.enable_diagnostics = enable;
        self
    }

    /// Sets [`EngineConfig::data_dir`].
    #[must_use]
    pub fn data_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.config.data_dir = Some(dir.into());
        self
    }

    /// Validates and returns the built [`EngineConfig`].
    pub fn build(self) -> Result<EngineConfig> {
        self.config.validate()?;
        Ok(self.config)
    }
}

fn unquote(value: &str) -> &str {
    if value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\'')))
    {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        let cfg = EngineConfig::default();
        assert!(cfg.validate().is_ok());
        assert_eq!(cfg.product_name, "Orion");
        assert_eq!(cfg.max_documents, DEFAULT_MAX_DOCUMENTS);
    }

    #[test]
    fn builder_validates_invalid_fields() {
        let err = EngineConfig::builder()
            .product_name("   ")
            .build()
            .unwrap_err();
        assert_eq!(err.kind(), ErrorKind::Config);
        assert_eq!(err.code(), "ORION_CONFIG_EMPTY_PRODUCT");

        let err = EngineConfig::builder()
            .user_agent_product("Orion 0.1")
            .build()
            .unwrap_err();
        assert_eq!(err.code(), "ORION_CONFIG_INVALID_UA");

        let err = EngineConfig::builder()
            .max_documents(0)
            .build()
            .unwrap_err();
        assert_eq!(err.code(), "ORION_CONFIG_INVALID_MAX_DOCS");
    }

    #[test]
    fn parses_key_value_configuration() {
        let raw = r#"
            # Orion engine settings
            product_name = "OrionTest"
            user_agent_product = OrionTest/0.2
            log_level = debug
            log_format = json
            max_documents = 128
            enable_diagnostics = false
        "#;

        let cfg = EngineConfig::parse_key_value(raw).unwrap();
        assert_eq!(cfg.product_name, "OrionTest");
        assert_eq!(cfg.user_agent_product, "OrionTest/0.2");
        assert_eq!(cfg.log_level, LogLevel::Debug);
        assert_eq!(cfg.log_format, LogFormat::Json);
        assert_eq!(cfg.max_documents, 128);
        assert!(!cfg.enable_diagnostics);
    }

    #[test]
    fn rejects_unknown_key_in_key_value_config() {
        let err = EngineConfig::parse_key_value("unknown_setting = 42").unwrap_err();
        assert_eq!(err.kind(), ErrorKind::Config);
        assert_eq!(err.code(), "ORION_CONFIG_UNKNOWN_KEY");
    }

    #[test]
    fn applies_env_overrides_deterministically() {
        let mut cfg = EngineConfig::default();
        cfg.apply_env_with(|key| match key {
            "ORION_LOG_LEVEL" => Some("trace".to_owned()),
            "ORION_MAX_DOCUMENTS" => Some("16".to_owned()),
            "ORION_DIAGNOSTICS" => Some("off".to_owned()),
            _ => None,
        })
        .unwrap();

        assert_eq!(cfg.log_level, LogLevel::Trace);
        assert_eq!(cfg.max_documents, 16);
        assert!(!cfg.enable_diagnostics);
    }
}

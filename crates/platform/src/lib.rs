//! Platform abstraction layer isolating OS-specific details from engine logic.
//!
//! All operating-system detection, hardware concurrency queries, and standard
//! directory resolution live here so higher-level crates remain portable across
//! Windows, Linux, and macOS without `unsafe` code.

use std::env;
use std::fmt;
use std::path::PathBuf;
use std::thread;

use error::{ErrorKind, OrionError, Result};
use logging::{LogLevel, log};

/// Supported target operating systems.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperatingSystem {
    /// Microsoft Windows.
    Windows,
    /// Linux-based operating systems.
    Linux,
    /// Apple macOS.
    MacOs,
    /// Any other target operating system.
    Other,
}

impl OperatingSystem {
    /// Returns the operating system detected at compile time.
    #[must_use]
    pub const fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Other
        }
    }

    /// Returns a lowercase identifier for this operating system.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Linux => "linux",
            Self::MacOs => "macos",
            Self::Other => "other",
        }
    }
}

impl fmt::Display for OperatingSystem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Supported CPU architectures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Architecture {
    /// 64-bit x86 (`x86_64`).
    X86_64,
    /// 64-bit ARM (`aarch64`).
    Aarch64,
    /// 32-bit x86 (`x86`).
    X86,
    /// Any other target architecture.
    Other,
}

impl Architecture {
    /// Returns the CPU architecture detected at compile time.
    #[must_use]
    pub const fn current() -> Self {
        if cfg!(target_arch = "x86_64") {
            Self::X86_64
        } else if cfg!(target_arch = "aarch64") {
            Self::Aarch64
        } else if cfg!(target_arch = "x86") {
            Self::X86
        } else {
            Self::Other
        }
    }

    /// Returns a lowercase identifier for this architecture.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64",
            Self::Aarch64 => "aarch64",
            Self::X86 => "x86",
            Self::Other => "other",
        }
    }
}

impl fmt::Display for Architecture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Snapshot of host platform properties relevant to the engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformInfo {
    /// Host operating system.
    pub os: OperatingSystem,
    /// Host CPU architecture.
    pub arch: Architecture,
    /// Available hardware parallelism (at least `1`).
    pub cpu_count: usize,
    /// Native path separator (`\` on Windows, `/` elsewhere).
    pub path_separator: char,
}

/// Resolves standard directories for application data, configuration, and temporary files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformPaths {
    /// Directory for persistent application data.
    pub data_dir: PathBuf,
    /// Directory for user configuration files.
    pub config_dir: PathBuf,
    /// Directory for temporary scratch files.
    pub temp_dir: PathBuf,
}

impl PlatformPaths {
    /// Resolves platform-appropriate directories for the given `app_name`.
    pub fn resolve(app_name: &str) -> Result<Self> {
        Self::resolve_with(app_name, OperatingSystem::current(), |key| {
            env::var(key).ok()
        })
    }

    /// Resolves platform directories using an explicit OS and environment lookup.
    pub fn resolve_with<F>(
        app_name: &str,
        os: OperatingSystem,
        mut lookup: F,
    ) -> Result<Self>
    where
        F: FnMut(&str) -> Option<String>,
    {
        if app_name.trim().is_empty() {
            return Err(OrionError::new(
                ErrorKind::Platform,
                "ORION_PLATFORM_INVALID_APP_NAME",
                "application name cannot be empty when resolving platform paths",
            ));
        }

        let temp_dir = env::temp_dir().join(app_name);

        let (data_dir, config_dir) = match os {
            OperatingSystem::Windows => {
                let local_app_data = lookup("LOCALAPPDATA")
                    .or_else(|| lookup("USERPROFILE").map(|home| format!("{home}\\AppData\\Local")))
                    .map(PathBuf::from)
                    .unwrap_or_else(|| temp_dir.clone());
                let roaming_app_data = lookup("APPDATA")
                    .or_else(|| {
                        lookup("USERPROFILE").map(|home| format!("{home}\\AppData\\Roaming"))
                    })
                    .map(PathBuf::from)
                    .unwrap_or_else(|| local_app_data.clone());
                (
                    local_app_data.join(app_name),
                    roaming_app_data.join(app_name),
                )
            }
            OperatingSystem::MacOs => {
                let home = lookup("HOME").map(PathBuf::from);
                let base = home
                    .map(|h| h.join("Library").join("Application Support"))
                    .unwrap_or_else(|| temp_dir.clone());
                (base.join(app_name), base.join(app_name))
            }
            OperatingSystem::Linux | OperatingSystem::Other => {
                let home = lookup("HOME").map(PathBuf::from);
                let data_base = lookup("XDG_DATA_HOME")
                    .map(PathBuf::from)
                    .or_else(|| home.as_ref().map(|h| h.join(".local").join("share")))
                    .unwrap_or_else(|| temp_dir.clone());
                let config_base = lookup("XDG_CONFIG_HOME")
                    .map(PathBuf::from)
                    .or_else(|| home.map(|h| h.join(".config")))
                    .unwrap_or_else(|| temp_dir.clone());
                (data_base.join(app_name), config_base.join(app_name))
            }
        };

        Ok(Self {
            data_dir,
            config_dir,
            temp_dir,
        })
    }
}

/// Queries the current host [`PlatformInfo`].
#[must_use]
pub fn current_platform() -> PlatformInfo {
    let cpu_count = thread::available_parallelism().map_or(1, usize::from);
    PlatformInfo {
        os: OperatingSystem::current(),
        arch: Architecture::current(),
        cpu_count,
        path_separator: std::path::MAIN_SEPARATOR,
    }
}

/// Performs initial platform probe and logs detected capabilities.
pub fn initialize_platform() -> Result<PlatformInfo> {
    let info = current_platform();
    let _ = log(
        LogLevel::Debug,
        "orion::platform",
        format!(
            "detected platform os={} arch={} cpus={}",
            info.os, info.arch, info.cpu_count
        ),
    );
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_current_platform_with_nonzero_cpus() {
        let info = current_platform();
        assert!(info.cpu_count >= 1);
    }

    #[test]
    fn resolves_windows_paths_from_env() {
        let paths = PlatformPaths::resolve_with("Orion", OperatingSystem::Windows, |key| {
            match key {
                "LOCALAPPDATA" => Some("C:\\Users\\Test\\AppData\\Local".to_owned()),
                "APPDATA" => Some("C:\\Users\\Test\\AppData\\Roaming".to_owned()),
                _ => None,
            }
        })
        .unwrap();

        assert_eq!(
            paths.data_dir,
            PathBuf::from("C:\\Users\\Test\\AppData\\Local").join("Orion")
        );
        assert_eq!(
            paths.config_dir,
            PathBuf::from("C:\\Users\\Test\\AppData\\Roaming").join("Orion")
        );
    }

    #[test]
    fn resolves_linux_xdg_paths() {
        let paths = PlatformPaths::resolve_with("Orion", OperatingSystem::Linux, |key| match key {
            "XDG_DATA_HOME" => Some("/home/test/.data".to_owned()),
            "XDG_CONFIG_HOME" => Some("/home/test/.cfg".to_owned()),
            _ => None,
        })
        .unwrap();

        assert_eq!(paths.data_dir, PathBuf::from("/home/test/.data/Orion"));
        assert_eq!(paths.config_dir, PathBuf::from("/home/test/.cfg/Orion"));
    }

    #[test]
    fn rejects_empty_app_name() {
        let err = PlatformPaths::resolve("").unwrap_err();
        assert_eq!(err.kind(), ErrorKind::Platform);
        assert_eq!(err.code(), "ORION_PLATFORM_INVALID_APP_NAME");
    }
}

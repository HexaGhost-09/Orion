//! Engine lifecycle state machine.

use std::fmt;

use error::{ErrorKind, OrionError, Result};

/// Operational state of an [`Engine`](crate::Engine) instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EngineState {
    /// Instance has been constructed in memory but subsystems are not initialized.
    Uninitialized,
    /// Subsystems are currently starting up.
    Initializing,
    /// Engine is initialized and ready to handle requests.
    Running,
    /// Engine is tearing down subsystems.
    ShuttingDown,
    /// Engine has completed shutdown and cannot be reused.
    Shutdown,
}

impl EngineState {
    /// Returns a lowercase identifier for this state.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Uninitialized => "uninitialized",
            Self::Initializing => "initializing",
            Self::Running => "running",
            Self::ShuttingDown => "shutting_down",
            Self::Shutdown => "shutdown",
        }
    }

    /// Returns `true` when the engine is actively running.
    #[must_use]
    pub const fn is_running(self) -> bool {
        matches!(self, Self::Running)
    }

    /// Returns `true` when the engine has finished shutting down.
    #[must_use]
    pub const fn is_shutdown(self) -> bool {
        matches!(self, Self::Shutdown)
    }

    /// Ensures the engine is currently in [`EngineState::Running`].
    pub fn require_running(self, operation: &str) -> Result<()> {
        if self.is_running() {
            Ok(())
        } else {
            Err(OrionError::new(
                ErrorKind::Lifecycle,
                "ORION_ENGINE_NOT_RUNNING",
                format!(
                    "cannot perform `{operation}` while engine is in `{}` state",
                    self.as_str()
                ),
            ))
        }
    }
}

impl fmt::Display for EngineState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn require_running_rejects_non_running_states() {
        assert!(EngineState::Running.require_running("test").is_ok());

        for state in [
            EngineState::Uninitialized,
            EngineState::Initializing,
            EngineState::ShuttingDown,
            EngineState::Shutdown,
        ] {
            let err = state.require_running("create_document").unwrap_err();
            assert_eq!(err.kind(), ErrorKind::Lifecycle);
            assert_eq!(err.code(), "ORION_ENGINE_NOT_RUNNING");
        }
    }
}

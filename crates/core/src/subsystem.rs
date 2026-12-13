//! Subsystem lifecycle trait and ordered registry.

use std::fmt;

use error::{ErrorKind, OrionError, Result};

/// Operational status of a registered engine subsystem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubsystemStatus {
    /// Registered but not yet initialized.
    Registered,
    /// Initialized and running.
    Running,
    /// Cleanly shut down.
    Stopped,
    /// Failed during initialization or shutdown.
    Failed,
}

impl SubsystemStatus {
    /// Returns a lowercase label for this status.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Registered => "registered",
            Self::Running => "running",
            Self::Stopped => "stopped",
            Self::Failed => "failed",
        }
    }
}

impl fmt::Display for SubsystemStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Lifecycle contract implemented by engine subsystems coordinated by `core`.
pub trait Subsystem: Send + Sync {
    /// Stable human-readable name of this subsystem.
    fn name(&self) -> &'static str;

    /// Initializes the subsystem before the engine enters `Running`.
    fn initialize(&mut self) -> Result<()>;

    /// Shuts down the subsystem and releases any owned resources.
    fn shutdown(&mut self) -> Result<()>;
}

struct RegisteredSubsystem {
    inner: Box<dyn Subsystem>,
    status: SubsystemStatus,
}

/// Ordered registry that initializes subsystems in insertion order and shuts
/// them down in reverse order.
#[derive(Default)]
pub struct SubsystemRegistry {
    entries: Vec<RegisteredSubsystem>,
}

impl fmt::Debug for SubsystemRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<(&'static str, SubsystemStatus)> = self
            .entries
            .iter()
            .map(|entry| (entry.inner.name(), entry.status))
            .collect();
        f.debug_struct("SubsystemRegistry")
            .field("subsystems", &names)
            .finish()
    }
}

impl SubsystemRegistry {
    /// Creates an empty [`SubsystemRegistry`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a subsystem for lifecycle management.
    pub fn register(&mut self, subsystem: Box<dyn Subsystem>) -> Result<()> {
        let name = subsystem.name();
        if self.entries.iter().any(|entry| entry.inner.name() == name) {
            return Err(OrionError::new(
                ErrorKind::Lifecycle,
                "ORION_SUBSYSTEM_DUPLICATE",
                format!("subsystem `{name}` is already registered"),
            ));
        }
        self.entries.push(RegisteredSubsystem {
            inner: subsystem,
            status: SubsystemStatus::Registered,
        });
        Ok(())
    }

    /// Initializes all registered subsystems in order.
    ///
    /// If any subsystem fails to initialize, already-initialized subsystems are
    /// shut down in reverse order before returning the error.
    pub fn initialize_all(&mut self) -> Result<()> {
        let mut initialized_indices = Vec::new();

        for idx in 0..self.entries.len() {
            let result = self.entries[idx].inner.initialize();
            match result {
                Ok(()) => {
                    self.entries[idx].status = SubsystemStatus::Running;
                    initialized_indices.push(idx);
                }
                Err(err) => {
                    self.entries[idx].status = SubsystemStatus::Failed;
                    for prev_idx in initialized_indices.into_iter().rev() {
                        if self.entries[prev_idx].inner.shutdown().is_ok() {
                            self.entries[prev_idx].status = SubsystemStatus::Stopped;
                        } else {
                            self.entries[prev_idx].status = SubsystemStatus::Failed;
                        }
                    }
                    return Err(err);
                }
            }
        }

        Ok(())
    }

    /// Shuts down all running subsystems in reverse registration order.
    pub fn shutdown_all(&mut self) -> Result<()> {
        let mut first_error: Option<OrionError> = None;

        for entry in self.entries.iter_mut().rev() {
            if entry.status != SubsystemStatus::Running {
                continue;
            }
            match entry.inner.shutdown() {
                Ok(()) => entry.status = SubsystemStatus::Stopped,
                Err(err) => {
                    entry.status = SubsystemStatus::Failed;
                    if first_error.is_none() {
                        first_error = Some(err);
                    }
                }
            }
        }

        match first_error {
            Some(err) => Err(err),
            None => Ok(()),
        }
    }

    /// Returns `(name, status)` pairs for all registered subsystems.
    #[must_use]
    pub fn statuses(&self) -> Vec<(&'static str, SubsystemStatus)> {
        self.entries
            .iter()
            .map(|entry| (entry.inner.name(), entry.status))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    struct RecordingSubsystem {
        name: &'static str,
        events: Arc<Mutex<Vec<String>>>,
        fail_init: bool,
    }

    impl Subsystem for RecordingSubsystem {
        fn name(&self) -> &'static str {
            self.name
        }

        fn initialize(&mut self) -> Result<()> {
            if self.fail_init {
                return Err(OrionError::new(
                    ErrorKind::Lifecycle,
                    "ORION_TEST_INIT_FAIL",
                    "intentional init failure",
                ));
            }
            self.events
                .lock()
                .unwrap()
                .push(format!("init:{}", self.name));
            Ok(())
        }

        fn shutdown(&mut self) -> Result<()> {
            self.events
                .lock()
                .unwrap()
                .push(format!("shutdown:{}", self.name));
            Ok(())
        }
    }

    #[test]
    fn initializes_in_order_and_shuts_down_in_reverse() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let mut registry = SubsystemRegistry::new();

        registry
            .register(Box::new(RecordingSubsystem {
                name: "first",
                events: events.clone(),
                fail_init: false,
            }))
            .unwrap();
        registry
            .register(Box::new(RecordingSubsystem {
                name: "second",
                events: events.clone(),
                fail_init: false,
            }))
            .unwrap();

        registry.initialize_all().unwrap();
        registry.shutdown_all().unwrap();

        assert_eq!(
            *events.lock().unwrap(),
            vec![
                "init:first",
                "init:second",
                "shutdown:second",
                "shutdown:first"
            ]
        );
    }

    #[test]
    fn rolls_back_initialized_subsystems_on_failure() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let mut registry = SubsystemRegistry::new();

        registry
            .register(Box::new(RecordingSubsystem {
                name: "alpha",
                events: events.clone(),
                fail_init: false,
            }))
            .unwrap();
        registry
            .register(Box::new(RecordingSubsystem {
                name: "beta",
                events: events.clone(),
                fail_init: true,
            }))
            .unwrap();

        assert!(registry.initialize_all().is_err());
        assert_eq!(
            *events.lock().unwrap(),
            vec!["init:alpha", "shutdown:alpha"]
        );
    }
}

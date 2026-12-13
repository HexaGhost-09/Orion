//! Runtime diagnostic snapshots for an [`Engine`](crate::Engine) instance.

use std::fmt;

use platform::PlatformInfo;

use crate::engine::EngineId;
use crate::lifecycle::EngineState;
use crate::subsystem::SubsystemStatus;

/// Status snapshot for a single registered subsystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubsystemSnapshot {
    /// Registered subsystem name.
    pub name: &'static str,
    /// Current lifecycle status.
    pub status: SubsystemStatus,
}

/// Point-in-time diagnostic summary of an [`Engine`](crate::Engine) instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineDiagnostics {
    /// Engine instance identifier.
    pub engine_id: EngineId,
    /// Configured product name.
    pub product_name: String,
    /// Current lifecycle state.
    pub state: EngineState,
    /// Elapsed milliseconds since engine initialization.
    pub uptime_ms: u128,
    /// Currently tracked active documents.
    pub active_documents: usize,
    /// Configured maximum document limit.
    pub max_documents: usize,
    /// Host platform metadata.
    pub platform: PlatformInfo,
    /// Statuses of registered subsystems.
    pub subsystems: Vec<SubsystemSnapshot>,
}

impl fmt::Display for EngineDiagnostics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "Engine {} ({}) state={} uptime={}ms docs={}/{} os={}/{} cpus={}",
            self.engine_id.get(),
            self.product_name,
            self.state,
            self.uptime_ms,
            self.active_documents,
            self.max_documents,
            self.platform.os,
            self.platform.arch,
            self.platform.cpu_count,
        )?;
        for sub in &self.subsystems {
            writeln!(f, "  subsystem {}: {}", sub.name, sub.status)?;
        }
        Ok(())
    }
}

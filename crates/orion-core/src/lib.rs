//! Core lifecycle primitives. This crate contains no browser UI.

use std::sync::atomic::{AtomicU64, Ordering};

use orion_dom::Document;

static NEXT_ENGINE_ID: AtomicU64 = AtomicU64::new(1);

/// Identity of an in-process Orion engine instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EngineId(u64);

impl EngineId {
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Configuration supplied by the embedding application.
#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub product_name: String,
    pub user_agent_product: String,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            product_name: "Orion".into(),
            user_agent_product: "OrionEngine/0.1".into(),
        }
    }
}

/// Initialized engine instance. Navigation, networking, scripts and rendering
/// are not implemented yet.
#[derive(Debug)]
pub struct Engine {
    id: EngineId,
    config: EngineConfig,
}

impl Engine {
    #[must_use]
    pub fn new(config: EngineConfig) -> Self {
        Self {
            id: EngineId(NEXT_ENGINE_ID.fetch_add(1, Ordering::Relaxed)),
            config,
        }
    }

    #[must_use]
    pub const fn id(&self) -> EngineId {
        self.id
    }

    #[must_use]
    pub const fn config(&self) -> &EngineConfig {
        &self.config
    }

    #[must_use]
    pub fn create_document(&self) -> Document {
        Document::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_instances_have_distinct_ids() {
        let a = Engine::new(EngineConfig::default());
        let b = Engine::new(EngineConfig::default());
        assert_ne!(a.id(), b.id());
    }
}

//! Security policy contracts for Orion.
//!
//! These declarations do not apply OS sandbox restrictions or provide process
//! isolation by themselves. Enforcement must be implemented per platform.

/// Logical role assigned to an engine process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProcessRole {
    Browser,
    Renderer,
    Network,
    Gpu,
    Utility,
}

/// Explicit capabilities granted to a process role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SandboxPolicy {
    pub allow_network: bool,
    pub allow_filesystem_read: bool,
    pub allow_filesystem_write: bool,
    pub allow_device_access: bool,
    pub allow_child_processes: bool,
}

impl SandboxPolicy {
    /// Restrictive renderer defaults; these are not enforced yet.
    #[must_use]
    pub const fn renderer_default() -> Self {
        Self {
            allow_network: false,
            allow_filesystem_read: false,
            allow_filesystem_write: false,
            allow_device_access: false,
            allow_child_processes: false,
        }
    }

    /// Explicit policy for a trusted browser host process.
    #[must_use]
    pub const fn browser_default() -> Self {
        Self {
            allow_network: true,
            allow_filesystem_read: true,
            allow_filesystem_write: true,
            allow_device_access: true,
            allow_child_processes: true,
        }
    }
}

/// Origin identity used as input to future site-isolation decisions.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OriginKey {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
}

impl OriginKey {
    pub fn new(scheme: &str, host: &str, port: Option<u16>) -> Option<Self> {
        if scheme.is_empty()
            || host.is_empty()
            || scheme.chars().any(char::is_whitespace)
            || host.chars().any(char::is_whitespace)
        {
            return None;
        }
        Some(Self {
            scheme: scheme.to_ascii_lowercase(),
            host: host.to_ascii_lowercase(),
            port,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderer_policy_starts_restricted() {
        let policy = SandboxPolicy::renderer_default();
        assert!(!policy.allow_network);
        assert!(!policy.allow_filesystem_write);
        assert!(!policy.allow_child_processes);
    }

    #[test]
    fn origin_key_normalizes_ascii_case() {
        let origin = OriginKey::new("HTTPS", "Example.COM", Some(443)).unwrap();
        assert_eq!(origin.scheme, "https");
        assert_eq!(origin.host, "example.com");
    }
}

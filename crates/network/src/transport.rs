//! Transport and TLS certificate-validation abstractions.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use error::{ErrorKind, OrionError, Result};

/// Combined readable and writable stream trait for HTTP/HTTPS transports.
pub trait ReadWrite: Read + Write + Send {}

impl<T: Read + Write + Send> ReadWrite for T {}

/// TLS security policy enforced for `https://` connections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TlsPolicy {
    /// Whether server TLS certificates and hostnames must be strictly validated.
    ///
    /// Disabling this is rejected by [`TlsPolicy::validate`] to prevent insecure
    /// production connections.
    pub strict_cert_validation: bool,
}

impl Default for TlsPolicy {
    fn default() -> Self {
        Self {
            strict_cert_validation: true,
        }
    }
}

impl TlsPolicy {
    /// Ensures the TLS policy enforces certificate validation.
    pub fn validate(&self) -> Result<()> {
        if !self.strict_cert_validation {
            return Err(OrionError::new(
                ErrorKind::Platform,
                "ORION_NET_TLS_INSECURE_POLICY",
                "disabling TLS certificate validation is not permitted",
            ));
        }
        Ok(())
    }
}

/// Pluggable TLS connector interface (for example backed by `rustls`).
pub trait TlsConnector: Send + Sync {
    /// Opens a TLS-encrypted stream to `host:port`, validating certificates
    /// according to `policy`.
    fn connect(
        &self,
        host: &str,
        port: u16,
        timeout: Duration,
        policy: &TlsPolicy,
    ) -> Result<Box<dyn ReadWrite>>;
}

/// Opens a plain TCP stream with connect, read, and write timeouts.
pub fn connect_tcp(host: &str, port: u16, timeout: Duration) -> Result<TcpStream> {
    let lookup_host = host
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(host);
    let addrs: Vec<_> = (lookup_host, port)
        .to_socket_addrs()
        .map_err(|err| {
            OrionError::new(
                ErrorKind::Io,
                "ORION_NET_DNS_FAILED",
                format!("failed to resolve host `{host}`"),
            )
            .with_source(err)
        })?
        .collect();

    let Some(&addr) = addrs.first() else {
        return Err(OrionError::new(
            ErrorKind::Io,
            "ORION_NET_NO_ADDRESS",
            format!("no socket addresses resolved for `{host}`"),
        ));
    };

    let stream = TcpStream::connect_timeout(&addr, timeout).map_err(|err| {
        OrionError::new(
            ErrorKind::Io,
            "ORION_NET_CONNECT_FAILED",
            format!("failed to connect to {host}:{port}"),
        )
        .with_source(err)
    })?;

    stream
        .set_read_timeout(Some(timeout))
        .map_err(OrionError::from)?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(OrionError::from)?;
    Ok(stream)
}

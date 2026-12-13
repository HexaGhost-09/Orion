//! Synchronous HTTP/1.1 client with redirect, timeout, TLS policy, and size-limit enforcement.

use std::fmt;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::Arc;
use std::time::Duration;

use error::{ErrorKind, OrionError, Result};
use logging::{LogLevel, log};
use url::{Scheme, Url};

use crate::cache::ResponseCache;
use crate::transport::{ReadWrite, TlsConnector, TlsPolicy, connect_tcp};

/// Default request timeout (10 seconds).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);
/// Default maximum response header block size (64 KiB).
pub const DEFAULT_MAX_HEADER_BYTES: usize = 64 * 1024;
/// Default maximum response body size (16 MiB).
pub const DEFAULT_MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

/// Supported HTTP request methods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Method {
    /// HTTP `GET`.
    Get,
}

impl Method {
    /// Returns the uppercase HTTP method token.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
        }
    }
}

impl fmt::Display for Method {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Outgoing HTTP/HTTPS request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// HTTP method.
    pub method: Method,
    /// Target URL.
    pub url: Url,
    /// Additional request headers.
    pub headers: Vec<(String, String)>,
    /// Optional per-request timeout override.
    pub timeout: Option<Duration>,
}

impl Request {
    /// Creates a new `GET` [`Request`] for `url`.
    #[must_use]
    pub fn get(url: Url) -> Self {
        Self {
            method: Method::Get,
            url,
            headers: Vec::new(),
            timeout: None,
        }
    }

    /// Appends a request header.
    #[must_use]
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    /// Sets a per-request timeout override.
    #[must_use]
    pub const fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }
}

/// Received HTTP/HTTPS response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    /// Three-digit HTTP status code.
    pub status: u16,
    /// Status reason phrase.
    pub status_text: String,
    /// Parsed response headers.
    pub headers: Vec<(String, String)>,
    /// Response payload bytes.
    pub body: Vec<u8>,
    /// Final URL after following any redirects.
    pub final_url: Url,
    /// Whether this response was served from the cache.
    pub from_cache: bool,
}

impl Response {
    /// Returns the first header value matching `name` (ASCII case-insensitive).
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// Policy controlling HTTP redirect following.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedirectPolicy {
    /// Maximum number of redirects followed per request.
    pub max_redirects: usize,
    /// Whether `https://` to `http://` scheme downgrades are allowed (default `false`).
    pub allow_https_to_http_downgrade: bool,
}

impl Default for RedirectPolicy {
    fn default() -> Self {
        Self {
            max_redirects: 5,
            allow_https_to_http_downgrade: false,
        }
    }
}

/// Configuration for [`HttpClient`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpClientConfig {
    /// Default connect/read/write timeout.
    pub default_timeout: Duration,
    /// Maximum allowed response header section size in bytes.
    pub max_header_bytes: usize,
    /// Maximum allowed response body size in bytes.
    pub max_response_bytes: usize,
    /// `User-Agent` header value sent on outgoing requests.
    pub user_agent: String,
    /// Redirect handling policy.
    pub redirect_policy: RedirectPolicy,
    /// TLS certificate validation policy.
    pub tls_policy: TlsPolicy,
}

impl Default for HttpClientConfig {
    fn default() -> Self {
        Self {
            default_timeout: DEFAULT_TIMEOUT,
            max_header_bytes: DEFAULT_MAX_HEADER_BYTES,
            max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
            user_agent: "OrionEngine/0.1".to_owned(),
            redirect_policy: RedirectPolicy::default(),
            tls_policy: TlsPolicy::default(),
        }
    }
}

/// Synchronous HTTP/1.1 client with pluggable [`TlsConnector`] and [`ResponseCache`].
pub struct HttpClient {
    config: HttpClientConfig,
    tls_connector: Option<Arc<dyn TlsConnector>>,
    cache: Option<Arc<dyn ResponseCache>>,
}

impl fmt::Debug for HttpClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpClient")
            .field("config", &self.config)
            .field("has_tls_connector", &self.tls_connector.is_some())
            .field("has_cache", &self.cache.is_some())
            .finish()
    }
}

impl HttpClient {
    /// Creates a new [`HttpClient`] with the given configuration.
    #[must_use]
    pub fn new(config: HttpClientConfig) -> Self {
        Self {
            config,
            tls_connector: None,
            cache: None,
        }
    }

    /// Configures a [`TlsConnector`] for `https://` requests.
    #[must_use]
    pub fn with_tls_connector(mut self, connector: Arc<dyn TlsConnector>) -> Self {
        self.tls_connector = Some(connector);
        self
    }

    /// Configures a [`ResponseCache`] for cacheable `GET` responses.
    #[must_use]
    pub fn with_cache(mut self, cache: Arc<dyn ResponseCache>) -> Self {
        self.cache = Some(cache);
        self
    }

    /// Convenience helper for sending a `GET` request to `url`.
    pub fn get(&self, url: &Url) -> Result<Response> {
        self.send(&Request::get(url.clone()))
    }

    /// Executes `request`, validating URL/TLS/redirect policies and honoring the cache.
    pub fn send(&self, request: &Request) -> Result<Response> {
        self.config.tls_policy.validate()?;
        validate_outgoing_headers(&request.headers)?;

        let timeout = request.timeout.unwrap_or(self.config.default_timeout);
        let mut current_url = request.url.clone();
        let mut redirects = 0usize;

        loop {
            validate_network_url(&current_url)?;

            if !current_url.has_credentials() {
                if let Some(cache) = &self.cache {
                    if let Some(cached) = cache.get_fresh(&current_url.serialize()) {
                        let _ = log(
                            LogLevel::Debug,
                            "orion::network",
                            format!("cache hit for {}", current_url.redacted_for_logging()),
                        );
                        return Ok(cached);
                    }
                }
            }

            let _ = log(
                LogLevel::Debug,
                "orion::network",
                format!(
                    "{} {}",
                    request.method,
                    current_url.redacted_for_logging()
                ),
            );

            let response = self.execute_single(&current_url, request, timeout)?;

            if is_redirect_status(response.status) {
                let Some(location) = response.header("location") else {
                    return Err(OrionError::new(
                        ErrorKind::Io,
                        "ORION_NET_MISSING_LOCATION",
                        format!("redirect status {} missing Location header", response.status),
                    ));
                };

                if redirects >= self.config.redirect_policy.max_redirects {
                    return Err(OrionError::new(
                        ErrorKind::Io,
                        "ORION_NET_TOO_MANY_REDIRECTS",
                        format!(
                            "exceeded maximum redirects ({})",
                            self.config.redirect_policy.max_redirects
                        ),
                    ));
                }

                let next_url = current_url.resolve(location)?;
                validate_redirect(&current_url, &next_url, &self.config.redirect_policy)?;
                current_url = next_url;
                redirects += 1;
                continue;
            }

            if !current_url.has_credentials() {
                if let Some(cache) = &self.cache {
                    cache.put(&current_url.serialize(), &response);
                }
            }

            return Ok(response);
        }
    }

    fn execute_single(
        &self,
        url: &Url,
        request: &Request,
        timeout: Duration,
    ) -> Result<Response> {
        let host = url.host().ok_or_else(|| {
            OrionError::new(
                ErrorKind::Url,
                "ORION_NET_MISSING_HOST",
                "network URL must include a host",
            )
        })?;
        let port = url.effective_port().ok_or_else(|| {
            OrionError::new(
                ErrorKind::Url,
                "ORION_NET_MISSING_PORT",
                "unable to determine target port",
            )
        })?;

        let mut stream: Box<dyn ReadWrite> = match url.scheme() {
            Scheme::Http => Box::new(connect_tcp(host, port, timeout)?),
            Scheme::Https => {
                let Some(connector) = &self.tls_connector else {
                    return Err(OrionError::new(
                        ErrorKind::Platform,
                        "ORION_NET_TLS_UNAVAILABLE",
                        "HTTPS requires a configured TlsConnector (rustls integration pending)",
                    ));
                };
                connector.connect(host, port, timeout, &self.config.tls_policy)?
            }
            other => {
                return Err(OrionError::new(
                    ErrorKind::Url,
                    "ORION_NET_UNSUPPORTED_SCHEME",
                    format!("unsupported network scheme `{other}`"),
                ));
            }
        };

        let target = url.request_target();
        if target.contains(['\r', '\n']) {
            return Err(OrionError::new(
                ErrorKind::Url,
                "ORION_NET_CRLF_INJECTION",
                "request target contains illegal CR/LF characters",
            ));
        }

        let host_header = if url.port().is_some() && url.port() != url.scheme().default_port() {
            format!("{host}:{port}")
        } else {
            host.to_owned()
        };

        let mut wire = format!(
            "{} {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {}\r\nConnection: close\r\n",
            request.method, target, host_header, self.config.user_agent
        );
        for (name, value) in &request.headers {
            wire.push_str(name);
            wire.push_str(": ");
            wire.push_str(value);
            wire.push_str("\r\n");
        }
        wire.push_str("\r\n");

        stream.write_all(wire.as_bytes()).map_err(OrionError::from)?;
        stream.flush().map_err(OrionError::from)?;

        read_http_response(
            stream,
            url.clone(),
            self.config.max_header_bytes,
            self.config.max_response_bytes,
        )
    }
}

fn validate_network_url(url: &Url) -> Result<()> {
    if !url.scheme().is_http_or_https() {
        return Err(OrionError::new(
            ErrorKind::Url,
            "ORION_NET_UNSUPPORTED_SCHEME",
            format!("unsupported network scheme `{}`", url.scheme()),
        ));
    }
    if url.host().is_none() {
        return Err(OrionError::new(
            ErrorKind::Url,
            "ORION_NET_MISSING_HOST",
            "network URL must include a host",
        ));
    }
    Ok(())
}

fn validate_redirect(from: &Url, to: &Url, policy: &RedirectPolicy) -> Result<()> {
    if !to.scheme().is_http_or_https() {
        return Err(OrionError::new(
            ErrorKind::Url,
            "ORION_NET_UNSAFE_REDIRECT",
            format!("refusing redirect to non-HTTP(S) scheme `{}`", to.scheme()),
        ));
    }

    if *from.scheme() == Scheme::Https
        && *to.scheme() == Scheme::Http
        && !policy.allow_https_to_http_downgrade
    {
        return Err(OrionError::new(
            ErrorKind::Url,
            "ORION_NET_REDIRECT_DOWNGRADE",
            "refusing HTTPS to HTTP redirect downgrade",
        ));
    }

    Ok(())
}

fn validate_outgoing_headers(headers: &[(String, String)]) -> Result<()> {
    for (name, value) in headers {
        if name.trim().is_empty()
            || name.contains([':', '\r', '\n'])
            || value.contains(['\r', '\n'])
        {
            return Err(OrionError::new(
                ErrorKind::Url,
                "ORION_NET_INVALID_HEADER",
                "outgoing HTTP header contains invalid characters",
            ));
        }
    }
    Ok(())
}

const fn is_redirect_status(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

fn read_http_response(
    stream: Box<dyn ReadWrite>,
    final_url: Url,
    max_header_bytes: usize,
    max_response_bytes: usize,
) -> Result<Response> {
    let mut reader = BufReader::new(stream);
    let mut header_buf = Vec::new();
    let mut line = Vec::new();

    loop {
        line.clear();
        let bytes_read = reader.read_until(b'\n', &mut line).map_err(|err| {
            OrionError::new(
                ErrorKind::Io,
                "ORION_NET_READ_FAILED",
                "failed reading HTTP response headers",
            )
            .with_source(err)
        })?;

        if bytes_read == 0 {
            return Err(OrionError::new(
                ErrorKind::Io,
                "ORION_NET_MALFORMED_RESPONSE",
                "unexpected EOF while reading HTTP response headers",
            ));
        }

        if header_buf.len() + bytes_read > max_header_bytes {
            return Err(OrionError::new(
                ErrorKind::Io,
                "ORION_NET_HEADERS_TOO_LARGE",
                "HTTP response headers exceeded maximum allowed size",
            ));
        }

        header_buf.extend_from_slice(&line);
        if line == b"\r\n" || line == b"\n" {
            break;
        }
    }

    let header_str = std::str::from_utf8(&header_buf).map_err(|_| {
        OrionError::new(
            ErrorKind::Io,
            "ORION_NET_MALFORMED_RESPONSE",
            "HTTP response headers are not valid UTF-8",
        )
    })?;

    let mut lines = header_str.lines();
    let status_line = lines.next().ok_or_else(|| {
        OrionError::new(
            ErrorKind::Io,
            "ORION_NET_MALFORMED_RESPONSE",
            "missing HTTP status line",
        )
    })?;

    let (status, status_text) = parse_status_line(status_line)?;
    let mut headers = Vec::new();

    for raw_header in lines {
        let trimmed = raw_header.trim_end_matches('\r');
        if trimmed.is_empty() {
            continue;
        }
        let Some((name, value)) = trimmed.split_once(':') else {
            return Err(OrionError::new(
                ErrorKind::Io,
                "ORION_NET_MALFORMED_RESPONSE",
                format!("malformed HTTP header line `{trimmed}`"),
            ));
        };
        headers.push((name.trim().to_owned(), value.trim().to_owned()));
    }

    let is_chunked = headers
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("transfer-encoding") && v.to_ascii_lowercase().contains("chunked"));

    let content_length = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .map(|(_, v)| {
            v.parse::<usize>().map_err(|_| {
                OrionError::new(
                    ErrorKind::Io,
                    "ORION_NET_MALFORMED_RESPONSE",
                    format!("invalid Content-Length `{v}`"),
                )
            })
        })
        .transpose()?;

    let body = if is_chunked {
        read_chunked_body(&mut reader, max_response_bytes)?
    } else if let Some(len) = content_length {
        if len > max_response_bytes {
            return Err(OrionError::new(
                ErrorKind::Io,
                "ORION_NET_BODY_TOO_LARGE",
                "response Content-Length exceeds maximum allowed size",
            ));
        }
        let mut buf = vec![0u8; len];
        reader.read_exact(&mut buf).map_err(|err| {
            OrionError::new(
                ErrorKind::Io,
                "ORION_NET_MALFORMED_RESPONSE",
                "truncated HTTP response body",
            )
            .with_source(err)
        })?;
        buf
    } else {
        read_to_eof_bounded(&mut reader, max_response_bytes)?
    };

    Ok(Response {
        status,
        status_text,
        headers,
        body,
        final_url,
        from_cache: false,
    })
}

fn parse_status_line(line: &str) -> Result<(u16, String)> {
    let trimmed = line.trim_end_matches('\r');
    let mut parts = trimmed.splitn(3, ' ');
    let version = parts.next().unwrap_or("");
    let code_str = parts.next().unwrap_or("");
    let reason = parts.next().unwrap_or("");

    if !version.starts_with("HTTP/1.") {
        return Err(OrionError::new(
            ErrorKind::Io,
            "ORION_NET_MALFORMED_RESPONSE",
            format!("unsupported or malformed HTTP version in `{trimmed}`"),
        ));
    }

    let status = code_str.parse::<u16>().map_err(|_| {
        OrionError::new(
            ErrorKind::Io,
            "ORION_NET_MALFORMED_RESPONSE",
            format!("invalid HTTP status code `{code_str}`"),
        )
    })?;

    if !(100..=599).contains(&status) {
        return Err(OrionError::new(
            ErrorKind::Io,
            "ORION_NET_MALFORMED_RESPONSE",
            format!("out-of-range HTTP status code {status}"),
        ));
    }

    Ok((status, reason.to_owned()))
}

fn read_chunked_body<R: BufRead>(reader: &mut R, max_bytes: usize) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    let mut size_line = String::new();

    loop {
        size_line.clear();
        if reader.read_line(&mut size_line).map_err(OrionError::from)? == 0 {
            return Err(OrionError::new(
                ErrorKind::Io,
                "ORION_NET_MALFORMED_RESPONSE",
                "unexpected EOF in chunked HTTP body",
            ));
        }
        let hex_part = size_line
            .trim()
            .split(';')
            .next()
            .unwrap_or("")
            .trim();
        let chunk_len = usize::from_str_radix(hex_part, 16).map_err(|_| {
            OrionError::new(
                ErrorKind::Io,
                "ORION_NET_MALFORMED_RESPONSE",
                format!("invalid chunk size `{hex_part}`"),
            )
        })?;

        if chunk_len == 0 {
            break;
        }
        if chunk_len > max_bytes.saturating_sub(body.len()) {
            return Err(OrionError::new(
                ErrorKind::Io,
                "ORION_NET_BODY_TOO_LARGE",
                "chunked HTTP body exceeds maximum allowed size",
            ));
        }

        let start = body.len();
        body.resize(start + chunk_len, 0);
        reader.read_exact(&mut body[start..]).map_err(OrionError::from)?;

        let mut crlf = [0u8; 2];
        reader.read_exact(&mut crlf).map_err(OrionError::from)?;
        if &crlf != b"\r\n" {
            return Err(OrionError::new(
                ErrorKind::Io,
                "ORION_NET_MALFORMED_RESPONSE",
                "missing CRLF after HTTP chunk",
            ));
        }
    }

    Ok(body)
}

fn read_to_eof_bounded<R: Read>(reader: &mut R, max_bytes: usize) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = reader.read(&mut buf).map_err(OrionError::from)?;
        if n == 0 {
            break;
        }
        if body.len() + n > max_bytes {
            return Err(OrionError::new(
                ErrorKind::Io,
                "ORION_NET_BODY_TOO_LARGE",
                "HTTP response body exceeds maximum allowed size",
            ));
        }
        body.extend_from_slice(&buf[..n]);
    }
    Ok(body)
}

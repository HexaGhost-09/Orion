//! Structural URL parsing, relative resolution, serialization, and origin
//! representation for Orion.
//!
//! Supports scheme, optional authority credentials, host, port, path, query,
//! fragment, relative URL resolution, canonical serialization, and credential
//! redaction for safe logging. Full WHATWG IDNA/punycode and percent-encoding
//! normalization will be added in a later milestone.

use std::fmt;
use std::str::FromStr;

use error::{ErrorKind, OrionError, Result};

/// Recognized URL schemes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Scheme {
    /// Hypertext Transfer Protocol (`http`).
    Http,
    /// HTTP over TLS (`https`).
    Https,
    /// Local filesystem (`file`).
    File,
    /// Built-in browser resources (`about`).
    About,
    /// Inline data URL (`data`).
    Data,
    /// Any other valid lowercase scheme.
    Custom(String),
}

impl Scheme {
    /// Returns the canonical lowercase scheme string without a trailing colon.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Http => "http",
            Self::Https => "https",
            Self::File => "file",
            Self::About => "about",
            Self::Data => "data",
            Self::Custom(name) => name,
        }
    }

    /// Returns the default network port for this scheme, if one exists.
    #[must_use]
    pub const fn default_port(&self) -> Option<u16> {
        match self {
            Self::Http => Some(80),
            Self::Https => Some(443),
            Self::File | Self::About | Self::Data | Self::Custom(_) => None,
        }
    }

    /// Returns `true` for `http` and `https`.
    #[must_use]
    pub const fn is_http_or_https(&self) -> bool {
        matches!(self, Self::Http | Self::Https)
    }

    fn parse(raw: &str) -> Result<Self> {
        let lower = raw.to_ascii_lowercase();
        let mut chars = lower.chars();
        let Some(first) = chars.next() else {
            return Err(OrionError::new(
                ErrorKind::Url,
                "ORION_URL_EMPTY_SCHEME",
                "URL scheme cannot be empty",
            ));
        };
        if !first.is_ascii_alphabetic()
            || !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        {
            return Err(OrionError::new(
                ErrorKind::Url,
                "ORION_URL_INVALID_SCHEME",
                format!("invalid URL scheme `{raw}`"),
            ));
        }

        Ok(match lower.as_str() {
            "http" => Self::Http,
            "https" => Self::Https,
            "file" => Self::File,
            "about" => Self::About,
            "data" => Self::Data,
            _ => Self::Custom(lower),
        })
    }
}

impl fmt::Display for Scheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Security origin derived from a [`Url`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Origin {
    /// Scheme/host/port tuple origin for network schemes.
    Tuple {
        /// Canonical scheme.
        scheme: Scheme,
        /// Lowercased host.
        host: String,
        /// Explicit or default port.
        port: Option<u16>,
    },
    /// Opaque origin (for example `about:blank` or `data:` URLs).
    Opaque,
}

/// Parsed structural URL representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    scheme: Scheme,
    username: Option<String>,
    password: Option<String>,
    host: Option<String>,
    port: Option<u16>,
    path: String,
    query: Option<String>,
    fragment: Option<String>,
}

impl Url {
    /// Parses an absolute URL string into its structural components.
    pub fn parse(input: &str) -> Result<Self> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(OrionError::new(
                ErrorKind::Url,
                "ORION_URL_EMPTY",
                "URL input cannot be empty",
            ));
        }

        if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
            return Err(OrionError::new(
                ErrorKind::Url,
                "ORION_URL_WHITESPACE",
                "URL must not contain whitespace or control characters",
            ));
        }

        let Some((raw_scheme, after_colon)) = trimmed.split_once(':') else {
            return Err(OrionError::new(
                ErrorKind::Url,
                "ORION_URL_MISSING_SCHEME",
                "URL must include a scheme followed by `:`",
            ));
        };

        let scheme = Scheme::parse(raw_scheme)?;

        let (without_fragment, fragment) = match after_colon.split_once('#') {
            Some((before, frag)) => (before, Some(frag.to_owned())),
            None => (after_colon, None),
        };

        let (without_query, query) = match without_fragment.split_once('?') {
            Some((before, q)) => (before, Some(q.to_owned())),
            None => (without_fragment, None),
        };

        let (username, password, host, port, path) =
            if let Some(after_slashes) = without_query.strip_prefix("//") {
                let (authority, path_part) = match after_slashes.find('/') {
                    Some(idx) => (&after_slashes[..idx], &after_slashes[idx..]),
                    None => (after_slashes, "/"),
                };

                let (user, pass, host, port) = parse_authority(authority, &scheme)?;
                (user, pass, host, port, normalize_path(path_part))
            } else {
                (None, None, None, None, without_query.to_owned())
            };

        Ok(Self {
            scheme,
            username,
            password,
            host,
            port,
            path,
            query,
            fragment,
        })
    }

    /// Resolves a relative or absolute `reference` against `self` as the base URL.
    pub fn resolve(&self, reference: &str) -> Result<Self> {
        let trimmed = reference.trim();
        if trimmed.is_empty() {
            return Ok(self.clone());
        }

        if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
            return Err(OrionError::new(
                ErrorKind::Url,
                "ORION_URL_WHITESPACE",
                "URL reference must not contain whitespace or control characters",
            ));
        }

        // Absolute URL if it starts with `<scheme>:`.
        if let Some(colon_idx) = trimmed.find(':') {
            let before_colon = &trimmed[..colon_idx];
            if !before_colon.is_empty()
                && !before_colon.contains(['/', '?', '#'])
                && Scheme::parse(before_colon).is_ok()
            {
                return Self::parse(trimmed);
            }
        }

        // Scheme-relative URL (`//host/path...`).
        if trimmed.starts_with("//") {
            return Self::parse(&format!("{}:{}", self.scheme, trimmed));
        }

        // Fragment-only (`#frag`).
        if let Some(frag) = trimmed.strip_prefix('#') {
            let mut resolved = self.clone();
            resolved.fragment = Some(frag.to_owned());
            return Ok(resolved);
        }

        // Query-only (`?query#frag`).
        if let Some(after_q) = trimmed.strip_prefix('?') {
            let (q, frag) = match after_q.split_once('#') {
                Some((q, f)) => (q, Some(f.to_owned())),
                None => (after_q, None),
            };
            let mut resolved = self.clone();
            resolved.query = Some(q.to_owned());
            resolved.fragment = frag;
            return Ok(resolved);
        }

        // Path-relative or root-relative.
        let (path_and_query, fragment) = match trimmed.split_once('#') {
            Some((before, f)) => (before, Some(f.to_owned())),
            None => (trimmed, None),
        };
        let (path_part, query) = match path_and_query.split_once('?') {
            Some((p, q)) => (p, Some(q.to_owned())),
            None => (path_and_query, None),
        };

        let merged_path = if path_part.starts_with('/') {
            normalize_path(path_part)
        } else {
            let base_dir = match self.path.rfind('/') {
                Some(idx) => &self.path[..=idx],
                None => "/",
            };
            normalize_path(&format!("{base_dir}{path_part}"))
        };

        let mut resolved = self.clone();
        resolved.path = merged_path;
        resolved.query = query;
        resolved.fragment = fragment;
        Ok(resolved)
    }

    /// Serializes this URL into its canonical string form.
    #[must_use]
    pub fn serialize(&self) -> String {
        self.serialize_internal(false)
    }

    /// Serializes this URL with any embedded username/password redacted as `***`
    /// so credentials are never exposed in logs.
    #[must_use]
    pub fn redacted_for_logging(&self) -> String {
        self.serialize_internal(true)
    }

    fn serialize_internal(&self, redact_credentials: bool) -> String {
        let mut out = format!("{}:", self.scheme);

        if let Some(host) = &self.host {
            out.push_str("//");
            if let Some(user) = &self.username {
                if redact_credentials {
                    out.push_str("***");
                } else {
                    out.push_str(user);
                    if let Some(pass) = &self.password {
                        out.push(':');
                        out.push_str(pass);
                    }
                }
                out.push('@');
            }
            out.push_str(host);
            if let Some(port) = self.port {
                if Some(port) != self.scheme.default_port() {
                    use fmt::Write as _;
                    let _ = write!(out, ":{port}");
                }
            }
        } else if matches!(self.scheme, Scheme::File) && self.path.starts_with('/') {
            out.push_str("//");
        }

        out.push_str(&self.path);
        if let Some(q) = &self.query {
            out.push('?');
            out.push_str(q);
        }
        if let Some(f) = &self.fragment {
            out.push('#');
            out.push_str(f);
        }
        out
    }

    /// Returns the parsed [`Scheme`].
    #[must_use]
    pub const fn scheme(&self) -> &Scheme {
        &self.scheme
    }

    /// Returns `true` if the URL contained an embedded username or password.
    #[must_use]
    pub const fn has_credentials(&self) -> bool {
        self.username.is_some() || self.password.is_some()
    }

    /// Returns the lowercased host, if an authority was present.
    #[must_use]
    pub fn host(&self) -> Option<&str> {
        self.host.as_deref()
    }

    /// Returns the explicit port, if specified.
    #[must_use]
    pub const fn port(&self) -> Option<u16> {
        self.port
    }

    /// Returns the effective port (explicit port or scheme default).
    #[must_use]
    pub const fn effective_port(&self) -> Option<u16> {
        match self.port {
            Some(port) => Some(port),
            None => self.scheme.default_port(),
        }
    }

    /// Returns the normalized path component.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Returns the query string without the leading `?`, if present.
    #[must_use]
    pub fn query(&self) -> Option<&str> {
        self.query.as_deref()
    }

    /// Returns the fragment identifier without the leading `#`, if present.
    #[must_use]
    pub fn fragment(&self) -> Option<&str> {
        self.fragment.as_deref()
    }

    /// Returns `path` plus `?query` if present (used as the HTTP request target).
    #[must_use]
    pub fn request_target(&self) -> String {
        let mut target = if self.path.is_empty() {
            "/".to_owned()
        } else {
            self.path.clone()
        };
        if let Some(q) = &self.query {
            target.push('?');
            target.push_str(q);
        }
        target
    }

    /// Computes the [`Origin`] of this URL.
    #[must_use]
    pub fn origin(&self) -> Origin {
        match (&self.scheme, &self.host) {
            (Scheme::Http | Scheme::Https, Some(host)) => Origin::Tuple {
                scheme: self.scheme.clone(),
                host: host.clone(),
                port: self.effective_port(),
            },
            _ => Origin::Opaque,
        }
    }
}

impl FromStr for Url {
    type Err = OrionError;

    fn from_str(s: &str) -> Result<Self> {
        Self::parse(s)
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.serialize())
    }
}

fn normalize_path(raw: &str) -> String {
    let mut segments: Vec<&str> = Vec::new();
    let trailing_slash = raw.ends_with('/');

    for seg in raw.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            other => segments.push(other),
        }
    }

    let mut out = String::from("/");
    out.push_str(&segments.join("/"));
    if trailing_slash && out.len() > 1 {
        out.push('/');
    }
    out
}

type ParsedAuthority = (Option<String>, Option<String>, Option<String>, Option<u16>);

fn parse_authority(authority: &str, scheme: &Scheme) -> Result<ParsedAuthority> {
    if authority.is_empty() {
        if matches!(scheme, Scheme::File) {
            return Ok((None, None, None, None));
        }
        return Err(OrionError::new(
            ErrorKind::Url,
            "ORION_URL_EMPTY_HOST",
            format!("scheme `{scheme}` requires a host"),
        ));
    }

    let (username, password, host_port) = match authority.rsplit_once('@') {
        Some((creds, rest)) => {
            let (u, p) = match creds.split_once(':') {
                Some((user, pass)) => (Some(user.to_owned()), Some(pass.to_owned())),
                None => (Some(creds.to_owned()), None),
            };
            (u, p, rest)
        }
        None => (None, None, authority),
    };

    let (host_raw, port_raw) = if let Some(rest) = host_port.strip_prefix('[') {
        let Some((ipv6, after_bracket)) = rest.split_once(']') else {
            return Err(OrionError::new(
                ErrorKind::Url,
                "ORION_URL_INVALID_HOST",
                "unterminated IPv6 host literal",
            ));
        };
        let port = after_bracket.strip_prefix(':');
        if !after_bracket.is_empty() && port.is_none() {
            return Err(OrionError::new(
                ErrorKind::Url,
                "ORION_URL_INVALID_HOST",
                "unexpected characters after IPv6 host literal",
            ));
        }
        (format!("[{ipv6}]"), port)
    } else if let Some((h, p)) = host_port.rsplit_once(':') {
        (h.to_owned(), Some(p))
    } else {
        (host_port.to_owned(), None)
    };

    if host_raw.is_empty() {
        return Err(OrionError::new(
            ErrorKind::Url,
            "ORION_URL_EMPTY_HOST",
            "URL host cannot be empty",
        ));
    }

    let port = match port_raw {
        Some("") => {
            return Err(OrionError::new(
                ErrorKind::Url,
                "ORION_URL_INVALID_PORT",
                "URL port cannot be empty after `:`",
            ));
        }
        Some(p) => {
            let parsed = p.parse::<u16>().map_err(|_| {
                OrionError::new(
                    ErrorKind::Url,
                    "ORION_URL_INVALID_PORT",
                    format!("invalid port `{p}`"),
                )
            })?;
            Some(parsed)
        }
        None => None,
    };

    Ok((
        username,
        password,
        Some(host_raw.to_ascii_lowercase()),
        port,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_https_url_with_port_query_and_fragment() {
        let url = Url::parse("HTTPS://Example.COM:8443/docs/index.html?lang=en#top").unwrap();
        assert_eq!(url.scheme(), &Scheme::Https);
        assert_eq!(url.host(), Some("example.com"));
        assert_eq!(url.port(), Some(8443));
        assert_eq!(url.effective_port(), Some(8443));
        assert_eq!(url.path(), "/docs/index.html");
        assert_eq!(url.query(), Some("lang=en"));
        assert_eq!(url.fragment(), Some("top"));
        assert_eq!(
            url.serialize(),
            "https://example.com:8443/docs/index.html?lang=en#top"
        );
    }

    #[test]
    fn resolves_relative_urls_and_normalizes_dot_segments() {
        let base = Url::parse("https://example.com/a/b/index.html?x=1#old").unwrap();

        assert_eq!(
            base.resolve("sub/style.css").unwrap().serialize(),
            "https://example.com/a/b/sub/style.css"
        );
        assert_eq!(
            base.resolve("../c/./app.js").unwrap().serialize(),
            "https://example.com/a/c/app.js"
        );
        assert_eq!(
            base.resolve("/root.html?v=2").unwrap().serialize(),
            "https://example.com/root.html?v=2"
        );
        assert_eq!(
            base.resolve("//cdn.example.com/img.png")
                .unwrap()
                .serialize(),
            "https://cdn.example.com/img.png"
        );
        assert_eq!(
            base.resolve("?y=2").unwrap().serialize(),
            "https://example.com/a/b/index.html?y=2"
        );
        assert_eq!(
            base.resolve("#new").unwrap().serialize(),
            "https://example.com/a/b/index.html?x=1#new"
        );
    }

    #[test]
    fn redacts_credentials_for_logging_and_omits_default_port() {
        let url = Url::parse("https://alice:secret@example.com:443/account").unwrap();
        assert!(url.has_credentials());
        assert_eq!(
            url.redacted_for_logging(),
            "https://***@example.com/account"
        );
    }

    #[test]
    fn computes_tuple_and_opaque_origins() {
        let a = Url::parse("https://example.com/a").unwrap();
        let b = Url::parse("https://example.com:443/b").unwrap();
        assert_eq!(a.origin(), b.origin());

        let about = Url::parse("about:blank").unwrap();
        assert_eq!(about.origin(), Origin::Opaque);
        assert_eq!(about.path(), "blank");
    }

    #[test]
    fn rejects_invalid_urls() {
        assert_eq!(Url::parse("").unwrap_err().code(), "ORION_URL_EMPTY");
        assert_eq!(
            Url::parse("example.com/no-scheme").unwrap_err().code(),
            "ORION_URL_MISSING_SCHEME"
        );
        assert_eq!(
            Url::parse("https://example.com:99999/").unwrap_err().code(),
            "ORION_URL_INVALID_PORT"
        );
        assert_eq!(
            Url::parse("https://example.com/has space")
                .unwrap_err()
                .code(),
            "ORION_URL_WHITESPACE"
        );
    }
}

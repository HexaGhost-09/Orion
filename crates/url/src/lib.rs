//! Structural URL parsing and origin representation for Orion.
//!
//! This is an initial foundation parser supporting scheme, authority (host and
//! port), path, query, and fragment extraction. Full WHATWG URL standard
//! normalization, IDNA, and percent-encoding rules will be implemented in a
//! later milestone.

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
    raw: String,
    scheme: Scheme,
    host: Option<String>,
    port: Option<u16>,
    path: String,
    query: Option<String>,
    fragment: Option<String>,
}

impl Url {
    /// Parses a URL string into its structural components.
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

        let (host, port, path) = if let Some(after_slashes) = without_query.strip_prefix("//") {
            let (authority, path_part) = match after_slashes.find('/') {
                Some(idx) => (&after_slashes[..idx], &after_slashes[idx..]),
                None => (after_slashes, "/"),
            };

            let (host, port) = parse_authority(authority, &scheme)?;
            (host, port, path_part.to_owned())
        } else {
            (None, None, without_query.to_owned())
        };

        Ok(Self {
            raw: trimmed.to_owned(),
            scheme,
            host,
            port,
            path,
            query,
            fragment,
        })
    }

    /// Returns the original trimmed URL string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.raw
    }

    /// Returns the parsed [`Scheme`].
    #[must_use]
    pub const fn scheme(&self) -> &Scheme {
        &self.scheme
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

    /// Returns the path component.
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
        f.write_str(&self.raw)
    }
}

fn parse_authority(authority: &str, scheme: &Scheme) -> Result<(Option<String>, Option<u16>)> {
    if authority.is_empty() {
        if matches!(scheme, Scheme::File) {
            return Ok((None, None));
        }
        return Err(OrionError::new(
            ErrorKind::Url,
            "ORION_URL_EMPTY_HOST",
            format!("scheme `{scheme}` requires a host"),
        ));
    }

    let (host_raw, port_raw) = if let Some(rest) = authority.strip_prefix('[') {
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
    } else if let Some((h, p)) = authority.rsplit_once(':') {
        (h.to_owned(), Some(p))
    } else {
        (authority.to_owned(), None)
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

    Ok((Some(host_raw.to_ascii_lowercase()), port))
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
    fn parses_windows_file_url() {
        let file = Url::parse("file:///C:/Users/Orion/index.html").unwrap();
        assert_eq!(file.scheme(), &Scheme::File);
        assert_eq!(file.host(), None);
        assert_eq!(file.path(), "/C:/Users/Orion/index.html");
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

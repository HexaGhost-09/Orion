//! Resource loading abstraction for HTML documents, CSS stylesheets, images, and fonts.
//!
//! Intentionally decoupled from `dom` and `layout`.

use error::{ErrorKind, OrionError, Result};
use url::Url;

use crate::http::{HttpClient, Request};

/// Category of web resource being fetched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceKind {
    /// HTML document (`text/html`).
    HtmlDocument,
    /// CSS stylesheet (`text/css`).
    CssStylesheet,
    /// Image asset (`image/*`).
    Image,
    /// Web font asset (`font/*`).
    Font,
    /// JavaScript source (`application/javascript`).
    Script,
}

impl ResourceKind {
    /// Returns the default `Accept` header for this resource kind.
    #[must_use]
    pub const fn accept_header(self) -> &'static str {
        match self {
            Self::HtmlDocument => "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8",
            Self::CssStylesheet => "text/css,*/*;q=0.1",
            Self::Image => "image/png,image/jpeg,image/webp,image/*;q=0.8,*/*;q=0.5",
            Self::Font => "font/woff2,font/woff,font/ttf,*/*;q=0.5",
            Self::Script => "application/javascript,text/javascript,*/*;q=0.1",
        }
    }
}

/// Fetched resource payload and metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedResource {
    /// Requested resource category.
    pub kind: ResourceKind,
    /// Final resolved URL after any redirects.
    pub url: Url,
    /// `Content-Type` header value, if present.
    pub content_type: Option<String>,
    /// Raw resource bytes.
    pub bytes: Vec<u8>,
    /// Whether the resource was served from cache.
    pub from_cache: bool,
}

/// High-level resource loader backed by [`HttpClient`].
#[derive(Debug)]
pub struct ResourceLoader {
    client: HttpClient,
}

impl ResourceLoader {
    /// Creates a new [`ResourceLoader`] wrapping `client`.
    #[must_use]
    pub const fn new(client: HttpClient) -> Self {
        Self { client }
    }

    /// Loads a resource of `kind` from `url`, rejecting non-2xx responses.
    pub fn load(&self, kind: ResourceKind, url: &Url) -> Result<LoadedResource> {
        let request = Request::get(url.clone()).with_header("Accept", kind.accept_header());
        let response = self.client.send(&request)?;

        if !(200..300).contains(&response.status) {
            return Err(OrionError::new(
                ErrorKind::Io,
                "ORION_NET_HTTP_STATUS",
                format!(
                    "unexpected HTTP status {} ({}) while loading {}",
                    response.status,
                    response.status_text,
                    response.final_url.redacted_for_logging()
                ),
            ));
        }

        let content_type = response.header("content-type").map(str::to_owned);
        Ok(LoadedResource {
            kind,
            url: response.final_url,
            content_type,
            bytes: response.body,
            from_cache: response.from_cache,
        })
    }
}

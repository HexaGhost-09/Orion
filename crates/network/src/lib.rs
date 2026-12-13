//! HTTP/HTTPS networking, TLS policy, caching, and resource loading for Orion.
//!
//! ## Supported Features
//! - Synchronous HTTP/1.1 `GET` requests over TCP with connect/read/write timeouts.
//! - Status line, header, `Content-Length`, and `Transfer-Encoding: chunked` parsing.
//! - Redirect handling with `Location` resolution, loop/max-redirect limits,
//!   non-HTTP(S) scheme rejection, and HTTPS-to-HTTP downgrade protection.
//! - Pluggable [`TlsConnector`] with strict [`TlsPolicy`] certificate validation.
//! - Basic [`MemoryCache`] honoring `Cache-Control: max-age`, `no-cache`, and `no-store`.
//! - [`ResourceLoader`] abstraction for HTML, CSS, images, and fonts.
//!
//! ## Currently Unsupported
//! - Built-in TLS implementation (`rustls` integration pending; `https://`
//!   returns `ORION_NET_TLS_UNAVAILABLE` unless a [`TlsConnector`] is supplied).
//! - HTTP/2, HTTP/3, `POST`/other methods, cookies, and gzip/brotli decompression.
//! - Async I/O runtime integration.

pub mod cache;
pub mod http;
pub mod loader;
pub mod transport;

pub use cache::{CacheEntry, MemoryCache, ResponseCache};
pub use http::{
    HttpClient, HttpClientConfig, Method, RedirectPolicy, Request, Response,
    DEFAULT_MAX_HEADER_BYTES, DEFAULT_MAX_RESPONSE_BYTES, DEFAULT_TIMEOUT,
};
pub use loader::{LoadedResource, ResourceKind, ResourceLoader};
pub use transport::{ReadWrite, TlsConnector, TlsPolicy};

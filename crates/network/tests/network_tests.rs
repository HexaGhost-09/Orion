//! Integration tests for Orion's HTTP client, redirects, TLS policy, caching,
//! timeouts, malformed responses, and ResourceLoader using a local TcpListener.

use std::io::{Cursor, Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use error::{ErrorKind, OrionError, Result};
use network::{
    HttpClient, HttpClientConfig, MemoryCache, ReadWrite, ResourceKind, ResourceLoader,
    TlsConnector, TlsPolicy,
};
use url::Url;

fn spawn_test_server<F>(handler: F) -> (String, thread::JoinHandle<()>)
where
    F: FnOnce(&mut std::net::TcpStream) + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut req_buf = [0u8; 2048];
            let _ = stream.read(&mut req_buf);
            handler(&mut stream);
        }
    });
    (format!("http://127.0.0.1:{}", addr.port()), handle)
}

#[test]
fn performs_http_get_with_headers_and_body() {
    let (base, handle) = spawn_test_server(|stream| {
        let body = b"<h1>Hello</h1>";
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        stream.write_all(resp.as_bytes()).unwrap();
        stream.write_all(body).unwrap();
    });

    let client = HttpClient::new(HttpClientConfig::default());
    let url = Url::parse(&format!("{base}/index.html")).unwrap();
    let resp = client.get(&url).unwrap();

    assert_eq!(resp.status, 200);
    assert_eq!(resp.status_text, "OK");
    assert_eq!(
        resp.header("content-type"),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(resp.body, b"<h1>Hello</h1>");
    assert!(!resp.from_cache);
    handle.join().unwrap();
}

#[test]
fn decodes_chunked_transfer_encoding() {
    let (base, handle) = spawn_test_server(|stream| {
        let resp = concat!(
            "HTTP/1.1 200 OK\r\n",
            "Transfer-Encoding: chunked\r\n\r\n",
            "5\r\nHello\r\n",
            "7\r\n, Orion\r\n",
            "0\r\n\r\n"
        );
        stream.write_all(resp.as_bytes()).unwrap();
    });

    let client = HttpClient::new(HttpClientConfig::default());
    let resp = client.get(&Url::parse(&base).unwrap()).unwrap();
    assert_eq!(resp.body, b"Hello, Orion");
    handle.join().unwrap();
}

#[test]
fn follows_relative_redirects_and_caches_responses() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = thread::spawn(move || {
        for i in 0..2 {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                if i == 0 {
                    let resp =
                        "HTTP/1.1 302 Found\r\nLocation: /final.css\r\nContent-Length: 0\r\n\r\n";
                    stream.write_all(resp.as_bytes()).unwrap();
                } else {
                    let body = b"body { color: black; }";
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/css\r\nCache-Control: max-age=60\r\nContent-Length: {}\r\n\r\n",
                        body.len()
                    );
                    stream.write_all(resp.as_bytes()).unwrap();
                    stream.write_all(body).unwrap();
                }
            }
        }
    });

    let cache = Arc::new(MemoryCache::new());
    let client = HttpClient::new(HttpClientConfig::default()).with_cache(cache);
    let loader = ResourceLoader::new(client);

    let start_url = Url::parse(&format!("http://127.0.0.1:{}/old.css", addr.port())).unwrap();
    let first = loader
        .load(ResourceKind::CssStylesheet, &start_url)
        .unwrap();
    assert!(!first.from_cache);
    assert_eq!(first.url.path(), "/final.css");
    assert_eq!(first.bytes, b"body { color: black; }");

    // Second request to final URL hits cache without touching TCP listener
    let second = loader
        .load(ResourceKind::CssStylesheet, &first.url)
        .unwrap();
    assert!(second.from_cache);
    assert_eq!(second.bytes, b"body { color: black; }");

    handle.join().unwrap();
}

#[test]
fn rejects_unsafe_redirects_and_unsupported_schemes() {
    let client = HttpClient::new(HttpClientConfig::default());

    let file_url = Url::parse("file:///C:/Windows/System32/drivers/etc/hosts").unwrap();
    assert_eq!(
        client.get(&file_url).unwrap_err().code(),
        "ORION_NET_UNSUPPORTED_SCHEME"
    );

    let (base, handle) = spawn_test_server(|stream| {
        let resp =
            "HTTP/1.1 302 Found\r\nLocation: file:///etc/passwd\r\nContent-Length: 0\r\n\r\n";
        stream.write_all(resp.as_bytes()).unwrap();
    });

    let err = client.get(&Url::parse(&base).unwrap()).unwrap_err();
    assert_eq!(err.code(), "ORION_NET_UNSAFE_REDIRECT");
    handle.join().unwrap();
}

#[test]
fn enforces_timeouts_and_malformed_response_checks() {
    let (base_malformed, h1) = spawn_test_server(|stream| {
        stream.write_all(b"NOT_HTTP\r\n\r\n").unwrap();
    });
    let client = HttpClient::new(HttpClientConfig::default());
    let err = client
        .get(&Url::parse(&base_malformed).unwrap())
        .unwrap_err();
    assert_eq!(err.code(), "ORION_NET_MALFORMED_RESPONSE");
    h1.join().unwrap();

    let (base_timeout, h2) = spawn_test_server(|_stream| {
        thread::sleep(Duration::from_millis(250));
    });
    let fast_cfg = HttpClientConfig {
        default_timeout: Duration::from_millis(50),
        ..HttpClientConfig::default()
    };
    let fast_client = HttpClient::new(fast_cfg);
    assert!(fast_client
        .get(&Url::parse(&base_timeout).unwrap())
        .is_err());
    h2.join().unwrap();
}

struct MockTlsDowngradeStream {
    inner: Cursor<Vec<u8>>,
}

impl Read for MockTlsDowngradeStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.inner.read(buf)
    }
}

impl Write for MockTlsDowngradeStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct MockTlsConnector;

impl TlsConnector for MockTlsConnector {
    fn connect(
        &self,
        _host: &str,
        _port: u16,
        _timeout: Duration,
        policy: &TlsPolicy,
    ) -> Result<Box<dyn ReadWrite>> {
        policy.validate()?;
        let raw = b"HTTP/1.1 301 Moved Permanently\r\nLocation: http://example.com/\r\nContent-Length: 0\r\n\r\n".to_vec();
        Ok(Box::new(MockTlsDowngradeStream {
            inner: Cursor::new(raw),
        }))
    }
}

#[test]
fn blocks_https_to_http_downgrade_and_insecure_tls_policy() {
    let insecure_cfg = HttpClientConfig {
        tls_policy: TlsPolicy {
            strict_cert_validation: false,
        },
        ..HttpClientConfig::default()
    };
    let insecure_client = HttpClient::new(insecure_cfg);
    let https_url = Url::parse("https://example.com/").unwrap();
    assert_eq!(
        insecure_client.get(&https_url).unwrap_err().code(),
        "ORION_NET_TLS_INSECURE_POLICY"
    );

    let strict_client =
        HttpClient::new(HttpClientConfig::default()).with_tls_connector(Arc::new(MockTlsConnector));
    let err = strict_client.get(&https_url).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Url);
    assert_eq!(err.code(), "ORION_NET_REDIRECT_DOWNGRADE");
}

#[test]
fn returns_explicit_error_when_https_connector_is_absent() {
    let client = HttpClient::new(HttpClientConfig::default());
    let err = client
        .get(&Url::parse("https://example.com/").unwrap())
        .unwrap_err();
    assert_eq!(err.code(), "ORION_NET_TLS_UNAVAILABLE");
    let _ = OrionError::new(ErrorKind::Platform, "TEST", "ok");
}

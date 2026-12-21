//! The read-only HTTP/SSE overlay server (Axum on 127.0.0.1 only).
//!
//! Every route is GET-only and lives under `/overlay/<token>/`. The server
//! can serve the overlay page and stream the current approved render
//! payload; it has no way to change program state, start listening or reach
//! the filesystem. Requests with a foreign `Host` header (DNS rebinding) or a
//! wrong token get a plain 404/421 with no detail. URLs are never logged.

use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use futures_util::stream::{self, StreamExt};
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio_stream::wrappers::WatchStream;

use crate::presentation::program::RenderPayload;

/// At most this many browser sources may be connected at once.
pub const MAX_CLIENTS: usize = 8;

const PAGE: &str = include_str!("assets/overlay.html");
const SCRIPT: &str = include_str!("assets/overlay.js");
const STAGE_CSS: &str = include_str!("../../../src/styles/stage.css");
const FONT: &[u8] = include_bytes!("../../../public/fonts/lato/lato-latin-700-normal.woff2");
const PAGE_CSS: &str = "@font-face{font-family:\"Lato\";font-weight:700;font-style:normal;src:url(\"font.woff2\") format(\"woff2\");}\n\
html,body{margin:0;width:100%;height:100%;background:transparent;overflow:hidden;}\n";
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; connect-src 'self'; \
img-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

pub type ClientsChanged = Arc<dyn Fn(usize) + Send + Sync>;

#[derive(Clone)]
pub struct Shared {
    pub token: Arc<str>,
    pub port: u16,
    pub program: watch::Receiver<Arc<RenderPayload>>,
    pub clients: Arc<AtomicUsize>,
    pub shutdown: watch::Receiver<bool>,
    pub on_clients: ClientsChanged,
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

impl Shared {
    fn authorized(&self, token: &str) -> bool {
        constant_time_eq(token.as_bytes(), self.token.as_bytes())
    }

    fn base(&self) -> String {
        format!("/overlay/{}", self.token)
    }
}

/// Host check, method check and security headers for every response.
async fn guard(State(shared): State<Shared>, request: Request, next: Next) -> Response {
    let allowed = |host: &str| {
        host == format!("127.0.0.1:{}", shared.port) || host == format!("localhost:{}", shared.port)
    };
    let host_ok = request
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .is_some_and(allowed);
    let mut response = if !host_ok {
        StatusCode::MISDIRECTED_REQUEST.into_response()
    } else if request.method() != axum::http::Method::GET
        && request.method() != axum::http::Method::HEAD
    {
        StatusCode::METHOD_NOT_ALLOWED.into_response()
    } else {
        next.run(request).await
    };
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        "cross-origin-resource-policy",
        HeaderValue::from_static("same-origin"),
    );
    response
}

fn typed(content_type: &'static str, body: impl Into<Body>) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    (headers, body.into()).into_response()
}

async fn page(State(s): State<Shared>, Path(token): Path<String>) -> Response {
    if !s.authorized(&token) {
        return StatusCode::NOT_FOUND.into_response();
    }
    typed(
        "text/html; charset=utf-8",
        PAGE.replace("{{BASE}}", &s.base()),
    )
}

async fn css(State(s): State<Shared>, Path(token): Path<String>) -> Response {
    if !s.authorized(&token) {
        return StatusCode::NOT_FOUND.into_response();
    }
    typed("text/css; charset=utf-8", format!("{PAGE_CSS}{STAGE_CSS}"))
}

async fn script(State(s): State<Shared>, Path(token): Path<String>) -> Response {
    if !s.authorized(&token) {
        return StatusCode::NOT_FOUND.into_response();
    }
    typed("text/javascript; charset=utf-8", SCRIPT)
}

async fn font(State(s): State<Shared>, Path(token): Path<String>) -> Response {
    if !s.authorized(&token) {
        return StatusCode::NOT_FOUND.into_response();
    }
    typed("font/woff2", FONT)
}

async fn state(State(s): State<Shared>, Path(token): Path<String>) -> Response {
    if !s.authorized(&token) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let payload = s.program.borrow().clone();
    axum::Json(payload.as_ref().clone()).into_response()
}

/// Decrements the client count when an event stream is dropped.
struct ClientGuard {
    clients: Arc<AtomicUsize>,
    on_clients: ClientsChanged,
}

impl Drop for ClientGuard {
    fn drop(&mut self) {
        let now = self.clients.fetch_sub(1, Ordering::SeqCst) - 1;
        (self.on_clients)(now);
    }
}

async fn events(State(s): State<Shared>, Path(token): Path<String>) -> Response {
    if !s.authorized(&token) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let previous = s.clients.fetch_add(1, Ordering::SeqCst);
    if previous >= MAX_CLIENTS {
        s.clients.fetch_sub(1, Ordering::SeqCst);
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    (s.on_clients)(previous + 1);
    let guard = ClientGuard {
        clients: s.clients.clone(),
        on_clients: s.on_clients.clone(),
    };
    let mut shutdown = s.shutdown.clone();
    let hello = stream::once(async {
        Ok::<_, Infallible>(
            Event::default()
                .retry(Duration::from_secs(2))
                .comment("voxlumeo"),
        )
    });
    // WatchStream yields the current payload first, then every change.
    let updates = WatchStream::new(s.program.clone()).map(move |payload| {
        let _keep_alive_while_streaming = &guard;
        Ok::<_, Infallible>(
            Event::default()
                .event("render")
                .json_data(payload.as_ref())
                .unwrap_or_else(|_| Event::default().comment("encode error")),
        )
    });
    let until_shutdown = async move {
        let _ = shutdown.wait_for(|stop| *stop).await;
    };
    let goodbye = stream::once(async {
        Ok::<_, Infallible>(Event::default().event("shutdown").data("stopped"))
    });
    let body = hello
        .chain(updates.take_until(until_shutdown))
        .chain(goodbye);
    Sse::new(body)
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
        .into_response()
}

async fn not_found() -> StatusCode {
    StatusCode::NOT_FOUND
}

pub fn router(shared: Shared) -> Router {
    Router::new()
        .route("/overlay/{token}", get(page))
        .route("/overlay/{token}/", get(page))
        .route("/overlay/{token}/stage.css", get(css))
        .route("/overlay/{token}/overlay.js", get(script))
        .route("/overlay/{token}/font.woff2", get(font))
        .route("/overlay/{token}/state", get(state))
        .route("/overlay/{token}/events", get(events))
        .fallback(not_found)
        .layer(middleware::from_fn_with_state(shared.clone(), guard))
        .with_state(shared)
}

/// Serve until `shutdown` turns true. Event streams end first (they watch the
/// same signal), so graceful shutdown cannot hang on open browser sources.
pub async fn serve(listener: TcpListener, shared: Shared) {
    let mut shutdown = shared.shutdown.clone();
    let app = router(shared).into_make_service_with_connect_info::<SocketAddr>();
    let result = axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let _ = shutdown.wait_for(|stop| *stop).await;
        })
        .await;
    if let Err(err) = result {
        log::warn!("overlay server stopped with an error: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presentation::program::{OutputTarget, ProgramState};
    use std::net::Ipv4Addr;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn start() -> (
        u16,
        watch::Sender<Arc<RenderPayload>>,
        watch::Sender<bool>,
        Arc<AtomicUsize>,
    ) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let program = ProgramState::new("epoch".into());
        let (tx, rx) = watch::channel(Arc::new(program.render(OutputTarget::Overlay)));
        let (stop_tx, stop_rx) = watch::channel(false);
        let clients = Arc::new(AtomicUsize::new(0));
        let shared = Shared {
            token: Arc::from("a".repeat(64)),
            port,
            program: rx,
            clients: clients.clone(),
            shutdown: stop_rx,
            on_clients: Arc::new(|_| {}),
        };
        tokio::spawn(serve(listener, shared));
        (port, tx, stop_tx, clients)
    }

    async fn raw(port: u16, request: String) -> String {
        let mut stream = tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut buf = vec![0u8; 16 * 1024];
        let n = tokio::time::timeout(Duration::from_secs(2), stream.read(&mut buf))
            .await
            .unwrap()
            .unwrap();
        String::from_utf8_lossy(&buf[..n]).into_owned()
    }

    fn get(port: u16, path: &str, host: &str) -> String {
        format!("GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n")
    }

    #[tokio::test]
    async fn serves_page_with_security_headers_only_for_the_token() {
        let (port, _tx, _stop, _) = start().await;
        let token = "a".repeat(64);
        let ok = raw(port, get(port, &format!("/overlay/{token}/"), "127.0.0.1")).await;
        assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
        let lower = ok.to_lowercase();
        assert!(lower.contains("content-security-policy: default-src 'none'"));
        assert!(lower.contains("referrer-policy: no-referrer"));
        assert!(!lower.contains("access-control-allow-origin"));
        assert!(ok.contains(&format!("/overlay/{token}/overlay.js")));

        let wrong = raw(
            port,
            get(port, &format!("/overlay/{}/", "b".repeat(64)), "127.0.0.1"),
        )
        .await;
        assert!(wrong.starts_with("HTTP/1.1 404"), "{wrong}");
        let root = raw(port, get(port, "/", "localhost")).await;
        assert!(root.starts_with("HTTP/1.1 404"));
    }

    #[tokio::test]
    async fn rejects_foreign_hosts_and_writes() {
        let (port, _tx, _stop, _) = start().await;
        let token = "a".repeat(64);
        let rebinding = raw(
            port,
            get(port, &format!("/overlay/{token}/state"), "evil.example"),
        )
        .await;
        assert!(rebinding.starts_with("HTTP/1.1 421"), "{rebinding}");
        let post = raw(
            port,
            format!("POST /overlay/{token}/state HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
        )
        .await;
        assert!(post.starts_with("HTTP/1.1 405"), "{post}");
    }

    #[tokio::test]
    async fn state_reports_blank_on_start() {
        let (port, _tx, _stop, _) = start().await;
        let token = "a".repeat(64);
        let body = raw(
            port,
            get(port, &format!("/overlay/{token}/state"), "127.0.0.1"),
        )
        .await;
        assert!(body.contains("\"visible\":false"), "{body}");
        assert!(body.contains("\"lines\":[]"));
    }

    #[tokio::test]
    async fn event_stream_sends_snapshot_counts_clients_and_ends_on_shutdown() {
        let (port, _tx, stop, clients) = start().await;
        let token = "a".repeat(64);
        let mut stream = tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .unwrap();
        stream
            .write_all(get(port, &format!("/overlay/{token}/events"), "127.0.0.1").as_bytes())
            .await
            .unwrap();
        let mut buf = vec![0u8; 8192];
        let mut text = String::new();
        while !text.contains("event: render") {
            let n = tokio::time::timeout(Duration::from_secs(2), stream.read(&mut buf))
                .await
                .unwrap()
                .unwrap();
            text.push_str(&String::from_utf8_lossy(&buf[..n]));
        }
        assert!(text.contains("text/event-stream"));
        assert_eq!(clients.load(Ordering::SeqCst), 1);
        stop.send(true).unwrap();
        let mut rest = String::new();
        loop {
            match tokio::time::timeout(Duration::from_secs(2), stream.read(&mut buf))
                .await
                .unwrap()
            {
                Ok(0) | Err(_) => break,
                Ok(n) => rest.push_str(&String::from_utf8_lossy(&buf[..n])),
            }
        }
        assert!(rest.contains("event: shutdown"), "{rest}");
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(clients.load(Ordering::SeqCst), 0);
    }
}
